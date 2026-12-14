//! Native Metal PBR-Remastered HDR 3D renderer (`wgpu 30`) shared with Masonry 0.5 / Vello 0.12.1.
//!
//! Render Graph (Milestone 2 Full Pipeline):
//!   Pass 0: Live `256^2 x 6` `Rgba16Float` Reflection Cubemap around player car (amortized 2 faces/frame)
//!   Pass 1: 4-Cascade Texel-Snapped Directional Shadow Maps (`2048^2 x 4` `Depth32Float`)
//!   Pass 2: Main HDR `Rgba16Float` Scene Pass (Sky + Frustum-Culled MC3/GT4 World + 5-Node Clearcoat Cars + FX)
//!   Pass 3: 4-Level Dual-Kawase HDR Bloom Pyramid -> AgX Punchy Filmic Tone Mapping -> Vello HUD Composite

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use frankenrace_sim::{WORLD_BOUNDS, WORLD_UNITS_PER_METER, track_catalog};
use glam::{Mat4, Vec3, Vec4};

use crate::asset_format::{
    BakedCar3d, BakedTexture, BakedWorld3d, CarNodeRange, CarVertex, StreetlampPoint,
    WINDSCREEN_NODE, WorldDrawGroup, WorldVertex, find_assets3d_dir,
};
use crate::camera::CameraRig3d;
use crate::garage::MAX_CONVOY;
use crate::procedural_track::build_procedural_track;
use crate::sky::evaluate_atmosphere;
use crate::snapshot::{Camera3dMode, CarSnapshot3d, RenderSnapshot3d};
use crate::wet_gpu::SharedGpuWetSurface;

const SHADERS_WGSL: &str = include_str!("shaders.wgsl");
const SHADOW_SIZE: u32 = 2048;
const CSM_CASCADES: usize = 4;
const ENV_CUBE_SIZE: u32 = 256;
const MAX_DYNAMIC_LIGHTS: usize = 48;
const MAX_DYNAMIC_SPOTS: usize = 12;
const MAX_CAR_DRAW_SLOTS: usize = 128;
const MAX_PASS_SLOTS: usize = 12; // 4 shadow cascades + 6 cubemap faces
const UNIFORM_STRIDE: u64 = 256; // Metal minUniformBufferOffsetAlignment

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLightPoint {
    pos_radius: [f32; 4],
    color_int: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSpotBeam {
    pos_range: [f32; 4],
    dir_cos: [f32; 4],
    color_int: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuCarShadowBox {
    pos_yaw: [f32; 4],
    half_ext: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    csm_vp: [[[f32; 4]; 4]; CSM_CASCADES],
    csm_splits: [f32; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    ambient_sky: [f32; 4],
    ambient_ground: [f32; 4],
    fog_color: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    wet_bounds: [f32; 4],
    post_params: [f32; 4],
    env_params: [f32; 4],
    lights: [GpuLightPoint; MAX_DYNAMIC_LIGHTS],
    spots: [GpuSpotBeam; MAX_DYNAMIC_SPOTS],
    car_ao: [GpuCarShadowBox; MAX_CONVOY],
    convoy: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassMatrixUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye_pos: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CarUniforms {
    model: [[f32; 4]; 4],
    accent: [f32; 4],
    flags: [f32; 4],
    custom: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FxVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
    kind: u32,
    seed: f32,
}

struct GpuWorld {
    key: String,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    groups: Vec<WorldDrawGroup>,
    tex_bind_groups: Vec<wgpu::BindGroup>,
    streetlamps: Vec<StreetlampPoint>,
    is_tokyo: bool,
}

struct GpuCar {
    // Some baked meshes are centered on the axles, others on the body.
    body_center_x: f32,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    nodes: Vec<CarNodeRange>,
    windscreen: Option<CarNodeRange>,
    tex_bind_group: Option<wgpu::BindGroup>,
}

// Unlike the opaque body, the thin sheet must not cast a solid shadow or
// consume another dynamic transform. Its trim and glass share the body slot.
fn take_windscreen(nodes: &mut Vec<CarNodeRange>) -> Option<CarNodeRange> {
    let index = nodes.iter().position(|n| n.node_id == WINDSCREEN_NODE)?;
    Some(nodes.remove(index))
}

impl GpuCar {
    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        indices: std::ops::Range<u32>,
        offset: u32,
        uniforms: &wgpu::BindGroup,
        fallback: &wgpu::BindGroup,
        mirror: bool,
    ) {
        pass.set_bind_group(1, self.tex_bind_group.as_ref().unwrap_or(fallback), &[]);
        pass.set_bind_group(2, uniforms, &[offset]);
        pass.set_vertex_buffer(0, self.vbuf.slice(..));
        pass.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(indices, 0, 0..if mirror { 2 } else { 1 });
    }
}

struct RenderTargets {
    width: u32,
    height: u32,
    hdr_view: wgpu::TextureView,
    depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    depth_copy_tex: wgpu::Texture,
    bg_fx_depth: wgpu::BindGroup,
    // 4-level Dual-Kawase bloom pyramid: mip0 (1/2), mip1 (1/4), mip2 (1/8), mip3 (1/16) + upsample outputs
    bloom_down: [wgpu::TextureView; 4],
    bloom_up: [wgpu::TextureView; 3], // up2 (1/8), up1 (1/4), up0 (1/2)
    ldr_tex: wgpu::Texture,
    ldr_view: wgpu::TextureView,
    bg_extract: wgpu::BindGroup,
    bg_down: [wgpu::BindGroup; 3],
    bg_up: [wgpu::BindGroup; 3],
    bg_tonemap: wgpu::BindGroup,
}

pub struct Renderer3d {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    camera_rig: CameraRig3d,
    pub last_camera: crate::Camera3dState,

    albedo_bgl: wgpu::BindGroupLayout,
    car_tex_bgl: wgpu::BindGroupLayout,
    fx_depth_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    albedo_sampler: wgpu::Sampler,
    linear_sampler: wgpu::Sampler,
    default_white_bg: wgpu::BindGroup,
    default_car_tex_bg: wgpu::BindGroup,
    flat_normal_view: wgpu::TextureView,
    neutral_orm_view: wgpu::TextureView,

    frame_buf: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    pass_dyn_buf: wgpu::Buffer,
    pass_dyn_bg: wgpu::BindGroup,
    car_dyn_buf: wgpu::Buffer,
    car_dyn_bg: wgpu::BindGroup,

    post_extract_buf: wgpu::Buffer,
    post_down_bufs: [wgpu::Buffer; 3],
    post_up_bufs: [wgpu::Buffer; 3],
    post_tonemap_buf: wgpu::Buffer,

    // 4-cascade CSM shadow array views
    shadow_layer_views: [wgpu::TextureView; CSM_CASCADES],
    // Live 256^2 x 6 reflection cubemap face views + depth
    env_face_views: [wgpu::TextureView; 6],
    env_depth_view: wgpu::TextureView,
    env_cube_seeded: bool,
    env_next_face: usize,

    sky_pipeline: wgpu::RenderPipeline,
    shadow_world_pipeline: wgpu::RenderPipeline,
    shadow_car_pipeline: wgpu::RenderPipeline,
    env_sky_pipeline: wgpu::RenderPipeline,
    env_world_opaque_pipeline: wgpu::RenderPipeline,
    env_world_additive_pipeline: wgpu::RenderPipeline,
    world_opaque_pipeline: wgpu::RenderPipeline,
    world_translucent_pipeline: wgpu::RenderPipeline,
    world_additive_pipeline: wgpu::RenderPipeline,
    car_pipeline: wgpu::RenderPipeline,
    pane_pipeline: wgpu::RenderPipeline,
    fx_pipeline: wgpu::RenderPipeline,
    bloom_extract_pipeline: wgpu::RenderPipeline,
    kawase_down_pipeline: wgpu::RenderPipeline,
    kawase_up_pipeline: wgpu::RenderPipeline,
    tonemap_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,

    fx_vbuf: wgpu::Buffer,
    fx_vbuf_cap: usize,

    wet_gpu: Option<SharedGpuWetSurface>,
    targets: Option<RenderTargets>,
    world: Option<GpuWorld>,
    cars: HashMap<String, GpuCar>,
}

fn world_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x3 },
        wgpu::VertexAttribute { offset: 24, shader_location: 2, format: wgpu::VertexFormat::Float32x2 },
        wgpu::VertexAttribute { offset: 32, shader_location: 3, format: wgpu::VertexFormat::Unorm8x4 },
        wgpu::VertexAttribute { offset: 36, shader_location: 4, format: wgpu::VertexFormat::Uint32 },
        wgpu::VertexAttribute { offset: 40, shader_location: 5, format: wgpu::VertexFormat::Uint32 },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<WorldVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: ATTRS,
    }
}

fn car_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x3 },
        wgpu::VertexAttribute { offset: 24, shader_location: 2, format: wgpu::VertexFormat::Float32x2 },
        wgpu::VertexAttribute { offset: 32, shader_location: 3, format: wgpu::VertexFormat::Unorm8x4 },
        wgpu::VertexAttribute { offset: 36, shader_location: 4, format: wgpu::VertexFormat::Uint32 },
        wgpu::VertexAttribute { offset: 40, shader_location: 5, format: wgpu::VertexFormat::Uint32 },
        wgpu::VertexAttribute { offset: 44, shader_location: 6, format: wgpu::VertexFormat::Float32 },
        wgpu::VertexAttribute {
            offset: 48,
            shader_location: 7,
            format: wgpu::VertexFormat::Float32x4,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<CarVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: ATTRS,
    }
}

fn fx_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
        wgpu::VertexAttribute { offset: 20, shader_location: 2, format: wgpu::VertexFormat::Float32x4 },
        wgpu::VertexAttribute { offset: 36, shader_location: 3, format: wgpu::VertexFormat::Uint32 },
        wgpu::VertexAttribute { offset: 40, shader_location: 4, format: wgpu::VertexFormat::Float32 },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<FxVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: ATTRS,
    }
}

/// Extract 6 normalized Gribb-Hartmann frustum planes from column-major `view_proj` (`Mat4`).
fn extract_frustum_planes(vp: Mat4) -> [Vec4; 6] {
    let r0 = vp.row(0);
    let r1 = vp.row(1);
    let r2 = vp.row(2);
    let r3 = vp.row(3);
    let raw = [
        r3 + r0, // left
        r3 - r0, // right
        r3 + r1, // bottom
        r3 - r1, // top
        r2,      // near (WebGPU/Metal [0, 1] Z)
        r3 - r2, // far
    ];
    raw.map(|p| {
        let len = p.truncate().length().max(1e-6);
        p / len
    })
}

fn sphere_in_frustum(planes: &[Vec4; 6], sphere: [f32; 4]) -> bool {
    let c = Vec3::new(sphere[0], sphere[1], sphere[2]);
    let r = sphere[3];
    for p in planes {
        if p.truncate().dot(c) + p.w < -r {
            return false;
        }
    }
    true
}

/// Builds a texel-snapped orthographic directional shadow cascade centered around `focus`.
fn build_csm_cascade(focus: Vec3, sun_dir: Vec3, radius_m: f32) -> Mat4 {
    let up = if sun_dir.y.abs() > 0.98 { Vec3::Z } else { Vec3::Y };
    let dist_back = radius_m * 1.9 + 45.0;
    let light_view = Mat4::look_at_rh(focus + sun_dir * dist_back, focus, up);
    // Texel-snap light-space origin to eliminate shadow edge shimmer while driving!
    let texel_world = (radius_m * 2.0) / SHADOW_SIZE as f32;
    let origin_ls = light_view.transform_point3(Vec3::ZERO);
    let snap_x = (origin_ls.x / texel_world).floor() * texel_world - origin_ls.x;
    let snap_y = (origin_ls.y / texel_world).floor() * texel_world - origin_ls.y;
    let snapped_view = Mat4::from_translation(Vec3::new(snap_x, snap_y, 0.0)) * light_view;
    let proj = Mat4::orthographic_rh(
        -radius_m,
        radius_m,
        -radius_m,
        radius_m,
        1.0,
        radius_m * 3.8 + 110.0,
    );
    proj * snapped_view
}

impl Renderer3d {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frankenrace-3d-shaders-m2"),
            source: wgpu::ShaderSource::Wgsl(SHADERS_WGSL.into()),
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("3d-linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let albedo_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("3d-albedo-sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("3d-shadow-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        // 4-Cascade Shadow Map Array (2048^2 x 4 Depth32Float)
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-csm-shadow-array"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: CSM_CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_array_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadow_layer_views = std::array::from_fn(|i| {
            shadow_tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });

        // Live 256^2 x 6 HDR Reflection Cubemap around player car
        let env_cube_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-live-env-cubemap"),
            size: wgpu::Extent3d {
                width: ENV_CUBE_SIZE,
                height: ENV_CUBE_SIZE,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let env_cube_view = env_cube_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        });
        let env_face_views = std::array::from_fn(|i| {
            env_cube_tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let env_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-env-cube-depth"),
            size: wgpu::Extent3d {
                width: ENV_CUBE_SIZE,
                height: ENV_CUBE_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let env_depth_view = env_depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let wet_gpu = SharedGpuWetSurface::new(&device, &queue).ok();

        let white_tex = Self::upload_texture(
            &device,
            &queue,
            &BakedTexture {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            },
        );
        let white_view = white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let white_srgb_tex = Self::upload_texture_ex(
            &device,
            &queue,
            &BakedTexture {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            },
            true,
            false,
        );
        let white_srgb_view = white_srgb_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let flat_normal_tex = Self::upload_texture_ex(
            &device,
            &queue,
            &BakedTexture {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 255],
            },
            false,
            true,
        );
        let flat_normal_view = flat_normal_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let neutral_orm_tex = Self::upload_texture_ex(
            &device,
            &queue,
            &BakedTexture {
                width: 1,
                height: 1,
                rgba: vec![255, 128, 0, 255],
            },
            false,
            false,
        );
        let neutral_orm_view = neutral_orm_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let wet_view_ref = wet_gpu.as_ref().map_or(&white_view, |w| &w.output_view);

        // Group 0 (Main Scene): FrameUniforms + CSM Shadow Array + Wet Surface + Live Env Cubemap
        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-frame-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-frame-uniforms"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-frame-bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_array_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(wet_view_ref) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&linear_sampler) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&env_cube_view) },
            ],
        });

        // Dynamic PassMatrixUniform Group 0 for CSM Cascades + Env Cubemap faces (zero texture usage conflict!)
        let pass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-pass-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<PassMatrixUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let pass_dyn_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-pass-dyn-buf"),
            size: UNIFORM_STRIDE * MAX_PASS_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pass_dyn_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-pass-dyn-bg"),
            layout: &pass_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &pass_dyn_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<PassMatrixUniform>() as u64),
                }),
            }],
        });

        // Group 1: Albedo Texture
        let albedo_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-albedo-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let default_white_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-default-white-bg"),
            layout: &albedo_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&white_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&albedo_sampler) },
            ],
        });

        // Group 1 (Cars): sRGB Albedo + Sampler + Normal Map + ORM Map
        let car_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-car-tex-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let default_car_tex_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-default-car-tex-bg"),
            layout: &car_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white_srgb_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&albedo_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&flat_normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&neutral_orm_view),
                },
            ],
        });

        // Group 2: Dynamic Per-Car Draw Uniforms
        let car_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-car-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<CarUniforms>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let car_dyn_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-car-dyn-uniforms"),
            size: UNIFORM_STRIDE * MAX_CAR_DRAW_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let car_dyn_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-car-dyn-bg"),
            layout: &car_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &car_dyn_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<CarUniforms>() as u64),
                }),
            }],
        });

        // Post-process & Composite BGL
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-post-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let mk_post_buf = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let post_extract_buf = mk_post_buf("3d-post-extract");
        let post_down_bufs = [
            mk_post_buf("3d-post-down-0"),
            mk_post_buf("3d-post-down-1"),
            mk_post_buf("3d-post-down-2"),
        ];
        let post_up_bufs = [
            mk_post_buf("3d-post-up-0"),
            mk_post_buf("3d-post-up-1"),
            mk_post_buf("3d-post-up-2"),
        ];
        let post_tonemap_buf = mk_post_buf("3d-post-tonemap");

        // FX Scene-Depth BGL (Group 1 for soft-particle depth fade)
        let fx_depth_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-fx-depth-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        // Pipeline layouts
        let frame_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-frame-only-layout"),
            bind_group_layouts: &[Some(&frame_bgl)],
            immediate_size: 0,
        });
        let fx_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-fx-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&fx_depth_bgl)],
            immediate_size: 0,
        });
        let world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-world-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&albedo_bgl)],
            immediate_size: 0,
        });
        let car_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-car-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&car_tex_bgl), Some(&car_bgl)],
            immediate_size: 0,
        });
        let pass_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-pass-only-layout"),
            bind_group_layouts: &[Some(&pass_bgl)],
            immediate_size: 0,
        });
        let pass_world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-pass-world-layout"),
            bind_group_layouts: &[Some(&pass_bgl), Some(&albedo_bgl)],
            immediate_size: 0,
        });
        let shadow_car_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-shadow-car-layout"),
            bind_group_layouts: &[Some(&pass_bgl), Some(&car_tex_bgl), Some(&car_bgl)],
            immediate_size: 0,
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-post-layout"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });

        let hdr_format = wgpu::TextureFormat::Rgba16Float;
        let additive_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };

        // Sky dome pipelines (main & env cubemap)
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-sky-pipeline"),
            layout: Some(&frame_only_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let env_sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-env-sky-pipeline"),
            layout: Some(&pass_only_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_env_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // Env cubemap world pipelines
        let mk_env_world = |label, blend, depth_write| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pass_world_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_env_world"),
                    compilation_options: Default::default(),
                    buffers: &[Some(world_vertex_layout())],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_env_world"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let env_world_opaque_pipeline = mk_env_world("3d-env-world-opaque", None, true);
        let env_world_additive_pipeline =
            mk_env_world("3d-env-world-additive", Some(additive_blend), false);

        // Shadow pipelines
        let shadow_depth_state = wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: 1,
                slope_scale: 1.4,
                clamp: 0.0,
            },
        };
        let shadow_world_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("3d-shadow-world"),
                layout: Some(&pass_only_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow_world"),
                    compilation_options: Default::default(),
                    buffers: &[Some(world_vertex_layout())],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(shadow_depth_state.clone()),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
        let shadow_car_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-shadow-car"),
            layout: Some(&shadow_car_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow_car"),
                compilation_options: Default::default(),
                buffers: &[Some(car_vertex_layout())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(shadow_depth_state),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });

        // Main world PBR pipelines
        let mk_world_pipeline = |label, blend, depth_write| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&world_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_world"),
                    compilation_options: Default::default(),
                    buffers: &[Some(world_vertex_layout())],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_world"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let world_opaque_pipeline = mk_world_pipeline("3d-world-opaque", None, true);
        let world_translucent_pipeline = mk_world_pipeline(
            "3d-world-translucent",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        let world_additive_pipeline =
            mk_world_pipeline("3d-world-additive", Some(additive_blend), false);

        // Car PBR + Clearcoat + Cubemap IBL pipeline
        let make_car_pipeline = |label, entry, blend, write| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&car_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_car"),
                    compilation_options: Default::default(),
                    buffers: &[Some(car_vertex_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let car_pipeline = make_car_pipeline("3d-car-pbr", "fs_car", None, true);
        let pane_pipeline = make_car_pipeline(
            "3d-windscreen",
            "fs_pane",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );

        // FX pipeline (with depth-buffer soft-particle fade)
        let fx_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-fx"),
            layout: Some(&fx_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fx"),
                compilation_options: Default::default(),
                buffers: &[Some(fx_vertex_layout())],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_fx"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // Post-processing pipelines (Dual-Kawase + AgX Filmic + Vello Composite)
        let mk_post_pipeline = |label, entry, format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&post_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let bloom_extract_pipeline =
            mk_post_pipeline("3d-bloom-extract", "fs_bloom_extract", hdr_format);
        let kawase_down_pipeline =
            mk_post_pipeline("3d-kawase-down", "fs_kawase_down", hdr_format);
        let kawase_up_pipeline = mk_post_pipeline("3d-kawase-up", "fs_kawase_up", hdr_format);
        let tonemap_pipeline =
            mk_post_pipeline("3d-tonemap-agx", "fs_tonemap", wgpu::TextureFormat::Rgba8Unorm);
        let composite_pipeline = mk_post_pipeline(
            "3d-vello-composite",
            "fs_composite",
            wgpu::TextureFormat::Rgba8Unorm,
        );

        let fx_vbuf_cap = 16384;
        let fx_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-fx-vbuf"),
            size: (fx_vbuf_cap * std::mem::size_of::<FxVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut cars = HashMap::new();
        cars.insert("__gt_wing".to_string(), build_gt_wing_gpu(&device));

        Self {
            device,
            queue,
            camera_rig: CameraRig3d::new(),
            last_camera: crate::Camera3dState::default(),
            albedo_bgl,
            car_tex_bgl,
            fx_depth_bgl,
            post_bgl,
            albedo_sampler,
            linear_sampler,
            default_white_bg,
            default_car_tex_bg,
            flat_normal_view,
            neutral_orm_view,
            frame_buf,
            frame_bg,
            pass_dyn_buf,
            pass_dyn_bg,
            car_dyn_buf,
            car_dyn_bg,
            post_extract_buf,
            post_down_bufs,
            post_up_bufs,
            post_tonemap_buf,
            shadow_layer_views,
            env_face_views,
            env_depth_view,
            env_cube_seeded: false,
            env_next_face: 0,
            sky_pipeline,
            shadow_world_pipeline,
            shadow_car_pipeline,
            env_sky_pipeline,
            env_world_opaque_pipeline,
            env_world_additive_pipeline,
            world_opaque_pipeline,
            world_translucent_pipeline,
            world_additive_pipeline,
            car_pipeline,
            pane_pipeline,
            fx_pipeline,
            bloom_extract_pipeline,
            kawase_down_pipeline,
            kawase_up_pipeline,
            tonemap_pipeline,
            composite_pipeline,
            fx_vbuf,
            fx_vbuf_cap,
            wet_gpu,
            targets: None,
            world: None,
            cars,
        }
    }

    pub fn snap_camera(&mut self) {
        self.camera_rig.snap_next();
    }

    fn upload_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex: &BakedTexture,
    ) -> wgpu::Texture {
        Self::upload_texture_ex(device, queue, tex, false, false)
    }

    fn upload_texture_ex(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex: &BakedTexture,
        srgb: bool,
        is_normal: bool,
    ) -> wgpu::Texture {
        #[inline]
        fn srgb_u8_to_lin(c: u8) -> f32 {
            let s = f32::from(c) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        #[inline]
        fn lin_to_srgb_u8(v: f32) -> u8 {
            let c = v.clamp(0.0, 1.0);
            let s = if c <= 0.0031308 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (s * 255.0).round().clamp(0.0, 255.0) as u8
        }

        let w = tex.width.max(1);
        let h = tex.height.max(1);
        let mip_count = (w.max(h).ilog2() + 1).max(1);
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let gpu_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-baked-tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let expected = (w as usize) * (h as usize) * 4;
        let mut cur_w = w;
        let mut cur_h = h;
        let mut cur_rgba = if tex.rgba.len() >= expected {
            tex.rgba[..expected].to_vec()
        } else {
            let mut padded = vec![255u8; expected];
            padded[..tex.rgba.len()].copy_from_slice(&tex.rgba);
            padded
        };

        for level in 0..mip_count {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu_tex,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &cur_rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(cur_w * 4),
                    rows_per_image: Some(cur_h),
                },
                wgpu::Extent3d {
                    width: cur_w,
                    height: cur_h,
                    depth_or_array_layers: 1,
                },
            );
            if level + 1 >= mip_count {
                break;
            }
            let next_w = (cur_w / 2).max(1);
            let next_h = (cur_h / 2).max(1);
            let mut next_rgba = vec![0u8; (next_w as usize) * (next_h as usize) * 4];
            for ny in 0..next_h {
                let sy0 = (ny * 2).min(cur_h - 1);
                let sy1 = (sy0 + 1).min(cur_h - 1);
                for nx in 0..next_w {
                    let sx0 = (nx * 2).min(cur_w - 1);
                    let sx1 = (sx0 + 1).min(cur_w - 1);
                    let coords = [(sx0, sy0), (sx1, sy0), (sx0, sy1), (sx1, sy1)];
                    let dst = ((ny * next_w + nx) * 4) as usize;
                    if is_normal {
                        let (mut nx_s, mut ny_s, mut nz_s) = (0.0f32, 0.0f32, 0.0f32);
                        for (sx, sy) in coords {
                            let off = ((sy * cur_w + sx) * 4) as usize;
                            nx_s += f32::from(cur_rgba[off]) * (2.0 / 255.0) - 1.0;
                            ny_s += f32::from(cur_rgba[off + 1]) * (2.0 / 255.0) - 1.0;
                            nz_s += f32::from(cur_rgba[off + 2]) * (2.0 / 255.0) - 1.0;
                        }
                        let len = (nx_s * nx_s + ny_s * ny_s + nz_s * nz_s).sqrt();
                        let (rx, ry, rz) = if len > 1e-4 {
                            (nx_s / len, ny_s / len, nz_s / len)
                        } else {
                            (0.0, 0.0, 1.0)
                        };
                        next_rgba[dst] = ((rx * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                        next_rgba[dst + 1] =
                            ((ry * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                        next_rgba[dst + 2] =
                            ((rz * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                        next_rgba[dst + 3] = 255;
                    } else if srgb {
                        let (mut wr, mut wg, mut wb, mut wsum) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                        let (mut pr, mut pg, mut pb) = (0.0f32, 0.0f32, 0.0f32);
                        let (mut asum, mut amin, mut amax) = (0u32, 255u8, 0u8);
                        for (sx, sy) in coords {
                            let off = ((sy * cur_w + sx) * 4) as usize;
                            let r = srgb_u8_to_lin(cur_rgba[off]);
                            let g = srgb_u8_to_lin(cur_rgba[off + 1]);
                            let b = srgb_u8_to_lin(cur_rgba[off + 2]);
                            let a = cur_rgba[off + 3];
                            let af = f32::from(a) / 255.0;
                            pr += r;
                            pg += g;
                            pb += b;
                            asum += u32::from(a);
                            amin = amin.min(a);
                            amax = amax.max(a);
                            if a > 0 {
                                wr += r * af;
                                wg += g * af;
                                wb += b * af;
                                wsum += af;
                            }
                        }
                        let (lr, lg, lb) = if wsum > 1e-5 {
                            (wr / wsum, wg / wsum, wb / wsum)
                        } else {
                            (pr * 0.25, pg * 0.25, pb * 0.25)
                        };
                        let mut a_avg = (asum / 4) as f32;
                        if amin < 32 && amax > 200 {
                            a_avg = (a_avg * 1.15).min(255.0);
                        }
                        next_rgba[dst] = lin_to_srgb_u8(lr);
                        next_rgba[dst + 1] = lin_to_srgb_u8(lg);
                        next_rgba[dst + 2] = lin_to_srgb_u8(lb);
                        next_rgba[dst + 3] = a_avg.round().clamp(0.0, 255.0) as u8;
                    } else {
                        let mut wr = 0u32;
                        let mut wg = 0u32;
                        let mut wb = 0u32;
                        let mut wsum = 0u32;
                        let mut pr = 0u32;
                        let mut pg = 0u32;
                        let mut pb = 0u32;
                        let mut asum = 0u32;
                        let mut amin = 255u8;
                        let mut amax = 0u8;
                        for (sx, sy) in coords {
                            let off = ((sy * cur_w + sx) * 4) as usize;
                            let r = u32::from(cur_rgba[off]);
                            let g = u32::from(cur_rgba[off + 1]);
                            let b = u32::from(cur_rgba[off + 2]);
                            let a = cur_rgba[off + 3];
                            let au = u32::from(a);
                            pr += r;
                            pg += g;
                            pb += b;
                            asum += au;
                            amin = amin.min(a);
                            amax = amax.max(a);
                            if au > 0 {
                                wr += r * au;
                                wg += g * au;
                                wb += b * au;
                                wsum += au;
                            }
                        }
                        let (r_out, g_out, b_out) = if let (Some(r), Some(g), Some(b)) = (
                            wr.checked_div(wsum),
                            wg.checked_div(wsum),
                            wb.checked_div(wsum),
                        ) {
                            (r.min(255) as u8, g.min(255) as u8, b.min(255) as u8)
                        } else {
                            ((pr / 4) as u8, (pg / 4) as u8, (pb / 4) as u8)
                        };
                        let mut a_avg = (asum / 4) as f32;
                        if amin < 32 && amax > 200 {
                            a_avg = (a_avg * 1.15).min(255.0);
                        }
                        next_rgba[dst] = r_out;
                        next_rgba[dst + 1] = g_out;
                        next_rgba[dst + 2] = b_out;
                        next_rgba[dst + 3] = a_avg.round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            cur_w = next_w;
            cur_h = next_h;
            cur_rgba = next_rgba;
        }
        gpu_tex
    }

    fn ensure_targets(&mut self, width: u32, height: u32) {
        let w = width.max(16);
        let h = height.max(16);
        if let Some(t) = &self.targets
            && t.width == w
            && t.height == h
        {
            return;
        }
        let mk_tex = |label, tw, th, format, usage| {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: tw,
                    height: th,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };

        let hdr_usage =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let (_, hdr_view) = mk_tex("3d-hdr", w, h, wgpu::TextureFormat::Rgba16Float, hdr_usage);
        let (depth_tex, depth_view) = mk_tex(
            "3d-depth",
            w,
            h,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let (depth_copy_tex, depth_copy_view) = mk_tex(
            "3d-depth-copy",
            w,
            h,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let bg_fx_depth = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-bg-fx-depth"),
            layout: &self.fx_depth_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&depth_copy_view),
            }],
        });

        let bloom_dims = [
            ((w / 2).max(8), (h / 2).max(8)),
            ((w / 4).max(4), (h / 4).max(4)),
            ((w / 8).max(4), (h / 8).max(4)),
            ((w / 16).max(2), (h / 16).max(2)),
        ];
        let bloom_down = [
            mk_tex("3d-bdown-0", bloom_dims[0].0, bloom_dims[0].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
            mk_tex("3d-bdown-1", bloom_dims[1].0, bloom_dims[1].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
            mk_tex("3d-bdown-2", bloom_dims[2].0, bloom_dims[2].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
            mk_tex("3d-bdown-3", bloom_dims[3].0, bloom_dims[3].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
        ];
        let bloom_up = [
            mk_tex("3d-bup-2", bloom_dims[2].0, bloom_dims[2].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
            mk_tex("3d-bup-1", bloom_dims[1].0, bloom_dims[1].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
            mk_tex("3d-bup-0", bloom_dims[0].0, bloom_dims[0].1, wgpu::TextureFormat::Rgba16Float, hdr_usage).1,
        ];
        let (ldr_tex, ldr_view) = mk_tex(
            "3d-ldr",
            w,
            h,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );

        let mk_post_bg = |label, va: &wgpu::TextureView, vb: &wgpu::TextureView, buf: &wgpu::Buffer| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.post_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(va) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(vb) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.linear_sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: buf.as_entire_binding() },
                ],
            })
        };

        let bg_extract = mk_post_bg("3d-bg-extract", &hdr_view, &hdr_view, &self.post_extract_buf);
        let bg_down = [
            mk_post_bg("3d-bg-down-0", &bloom_down[0], &bloom_down[0], &self.post_down_bufs[0]),
            mk_post_bg("3d-bg-down-1", &bloom_down[1], &bloom_down[1], &self.post_down_bufs[1]),
            mk_post_bg("3d-bg-down-2", &bloom_down[2], &bloom_down[2], &self.post_down_bufs[2]),
        ];
        let bg_up = [
            mk_post_bg("3d-bg-up-2", &bloom_down[3], &bloom_down[2], &self.post_up_bufs[0]),
            mk_post_bg("3d-bg-up-1", &bloom_up[0], &bloom_down[1], &self.post_up_bufs[1]),
            mk_post_bg("3d-bg-up-0", &bloom_up[1], &bloom_down[0], &self.post_up_bufs[2]),
        ];
        let bg_tonemap = mk_post_bg("3d-bg-tonemap", &hdr_view, &bloom_up[2], &self.post_tonemap_buf);

        self.targets = Some(RenderTargets {
            width: w,
            height: h,
            hdr_view,
            depth_tex,
            depth_view,
            depth_copy_tex,
            bg_fx_depth,
            bloom_down,
            bloom_up,
            ldr_tex,
            ldr_view,
            bg_extract,
            bg_down,
            bg_up,
            bg_tonemap,
        });
    }

    fn ensure_world(&mut self, snap: &RenderSnapshot3d) {
        let want_key = if snap.camera_mode == Camera3dMode::GarageShowroom {
            snap.showroom_scene_id
                .clone()
                .map(|id| format!("showroom:{id}"))
                .unwrap_or_else(|| format!("route:{}", snap.route_id))
        } else if let Some(city) = &snap.city_id {
            format!("city:{city}:{}", snap.route_id)
        } else {
            format!("route:{}", snap.route_id)
        };
        if self.world.as_ref().is_some_and(|w| w.key == want_key) {
            return;
        }

        let baked_world = find_assets3d_dir().and_then(|root| {
            if snap.camera_mode == Camera3dMode::GarageShowroom
                && let Some(sid) = &snap.showroom_scene_id
            {
                let p = root.join("showrooms").join(format!("{sid}.fr3d"));
                if let Ok(w) = BakedWorld3d::load_file(&p) {
                    return Some(w);
                }
            }
            let gt4_slug = snap.route_id.strip_prefix("gt4/").unwrap_or(&snap.route_id);
            let gt4_p = root.join("gt4_courses").join(format!("{gt4_slug}.fr3d"));
            if let Ok(w) = BakedWorld3d::load_file(&gt4_p) {
                return Some(w);
            }
            if let Some(city) = &snap.city_id {
                let city_p = root.join("cities").join(format!("{city}.fr3d"));
                if let Ok(w) = BakedWorld3d::load_file(&city_p) {
                    return Some(w);
                }
            }
            None
        });

        let world_data = baked_world.unwrap_or_else(|| {
            let cat = track_catalog();
            let route = cat
                .route_by_id(&snap.route_id)
                .unwrap_or(&cat.routes[0]);
            build_procedural_track(route, snap.is_dijon)
        });

        let vbuf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-world-vbuf"),
            size: (world_data.vertices.len().max(1) * std::mem::size_of::<WorldVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !world_data.vertices.is_empty() {
            self.queue
                .write_buffer(&vbuf, 0, bytemuck::cast_slice(&world_data.vertices));
        }
        let ibuf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-world-ibuf"),
            size: (world_data.indices.len().max(1) * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !world_data.indices.is_empty() {
            self.queue
                .write_buffer(&ibuf, 0, bytemuck::cast_slice(&world_data.indices));
        }

        let tex_bind_groups = world_data
            .textures
            .iter()
            .map(|t| {
                let gpu_tex = Self::upload_texture(&self.device, &self.queue, t);
                let view = gpu_tex.create_view(&wgpu::TextureViewDescriptor::default());
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("3d-world-tex-bg"),
                    layout: &self.albedo_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.albedo_sampler) },
                    ],
                })
            })
            .collect();

        let is_tokyo = snap.city_id.as_deref() == Some("tokyo");
        self.world = Some(GpuWorld {
            key: want_key,
            vbuf,
            ibuf,
            groups: world_data.groups,
            tex_bind_groups,
            streetlamps: world_data.streetlamps,
            is_tokyo,
        });
        self.env_cube_seeded = false;
    }

    fn ensure_car(&mut self, car: &CarSnapshot3d) {
        if self.cars.contains_key(&car.model_id) {
            return;
        }
        let mut baked = load_baked_car_from(find_assets3d_dir(), &car.model_id);

        let vbuf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-car-vbuf"),
            size: (baked.vertices.len().max(1) * std::mem::size_of::<CarVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !baked.vertices.is_empty() {
            self.queue
                .write_buffer(&vbuf, 0, bytemuck::cast_slice(&baked.vertices));
        }
        let ibuf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-car-ibuf"),
            size: (baked.indices.len().max(1) * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !baked.indices.is_empty() {
            self.queue
                .write_buffer(&ibuf, 0, bytemuck::cast_slice(&baked.indices));
        }
        let tex_bind_group = baked.textures.first().map(|t| {
            let gpu_tex = Self::upload_texture_ex(&self.device, &self.queue, t, true, false);
            let albedo_view = gpu_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let normal_view_owned = baked.textures.get(1).map(|nt| {
                Self::upload_texture_ex(&self.device, &self.queue, nt, false, true)
                    .create_view(&wgpu::TextureViewDescriptor::default())
            });
            let orm_view_owned = baked.textures.get(2).map(|ot| {
                Self::upload_texture_ex(&self.device, &self.queue, ot, false, false)
                    .create_view(&wgpu::TextureViewDescriptor::default())
            });
            let normal_view = normal_view_owned.as_ref().unwrap_or(&self.flat_normal_view);
            let orm_view = orm_view_owned.as_ref().unwrap_or(&self.neutral_orm_view);
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3d-car-tex-bg"),
                layout: &self.car_tex_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&albedo_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.albedo_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(orm_view),
                    },
                ],
            })
        });
        let (rear, front) = baked
            .vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v.pos[0]), hi.max(v.pos[0]))
            });
        let body_center_x = if rear < front {
            (rear + front) * 0.5
        } else {
            car.body_center_offset_m
        };
        self.cars.insert(
            car.model_id.clone(),
            GpuCar {
                body_center_x,
                vbuf,
                ibuf,
                windscreen: take_windscreen(&mut baked.nodes),
                nodes: baked.nodes,
                tex_bind_group,
            },
        );
    }

    fn build_fx_geometry(
        &self,
        snap: &RenderSnapshot3d,
        cam_eye: Vec3,
        rain_intensity: f32,
        night_factor: f32,
    ) -> Vec<FxVertex> {
        let mut verts = Vec::with_capacity(2048);

        // 1. 3D Tire skid ribbons
        for skid in &snap.skids {
            let dir = skid.p1 - skid.p0;
            let len = dir.length();
            if len < 0.05 {
                continue;
            }
            let side = Vec3::Y.cross(dir / len).normalize_or_zero() * 0.14;
            let a = (skid.alpha * 0.52).clamp(0.0, 0.72);
            let col = [0.02, 0.02, 0.025, a];
            let q0 = skid.p0 - side;
            let q1 = skid.p0 + side;
            let q2 = skid.p1 + side;
            let q3 = skid.p1 - side;
            for &(p, uv) in &[
                (q0, [0.0, 0.0]), (q1, [1.0, 0.0]), (q2, [1.0, 1.0]),
                (q0, [0.0, 0.0]), (q2, [1.0, 1.0]), (q3, [0.0, 1.0]),
            ] {
                verts.push(FxVertex { pos: p.to_array(), uv, color: col, kind: 0, seed: 0.0 });
            }
        }

        // 2. Camera-facing depth-soft tire smoke, spray, turf, boost & sparks (velocity-stretched, smooth fade-in/out)
        for pt in &snap.particles {
            let to_cam = (cam_eye - pt.pos).normalize_or_zero();
            let right = Vec3::Y.cross(to_cam).normalize_or_zero();
            let up = to_cam.cross(right).normalize_or_zero();
            let life = pt.alpha.clamp(0.0, 1.0);
            let age = 1.0 - life;
            // Smooth birth fade-in (0..0.18) and smooth dissipation (0.18..1.0) so puffs never pop in/out
            let fade_in = (age / 0.18).clamp(0.0, 1.0);
            let fade_out = (life / 0.65).clamp(0.0, 1.0);
            let env_alpha = (fade_in * fade_in * (3.0 - 2.0 * fade_in)) * (fade_out * fade_out);
            if env_alpha < 0.01 {
                continue;
            }
            let size_var = 0.78 + pt.seed * 0.44;
            let r = (pt.size_m * 0.42 * size_var).clamp(0.08, 0.34) * (0.72 + age * 0.65);
            // Stretch smoke/spray softly along horizontal travel direction so puffs form trails, not bokeh discs
            let vel_screen_x = pt.vel.dot(right);
            let stretch_x = if pt.color_id == 2 {
                (1.15 + vel_screen_x.abs() * 0.04).clamp(1.10, 1.55)
            } else {
                1.0
            };
            let stretch_y = if pt.color_id == 2 { 0.82 } else { 1.0 };
            let col = match pt.color_id {
                0 => [3.2, 1.3, 0.2, env_alpha * 0.80],
                1 => [0.2, 2.0, 3.8, env_alpha * 0.80],
                2 => [0.52, 0.56, 0.62, env_alpha * 0.26],
                3 => [0.20, 0.36, 0.14, env_alpha * 0.55],
                4 => [0.34, 0.24, 0.14, env_alpha * 0.60],
                5 => [3.8, 2.8, 0.7, env_alpha * 0.90],
                _ => [3.6, 1.1, 0.15, env_alpha * 0.90],
            };
            let rx = right * (r * stretch_x);
            let ry = up * (r * stretch_y);
            let p0 = pt.pos - rx - ry;
            let p1 = pt.pos + rx - ry;
            let p2 = pt.pos + rx + ry;
            let p3 = pt.pos - rx + ry;
            for &(p, uv) in &[
                (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
            ] {
                verts.push(FxVertex { pos: p.to_array(), uv, color: col, kind: 1, seed: pt.seed });
            }
        }

        // 2b. Subtle continuous wet-weather tire spray mist behind rolling wheels on wet roads
        if snap.max_water > 0.18 {
            let wet = snap.max_water.clamp(0.0, 1.0);
            let t = snap.race_time_s as f32;
            for (ci, car) in snap.cars.iter().enumerate() {
                if car.speed_mps < 4.5 {
                    continue;
                }
                let speed_f = ((car.speed_mps - 4.5) / 38.0).clamp(0.0, 1.0);
                let fwd = car.forward_xz();
                let right_c = car.right_xz();
                let rear_x = car.body_center_offset_m - car.length_m * 0.44;
                let sides: &[f32] = if car.is_motorcycle { &[0.0] } else { &[-1.0, 1.0] };
                for &side in sides {
                    let wheel_base = car.pos_m
                        + fwd * rear_x
                        + right_c * (side * car.rear_track_m * 0.48);
                    for k in 0..4usize {
                        let phase = (t * (2.6 + speed_f * 2.2)
                            + k as f32 * 0.25
                            + ci as f32 * 0.17
                            + (side + 1.0) * 0.31)
                            .fract();
                        let fade_in = (phase / 0.20).clamp(0.0, 1.0);
                        let fade_out = 1.0 - phase;
                        let a = fade_in * fade_out * fade_out * wet * speed_f * 0.22;
                        if a < 0.008 {
                            continue;
                        }
                        let trail_dist = 0.25 + phase * (1.2 + speed_f * 2.8);
                        let seed = ((ci as f32 * 3.17 + k as f32 * 1.91 + side * 0.73).sin() * 437.5).fract().abs();
                        let jitter = (seed - 0.5) * 0.24;
                        let wp = wheel_base
                            - fwd * trail_dist
                            + right_c * (jitter * (0.4 + phase))
                            + Vec3::Y * (0.14 + phase * (0.28 + speed_f * 0.35));
                        let to_cam = (cam_eye - wp).normalize_or_zero();
                        let r_v = Vec3::Y.cross(to_cam).normalize_or_zero();
                        let u_v = to_cam.cross(r_v).normalize_or_zero();
                        let rad = (0.16 + phase * 0.24).min(0.36);
                        let col = [0.58, 0.63, 0.70, a];
                        let rx = r_v * (rad * 1.35);
                        let ry = u_v * (rad * 0.85);
                        let p0 = wp - rx - ry;
                        let p1 = wp + rx - ry;
                        let p2 = wp + rx + ry;
                        let p3 = wp - rx + ry;
                        for &(p, uv) in &[
                            (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                            (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
                        ] {
                            verts.push(FxVertex { pos: p.to_array(), uv, color: col, kind: 1, seed });
                        }
                    }
                }
            }
        }

        // 3. Exhaust backfire flames
        for car in &snap.cars {
            if car.backfire_intensity > 0.05 {
                let bm = car.body_matrix();
                let rear_x = car.body_center_offset_m - car.length_m * 0.5 - 0.12;
                let sides: &[f32] = if car.is_motorcycle { &[0.0] } else { &[-1.0, 1.0] };
                for &side in sides {
                    let wp = bm.transform_point3(Vec3::new(rear_x, 0.22, side * car.width_m * 0.21));
                    let to_cam = (cam_eye - wp).normalize_or_zero();
                    let right = Vec3::Y.cross(to_cam).normalize_or_zero();
                    let up = to_cam.cross(right).normalize_or_zero();
                    let r = 0.20 * car.backfire_intensity;
                    let col = [4.5, 1.8, 0.35, car.backfire_intensity * 0.85];
                    let p0 = wp - right * r - up * r;
                    let p1 = wp + right * r - up * r;
                    let p2 = wp + right * r + up * r;
                    let p3 = wp - right * r + up * r;
                    for &(p, uv) in &[
                        (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                        (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
                    ] {
                        verts.push(FxVertex { pos: p.to_array(), uv, color: col, kind: 1, seed: 0.42 });
                    }
                }
            }
        }

        // 4. 3D Falling rain streaks (minimum camera-distance shell + finer, denser streaks)
        if rain_intensity > 0.05 {
            let count = (rain_intensity * 420.0) as usize;
            let t = snap.race_time_s as f32;
            let focus = snap.cars.get(snap.player_index).map_or(cam_eye, |c| c.pos_m);
            for i in 0..count {
                let fi = i as f32;
                let rx = ((fi * 17.31).sin() * 43_758.547).fract() * 2.0 - 1.0;
                let rz = ((fi * 31.17).sin() * 29_311.123).fract() * 2.0 - 1.0;
                let ry = (((fi * 7.91).sin() * 19_381.41).fract() - t * 2.8).rem_euclid(1.0);
                let base = focus + Vec3::new(rx * 28.0, ry * 16.0, rz * 28.0);
                let cam_dist = (base - cam_eye).length();
                // Enforce minimum camera-distance shell so no thick blurry lone streak cuts the foreground
                if cam_dist < 5.5 {
                    continue;
                }
                let to_cam = (cam_eye - base) / cam_dist;
                let side = Vec3::Y.cross(to_cam).normalize_or_zero() * 0.0085;
                let drop = Vec3::new(-0.08, -0.52, -0.05);
                let dist_fade = ((cam_dist - 5.5) / 5.0).clamp(0.0, 1.0);
                let col = [0.72, 0.80, 0.92, rain_intensity * 0.22 * dist_fade];
                let p0 = base - side;
                let p1 = base + side;
                let p2 = base + drop + side;
                let p3 = base + drop - side;
                for &(p, uv) in &[
                    (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                    (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
                ] {
                    verts.push(FxVertex { pos: p.to_array(), uv, color: col, kind: 2, seed: 0.0 });
                }
            }
        }

        // 5. Smooth circular radial streetlamp glow halos (kind == 3 -> guaranteed 0.0 before r >= 0.48, zero square boxes)
        if night_factor > 0.14
            && let Some(world) = &self.world
        {
            let glow_a = ((night_factor - 0.14) / 0.65).clamp(0.0, 1.0);
            for lp in &world.streetlamps {
                let p = Vec3::from_array(lp.pos);
                let to_cam = cam_eye - p;
                let dist = to_cam.length();
                if !(2.5..185.0).contains(&dist) {
                    continue;
                }
                let dir = to_cam / dist;
                let right = Vec3::Y.cross(dir).normalize_or_zero();
                let up = dir.cross(right).normalize_or_zero();
                let dist_fade = (1.0 - (dist / 185.0).powi(2)).clamp(0.0, 1.0);
                let r = (1.55 + dist * 0.012).min(2.8);
                let col = [
                    lp.color[0] * 1.45,
                    lp.color[1] * 1.32,
                    lp.color[2] * 1.15,
                    0.46 * glow_a * dist_fade,
                ];
                let p0 = p - right * r - up * r;
                let p1 = p + right * r - up * r;
                let p2 = p + right * r + up * r;
                let p3 = p - right * r + up * r;
                for &(pt, uv) in &[
                    (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                    (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
                ] {
                    verts.push(FxVertex { pos: pt.to_array(), uv, color: col, kind: 3, seed: 0.0 });
                }
            }
        }
        // 5b. Subtle front-facing headlamp lens glints at dusk/night (recessed over lenses, strictly front-hemisphere)
        if night_factor > 0.25 {
            let hl_a = ((night_factor - 0.25) / 0.55).clamp(0.0, 1.0);
            for car in &snap.cars {
                let bm = car.body_matrix();
                let fwd = bm.transform_vector3(Vec3::X).normalize_or_zero();
                let front_x = car.body_center_offset_m + car.length_m * 0.39;
                let lateral = if car.is_motorcycle { 0.0 } else { car.width_m * 0.33 };
                let sides: &[f32] = if car.is_motorcycle { &[0.0] } else { &[-1.0, 1.0] };
                for &side in sides {
                    let lp = bm.transform_point3(Vec3::new(front_x, 0.39, side * lateral));
                    let to_cam = cam_eye - lp;
                    let dist = to_cam.length();
                    if !(0.8..120.0).contains(&dist) {
                        continue;
                    }
                    let dir = to_cam / dist;
                    let facing = dir.dot(fwd);
                    if facing < 0.22 {
                        continue;
                    }
                    let face_f = ((facing - 0.22) / 0.55).clamp(0.0, 1.0);
                    let right_b = Vec3::Y.cross(dir).normalize_or_zero();
                    let up_b = dir.cross(right_b).normalize_or_zero();
                    let r = 0.14 * (0.8 + 0.2 * face_f);
                    let col = [2.4, 2.2, 1.82, 0.42 * hl_a * face_f];
                    let p0 = lp - right_b * r - up_b * r;
                    let p1 = lp + right_b * r - up_b * r;
                    let p2 = lp + right_b * r + up_b * r;
                    let p3 = lp - right_b * r + up_b * r;
                    for &(pt, uv) in &[
                        (p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]),
                        (p0, [0.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]),
                    ] {
                        verts.push(FxVertex { pos: pt.to_array(), uv, color: col, kind: 3, seed: 0.0 });
                    }
                }
            }
        }
        verts
    }

    /// Renders the full PBR-Remastered HDR 3D pipeline into internal `ldr_view`.
    pub fn render_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        width: u32,
        height: u32,
        snap: &RenderSnapshot3d,
    ) -> bool {
        self.ensure_targets(width, height);
        let showroom = snap.camera_mode == Camera3dMode::GarageShowroom;
        let studio = showroom && snap.showroom_scene_id.as_deref() == Some(crate::garage::STUDIO);
        if !studio {
            self.ensure_world(snap);
        }
        // Browsing a long catalog must not retain every full-resolution GPU
        // model. Keep the current convoy and the shared accessory when trimming.
        if showroom && self.cars.len() >= 16 {
            self.cars.retain(|id, _| {
                id == "__gt_wing" || snap.cars.iter().any(|car| car.model_id == *id)
            });
        }
        for car in &snap.cars {
            self.ensure_car(car);
        }

        let wet_ran = if let Some(wet) = &mut self.wet_gpu {
            wet.encode_if_dirty(&self.queue, encoder, &snap.water, snap.light_mode)
        } else {
            false
        };

        // Keep the race world resident without drawing it behind the studio.
        let backdrop = self.world.as_ref().filter(|_| !studio);
        let is_tokyo = backdrop.is_some_and(|w| w.is_tokyo);
        let rain = snap.showers.iter().copied().fold(0.0f32, f32::max);
        let mut atmo = evaluate_atmosphere(snap.time_of_day_hours, snap.max_water, rain, is_tokyo);

        let sx0 = (snap.stage_x_range[0].clamp(0.0, 0.9) * width as f32).floor();
        let sx1 = (snap.stage_x_range[1].clamp(0.1, 1.0) * width as f32).ceil();
        let sw = (sx1 - sx0).max(32.0);
        let sh = height.max(32) as f32;
        let aspect = sw / sh;

        let is_showroom_stage = showroom && snap.showroom_scene_id.is_some();
        let mut effective_snap = snap.clone();
        if is_showroom_stage && effective_snap.showroom_car_index < effective_snap.cars.len() {
            if studio {
                atmo = evaluate_atmosphere(12.8, 0., 0., false);
                atmo.bloom_strength = 0.19;
                effective_snap.max_water = 0.;
                effective_snap.skids.clear();
                effective_snap.particles.clear();
            }
            atmo.ambient_sky += Vec3::splat(0.11);
            atmo.ambient_ground += Vec3::splat(0.07);
            // The Garage supplies the complete moving lineup. Standalone captures may
            // instead supply the whole grid and request a single parked car.
            if snap.garage_motion.is_none() {
                effective_snap.cars.swap(0, snap.showroom_car_index);
                effective_snap.cars.truncate(1);
                effective_snap.showroom_car_index = 0;
            }
            effective_snap.player_index = 0;
            for parked in &mut effective_snap.cars {
                parked.pos_m = Vec3::ZERO;
                parked.heading_rad = 0.;
                parked.road_pitch_rad = 0.;
                parked.road_roll_rad = 0.;
                parked.roll_rad = 0.;
                parked.pitch_rad = 0.;
                parked.heave_m = 0.;
                parked.bike_lean_rad = 0.;
                parked.speed_mps = 0.;
            }
        }
        if showroom && let Some(car) = effective_snap.cars.get(effective_snap.showroom_car_index) {
            let (length, height) = snap
                .garage_motion
                .as_ref()
                .map_or((car.length_m, car.height_m), |motion| {
                    (motion.length, motion.height)
                });
            let fit = if studio {
                // Leave room for the banner and slot strip on compact stages.
                (length / (3.55 * aspect)).max(height / 1.5).clamp(0.9, 2.1)
            } else {
                (length / (4.5 * aspect)).clamp(0.88, 1.65)
            };
            effective_snap.orbit_distance_m *= fit;
        }
        let mut cam = self.camera_rig.update(&effective_snap, |_a, _b| None);
        if let Some(motion) = &snap.garage_motion {
            motion.stage(&mut effective_snap, &mut cam, aspect);
            // Match visual bumpers to the layout without moving the shadow
            // or changing the parked pose when the camera comes back down.
            for car in &mut effective_snap.cars {
                if let Some(mesh) = self.cars.get(&car.model_id) {
                    let shift = (car.body_center_offset_m - mesh.body_center_x) * motion.marker;
                    car.pos_m += car.forward_xz() * shift;
                    car.body_center_offset_m -= shift;
                }
            }
        }
        self.last_camera = cam;
        let view = cam.view_matrix();
        let proj = cam.proj_matrix(aspect);
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();
        let cam_frustum = extract_frustum_planes(view_proj);

        let focus = if is_showroom_stage {
            Vec3::ZERO
        } else {
            effective_snap
                .cars
                .get(if snap.camera_mode == Camera3dMode::GarageShowroom {
                    effective_snap.showroom_car_index
                } else {
                    effective_snap.player_index
                })
                .map_or(Vec3::ZERO, |c| c.pos_m)
        };

        // ---- Build 4-Cascade CSM Matrices + Dynamic Pass Buffer ----
        let csm_radii = [18.0f32, 55.0, 150.0, 420.0];
        let mut csm_mats = [Mat4::IDENTITY; CSM_CASCADES];
        for ci in 0..CSM_CASCADES {
            let m = build_csm_cascade(focus, atmo.sun_dir, csm_radii[ci]);
            csm_mats[ci] = m;
            let pu = PassMatrixUniform {
                view_proj: m.to_cols_array_2d(),
                inv_view_proj: m.inverse().to_cols_array_2d(),
                eye_pos: [focus.x, focus.y, focus.z, atmo.night_factor],
            };
            self.queue.write_buffer(
                &self.pass_dyn_buf,
                (ci as u64) * UNIFORM_STRIDE,
                bytemuck::bytes_of(&pu),
            );
        }

        // ---- PASS 0: Live 256^2 x 6 Dynamic Reflection Cubemap around Player Car ----
        // Standard WebGPU/Metal cube face orientations (+X, -X, +Y, -Y, +Z, -Z)
        let cube_eye = focus + Vec3::Y * 1.45;
        let cube_proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_2, 1.0, 0.5, 420.0);
        let cube_dirs: [(Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y),
            (Vec3::Y, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::Z),
            (Vec3::Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
        ];
        let faces_to_render: Vec<usize> = if !self.env_cube_seeded {
            self.env_cube_seeded = true;
            (0..6).collect()
        } else {
            let f0 = self.env_next_face % 6;
            let f1 = (self.env_next_face + 1) % 6;
            self.env_next_face = (self.env_next_face + 2) % 6;
            vec![f0, f1]
        };

        for &fi in &faces_to_render {
            let (dir, up) = cube_dirs[fi];
            let cv = Mat4::look_at_rh(cube_eye, cube_eye + dir, up);
            let cvp = cube_proj * cv;
            let pu = PassMatrixUniform {
                view_proj: cvp.to_cols_array_2d(),
                inv_view_proj: cvp.inverse().to_cols_array_2d(),
                eye_pos: [cube_eye.x, cube_eye.y, cube_eye.z, atmo.night_factor],
            };
            let pass_slot = (CSM_CASCADES + fi) as u32;
            let dyn_off = pass_slot * UNIFORM_STRIDE as u32;
            self.queue.write_buffer(
                &self.pass_dyn_buf,
                u64::from(dyn_off),
                bytemuck::bytes_of(&pu),
            );
            let face_frustum = extract_frustum_planes(cvp);

            let mut cpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-env-cube-face-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.env_face_views[fi],
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.env_depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            cpass.set_pipeline(&self.env_sky_pipeline);
            cpass.set_bind_group(0, &self.pass_dyn_bg, &[dyn_off]);
            cpass.draw(0..3, 0..1);

            if let Some(world) = backdrop {
                cpass.set_vertex_buffer(0, world.vbuf.slice(..));
                cpass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);

                cpass.set_pipeline(&self.env_world_opaque_pipeline);
                cpass.set_bind_group(0, &self.pass_dyn_bg, &[dyn_off]);
                for g in &world.groups {
                    if matches!(g.bucket, 0 | 1 | 4 | 5) && sphere_in_frustum(&face_frustum, g.sphere) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        cpass.set_bind_group(1, bg, &[]);
                        cpass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
                cpass.set_pipeline(&self.env_world_additive_pipeline);
                cpass.set_bind_group(0, &self.pass_dyn_bg, &[dyn_off]);
                for g in &world.groups {
                    if g.bucket == 3 && sphere_in_frustum(&face_frustum, g.sphere) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        cpass.set_bind_group(1, bg, &[]);
                        cpass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }
        }

        // ---- Gather 48 nearest streetlamps, 12 headlamp spot cones, and car contact AO boxes ----
        let mut gpu_lights = [GpuLightPoint {
            pos_radius: [0.0; 4],
            color_int: [0.0; 4],
        }; MAX_DYNAMIC_LIGHTS];
        let mut light_count = 0usize;

        if let Some(world) = backdrop
            && atmo.night_factor > 0.05
        {
            let mut sorted: Vec<(f32, &StreetlampPoint)> = world
                .streetlamps
                .iter()
                .map(|l| ((Vec3::from_array(l.pos) - focus).length_squared(), l))
                .filter(|(d2, _)| *d2 < 260.0 * 260.0)
                .collect();
            sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, lp) in sorted.into_iter().take(MAX_DYNAMIC_LIGHTS - 4) {
                gpu_lights[light_count] = GpuLightPoint {
                    pos_radius: [lp.pos[0], lp.pos[1], lp.pos[2], lp.radius_m],
                    color_int: [lp.color[0], lp.color[1], lp.color[2], lp.intensity * atmo.night_factor],
                };
                light_count += 1;
            }
        }

        let mut gpu_spots = [GpuSpotBeam { pos_range: [0.0; 4], dir_cos: [0.0; 4], color_int: [0.0; 4] }; MAX_DYNAMIC_SPOTS];
        let mut spot_count = 0usize;
        // Gate headlamp projection beams strictly to dusk/night (zero bright beams on sunlit midday asphalt)
        let headlamp_strength = if atmo.night_factor > 0.12 {
            (((atmo.night_factor - 0.12) / 0.88) * 5.2).clamp(0.0, 5.4)
        } else {
            0.0
        };
        let brake_bounce_strength = if atmo.night_factor > 0.15 {
            (((atmo.night_factor - 0.15) / 0.85) * 0.16).clamp(0.0, 0.18)
        } else {
            0.0
        };

        let mut car_ao = [GpuCarShadowBox {
            pos_yaw: [0.0; 4],
            half_ext: [0.0; 4],
        }; MAX_CONVOY];
        for (ci, car) in effective_snap.cars.iter().enumerate() {
            if ci < MAX_CONVOY {
                let fwd = car.forward_xz();
                let center = car.pos_m + fwd * car.body_center_offset_m;
                let ao_half_w = if car.is_motorcycle {
                    (car.width_m * 0.28).clamp(0.18, 0.30)
                } else {
                    car.width_m * 0.5
                };
                car_ao[ci] = GpuCarShadowBox {
                    pos_yaw: [center.x, car.pos_m.y, center.z, car.heading_rad],
                    half_ext: [car.length_m * 0.5, ao_half_w, 1.0, car.road_pitch_rad],
                };
            }
            let bm = car.body_matrix();
            let beam_dir = bm.transform_vector3(Vec3::new(1.0, -0.34, 0.0)).normalize_or_zero();
            let sides: &[f32] = if car.is_motorcycle { &[0.0] } else { &[-1.0, 1.0] };
            if headlamp_strength > 0.05 && spot_count + sides.len() <= MAX_DYNAMIC_SPOTS {
                let front_x = car.body_center_offset_m + car.length_m * 0.44;
                let lateral = if car.is_motorcycle { 0.0 } else { car.width_m * 0.32 };
                for &side in sides {
                    let origin = bm.transform_point3(Vec3::new(front_x, 0.56, side * lateral));
                    gpu_spots[spot_count] = GpuSpotBeam {
                        pos_range: [origin.x, origin.y, origin.z, 72.0],
                        dir_cos: [beam_dir.x, beam_dir.y, beam_dir.z, 0.40],
                        color_int: [1.0, 0.94, 0.82, headlamp_strength],
                    };
                    spot_count += 1;
                }
            }
            if car.braking_visual
                && brake_bounce_strength > 0.005
                && light_count + sides.len() <= MAX_DYNAMIC_LIGHTS
            {
                // Dusk/night crimson road-bounce behind tail clusters (placed low & back so it lights road, not rear bumper)
                let lateral = if car.is_motorcycle { 0.0 } else { car.width_m * 0.34 };
                for &side in sides {
                    let tail = bm.transform_point3(Vec3::new(
                        car.body_center_offset_m - car.length_m * 0.5 - 0.55,
                        0.28,
                        side * lateral,
                    ));
                    gpu_lights[light_count] = GpuLightPoint {
                        pos_radius: [tail.x, tail.y, tail.z, 3.0],
                        color_int: [1.0, 0.06, 0.04, brake_bounce_strength],
                    };
                    light_count += 1;
                }
            }
        }

        let scale = WORLD_UNITS_PER_METER as f32;
        let wet_min_x = WORLD_BOUNDS[0] as f32 / scale;
        let wet_min_z = WORLD_BOUNDS[1] as f32 / scale;
        let wet_inv_x = 1.0 / (WORLD_BOUNDS[2] as f32 / scale);
        let wet_inv_z = 1.0 / (WORLD_BOUNDS[3] as f32 / scale);

        let frame_u = FrameUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            csm_vp: [
                csm_mats[0].to_cols_array_2d(),
                csm_mats[1].to_cols_array_2d(),
                csm_mats[2].to_cols_array_2d(),
                csm_mats[3].to_cols_array_2d(),
            ],
            csm_splits: csm_radii,
            camera_pos: [cam.eye.x, cam.eye.y, cam.eye.z, snap.race_time_s as f32],
            sun_dir: [atmo.sun_dir.x, atmo.sun_dir.y, atmo.sun_dir.z, atmo.sun_intensity],
            sun_color: [atmo.sun_color.x, atmo.sun_color.y, atmo.sun_color.z, atmo.night_factor],
            ambient_sky: [atmo.ambient_sky.x, atmo.ambient_sky.y, atmo.ambient_sky.z, atmo.wetness],
            ambient_ground: [atmo.ambient_ground.x, atmo.ambient_ground.y, atmo.ambient_ground.z, atmo.rain_intensity],
            fog_color: [atmo.fog_color.x, atmo.fog_color.y, atmo.fog_color.z, atmo.fog_density],
            sky_zenith: [atmo.sky_zenith.x, atmo.sky_zenith.y, atmo.sky_zenith.z, atmo.exposure],
            sky_horizon: [atmo.sky_horizon.x, atmo.sky_horizon.y, atmo.sky_horizon.z, atmo.bloom_strength],
            wet_bounds: [wet_min_x, wet_min_z, wet_inv_x, wet_inv_z],
            post_params: [
                atmo.bloom_threshold,
                light_count as f32,
                spot_count as f32,
                if snap.is_dijon && self.wet_gpu.is_some() {
                    1.0
                } else {
                    0.0
                },
            ],
            env_params: [
                1.0, // live cubemap is always seeded!
                if studio {
                    2.
                } else if is_showroom_stage {
                    1.
                } else {
                    0.
                },
                0.0,
                effective_snap.cars.len().min(MAX_CONVOY) as f32,
            ],
            lights: gpu_lights,
            spots: gpu_spots,
            car_ao,
            convoy: [
                effective_snap.showroom_car_index as f32,
                snap.garage_motion
                    .as_ref()
                    .map_or(0., |motion| motion.marker),
                effective_snap
                    .cars
                    .get(effective_snap.showroom_car_index)
                    .map_or(0., |c| c.height_m),
                0.,
            ],
        };
        self.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&frame_u));

        // ---- Precompute dynamic car node draw list ----
        struct CarDrawCmd {
            model_id: String,
            first_index: u32,
            index_count: u32,
            dyn_offset: u32,
        }
        let mut car_draws = Vec::with_capacity(64);
        let mut panes = Vec::new();
        let mut slot_idx = 0usize;

        for car in &effective_snap.cars {
            let Some(gpu_car) = self.cars.get(&car.model_id) else {
                continue;
            };
            let body_m = car.body_matrix();
            let wheel_base_m = car.wheel_base_matrix();
            let has_tex = gpu_car.tex_bind_group.is_some();
            // Apply GT4 Pat0 factory paint override if selected in Garage Showroom
            let paint_rgb = match car.paint_index {
                1 => [0.92, 0.92, 0.90], // Championship White
                2 => [0.16, 0.05, 0.28], // Midnight Purple III
                3 => [0.02, 0.14, 0.62], // Bayside Blue
                4 => [0.76, 0.03, 0.04], // Monza Red
                5 => [0.92, 0.68, 0.02], // Sunburst Yellow
                6 => [0.02, 0.22, 0.08], // British Racing Green
                7 => [0.52, 0.56, 0.62], // Titanium Silver
                8 => [0.03, 0.03, 0.04], // Obsidian Black
                _ => car.accent_rgb,
            };

            let rim_rgb = match car.custom_rim_id.as_deref() {
                Some("Gold Mesh" | "gold") => Some([0.88, 0.66, 0.14]),
                Some("Bronze TE37" | "bronze") => Some([0.52, 0.30, 0.12]),
                Some("Gunmetal" | "gunmetal") => Some([0.18, 0.21, 0.26]),
                Some("Chrome Lip" | "chrome") => Some([0.94, 0.96, 1.00]),
                _ => None,
            };

            for node in &gpu_car.nodes {
                if node.index_count == 0 || slot_idx >= MAX_CAR_DRAW_SLOTS {
                    continue;
                }
                let (model_mat, brake_heat) = match node.node_id {
                    0 => (body_m, 0.0),
                    1..=4 => {
                        let w_i = (node.node_id - 1) as usize;
                        let w = car.wheels[w_i];
                        let piv = Vec3::from_array(node.pivot) + Vec3::Y * w.wheel_y_offset_m;
                        let is_right = w_i == 1 || w_i == 3;
                        let camber = if is_right { w.camber_rad } else { -w.camber_rad };
                        let local = Mat4::from_translation(piv)
                            * Mat4::from_rotation_y(-w.steer_rad)
                            * Mat4::from_rotation_x(camber)
                            * Mat4::from_rotation_z(-w.spin_rad);
                        (wheel_base_m * local, w.brake_heat)
                    }
                    5..=8 => {
                        let w_i = (node.node_id - 5) as usize;
                        let w = car.wheels[w_i];
                        let piv = Vec3::from_array(node.pivot) + Vec3::Y * w.wheel_y_offset_m;
                        let is_right = w_i == 1 || w_i == 3;
                        let camber = if is_right { w.camber_rad } else { -w.camber_rad };
                        let local = Mat4::from_translation(piv)
                            * Mat4::from_rotation_y(-w.steer_rad)
                            * Mat4::from_rotation_x(camber);
                        (wheel_base_m * local, 0.0)
                    }
                    9 => {
                        let piv = Vec3::from_array(node.pivot);
                        let deploy = car.active_wing_deploy;
                        let local = Mat4::from_translation(piv + Vec3::Y * (deploy * 0.09))
                            * Mat4::from_rotation_z(-deploy * 0.24);
                        (body_m * local, 0.0)
                    }
                    _ => (body_m, 0.0),
                };

                let is_wheel_node = matches!(node.node_id, 1..=4);
                let tex_flag = if !has_tex {
                    0.0
                } else if car.paint_index > 0 && node.node_id == 0 {
                    2.0
                } else {
                    1.0
                };
                let custom = if let Some(rgb) = rim_rgb {
                    [
                        rgb[0],
                        rgb[1],
                        rgb[2],
                        if is_wheel_node && has_tex { 2.0 } else { 1.0 },
                    ]
                } else if is_wheel_node {
                    [0.0, 0.0, 0.0, -1.0]
                } else {
                    [0.0; 4]
                };

                let cu = CarUniforms {
                    model: model_mat.to_cols_array_2d(),
                    accent: [paint_rgb[0], paint_rgb[1], paint_rgb[2], brake_heat],
                    flags: [
                        if atmo.night_factor > 0.18 {
                            ((atmo.night_factor - 0.18) / 0.82).clamp(0.0, 1.0)
                        } else {
                            0.0
                        },
                        if car.braking_visual { 1.0 } else { 0.0 },
                        if car.reverse { 1.0 } else { 0.0 },
                        tex_flag,
                    ],
                    custom,
                };
                let offset = (slot_idx as u64) * UNIFORM_STRIDE;
                self.queue
                    .write_buffer(&self.car_dyn_buf, offset, bytemuck::bytes_of(&cu));
                if node.node_id == 0
                    && let Some(pane) = gpu_car.windscreen
                {
                    let range = pane.first_index..pane.first_index + pane.index_count;
                    panes.push((
                        cam.eye.distance_squared(car.pos_m),
                        gpu_car,
                        offset as u32,
                        range,
                    ));
                }
                car_draws.push(CarDrawCmd {
                    model_id: car.model_id.clone(),
                    first_index: node.first_index,
                    index_count: node.index_count,
                    dyn_offset: offset as u32,
                });
                slot_idx += 1;
            }

            // Optional GT4 Garage 3D Carbon GT Wing Kit mounted on rear deck
            if let Some(wing_kind) = car.custom_wing_id.as_deref()
                && !car.is_motorcycle
                && slot_idx < MAX_CAR_DRAW_SLOTS
                && let Some(wing_gpu) = self.cars.get("__gt_wing")
                && let Some(wnode) = wing_gpu.nodes.first()
            {
                let tall = if wing_kind == "swan_neck" { 1.25 } else { 1.0 };
                let deck_x = car.body_center_offset_m - car.length_m * 0.42;
                let deck_y = car.height_m * 0.72;
                let span_scale = (car.width_m * 0.90).clamp(1.35, 1.95);
                let wing_local = Mat4::from_translation(Vec3::new(deck_x, deck_y, 0.0))
                    * Mat4::from_rotation_z(-0.08 - car.active_wing_deploy * 0.16)
                    * Mat4::from_scale(Vec3::new(1.0, tall, span_scale));
                let cu = CarUniforms {
                    model: (body_m * wing_local).to_cols_array_2d(),
                    accent: [paint_rgb[0], paint_rgb[1], paint_rgb[2], 0.0],
                    flags: [0.0, 0.0, 0.0, 0.0],
                    custom: [0.0; 4],
                };
                let offset = (slot_idx as u64) * UNIFORM_STRIDE;
                self.queue.write_buffer(&self.car_dyn_buf, offset, bytemuck::bytes_of(&cu));
                car_draws.push(CarDrawCmd {
                    model_id: "__gt_wing".to_string(),
                    first_index: wnode.first_index,
                    index_count: wnode.index_count,
                    dyn_offset: offset as u32,
                });
                slot_idx += 1;
            }
        }

        // Upload dynamic FX geometry
        let fx_verts = self.build_fx_geometry(&effective_snap, cam.eye, atmo.rain_intensity, atmo.night_factor);
        if fx_verts.len() > self.fx_vbuf_cap {
            self.fx_vbuf_cap = fx_verts.len().next_power_of_two();
            self.fx_vbuf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("3d-fx-vbuf"),
                size: (self.fx_vbuf_cap * std::mem::size_of::<FxVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !fx_verts.is_empty() {
            self.queue.write_buffer(&self.fx_vbuf, 0, bytemuck::cast_slice(&fx_verts));
        }

        // ---- PASS 1: 4-Cascade Directional Shadow Maps ----
        for (ci, layer_view) in self.shadow_layer_views.iter().enumerate() {
            let dyn_off = (ci as u32) * UNIFORM_STRIDE as u32;
            let csm_frustum = extract_frustum_planes(csm_mats[ci]);
            let mut spass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-csm-cascade-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: layer_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(world) = backdrop {
                spass.set_pipeline(&self.shadow_world_pipeline);
                spass.set_bind_group(0, &self.pass_dyn_bg, &[dyn_off]);
                spass.set_vertex_buffer(0, world.vbuf.slice(..));
                spass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                for g in &world.groups {
                    if (g.bucket == 0 || g.bucket == 1) && sphere_in_frustum(&csm_frustum, g.sphere) {
                        spass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }
            if ci <= 2 {
                spass.set_pipeline(&self.shadow_car_pipeline);
                spass.set_bind_group(0, &self.pass_dyn_bg, &[dyn_off]);
                spass.set_bind_group(1, &self.default_car_tex_bg, &[]);
                for cmd in &car_draws {
                    if let Some(gpu_car) = self.cars.get(&cmd.model_id) {
                        spass.set_bind_group(2, &self.car_dyn_bg, &[cmd.dyn_offset]);
                        spass.set_vertex_buffer(0, gpu_car.vbuf.slice(..));
                        spass.set_index_buffer(gpu_car.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        spass.draw_indexed(cmd.first_index..cmd.first_index + cmd.index_count, 0, 0..1);
                    }
                }
            }
        }

        let targets = self.targets.as_ref().expect("targets created");

        // ---- PASS 2: Main HDR Scene Pass ----
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-hdr-scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.03, b: 0.05, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(sx0, 0.0, sw, sh, 0.0, 1.0);

            // 2a. Sky Dome
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            pass.draw(0..3, 0..1);

            // 2b. Frustum-culled World Opaque / Road / Cutout / Water
            if let Some(world) = backdrop {
                pass.set_vertex_buffer(0, world.vbuf.slice(..));
                pass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);

                pass.set_pipeline(&self.world_opaque_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for g in &world.groups {
                    if matches!(g.bucket, 0 | 1 | 4 | 5) && sphere_in_frustum(&cam_frustum, g.sphere) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }

            // 2c. 5-Node Clearcoat Vehicles with Live Cubemap Reflections
            pass.set_pipeline(&self.car_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for cmd in &car_draws {
                if let Some(gpu_car) = self.cars.get(&cmd.model_id) {
                    gpu_car.draw(
                        &mut pass,
                        cmd.first_index..cmd.first_index + cmd.index_count,
                        cmd.dyn_offset,
                        &self.car_dyn_bg,
                        &self.default_car_tex_bg,
                        studio,
                    );
                }
            }

            // Draw opaque trim into depth before blending the world or any glass.
            panes.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            for &(_, car, offset, ref range) in &panes {
                car.draw(
                    &mut pass,
                    range.clone(),
                    offset,
                    &self.car_dyn_bg,
                    &self.default_car_tex_bg,
                    studio,
                );
            }

            // 2d. World Translucent & Additive Neon (`sb=2`, `sb=3`)
            if let Some(world) = backdrop {
                pass.set_vertex_buffer(0, world.vbuf.slice(..));
                pass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);

                pass.set_pipeline(&self.world_translucent_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for g in &world.groups {
                    if g.bucket == 2 && sphere_in_frustum(&cam_frustum, g.sphere) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }

                pass.set_pipeline(&self.world_additive_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for g in &world.groups {
                    if g.bucket == 3 && sphere_in_frustum(&cam_frustum, g.sphere) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }
            if !panes.is_empty() {
                pass.set_pipeline(&self.pane_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for (_, car, offset, range) in panes {
                    car.draw(
                        &mut pass,
                        range,
                        offset,
                        &self.car_dyn_bg,
                        &self.default_car_tex_bg,
                        false,
                    );
                }
            }
        }

        // ---- PASS 2e: Copy scene depth for soft-particle fade, then draw 3D FX ----
        if !fx_verts.is_empty() {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &targets.depth_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::DepthOnly,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &targets.depth_copy_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::DepthOnly,
                },
                wgpu::Extent3d {
                    width: targets.width,
                    height: targets.height,
                    depth_or_array_layers: 1,
                },
            );
            let mut fx_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-hdr-fx-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            fx_pass.set_viewport(sx0, 0.0, sw, sh, 0.0, 1.0);
            fx_pass.set_pipeline(&self.fx_pipeline);
            fx_pass.set_bind_group(0, &self.frame_bg, &[]);
            fx_pass.set_bind_group(1, &targets.bg_fx_depth, &[]);
            fx_pass.set_vertex_buffer(0, self.fx_vbuf.slice(..));
            fx_pass.draw(0..fx_verts.len() as u32, 0..1);
        }

        // ---- PASS 3: 4-Level Dual-Kawase HDR Bloom Pyramid + AgX Punchy Filmic Tone Map ----
        let bdims = [
            ((width / 2).max(8) as f32, (height / 2).max(8) as f32),
            ((width / 4).max(4) as f32, (height / 4).max(4) as f32),
            ((width / 8).max(4) as f32, (height / 8).max(4) as f32),
            ((width / 16).max(2) as f32, (height / 16).max(2) as f32),
        ];
        self.queue.write_buffer(
            &self.post_extract_buf,
            0,
            bytemuck::cast_slice(&[atmo.bloom_threshold, 0.0f32, 0.0, 0.0]),
        );
        for i in 0..3 {
            self.queue.write_buffer(
                &self.post_down_bufs[i],
                0,
                bytemuck::cast_slice(&[0.0f32, 1.0 / bdims[i].0, 1.0 / bdims[i].1, 0.0]),
            );
            let src_i = 3 - i;
            self.queue.write_buffer(
                &self.post_up_bufs[i],
                0,
                bytemuck::cast_slice(&[0.0f32, 1.0 / bdims[src_i].0, 1.0 / bdims[src_i].1, 0.0]),
            );
        }
        self.queue.write_buffer(
            &self.post_tonemap_buf,
            0,
            bytemuck::cast_slice(&[atmo.exposure, atmo.bloom_strength * 0.42, 0.0f32, 0.0]),
        );

        let targets = self.targets.as_ref().expect("targets");
        let run_fs = |enc: &mut wgpu::CommandEncoder,
                      label: &str,
                      view: &wgpu::TextureView,
                      pipe: &wgpu::RenderPipeline,
                      bg: &wgpu::BindGroup| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };

        run_fs(encoder, "3d-bloom-extract", &targets.bloom_down[0], &self.bloom_extract_pipeline, &targets.bg_extract);
        run_fs(encoder, "3d-kawase-down-1", &targets.bloom_down[1], &self.kawase_down_pipeline, &targets.bg_down[0]);
        run_fs(encoder, "3d-kawase-down-2", &targets.bloom_down[2], &self.kawase_down_pipeline, &targets.bg_down[1]);
        run_fs(encoder, "3d-kawase-down-3", &targets.bloom_down[3], &self.kawase_down_pipeline, &targets.bg_down[2]);
        run_fs(encoder, "3d-kawase-up-2", &targets.bloom_up[0], &self.kawase_up_pipeline, &targets.bg_up[0]);
        run_fs(encoder, "3d-kawase-up-1", &targets.bloom_up[1], &self.kawase_up_pipeline, &targets.bg_up[1]);
        run_fs(encoder, "3d-kawase-up-0", &targets.bloom_up[2], &self.kawase_up_pipeline, &targets.bg_up[2]);
        run_fs(encoder, "3d-tonemap-agx", &targets.ldr_view, &self.tonemap_pipeline, &targets.bg_tonemap);

        wet_ran
    }

    pub fn composite_with_vello(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        vello_view: &wgpu::TextureView,
        out_view: &wgpu::TextureView,
    ) {
        let Some(targets) = &self.targets else {
            return;
        };
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-vello-composite-bg"),
            layout: &self.post_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&targets.ldr_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(vello_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.linear_sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: self.post_tonemap_buf.as_entire_binding() },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("3d-vello-composite-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.composite_pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn render_to_rgba8(
        &mut self,
        snap: &RenderSnapshot3d,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("3d-headless-encoder"),
            });
        self.render_scene(&mut encoder, width, height, snap);
        let targets = self.targets.as_ref().ok_or("missing render targets")?;
        let bytes_per_row = (width * 4).div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d-headless-readback"),
            size: u64::from(bytes_per_row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &targets.ldr_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|_| "readback channel dropped".to_string())?
            .map_err(|e| format!("readback map failed: {e:?}"))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| format!("map range: {e:?}"))?;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let row_bytes = (width * 4) as usize;
        for y in 0..height as usize {
            let src = y * bytes_per_row as usize;
            let dst = y * row_bytes;
            pixels[dst..dst + row_bytes].copy_from_slice(&mapped[src..src + row_bytes]);
        }
        drop(mapped);
        readback.unmap();
        Ok(pixels)
    }
}

/// Sculpted 3D Carbon GT Wing mesh (`__gt_wing`) mounted dynamically on the rear deck when equipped.
/// Local space: centered at `(0, 0, 0)` deck attachment; Z in `[-0.5, +0.5]` (scaled by vehicle width).
fn build_gt_wing_gpu(device: &wgpu::Device) -> GpuCar {
    use wgpu::util::DeviceExt;
    let mut verts: Vec<CarVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let push_box = |verts: &mut Vec<CarVertex>,
                    indices: &mut Vec<u32>,
                    min: [f32; 3],
                    max: [f32; 3],
                    mat: u32,
                    cc: f32| {
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([0.0, 1.0, 0.0], [[min[0], max[1], min[2]], [max[0], max[1], min[2]], [max[0], max[1], max[2]], [min[0], max[1], max[2]]]),
            ([0.0, -1.0, 0.0], [[min[0], min[1], max[2]], [max[0], min[1], max[2]], [max[0], min[1], min[2]], [min[0], min[1], min[2]]]),
            ([1.0, 0.0, 0.0], [[max[0], min[1], min[2]], [max[0], max[1], min[2]], [max[0], max[1], max[2]], [max[0], min[1], max[2]]]),
            ([-1.0, 0.0, 0.0], [[min[0], min[1], max[2]], [min[0], max[1], max[2]], [min[0], max[1], min[2]], [min[0], min[1], min[2]]]),
            ([0.0, 0.0, 1.0], [[min[0], min[1], max[2]], [min[0], max[1], max[2]], [max[0], max[1], max[2]], [max[0], min[1], max[2]]]),
            ([0.0, 0.0, -1.0], [[max[0], min[1], min[2]], [max[0], max[1], min[2]], [min[0], max[1], min[2]], [min[0], min[1], min[2]]]),
        ];
        for (n, corners) in faces {
            let base = verts.len() as u32;
            for c in corners {
                verts.push(CarVertex {
                    pos: c,
                    normal: n,
                    uv: [0.0, 0.0],
                    color: [255, 255, 255, 255],
                    tex_idx: u32::MAX,
                    material_kind: mat,
                    clearcoat: cc,
                    tangent: [1.0, 0.0, 0.0, 1.0],
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    };

    // Main cambered carbon fiber airfoil blade (Y = 0.24..0.28, X = -0.18..0.12, Z = -0.50..0.50)
    push_box(&mut verts, &mut indices, [-0.18, 0.24, -0.50], [0.12, 0.275, 0.50], 3, 0.85);
    // Secondary Gurney flap lip on trailing edge
    push_box(&mut verts, &mut indices, [-0.20, 0.265, -0.49], [-0.16, 0.295, 0.49], 3, 0.90);
    // Left & right aero endplates
    push_box(&mut verts, &mut indices, [-0.22, 0.15, -0.515], [0.15, 0.34, -0.495], 3, 0.80);
    push_box(&mut verts, &mut indices, [-0.22, 0.15, 0.495], [0.15, 0.34, 0.515], 3, 0.80);
    // Twin CNC billet aluminum uprights + deck mount plates
    for s in [-0.24f32, 0.24f32] {
        push_box(&mut verts, &mut indices, [-0.08, 0.0, s - 0.012], [0.06, 0.25, s + 0.012], 4, 0.60);
        push_box(&mut verts, &mut indices, [-0.11, -0.02, s - 0.035], [0.09, 0.015, s + 0.035], 3, 0.50);
    }

    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("3d-gt-wing-vbuf"),
        contents: bytemuck::cast_slice(&verts),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("3d-gt-wing-ibuf"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    GpuCar {
        body_center_x: 0.,
        vbuf,
        ibuf,
        windscreen: None,
        nodes: vec![CarNodeRange {
            node_id: 0,
            first_index: 0,
            index_count: indices.len() as u32,
            pivot: [0.0; 3],
        }],
        tex_bind_group: None,
    }
}

fn load_baked_car_from(root: Option<std::path::PathBuf>, model_id: &str) -> BakedCar3d {
    let root = root.unwrap_or_else(|| {
        panic!(
            "cannot load 3D car mesh '{model_id}': could not locate assets3d/cars/ directory \
             (set FRANKENRACE_ASSETS3D_DIR or populate assets3d/)"
        )
    });
    let path = root.join("cars").join(format!("{model_id}.fr3d"));
    BakedCar3d::load_file(&path).unwrap_or_else(|err| {
        panic!(
            "failed to load 3D car mesh '{model_id}' from {}: {err}",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windscreen_is_separate_from_shadow_and_wheel_draws() {
        let node = |node_id| CarNodeRange {
            node_id,
            first_index: 3 * node_id,
            index_count: 3,
            pivot: [0.0; 3],
        };
        let mut nodes = vec![node(0), node(1), node(10), node(2), node(5), node(9)];
        let glass = take_windscreen(&mut nodes).unwrap();
        assert_eq!((glass.first_index, glass.index_count), (30, 3));
        assert!(take_windscreen(&mut nodes).is_none());
        assert_eq!(
            nodes.iter().map(|n| n.node_id).collect::<Vec<_>>(),
            [0, 1, 2, 5, 9]
        );
    }

    #[test]
    #[should_panic(expected = "could not locate assets3d/cars/ directory")]
    fn load_baked_car_panics_when_assets3d_missing() {
        let _ = load_baked_car_from(None, "gran-turismo-4/alfa_romeo_147_gta_02");
    }

    #[test]
    #[should_panic(expected = "failed to load 3D car mesh")]
    fn load_baked_car_panics_when_mesh_file_missing() {
        let missing_root = std::env::temp_dir().join("frankenrace-nonexistent-assets3d");
        let _ = load_baked_car_from(Some(missing_root), "missing/car");
    }
}

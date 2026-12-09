//! Native Metal HDR PBR 3D renderer (`wgpu 30`) shared with Masonry 0.5 / Vello 0.12.1.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use frankenrace_sim::{WORLD_BOUNDS, WORLD_UNITS_PER_METER, track_catalog};
use glam::{Mat4, Vec3};

use crate::asset_format::{
    BakedCar3d, BakedTexture, BakedWorld3d, CarNodeRange, CarVertex, StreetlampPoint,
    WorldDrawGroup, WorldVertex, find_assets3d_dir,
};
use crate::camera::CameraRig3d;
use crate::procedural_car::build_procedural_car;
use crate::procedural_track::build_procedural_track;
use crate::sky::evaluate_atmosphere;
use crate::snapshot::{Camera3dMode, CarSnapshot3d, RenderSnapshot3d};
use crate::wet_gpu::SharedGpuWetSurface;

const SHADERS_WGSL: &str = include_str!("shaders.wgsl");
const SHADOW_SIZE: u32 = 2048;
const MAX_DYNAMIC_LIGHTS: usize = 32;
const MAX_DYNAMIC_SPOTS: usize = 12;
const MAX_CAR_DRAW_SLOTS: usize = 128;
const CAR_UNIFORM_STRIDE: u64 = 256; // Metal/WebGPU minUniformBufferOffsetAlignment = 256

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
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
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
    lights: [GpuLightPoint; MAX_DYNAMIC_LIGHTS],
    spots: [GpuSpotBeam; MAX_DYNAMIC_SPOTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CarUniforms {
    model: [[f32; 4]; 4],
    accent: [f32; 4],
    flags: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FxVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
    kind: u32,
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
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    nodes: Vec<CarNodeRange>,
    tex_bind_group: Option<wgpu::BindGroup>,
}

struct RenderTargets {
    width: u32,
    height: u32,
    hdr_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    ldr_tex: wgpu::Texture,
    ldr_view: wgpu::TextureView,
    bloom_extract_bg: wgpu::BindGroup,
    bloom_blur_h_bg: wgpu::BindGroup,
    bloom_blur_v_bg: wgpu::BindGroup,
    tonemap_bg: wgpu::BindGroup,
}

pub struct Renderer3d {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    camera_rig: CameraRig3d,

    // Core layouts & pipelines
    albedo_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    albedo_sampler: wgpu::Sampler,
    linear_sampler: wgpu::Sampler,
    default_white_bg: wgpu::BindGroup,

    frame_buf: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    shadow_frame_bg: wgpu::BindGroup,
    car_dyn_buf: wgpu::Buffer,
    car_dyn_bg: wgpu::BindGroup,

    post_extract_buf: wgpu::Buffer,
    post_blur_h_buf: wgpu::Buffer,
    post_blur_v_buf: wgpu::Buffer,
    post_tonemap_buf: wgpu::Buffer,

    shadow_view: wgpu::TextureView,
    sky_pipeline: wgpu::RenderPipeline,
    shadow_world_pipeline: wgpu::RenderPipeline,
    shadow_car_pipeline: wgpu::RenderPipeline,
    world_opaque_pipeline: wgpu::RenderPipeline,
    world_translucent_pipeline: wgpu::RenderPipeline,
    world_additive_pipeline: wgpu::RenderPipeline,
    car_pipeline: wgpu::RenderPipeline,
    fx_pipeline: wgpu::RenderPipeline,
    bloom_extract_pipeline: wgpu::RenderPipeline,
    bloom_blur_pipeline: wgpu::RenderPipeline,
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
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 12,
            shader_location: 1,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 24,
            shader_location: 2,
            format: wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset: 32,
            shader_location: 3,
            format: wgpu::VertexFormat::Unorm8x4,
        },
        wgpu::VertexAttribute {
            offset: 36,
            shader_location: 4,
            format: wgpu::VertexFormat::Uint32,
        },
        wgpu::VertexAttribute {
            offset: 40,
            shader_location: 5,
            format: wgpu::VertexFormat::Uint32,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<WorldVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: ATTRS,
    }
}

fn car_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 12,
            shader_location: 1,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 24,
            shader_location: 2,
            format: wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset: 32,
            shader_location: 3,
            format: wgpu::VertexFormat::Unorm8x4,
        },
        wgpu::VertexAttribute {
            offset: 36,
            shader_location: 4,
            format: wgpu::VertexFormat::Uint32,
        },
        wgpu::VertexAttribute {
            offset: 40,
            shader_location: 5,
            format: wgpu::VertexFormat::Uint32,
        },
        wgpu::VertexAttribute {
            offset: 44,
            shader_location: 6,
            format: wgpu::VertexFormat::Float32,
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
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: 12,
            shader_location: 1,
            format: wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset: 20,
            shader_location: 2,
            format: wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset: 36,
            shader_location: 3,
            format: wgpu::VertexFormat::Uint32,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<FxVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: ATTRS,
    }
}

impl Renderer3d {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frankenrace-3d-shaders"),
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

        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-shadow-map"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let wet_gpu = SharedGpuWetSurface::new(&device, &queue).ok();

        // Fallback 1x1 transparent/white texture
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
        let wet_view_ref = wet_gpu
            .as_ref()
            .map_or(&white_view, |w| &w.output_view);

        // Group 0: FrameUniforms + Shadow + WetSurface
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
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(wet_view_ref),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&linear_sampler),
                },
            ],
        });

        // Shadow-only Group 0 (uniform buffer only, so `shadow_view` isn't bound as both depth attachment & sampled texture!)
        let shadow_frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d-shadow-frame-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shadow_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d-shadow-frame-bg"),
            layout: &shadow_frame_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buf.as_entire_binding(),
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
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&albedo_sampler),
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
            size: CAR_UNIFORM_STRIDE * MAX_CAR_DRAW_SLOTS as u64,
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
        let post_blur_h_buf = mk_post_buf("3d-post-blur-h");
        let post_blur_v_buf = mk_post_buf("3d-post-blur-v");
        let post_tonemap_buf = mk_post_buf("3d-post-tonemap");

        // Pipeline layouts
        let frame_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-frame-only-layout"),
            bind_group_layouts: &[Some(&frame_bgl)],
            immediate_size: 0,
        });
        let world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-world-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&albedo_bgl)],
            immediate_size: 0,
        });
        let car_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-car-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&albedo_bgl), Some(&car_bgl)],
            immediate_size: 0,
        });
        let shadow_world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-shadow-world-layout"),
            bind_group_layouts: &[Some(&shadow_frame_bgl)],
            immediate_size: 0,
        });
        let shadow_car_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-shadow-car-layout"),
            bind_group_layouts: &[Some(&shadow_frame_bgl), Some(&albedo_bgl), Some(&car_bgl)],
            immediate_size: 0,
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3d-post-layout"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });

        let hdr_format = wgpu::TextureFormat::Rgba16Float;

        // 1. Sky dome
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

        // 2. Shadow map pipelines
        let shadow_depth_state = wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
        };
        let shadow_world_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("3d-shadow-world"),
                layout: Some(&shadow_world_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow_world"),
                    compilation_options: Default::default(),
                    buffers: &[Some(world_vertex_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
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
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(shadow_depth_state),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });

        // 3. World PBR pipelines (opaque, translucent, additive neon)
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
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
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
        let additive_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let world_additive_pipeline =
            mk_world_pipeline("3d-world-additive", Some(additive_blend), false);

        // 4. Car PBR + Dual-Lobe Clearcoat pipeline
        let car_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-car-pbr"),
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
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_car"),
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

        // 5. FX pipeline (skids, smoke, sparks, rain)
        let fx_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3d-fx"),
            layout: Some(&frame_only_layout),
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

        // 6. Post-processing & Vello composite pipelines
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
        let bloom_blur_pipeline = mk_post_pipeline("3d-bloom-blur", "fs_bloom_blur", hdr_format);
        let tonemap_pipeline =
            mk_post_pipeline("3d-tonemap", "fs_tonemap", wgpu::TextureFormat::Rgba8Unorm);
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

        Self {
            device,
            queue,
            camera_rig: CameraRig3d::new(),
            albedo_bgl,
            post_bgl,
            albedo_sampler,
            linear_sampler,
            default_white_bg,
            frame_buf,
            frame_bg,
            shadow_frame_bg,
            car_dyn_buf,
            car_dyn_bg,
            post_extract_buf,
            post_blur_h_buf,
            post_blur_v_buf,
            post_tonemap_buf,
            shadow_view,
            sky_pipeline,
            shadow_world_pipeline,
            shadow_car_pipeline,
            world_opaque_pipeline,
            world_translucent_pipeline,
            world_additive_pipeline,
            car_pipeline,
            fx_pipeline,
            bloom_extract_pipeline,
            bloom_blur_pipeline,
            tonemap_pipeline,
            composite_pipeline,
            fx_vbuf,
            fx_vbuf_cap,
            wet_gpu,
            targets: None,
            world: None,
            cars: HashMap::new(),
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
        let w = tex.width.max(1);
        let h = tex.height.max(1);
        let gpu_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d-baked-tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &gpu_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &tex.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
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

        let (_, hdr_view) = mk_tex(
            "3d-hdr",
            w,
            h,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (_, depth_view) = mk_tex(
            "3d-depth",
            w,
            h,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let bw = (w / 2).max(8);
        let bh = (h / 2).max(8);
        let (_, bloom_a_view) = mk_tex(
            "3d-bloom-a",
            bw,
            bh,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (_, bloom_b_view) = mk_tex(
            "3d-bloom-b",
            bw,
            bh,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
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
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(va),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(vb),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: buf.as_entire_binding(),
                    },
                ],
            })
        };

        let bloom_extract_bg =
            mk_post_bg("3d-bg-extract", &hdr_view, &hdr_view, &self.post_extract_buf);
        let bloom_blur_h_bg = mk_post_bg(
            "3d-bg-blur-h",
            &bloom_a_view,
            &bloom_a_view,
            &self.post_blur_h_buf,
        );
        let bloom_blur_v_bg = mk_post_bg(
            "3d-bg-blur-v",
            &bloom_b_view,
            &bloom_b_view,
            &self.post_blur_v_buf,
        );
        let tonemap_bg = mk_post_bg(
            "3d-bg-tonemap",
            &hdr_view,
            &bloom_a_view,
            &self.post_tonemap_buf,
        );

        self.targets = Some(RenderTargets {
            width: w,
            height: h,
            hdr_view,
            depth_view,
            bloom_a_view,
            bloom_b_view,
            ldr_tex,
            ldr_view,
            bloom_extract_bg,
            bloom_blur_h_bg,
            bloom_blur_v_bg,
            tonemap_bg,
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

        // Try loading baked `.fr3d` world first (MC3 cities, GT4 courses, GT4 showrooms).
        let baked_world = find_assets3d_dir().and_then(|root| {
            if snap.camera_mode == Camera3dMode::GarageShowroom
                && let Some(sid) = &snap.showroom_scene_id
            {
                let p = root.join("showrooms").join(format!("{sid}.fr3d"));
                if let Ok(w) = BakedWorld3d::load_file(&p) {
                    return Some(w);
                }
            }
            let gt4_p = root.join("gt4_courses").join(format!("{}.fr3d", snap.route_id));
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
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.albedo_sampler),
                        },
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
    }

    fn ensure_car(&mut self, car: &CarSnapshot3d) {
        if self.cars.contains_key(&car.model_id) {
            return;
        }
        let baked = find_assets3d_dir()
            .and_then(|root| {
                let p = root.join("cars").join(format!("{}.fr3d", car.model_id));
                BakedCar3d::load_file(&p).ok()
            })
            .unwrap_or_else(|| build_procedural_car(car));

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
            let gpu_tex = Self::upload_texture(&self.device, &self.queue, t);
            let view = gpu_tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3d-car-tex-bg"),
                layout: &self.albedo_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.albedo_sampler),
                    },
                ],
            })
        });
        self.cars.insert(
            car.model_id.clone(),
            GpuCar {
                vbuf,
                ibuf,
                nodes: baked.nodes,
                tex_bind_group,
            },
        );
    }

    fn build_fx_geometry(&self, snap: &RenderSnapshot3d, cam_eye: Vec3, rain_intensity: f32) -> Vec<FxVertex> {
        let mut verts = Vec::with_capacity(2048);

        // 1. 3D Tire skid ribbons slightly above asphalt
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
                (q0, [0.0, 0.0]),
                (q1, [1.0, 0.0]),
                (q2, [1.0, 1.0]),
                (q0, [0.0, 0.0]),
                (q2, [1.0, 1.0]),
                (q3, [0.0, 1.0]),
            ] {
                verts.push(FxVertex {
                    pos: p.to_array(),
                    uv,
                    color: col,
                    kind: 0,
                });
            }
        }

        // 2. Camera-facing tire smoke, turf, boost, and spark billboards
        for pt in &snap.particles {
            let to_cam = (cam_eye - pt.pos).normalize_or_zero();
            let right = Vec3::Y.cross(to_cam).normalize_or_zero();
            let up = to_cam.cross(right).normalize_or_zero();
            let r = (pt.size_m * 0.22).clamp(0.10, 0.65) * (0.8 + (1.0 - pt.alpha) * 0.8);
            let col = match pt.color_id {
                0 => [3.5, 1.4, 0.2, pt.alpha * 0.85], // exhaust / boost orange (HDR!)
                1 => [0.2, 2.2, 4.2, pt.alpha * 0.85], // blue flame
                2 => [0.58, 0.62, 0.68, pt.alpha * 0.20], // realistic tire smoke
                3 => [0.22, 0.42, 0.14, pt.alpha * 0.75], // turf green
                4 => [0.36, 0.25, 0.14, pt.alpha * 0.75], // gravel/dirt
                5 => [4.5, 3.2, 0.8, pt.alpha * 0.95], // spark gold (HDR!)
                _ => [4.2, 1.2, 0.15, pt.alpha * 0.95], // spark orange
            };
            let p0 = pt.pos - right * r - up * r;
            let p1 = pt.pos + right * r - up * r;
            let p2 = pt.pos + right * r + up * r;
            let p3 = pt.pos - right * r + up * r;
            for &(p, uv) in &[
                (p0, [0.0, 0.0]),
                (p1, [1.0, 0.0]),
                (p2, [1.0, 1.0]),
                (p0, [0.0, 0.0]),
                (p2, [1.0, 1.0]),
                (p3, [0.0, 1.0]),
            ] {
                verts.push(FxVertex {
                    pos: p.to_array(),
                    uv,
                    color: col,
                    kind: 1,
                });
            }
        }

        // 3. Exhaust backfire flames on hard downshift / rev drop
        for car in &snap.cars {
            if car.backfire_intensity > 0.05 {
                let bm = car.body_matrix();
                let rear_x = car.body_center_offset_m - car.length_m * 0.5 - 0.12;
                for side in [-1.0f32, 1.0f32] {
                    let wp = bm.transform_point3(Vec3::new(rear_x, 0.22, side * car.width_m * 0.21));
                    let to_cam = (cam_eye - wp).normalize_or_zero();
                    let right = Vec3::Y.cross(to_cam).normalize_or_zero();
                    let up = to_cam.cross(right).normalize_or_zero();
                    let r = 0.22 * car.backfire_intensity;
                    let col = [6.0, 2.2, 0.45, car.backfire_intensity * 0.9];
                    let p0 = wp - right * r - up * r;
                    let p1 = wp + right * r - up * r;
                    let p2 = wp + right * r + up * r;
                    let p3 = wp - right * r + up * r;
                    for &(p, uv) in &[
                        (p0, [0.0, 0.0]),
                        (p1, [1.0, 0.0]),
                        (p2, [1.0, 1.0]),
                        (p0, [0.0, 0.0]),
                        (p2, [1.0, 1.0]),
                        (p3, [0.0, 1.0]),
                    ] {
                        verts.push(FxVertex {
                            pos: p.to_array(),
                            uv,
                            color: col,
                            kind: 1,
                        });
                    }
                }
            }
        }

        // 4. 3D Falling rain streaks around the camera when raining
        if rain_intensity > 0.05 {
            let count = (rain_intensity * 260.0) as usize;
            let t = snap.race_time_s as f32;
            let focus = snap
                .cars
                .get(snap.player_index)
                .map_or(cam_eye, |c| c.pos_m);
            for i in 0..count {
                let fi = i as f32;
                let rx = ((fi * 17.31).sin() * 43_758.547).fract() * 2.0 - 1.0;
                let rz = ((fi * 31.17).sin() * 29311.123).fract() * 2.0 - 1.0;
                let ry = (((fi * 7.91).sin() * 19381.41).fract() - t * 2.4).rem_euclid(1.0);
                let base = focus + Vec3::new(rx * 26.0, ry * 16.0, rz * 26.0);
                let to_cam = (cam_eye - base).normalize_or_zero();
                let side = Vec3::Y.cross(to_cam).normalize_or_zero() * 0.016;
                let drop = Vec3::new(-0.14, -0.78, -0.08);
                let col = [0.72, 0.80, 0.92, rain_intensity * 0.34];
                let p0 = base - side;
                let p1 = base + side;
                let p2 = base + drop + side;
                let p3 = base + drop - side;
                for &(p, uv) in &[
                    (p0, [0.0, 0.0]),
                    (p1, [1.0, 0.0]),
                    (p2, [1.0, 1.0]),
                    (p0, [0.0, 0.0]),
                    (p2, [1.0, 1.0]),
                    (p3, [0.0, 1.0]),
                ] {
                    verts.push(FxVertex {
                        pos: p.to_array(),
                        uv,
                        color: col,
                        kind: 2,
                    });
                }
            }
        }
        verts
    }

    /// Renders the 3D scene into internal `ldr_view` (and returns whether GLSL `wet.frag` ran).
    pub fn render_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        width: u32,
        height: u32,
        snap: &RenderSnapshot3d,
    ) -> bool {
        self.ensure_targets(width, height);
        self.ensure_world(snap);
        for car in &snap.cars {
            self.ensure_car(car);
        }

        // Run zero-readback GLSL `wet.frag` shader on shared GPU when wetness changes!
        let wet_ran = if let Some(wet) = &mut self.wet_gpu {
            wet.encode_if_dirty(&self.queue, encoder, &snap.water, snap.light_mode)
        } else {
            false
        };

        let is_tokyo = self.world.as_ref().is_some_and(|w| w.is_tokyo);
        let rain = snap
            .showers
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        let atmo = evaluate_atmosphere(snap.time_of_day_hours, snap.max_water, rain, is_tokyo);

        // Compute active stage viewport rectangle (centers car in visible 3D area!)
        let sx0 = (snap.stage_x_range[0].clamp(0.0, 0.9) * width as f32).floor();
        let sx1 = (snap.stage_x_range[1].clamp(0.1, 1.0) * width as f32).ceil();
        let sw = (sx1 - sx0).max(32.0);
        let sh = height.max(32) as f32;
        let aspect = sw / sh;

        let cam = self.camera_rig.update(snap, |_a, _b| None);
        let view = cam.view_matrix();
        let proj = cam.proj_matrix(aspect);
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        // Focus point for directional shadow frustum (texel-snapped to eliminate shadow shimmer!)
        let focus = snap
            .cars
            .get(if snap.camera_mode == Camera3dMode::GarageShowroom {
                snap.showroom_car_index
            } else {
                snap.player_index
            })
            .map_or(Vec3::ZERO, |c| c.pos_m);
        let shadow_radius = 65.0f32;
        let light_pos = focus + atmo.sun_dir * 120.0;
        let light_up = if atmo.sun_dir.y.abs() > 0.98 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let light_view = Mat4::look_at_rh(light_pos, focus, light_up);
        let light_proj = Mat4::orthographic_rh(
            -shadow_radius,
            shadow_radius,
            -shadow_radius,
            shadow_radius,
            10.0,
            280.0,
        );
        let light_vp = light_proj * light_view;

        // Collect nearest 32 streetlamps & car brake-light bounce + 12 headlamp spot beams
        let mut gpu_lights = [GpuLightPoint {
            pos_radius: [0.0; 4],
            color_int: [0.0; 4],
        }; MAX_DYNAMIC_LIGHTS];
        let mut light_count = 0usize;

        if let Some(world) = &self.world
            && atmo.night_factor > 0.05
        {
            let mut sorted: Vec<(f32, &StreetlampPoint)> = world
                .streetlamps
                .iter()
                .map(|l| {
                    let d2 = (Vec3::from_array(l.pos) - focus).length_squared();
                    (d2, l)
                })
                .filter(|(d2, _)| *d2 < 240.0 * 240.0)
                .collect();
            sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, lp) in sorted.into_iter().take(MAX_DYNAMIC_LIGHTS - 4) {
                gpu_lights[light_count] = GpuLightPoint {
                    pos_radius: [lp.pos[0], lp.pos[1], lp.pos[2], lp.radius_m],
                    color_int: [
                        lp.color[0],
                        lp.color[1],
                        lp.color[2],
                        lp.intensity * atmo.night_factor,
                    ],
                };
                light_count += 1;
            }
        }

        // Car headlamps (spots) + red brake light road bounce (points)
        let mut gpu_spots = [GpuSpotBeam {
            pos_range: [0.0; 4],
            dir_cos: [0.0; 4],
            color_int: [0.0; 4],
        }; MAX_DYNAMIC_SPOTS];
        let mut spot_count = 0usize;
        let headlamp_strength = (0.15 + 1.35 * atmo.night_factor).clamp(0.0, 1.8);

        for car in &snap.cars {
            let fwd = car.forward_xz();
            let right = car.right_xz();
            let beam_dir = (fwd - Vec3::Y * 0.14).normalize();
            if headlamp_strength > 0.25 && spot_count + 2 <= MAX_DYNAMIC_SPOTS {
                let front_x = car.body_center_offset_m + car.length_m * 0.48;
                for side in [-1.0f32, 1.0f32] {
                    let origin = car.pos_m
                        + fwd * front_x
                        + right * (side * car.width_m * 0.32)
                        + Vec3::Y * 0.56;
                    gpu_spots[spot_count] = GpuSpotBeam {
                        pos_range: [origin.x, origin.y, origin.z, 54.0],
                        dir_cos: [beam_dir.x, beam_dir.y, beam_dir.z, 0.78],
                        color_int: [1.0, 0.94, 0.82, headlamp_strength],
                    };
                    spot_count += 1;
                }
            }
            if car.braking_visual && light_count < MAX_DYNAMIC_LIGHTS {
                let tail = car.pos_m - fwd * (car.length_m * 0.55) + Vec3::Y * 0.65;
                gpu_lights[light_count] = GpuLightPoint {
                    pos_radius: [tail.x, tail.y, tail.z, 9.5],
                    color_int: [1.0, 0.06, 0.04, 1.2 + 0.8 * atmo.night_factor],
                };
                light_count += 1;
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
            light_vp: light_vp.to_cols_array_2d(),
            camera_pos: [cam.eye.x, cam.eye.y, cam.eye.z, snap.race_time_s as f32],
            sun_dir: [atmo.sun_dir.x, atmo.sun_dir.y, atmo.sun_dir.z, atmo.sun_intensity],
            sun_color: [atmo.sun_color.x, atmo.sun_color.y, atmo.sun_color.z, atmo.night_factor],
            ambient_sky: [atmo.ambient_sky.x, atmo.ambient_sky.y, atmo.ambient_sky.z, atmo.wetness],
            ambient_ground: [
                atmo.ambient_ground.x,
                atmo.ambient_ground.y,
                atmo.ambient_ground.z,
                atmo.rain_intensity,
            ],
            fog_color: [atmo.fog_color.x, atmo.fog_color.y, atmo.fog_color.z, atmo.fog_density],
            sky_zenith: [atmo.sky_zenith.x, atmo.sky_zenith.y, atmo.sky_zenith.z, atmo.exposure],
            sky_horizon: [
                atmo.sky_horizon.x,
                atmo.sky_horizon.y,
                atmo.sky_horizon.z,
                atmo.bloom_strength,
            ],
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
            lights: gpu_lights,
            spots: gpu_spots,
        };
        self.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&frame_u));

        // Precompute dynamic per-node car draw list & write dynamic uniform buffer
        struct CarDrawCmd {
            model_id: String,
            first_index: u32,
            index_count: u32,
            dyn_offset: u32,
        }
        let mut car_draws = Vec::with_capacity(64);
        let mut slot_idx = 0usize;

        for car in &snap.cars {
            let Some(gpu_car) = self.cars.get(&car.model_id) else {
                continue;
            };
            let body_m = car.body_matrix();
            let ground_m = car.ground_matrix();
            let has_tex = gpu_car.tex_bind_group.is_some();

            for node in &gpu_car.nodes {
                if node.index_count == 0 || slot_idx >= MAX_CAR_DRAW_SLOTS {
                    continue;
                }
                let (model_mat, brake_heat) = match node.node_id {
                    0 => (body_m, 0.0),
                    1..=4 => {
                        let w_i = (node.node_id - 1) as usize;
                        let w = car.wheels[w_i];
                        let piv = Vec3::from_array(node.pivot);
                        let is_right = w_i == 1 || w_i == 3;
                        let camber = if is_right { -w.camber_rad } else { w.camber_rad };
                        // Steer around Y, camber around X, spin around Z (wheel axle)
                        let local = Mat4::from_translation(piv)
                            * Mat4::from_rotation_y(-w.steer_rad)
                            * Mat4::from_rotation_x(camber)
                            * Mat4::from_rotation_z(-w.spin_rad);
                        (ground_m * local, w.brake_heat)
                    }
                    5..=8 => {
                        let w_i = (node.node_id - 5) as usize;
                        let w = car.wheels[w_i];
                        let piv = Vec3::from_array(node.pivot);
                        let local =
                            Mat4::from_translation(piv) * Mat4::from_rotation_y(-w.steer_rad);
                        (ground_m * local, 0.0)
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

                let cu = CarUniforms {
                    model: model_mat.to_cols_array_2d(),
                    accent: [
                        car.accent_rgb[0],
                        car.accent_rgb[1],
                        car.accent_rgb[2],
                        brake_heat,
                    ],
                    flags: [
                        if atmo.night_factor > 0.2 { 1.0 } else { 0.25 },
                        if car.braking_visual { 1.0 } else { 0.0 },
                        if car.reverse { 1.0 } else { 0.0 },
                        if has_tex { 1.0 } else { 0.0 },
                    ],
                };
                let offset = (slot_idx as u64) * CAR_UNIFORM_STRIDE;
                self.queue
                    .write_buffer(&self.car_dyn_buf, offset, bytemuck::bytes_of(&cu));
                car_draws.push(CarDrawCmd {
                    model_id: car.model_id.clone(),
                    first_index: node.first_index,
                    index_count: node.index_count,
                    dyn_offset: offset as u32,
                });
                slot_idx += 1;
            }
        }

        // Build & upload dynamic FX geometry
        let fx_verts = self.build_fx_geometry(snap, cam.eye, atmo.rain_intensity);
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
            self.queue
                .write_buffer(&self.fx_vbuf, 0, bytemuck::cast_slice(&fx_verts));
        }

        // ---- PASS 1: Directional Shadow Map ----
        {
            let mut spass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-shadow-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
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
            if let Some(world) = &self.world {
                spass.set_pipeline(&self.shadow_world_pipeline);
                spass.set_bind_group(0, &self.shadow_frame_bg, &[]);
                spass.set_vertex_buffer(0, world.vbuf.slice(..));
                spass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                for g in &world.groups {
                    if g.bucket == 0 || g.bucket == 1 {
                        spass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }
            spass.set_pipeline(&self.shadow_car_pipeline);
            spass.set_bind_group(0, &self.shadow_frame_bg, &[]);
            spass.set_bind_group(1, &self.default_white_bg, &[]);
            for cmd in &car_draws {
                if let Some(gpu_car) = self.cars.get(&cmd.model_id) {
                    spass.set_bind_group(2, &self.car_dyn_bg, &[cmd.dyn_offset]);
                    spass.set_vertex_buffer(0, gpu_car.vbuf.slice(..));
                    spass.set_index_buffer(gpu_car.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    spass.draw_indexed(cmd.first_index..cmd.first_index + cmd.index_count, 0, 0..1);
                }
            }
        }

        let targets = self.targets.as_ref().expect("targets created");

        // ---- PASS 2: Main HDR Scene Pass (Sky + World + Cars + FX) ----
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d-hdr-scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.03,
                            b: 0.05,
                            a: 1.0,
                        }),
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

            // 2a. Atmospheric Sky Dome
            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            pass.draw(0..3, 0..1);

            // 2b. World Geometry (opaque/road/cutout/water -> translucent -> additive neon)
            if let Some(world) = &self.world {
                pass.set_vertex_buffer(0, world.vbuf.slice(..));
                pass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);

                pass.set_pipeline(&self.world_opaque_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for g in &world.groups {
                    if matches!(g.bucket, 0 | 1 | 4 | 5) {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }

            // 2c. 5-Node Vehicles (PBR + Dual-Lobe Clearcoat + Headlamps + Glowing Rotors)
            pass.set_pipeline(&self.car_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for cmd in &car_draws {
                if let Some(gpu_car) = self.cars.get(&cmd.model_id) {
                    let bg = gpu_car
                        .tex_bind_group
                        .as_ref()
                        .unwrap_or(&self.default_white_bg);
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_bind_group(2, &self.car_dyn_bg, &[cmd.dyn_offset]);
                    pass.set_vertex_buffer(0, gpu_car.vbuf.slice(..));
                    pass.set_index_buffer(gpu_car.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(cmd.first_index..cmd.first_index + cmd.index_count, 0, 0..1);
                }
            }

            // 2d. World Translucent & Additive Neon (`sb=2`, `sb=3`)
            if let Some(world) = &self.world {
                pass.set_vertex_buffer(0, world.vbuf.slice(..));
                pass.set_index_buffer(world.ibuf.slice(..), wgpu::IndexFormat::Uint32);

                pass.set_pipeline(&self.world_translucent_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                for g in &world.groups {
                    if g.bucket == 2 {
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
                    if g.bucket == 3 {
                        let bg = world
                            .tex_bind_groups
                            .get(g.tex_idx as usize)
                            .unwrap_or(&self.default_white_bg);
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(g.first_index..g.first_index + g.index_count, 0, 0..1);
                    }
                }
            }

            // 2e. 3D Skids, Smoke, Sparks, Backfire & Rain
            if !fx_verts.is_empty() {
                pass.set_pipeline(&self.fx_pipeline);
                pass.set_bind_group(0, &self.frame_bg, &[]);
                pass.set_vertex_buffer(0, self.fx_vbuf.slice(..));
                pass.draw(0..fx_verts.len() as u32, 0..1);
            }
        }

        // ---- PASS 3: HDR Bloom Extract + Dual-Pass Kawase Blur + ACES Filmic Tone Map ----
        let bw = (width / 2).max(8) as f32;
        let bh = (height / 2).max(8) as f32;
        self.queue.write_buffer(
            &self.post_extract_buf,
            0,
            bytemuck::cast_slice(&[atmo.bloom_threshold, 0.0f32, 0.0, 0.0]),
        );
        self.queue.write_buffer(
            &self.post_blur_h_buf,
            0,
            bytemuck::cast_slice(&[0.0f32, 1.8 / bw, 1.8 / bh, 0.0]),
        );
        self.queue.write_buffer(
            &self.post_blur_v_buf,
            0,
            bytemuck::cast_slice(&[0.0f32, 3.2 / bw, 3.2 / bh, 0.0]),
        );
        self.queue.write_buffer(
            &self.post_tonemap_buf,
            0,
            bytemuck::cast_slice(&[atmo.exposure, atmo.bloom_strength, 0.0f32, 0.0]),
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

        run_fs(
            encoder,
            "3d-bloom-extract",
            &targets.bloom_a_view,
            &self.bloom_extract_pipeline,
            &targets.bloom_extract_bg,
        );
        run_fs(
            encoder,
            "3d-bloom-blur-1",
            &targets.bloom_b_view,
            &self.bloom_blur_pipeline,
            &targets.bloom_blur_h_bg,
        );
        run_fs(
            encoder,
            "3d-bloom-blur-2",
            &targets.bloom_a_view,
            &self.bloom_blur_pipeline,
            &targets.bloom_blur_v_bg,
        );
        run_fs(
            encoder,
            "3d-tonemap",
            &targets.ldr_view,
            &self.tonemap_pipeline,
            &targets.tonemap_bg,
        );

        wet_ran
    }

    /// Composites `vello_view` over the rendered 3D `ldr_view` into `out_view` (zero CPU readback!).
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
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&targets.ldr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(vello_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.post_tonemap_buf.as_entire_binding(),
                },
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

    /// Headless Metal offscreen capture to an RGBA8 byte buffer (for automated PNG/MP4 verification).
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

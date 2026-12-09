//! Zero-CPU-readback GPU execution of `languages/glsl/wet.frag` on the shared `wgpu 30` device.
//!
//! Renders sector wetness & puddle coverage directly into a GPU-resident `Rgba8Unorm` texture
//! sampled by the 3D asphalt shader (no staging buffer, no `device.poll`, preserves Language #10 GLSL ES).

use std::borrow::Cow;

use frankenrace_render::assets::SURFACE_MAP_PNG;
use frankenrace_render::wet_surface::WET_FRAG_GLSL;
use frankenrace_sim::{LightMode, SECTOR_COUNT};

const WET_TEX_W: u32 = 1024;
const WET_TEX_H: u32 = 1024;

const WET_VERT_GLSL: &str = r#"#version 450
layout(location = 0) out vec2 uv;
void main() {
    vec2 pos = vec2(
        (gl_VertexIndex & 1) == 0 ? -1.0 : 1.0,
        (gl_VertexIndex & 2) == 0 ? -1.0 : 1.0
    );
    uv = vec2(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

pub struct SharedGpuWetSurface {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pub output_tex: wgpu::Texture,
    pub output_view: wgpu::TextureView,
    active_surface_id: String,
    cache_key: Option<(LightMode, [u8; SECTOR_COUNT])>,
}

impl SharedGpuWetSurface {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, String> {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("wet3d-surface-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wet3d-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wet3d-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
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
            ],
        });

        let vert_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wet3d-vert-glsl"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(WET_VERT_GLSL),
                stage: wgpu::naga::ShaderStage::Vertex,
                defines: &[],
            },
        });
        let frag_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wet3d-frag-glsl"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(WET_FRAG_GLSL),
                stage: wgpu::naga::ShaderStage::Fragment,
                defines: &[],
            },
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wet3d-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wet3d-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &vert_mod,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &frag_mod,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let output_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wet3d-output"),
            size: wgpu::Extent3d {
                width: WET_TEX_W,
                height: WET_TEX_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let output_view = output_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = Self::upload_mask_bg(device, queue, &bgl, &sampler, &uniform_buf, SURFACE_MAP_PNG)?;

        Ok(Self {
            pipeline,
            bgl,
            sampler,
            uniform_buf,
            bind_group,
            output_tex,
            output_view,
            active_surface_id: "dijon-prenois".to_string(),
            cache_key: None,
        })
    }

    fn upload_mask_bg(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        uniform_buf: &wgpu::Buffer,
        png_bytes: &[u8],
    ) -> Result<wgpu::BindGroup, String> {
        let mask = image::load_from_memory(png_bytes)
            .map_err(|e| format!("decode wet surface mask: {e}"))?
            .to_rgba8();
        let (mw, mh) = mask.dimensions();
        let mask_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wet3d-surface-mask"),
            size: wgpu::Extent3d {
                width: mw,
                height: mh,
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
                texture: &mask_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            mask.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mw * 4),
                rows_per_image: Some(mh),
            },
            wgpu::Extent3d {
                width: mw,
                height: mh,
                depth_or_array_layers: 1,
            },
        );
        let mask_view = mask_tex.create_view(&wgpu::TextureViewDescriptor::default());
        Ok(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wet3d-bg"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        }))
    }

    pub fn set_surface_map(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_id: &str,
        png_bytes: &[u8],
    ) {
        if self.active_surface_id == surface_id {
            return;
        }
        if let Ok(bg) = Self::upload_mask_bg(
            device,
            queue,
            &self.bgl,
            &self.sampler,
            &self.uniform_buf,
            png_bytes,
        ) {
            self.bind_group = bg;
            self.active_surface_id = surface_id.to_string();
            self.cache_key = None;
        }
    }

    /// Runs `languages/glsl/wet.frag` on the GPU encoder whenever quantized wetness changes.
    /// Returns `true` when the GLSL shader ran so `rt.count("GLSL ES")` can be incremented.
    pub fn encode_if_dirty(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        water: &[f32; SECTOR_COUNT],
        light: LightMode,
    ) -> bool {
        let mut levels = [0u8; SECTOR_COUNT];
        for (i, &w) in water.iter().enumerate() {
            levels[i] = (w.clamp(0.0, 1.0) * 20.0).round() as u8;
        }
        let key = (light, levels);
        if self.cache_key == Some(key) {
            return false;
        }
        self.cache_key = Some(key);
        let uniforms: [f32; 8] = [
            f32::from(levels[0]) / 20.0,
            f32::from(levels[1]) / 20.0,
            f32::from(levels[2]) / 20.0,
            f32::from(levels[3]) / 20.0,
            f32::from(levels[4]) / 20.0,
            f32::from(levels[5]) / 20.0,
            light.level(),
            0.0,
        ];
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::cast_slice(&uniforms));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("wet3d-glsl-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..4, 0..1);
        true
    }
}

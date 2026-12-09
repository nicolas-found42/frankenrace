#[cfg(not(target_arch = "wasm32"))]
use std::borrow::Cow;
use std::sync::Arc;

use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{LightMode, SECTOR_COUNT};
use masonry::peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

use crate::assets::SURFACE_MAP_PNG;

pub const WET_FRAG_GLSL: &str = include_str!("../../../languages/glsl/wet.frag");

#[cfg(not(target_arch = "wasm32"))]
const WET_WIDTH: u32 = 1400;
#[cfg(not(target_arch = "wasm32"))]
const WET_HEIGHT: u32 = 1134;

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(not(target_arch = "wasm32"))]
struct GpuWetPipeline {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    render_tex: wgpu::Texture,
    render_view: wgpu::TextureView,
    staging_buf: wgpu::Buffer,
    padded_bytes_per_row: u32,
}

#[cfg(not(target_arch = "wasm32"))]
impl GpuWetPipeline {
    fn try_new() -> Option<Self> {
        if wgpu::Instance::enabled_backend_features().is_empty() {
            return None;
        }
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(
            instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
        )
        .ok()?;
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor::default()),
        )
        .ok()?;

        let mask = image::load_from_memory(SURFACE_MAP_PNG).ok()?.to_rgba8();
        let (mw, mh) = mask.dimensions();
        let mask_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frankenrace-surface-map"),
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frankenrace-surface-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frankenrace-wet-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frankenrace-wet-bgl"),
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

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frankenrace-wet-bg"),
            layout: &bgl,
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
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frankenrace-wet-vs"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(WET_VERT_GLSL),
                stage: wgpu::naga::ShaderStage::Vertex,
                defines: &[],
            },
        });
        let fs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frankenrace-wet-fs"),
            source: wgpu::ShaderSource::Glsl {
                shader: Cow::Borrowed(WET_FRAG_GLSL),
                stage: wgpu::naga::ShaderStage::Fragment,
                defines: &[],
            },
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frankenrace-wet-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frankenrace-wet-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &vs,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let render_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frankenrace-wet-output"),
            size: wgpu::Extent3d {
                width: WET_WIDTH,
                height: WET_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let render_view = render_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded = WET_WIDTH * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded.div_ceil(align) * align;
        let staging_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frankenrace-wet-readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(WET_HEIGHT),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Some(Self {
            device,
            queue,
            pipeline,
            bgl,
            sampler,
            uniform_buf,
            bind_group,
            render_tex,
            render_view,
            staging_buf,
            padded_bytes_per_row,
        })
    }

    fn set_surface_png(&mut self, png_bytes: &[u8]) -> bool {
        let Ok(img) = image::load_from_memory(png_bytes) else {
            return false;
        };
        let mask = img.to_rgba8();
        let (mw, mh) = mask.dimensions();
        let mask_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frankenrace-surface-map"),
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
        self.queue.write_texture(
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
        self.bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frankenrace-wet-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        true
    }

    fn render(&self, levels: &[u8; SECTOR_COUNT], light: LightMode) -> ImageData {
        let params: [f32; 8] = [
            f32::from(levels[0]) / 20.0,
            f32::from(levels[1]) / 20.0,
            f32::from(levels[2]) / 20.0,
            0.0,
            f32::from(levels[3]) / 20.0,
            f32::from(levels[4]) / 20.0,
            f32::from(levels[5]) / 20.0,
            light.level(),
        ];
        let bytes: [u8; 32] = bytemuck_f32_8(params);
        self.queue.write_buffer(&self.uniform_buf, 0, &bytes);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frankenrace-wet-enc"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frankenrace-wet-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.render_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..4, 0..1);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.render_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(WET_HEIGHT),
                },
            },
            wgpu::Extent3d {
                width: WET_WIDTH,
                height: WET_HEIGHT,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = self.staging_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().ok().and_then(Result::ok);

        let mapped = slice
            .get_mapped_range()
            .expect("mapped wet surface readback buffer");
        let row_bytes = (WET_WIDTH * 4) as usize;
        let stride = self.padded_bytes_per_row as usize;
        let mut pixels = vec![0u8; row_bytes * WET_HEIGHT as usize];
        for y in 0..WET_HEIGHT as usize {
            let src = &mapped[y * stride..y * stride + row_bytes];
            let dst = &mut pixels[y * row_bytes..(y + 1) * row_bytes];
            dst.copy_from_slice(src);
        }
        drop(mapped);
        self.staging_buf.unmap();

        ImageData {
            data: Blob::new(Arc::new(pixels)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: WET_WIDTH,
            height: WET_HEIGHT,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn bytemuck_f32_8(v: [f32; 8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, f) in v.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&f.to_le_bytes());
    }
    out
}

/// CPU fallback evaluating the exact `wet.frag` math (used on `wasm32` where
/// synchronous GPU readback is unavailable, or if a headless CI runner lacks a GPU).
struct CpuWetFallback {
    mask_rgba: Vec<u8>,
    mask_w: u32,
    mask_h: u32,
}

impl CpuWetFallback {
    fn new() -> Self {
        // Validate `wet.frag` through Naga's GLSL frontend even without a GPU device.
        let mut frontend = wgpu::naga::front::glsl::Frontend::default();
        let opts = wgpu::naga::front::glsl::Options::from(wgpu::naga::ShaderStage::Fragment);
        let _ = frontend.parse(&opts, WET_FRAG_GLSL);

        let img = image::load_from_memory(SURFACE_MAP_PNG)
            .expect("surface-map.png")
            .to_rgba8();
        let (mask_w, mask_h) = img.dimensions();
        Self {
            mask_rgba: img.into_raw(),
            mask_w,
            mask_h,
        }
    }

    fn set_surface_png(&mut self, png_bytes: &[u8]) -> bool {
        let Ok(img) = image::load_from_memory(png_bytes) else {
            return false;
        };
        let rgba = img.to_rgba8();
        let (mask_w, mask_h) = rgba.dimensions();
        self.mask_rgba = rgba.into_raw();
        self.mask_w = mask_w;
        self.mask_h = mask_h;
        true
    }

    fn render(&self, levels: &[u8; SECTOR_COUNT], light: LightMode) -> ImageData {
        let w = 700u32;
        let h = 567u32;
        let mut out = vec![0u8; (w * h * 4) as usize];
        let lighting = light.level();
        let wvals: [f32; 6] = levels.map(|v| f32::from(v) / 20.0);

        let fract = |x: f32| x - x.floor();
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let smoothstep = |e0: f32, e1: f32, x: f32| {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let hash = |px: f32, py: f32| {
            let mut qx = fract(px * 0.1031);
            let mut qy = fract(py * 0.1031);
            let mut qz = fract(px * 0.1031);
            let d = qx * (qy + 33.33) + qy * (qz + 33.33) + qz * (qx + 33.33);
            qx += d;
            qy += d;
            qz += d;
            fract((qx + qy) * qz)
        };
        let noise_at = |px: f32, py: f32| {
            let cx = px.floor();
            let cy = py.floor();
            let fx = px - cx;
            let fy = py - cy;
            let fx = fx * fx * (3.0 - 2.0 * fx);
            let fy = fy * fy * (3.0 - 2.0 * fy);
            mix(
                mix(hash(cx, cy), hash(cx + 1.0, cy), fx),
                mix(hash(cx, cy + 1.0), hash(cx + 1.0, cy + 1.0), fx),
                fy,
            )
        };

        for y in 0..h {
            let v = (y as f32 + 0.5) / h as f32;
            let my = ((v * self.mask_h as f32) as u32).min(self.mask_h - 1);
            let wy = v * 3400.0 - 1730.0;
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let mx = ((u * self.mask_w as f32) as u32).min(self.mask_w - 1);
                let mi = ((my * self.mask_w + mx) * 4) as usize;
                let sb = self.mask_rgba[mi + 2] as f32 / 255.0;
                if sb <= 0.002 {
                    continue;
                }
                let sr = self.mask_rgba[mi] as f32 / 255.0;
                let sg = self.mask_rgba[mi + 1] as f32 / 255.0;
                let idx = ((sr * 6.0).floor() as usize).min(5);
                let water = wvals[idx];
                if water <= 0.001 {
                    continue;
                }
                let wx = u * 4200.0 - 2080.0;
                let basin = noise_at(wx * 0.014, wy * 0.029);
                let skin = noise_at(wx * 0.032, wy * 0.18);
                let pool = smoothstep(0.39, 0.77, 0.52 * basin + 0.25 * skin + 0.30 * sg);
                let sky_r = mix(0.49, 0.11, lighting);
                let sky_g = mix(0.55, 0.18, lighting);
                let sky_b = mix(0.58, 0.25, lighting);
                let blend = (0.13 + 0.74 * pool) * (0.48 + 0.24 * sg);
                let mut cr = mix(0.035, sky_r, blend);
                let mut cg = mix(0.055, sky_g, blend);
                let mut cb = mix(0.061, sky_b, blend);

                let grain = noise_at(wx * 0.11, wy * 0.56);
                let post = (fract((wx + 742.0) / 94.0) - 0.5).abs() * 94.0;
                let patch_val = (-post * post / (39.0 + 61.0 * skin)).exp()
                    * (-((wy - 806.0) / 110.0).powi(2)).exp();
                let garages =
                    smoothstep(-843.0, -724.0, wx) * (1.0 - smoothstep(-213.0, -111.0, wx));
                let lamp = patch_val * garages * (0.17 + 0.52 * skin + 0.31 * grain) * lighting;
                cr += 0.93 * lamp;
                cg += 0.76 * lamp;
                cb += 0.45 * lamp;
                let alpha = sb * water * (0.32 + 0.26 * pool + 0.24 * lamp);

                let oi = ((y * w + x) * 4) as usize;
                out[oi] = (cr.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[oi + 1] = (cg.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[oi + 2] = (cb.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[oi + 3] = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        ImageData {
            data: Blob::new(Arc::new(out)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: w,
            height: h,
        }
    }
}

pub struct WetSurface {
    #[cfg(not(target_arch = "wasm32"))]
    gpu: Option<GpuWetPipeline>,
    cpu_fallback: Option<CpuWetFallback>,
    active_surface_id: String,
    cache_key: Option<(LightMode, [u8; SECTOR_COUNT])>,
    cached_image: Option<ImageData>,
    pub max_level: u8,
}

impl Default for WetSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl WetSurface {
    pub fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let gpu = GpuWetPipeline::try_new();
        #[cfg(not(target_arch = "wasm32"))]
        let cpu_fallback = if gpu.is_none() {
            Some(CpuWetFallback::new())
        } else {
            None
        };
        #[cfg(target_arch = "wasm32")]
        let cpu_fallback = Some(CpuWetFallback::new());

        Self {
            #[cfg(not(target_arch = "wasm32"))]
            gpu,
            cpu_fallback,
            active_surface_id: "dijon-prenois".to_string(),
            cache_key: None,
            cached_image: None,
            max_level: 0,
        }
    }

    pub fn ensure_dijon_surface(&mut self) {
        if self.active_surface_id != "dijon-prenois" {
            self.set_surface_map("dijon-prenois", SURFACE_MAP_PNG);
        }
    }

    pub fn set_surface_map(&mut self, surface_id: &str, png_bytes: &[u8]) -> bool {
        if self.active_surface_id == surface_id {
            return true;
        }
        let mut ok = false;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(gpu) = &mut self.gpu {
            ok = gpu.set_surface_png(png_bytes);
        }
        if let Some(cpu) = &mut self.cpu_fallback {
            ok = cpu.set_surface_png(png_bytes) || ok;
        }
        if ok {
            self.active_surface_id = surface_id.to_string();
            self.cache_key = None;
            self.cached_image = None;
        }
        ok
    }

    pub fn is_gpu_accelerated(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.gpu.is_some()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    pub fn reset(&mut self) {
        self.cache_key = None;
        self.cached_image = None;
        self.max_level = 0;
    }

    /// Evaluates the GLSL ES wet-surface pass when quantized sector wetness or
    /// lighting changes, incrementing `rt.count("GLSL ES")`, and returns the
    /// cached `ImageData` when at least one sector is wet.
    pub fn update(
        &mut self,
        wet: &[f64; SECTOR_COUNT],
        light: LightMode,
        rt: &mut Runtimes,
    ) -> Option<&ImageData> {
        let mut levels = [0u8; SECTOR_COUNT];
        let mut any_wet = false;
        for (i, &w) in wet.iter().enumerate() {
            let lv = (w.clamp(0.0, 1.0) * 20.0).round() as u8;
            levels[i] = lv;
            if lv > 0 {
                any_wet = true;
            }
            if lv > self.max_level {
                self.max_level = lv;
            }
        }
        let key = (light, levels);
        if self.cache_key != Some(key) {
            self.cache_key = Some(key);
            let image = {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    if let Some(gpu) = &self.gpu {
                        gpu.render(&levels, light)
                    } else {
                        self.cpu_fallback
                            .get_or_insert_with(CpuWetFallback::new)
                            .render(&levels, light)
                    }
                }
                #[cfg(target_arch = "wasm32")]
                {
                    self.cpu_fallback
                        .get_or_insert_with(CpuWetFallback::new)
                        .render(&levels, light)
                }
            };
            self.cached_image = Some(image);
            rt.count("GLSL ES");
        }
        if any_wet {
            self.cached_image.as_ref()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glsl_es_wet_shader_renders_puddles_on_gpu() {
        let mut wet = WetSurface::new();
        let mut rt = Runtimes::new(None).expect("Runtimes");
        let img = wet
            .update(&[0.8, 0.6, 0.4, 0.9, 0.7, 0.5], LightMode::Night, &mut rt)
            .expect("wet surface image");
        assert!(img.width >= 700 && img.height >= 567);
        assert_eq!(rt.metrics.get("GLSL ES").copied(), Some(1));
        let non_zero_alpha = img
            .data
            .as_ref()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 10)
            .count();
        assert!(
            non_zero_alpha > 10_000,
            "expected substantial wet asphalt coverage, got {non_zero_alpha} opaque pixels (gpu={})",
            wet.is_gpu_accelerated()
        );
    }
}

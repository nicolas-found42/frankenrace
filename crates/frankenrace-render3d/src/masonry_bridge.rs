//! Shared-device Masonry 0.5 / Vello 0.12.1 + Native Metal 3D compositor (`FrankenraceRenderer`).
//!
//! Zero CPU readback, zero Vello atlas copy:
//! 1. `Renderer3d` renders the full 3D HDR scene + bloom + ACES tone map into `scene3d_ldr_tex`.
//! 2. `VelloRenderer` renders the Masonry/Xilem Pit Wall + transparent Vello HUD into `vello_tex`.
//! 3. One fullscreen WGSL composite pass blends `vello_tex` over `scene3d_ldr_tex` into `target.view`.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicI8, Ordering},
};

use imaging::render::{
    ImageBufferFormat, ImageBufferTarget, ImageRenderer, ImageRendererError, ImageTargetError,
    RenderSource,
};
use imaging_vello::VelloRenderer;
use imaging_wgpu::{TextureRenderer, TextureRendererError, TextureTargetError, TextureViewTarget};

use crate::renderer::Renderer3d;
use crate::snapshot::{RenderSnapshot3d, shared_stage_3d};

struct VelloOffscreen {
    width: u32,
    height: u32,
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
}

enum CaptureSlotState {
    Idle,
    Pending(Arc<AtomicI8>),
}

struct CaptureRingSlot {
    buf: wgpu::Buffer,
    bytes_per_row: u32,
    width: u32,
    height: u32,
    sim_tick: u64,
    render_frame: u64,
    is_marker: bool,
    enc: Option<Arc<Mutex<crate::lab_capture::LabVideoEncoder>>>,
    state: CaptureSlotState,
}

pub struct FrankenraceRenderer {
    vello: VelloRenderer,
    pub renderer3d: Renderer3d,
    device: wgpu::Device,
    queue: wgpu::Queue,
    vello_target: Option<VelloOffscreen>,
    capture_target: Option<VelloOffscreen>,
    capture_ring: Vec<CaptureRingSlot>,
    last_captured_tick: Option<u64>,
}

impl FrankenraceRenderer {
    pub fn create_shared(
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Result<Self, TextureRendererError> {
        let vello = VelloRenderer::create(adapter, device.clone(), queue.clone())?;
        let renderer3d = Renderer3d::new(device.clone(), queue.clone());
        Ok(Self {
            vello,
            renderer3d,
            device,
            queue,
            vello_target: None,
            capture_target: None,
            capture_ring: Vec::with_capacity(3),
            last_captured_tick: None,
        })
    }

    fn ensure_capture_target(&mut self, width: u32, height: u32) -> &VelloOffscreen {
        let w = width.max(1);
        let h = height.max(1);
        let needs_new = self
            .capture_target
            .as_ref()
            .is_none_or(|t| t.width != w || t.height != h);
        if needs_new {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frankenrace-lab-capture-tex"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.capture_target = Some(VelloOffscreen {
                width: w,
                height: h,
                _tex: tex,
                view,
            });
        }
        self.capture_target.as_ref().expect("capture target")
    }

    fn ensure_vello_target(&mut self, width: u32, height: u32) -> &wgpu::TextureView {
        let w = width.max(1);
        let h = height.max(1);
        let needs_new = self
            .vello_target
            .as_ref()
            .is_none_or(|t| t.width != w || t.height != h);
        if needs_new {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frankenrace-vello-offscreen"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.vello_target = Some(VelloOffscreen {
                width: w,
                height: h,
                _tex: tex,
                view,
            });
        }
        &self.vello_target.as_ref().expect("vello target").view
    }

    /// Renders `snap` + Vello `source` composited into `target.view`.
    pub fn render_snapshot_and_ui(
        &mut self,
        snap: &RenderSnapshot3d,
        source: &mut dyn RenderSource,
        target: TextureViewTarget,
    ) -> Result<bool, TextureRendererError> {
        let w = target.width.max(1);
        let h = target.height.max(1);

        // 1. Render Vello UI/HUD into transparent offscreen texture
        let vello_view = self.ensure_vello_target(w, h).clone();
        self.vello.render_source_into_texture(
            source,
            TextureViewTarget::new(&vello_view, w, h),
        )?;

        // 2. Render 3D scene + composite Vello UI on top directly into `target.view`
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frankenrace-3d-composite-encoder"),
            });
        let wet_ran = self.renderer3d.render_scene(&mut encoder, w, h, snap);
        self.renderer3d
            .composite_with_vello(&mut encoder, &vello_view, &target.view);
        self.queue.submit(Some(encoder.finish()));
        Ok(wet_ran)
    }

    /// Headless composited capture (3D scene + live Vello HUD!) -> RGBA8 pixels.
    pub fn render_composited_rgba8(
        &mut self,
        snap: &RenderSnapshot3d,
        source: &mut dyn RenderSource,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let out_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frankenrace-headless-composite"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_snapshot_and_ui(snap, source, TextureViewTarget::new(&out_view, width, height))
            .map_err(|e| format!("render_snapshot_and_ui: {e}"))?;

        let bytes_per_row = (width * 4).div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frankenrace-composite-readback"),
            size: u64::from(bytes_per_row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frankenrace-composite-copy"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &out_tex,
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

    fn drain_capture_ring(&mut self) {
        if !self
            .capture_ring
            .iter()
            .any(|s| matches!(s.state, CaptureSlotState::Pending(_)))
        {
            return;
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
        for slot in &mut self.capture_ring {
            let status = match &slot.state {
                CaptureSlotState::Idle => continue,
                CaptureSlotState::Pending(flag) => flag.load(Ordering::Acquire),
            };
            if status == 0 {
                continue;
            }
            if status == 1 {
                let slice = slot.buf.slice(..);
                if let Ok(mapped) = slice.get_mapped_range() {
                    let row_bytes = (slot.width * 4) as usize;
                    let mut pixels = vec![0u8; row_bytes * slot.height as usize];
                    for y in 0..slot.height as usize {
                        let src = y * slot.bytes_per_row as usize;
                        let dst = y * row_bytes;
                        pixels[dst..dst + row_bytes].copy_from_slice(&mapped[src..src + row_bytes]);
                    }
                    drop(mapped);
                    if let Some(enc_arc) = slot.enc.as_ref()
                        && let Ok(enc) = enc_arc.lock()
                    {
                        enc.try_send(crate::lab_capture::CaptureFrameMsg {
                            sim_tick: slot.sim_tick,
                            render_frame: slot.render_frame,
                            is_marker: slot.is_marker,
                            width: slot.width,
                            height: slot.height,
                            rgba: pixels,
                        });
                    }
                }
                slot.buf.unmap();
            }
            slot.enc = None;
            slot.state = CaptureSlotState::Idle;
        }
    }

    fn capture_current_frame(
        &mut self,
        width: u32,
        height: u32,
        sim_tick: u64,
        render_frame: u64,
        is_marker: bool,
        enc_arc: &std::sync::Arc<std::sync::Mutex<crate::lab_capture::LabVideoEncoder>>,
    ) -> Result<(), String> {
        let Some(vello_view) = self.vello_target.as_ref().map(|t| t.view.clone()) else {
            return Ok(());
        };
        let bytes_per_row = (width * 4).div_ceil(256) * 256;
        let needed_bytes = u64::from(bytes_per_row * height);
        let slot_idx = if let Some(idx) = self
            .capture_ring
            .iter()
            .position(|s| matches!(s.state, CaptureSlotState::Idle))
        {
            idx
        } else if self.capture_ring.len() < 3 {
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frankenrace-lab-capture-ring-buf"),
                size: needed_bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.capture_ring.push(CaptureRingSlot {
                buf,
                bytes_per_row,
                width,
                height,
                sim_tick,
                render_frame,
                is_marker,
                enc: None,
                state: CaptureSlotState::Idle,
            });
            self.capture_ring.len() - 1
        } else {
            // All 3 GPU readback slots are still in flight; skip cleanly without blocking UI render.
            return Ok(());
        };

        let _ = self.ensure_capture_target(width, height);
        let cap = self.capture_target.as_ref().expect("capture target");

        let slot = &mut self.capture_ring[slot_idx];
        if slot.width != width || slot.height != height || slot.bytes_per_row != bytes_per_row {
            slot.buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frankenrace-lab-capture-ring-buf"),
                size: needed_bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            slot.width = width;
            slot.height = height;
            slot.bytes_per_row = bytes_per_row;
        }
        slot.sim_tick = sim_tick;
        slot.render_frame = render_frame;
        slot.is_marker = is_marker;
        slot.enc = Some(Arc::clone(enc_arc));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frankenrace-lab-capture-encoder"),
            });
        self.renderer3d
            .composite_with_vello(&mut encoder, &vello_view, &cap.view);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &cap._tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buf,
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

        let flag = Arc::new(AtomicI8::new(0));
        let flag_cb = Arc::clone(&flag);
        slot.buf.slice(..).map_async(wgpu::MapMode::Read, move |res| {
            flag_cb.store(if res.is_ok() { 1 } else { -1 }, Ordering::Release);
        });
        slot.state = CaptureSlotState::Pending(flag);
        let _ = self.device.poll(wgpu::PollType::Poll);
        Ok(())
    }
}

impl ImageRenderer for FrankenraceRenderer {
    fn supported_image_formats(&self) -> Vec<ImageBufferFormat> {
        self.vello.supported_image_formats()
    }

    fn render_source_into(
        &mut self,
        source: &mut dyn RenderSource,
        target: ImageBufferTarget<'_>,
    ) -> Result<(), ImageRendererError> {
        if target.format != ImageBufferFormat::Rgba8Unorm {
            return Err(ImageRendererError::Target(
                ImageTargetError::UnsupportedTargetFormat,
            ));
        }
        self.vello.render_source_into(source, target)
    }
}

impl TextureRenderer for FrankenraceRenderer {
    type TextureTarget = TextureViewTarget;

    fn create(
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Result<Self, TextureRendererError> {
        Self::create_shared(adapter, device, queue)
    }

    fn supported_texture_formats(&self) -> Vec<wgpu::TextureFormat> {
        vec![wgpu::TextureFormat::Rgba8Unorm]
    }

    fn render_source_into_texture(
        &mut self,
        source: &mut dyn RenderSource,
        target: Self::TextureTarget,
    ) -> Result<(), TextureRendererError> {
        let (snap, cap_enc, sim_tick, render_frame, is_marker) = shared_stage_3d()
            .lock()
            .map(|mut g| {
                let marker = g.capture_marker_pending;
                g.capture_marker_pending = false;
                (
                    g.latest.clone(),
                    g.capture_encoder.clone(),
                    g.capture_sim_tick,
                    g.capture_render_frame,
                    marker,
                )
            })
            .unwrap_or((RenderSnapshot3d::default(), None, 0, 0, false));
        let w = target.width.max(1);
        let h = target.height.max(1);
        let wet_ran = self.render_snapshot_and_ui(&snap, source, target)?;
        self.drain_capture_ring();

        let cam = self.renderer3d.last_camera;
        if let Ok(mut g) = shared_stage_3d().lock() {
            if wet_ran {
                g.wet_shader_invocations = g.wet_shader_invocations.saturating_add(1);
            }
            g.last_camera_pose = (cam.eye.to_array(), cam.target.to_array(), cam.fov_y_rad.to_degrees());
        }

        if let Some(enc_arc) = cap_enc {
            let due = is_marker
                || self
                    .last_captured_tick
                    .is_none_or(|prev| sim_tick.saturating_sub(prev) >= 4);
            if due {
                self.last_captured_tick = Some(sim_tick);
                let _ = self.capture_current_frame(w, h, sim_tick, render_frame, is_marker, &enc_arc);
            }
        } else {
            self.last_captured_tick = None;
        }
        Ok(())
    }

    fn render_source_texture(
        &mut self,
        source: &mut dyn RenderSource,
        width: u32,
        height: u32,
    ) -> Result<wgpu::Texture, TextureRendererError> {
        if width == 0 || height == 0 {
            return Err(TextureRendererError::Target(
                TextureTargetError::InvalidTarget("nonempty dimensions required"),
            ));
        }
        let out_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frankenrace-source-tex"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_source_into_texture(source, TextureViewTarget::new(&view, width, height))?;
        Ok(out_tex)
    }
}

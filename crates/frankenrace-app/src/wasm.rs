//! Pure-Rust WebAssembly + WebGPU + Vello runner for the GitHub Pages secondary target.
//! Zero authored JavaScript or TypeScript.

use std::cell::RefCell;
use std::rc::Rc;

use frankenrace_render::{RenderResources, render_race_canvas};
use frankenrace_sim::{InputState, WeekendSim};
use imaging::{
    BlurredRoundedRect, ClipRef, FillRef, GeometryRef, GlyphRunRef, GroupRef, PaintSink,
    StrokeRef, record,
};
use masonry::kurbo::{Rect, Size};
use masonry::parley::{FontContext, LayoutContext};
use masonry::peniko::{BlendMode, Color, Fill};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, KeyboardEvent};

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var out: VsOut;
    let x = f32((idx & 1u) * 2u) - 1.0;
    let y = f32(((idx >> 1u) & 1u) * 2u) - 1.0;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_samp, in.uv);
}
"#;

/// Lightweight adapter streaming `imaging::record::Scene` commands straight
/// into `vello::Scene` on `wasm32-unknown-unknown` (WebGPU).
struct VelloSink<'a> {
    scene: &'a mut vello::Scene,
    bounds: Rect,
}

impl PaintSink for VelloSink<'_> {
    fn push_clip(&mut self, clip: ClipRef<'_>) {
        match clip {
            ClipRef::Fill {
                transform,
                shape,
                fill_rule,
            } => match shape {
                GeometryRef::Rect(r) => self.scene.push_clip_layer(fill_rule, transform, &r),
                GeometryRef::RoundedRect(r) => self.scene.push_clip_layer(fill_rule, transform, &r),
                GeometryRef::Path(p) => self.scene.push_clip_layer(fill_rule, transform, p),
                GeometryRef::OwnedPath(p) => self.scene.push_clip_layer(fill_rule, transform, &p),
            },
            ClipRef::Stroke {
                transform,
                shape,
                stroke,
            } => match shape {
                GeometryRef::Rect(r) => self.scene.push_clip_layer(stroke, transform, &r),
                GeometryRef::RoundedRect(r) => self.scene.push_clip_layer(stroke, transform, &r),
                GeometryRef::Path(p) => self.scene.push_clip_layer(stroke, transform, p),
                GeometryRef::OwnedPath(p) => self.scene.push_clip_layer(stroke, transform, &p),
            },
        }
    }

    fn pop_clip(&mut self) {
        self.scene.pop_layer();
    }

    fn push_group(&mut self, group: GroupRef<'_>) {
        self.scene.push_layer(
            Fill::NonZero,
            group.composite.blend,
            group.composite.alpha,
            masonry::kurbo::Affine::IDENTITY,
            &self.bounds,
        );
    }

    fn pop_group(&mut self) {
        self.scene.pop_layer();
    }

    fn fill(&mut self, draw: FillRef<'_>) {
        let Some(brush) = draw.brush.as_raster() else {
            return;
        };
        let needs_layer =
            draw.composite.alpha < 0.999 || draw.composite.blend != BlendMode::default();
        if needs_layer {
            self.scene.push_layer(
                Fill::NonZero,
                draw.composite.blend,
                draw.composite.alpha,
                masonry::kurbo::Affine::IDENTITY,
                &self.bounds,
            );
        }
        match draw.shape {
            GeometryRef::Rect(r) => {
                self.scene
                    .fill(draw.fill_rule, draw.transform, brush, draw.brush_transform, &r);
            }
            GeometryRef::RoundedRect(r) => {
                self.scene
                    .fill(draw.fill_rule, draw.transform, brush, draw.brush_transform, &r);
            }
            GeometryRef::Path(p) => {
                self.scene
                    .fill(draw.fill_rule, draw.transform, brush, draw.brush_transform, p);
            }
            GeometryRef::OwnedPath(p) => {
                self.scene
                    .fill(draw.fill_rule, draw.transform, brush, draw.brush_transform, &p);
            }
        }
        if needs_layer {
            self.scene.pop_layer();
        }
    }

    fn stroke(&mut self, draw: StrokeRef<'_>) {
        let Some(brush) = draw.brush.as_raster() else {
            return;
        };
        let needs_layer =
            draw.composite.alpha < 0.999 || draw.composite.blend != BlendMode::default();
        if needs_layer {
            self.scene.push_layer(
                Fill::NonZero,
                draw.composite.blend,
                draw.composite.alpha,
                masonry::kurbo::Affine::IDENTITY,
                &self.bounds,
            );
        }
        match draw.shape {
            GeometryRef::Rect(r) => {
                self.scene
                    .stroke(draw.stroke, draw.transform, brush, draw.brush_transform, &r);
            }
            GeometryRef::RoundedRect(r) => {
                self.scene
                    .stroke(draw.stroke, draw.transform, brush, draw.brush_transform, &r);
            }
            GeometryRef::Path(p) => {
                self.scene
                    .stroke(draw.stroke, draw.transform, brush, draw.brush_transform, p);
            }
            GeometryRef::OwnedPath(p) => {
                self.scene
                    .stroke(draw.stroke, draw.transform, brush, draw.brush_transform, &p);
            }
        }
        if needs_layer {
            self.scene.pop_layer();
        }
    }

    fn glyph_run(
        &mut self,
        draw: GlyphRunRef<'_>,
        glyphs: &mut dyn Iterator<Item = record::Glyph>,
    ) {
        let Some(brush) = draw.brush.as_raster() else {
            return;
        };
        self.scene
            .draw_glyphs(draw.font)
            .font_size(draw.font_size)
            .transform(draw.transform)
            .glyph_transform(draw.glyph_transform)
            .normalized_coords(draw.normalized_coords)
            .hint(draw.hint)
            .brush(brush)
            .draw(
                draw.style,
                glyphs.map(|g| vello::Glyph {
                    id: g.id,
                    x: g.x,
                    y: g.y,
                }),
            );
    }

    fn blurred_rounded_rect(&mut self, draw: BlurredRoundedRect) {
        self.scene.draw_blurred_rounded_rect(
            draw.transform,
            draw.rect,
            draw.color,
            draw.radius,
            draw.std_dev,
        );
    }
}

struct WasmState {
    sim: WeekendSim,
    resources: RenderResources,
    input: InputState,
    font_cx: FontContext,
    layout_cx: LayoutContext<masonry::core::BrushIndex>,
    last_ts: f64,
    ui_tick: u32,
}

#[wasm_bindgen(start)]
pub fn start_wasm() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        if let Err(err) = run_webgpu_app().await
            && let Some(doc) = web_sys::window().and_then(|w| w.document())
            && let Some(el) = doc.get_element_by_id("status-line")
        {
            el.set_text_content(Some(&format!("WebGPU unavailable: {err}")));
        }
    });
}

async fn run_webgpu_app() -> Result<(), String> {
    let window = web_sys::window().ok_or("no browser window")?;
    let document = window.document().ok_or("no document")?;
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("frankenrace-canvas")
        .ok_or("missing #frankenrace-canvas")?
        .dyn_into()
        .map_err(|_| "element is not a canvas")?;

    let width = canvas.client_width().max(640) as u32;
    let height = canvas.client_height().max(420) as u32;
    canvas.set_width(width);
    canvas.set_height(height);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|e| format!("surface error: {e}"))?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("adapter error: {e}"))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .map_err(|e| format!("device error: {e}"))?;

    let caps = surface.get_capabilities(&adapter);
    let surface_format = caps
        .formats
        .first()
        .copied()
        .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);
    surface.configure(
        &device,
        &wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            color_space: Default::default(),
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        },
    );

    let vello_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("vello-target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let vello_view = vello_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("blit-shader"),
        source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
    });
    let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("blit-bgl"),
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
    let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blit-bg"),
        layout: &blit_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&vello_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&blit_sampler),
            },
        ],
    });
    let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("blit-layout"),
        bind_group_layouts: &[Some(&blit_bgl)],
        immediate_size: 0,
    });
    let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("blit-pipeline"),
        layout: Some(&blit_layout),
        vertex: wgpu::VertexState {
            module: &blit_shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &blit_shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    let renderer = Rc::new(RefCell::new(
        vello::Renderer::new(&device, vello::RendererOptions::default())
            .map_err(|e| format!("Vello init error: {e:?}"))?,
    ));
    let vello_scene = Rc::new(RefCell::new(vello::Scene::new()));

    let sim = WeekendSim::new(true)?;
    let state = Rc::new(RefCell::new(WasmState {
        sim,
        resources: RenderResources::new(),
        input: InputState::default(),
        font_cx: FontContext::new(),
        layout_cx: LayoutContext::new(),
        last_ts: 0.0,
        ui_tick: 0,
    }));

    bind_keyboard(&window, Rc::clone(&state));
    bind_button(&document, "btn-start", Rc::clone(&state), |st| {
        st.sim.start_from_grid();
    });
    bind_button(&document, "btn-weekend", Rc::clone(&state), |st| {
        st.sim.start_weekend();
    });
    bind_button(&document, "btn-camera", Rc::clone(&state), |st| {
        st.sim.camera = st.sim.camera.next();
        st.sim.pursuit_angle = None;
    });
    bind_button(&document, "btn-light", Rc::clone(&state), |st| {
        st.sim.light = st.sim.light.next();
    });
    bind_button(&document, "btn-weather", Rc::clone(&state), |st| {
        let next = st.sim.weather_mode.next();
        st.sim.set_weather_mode(next);
    });
    bind_button(&document, "btn-ai", Rc::clone(&state), |st| {
        st.sim.auto_drive = !st.sim.auto_drive;
    });
    bind_button(&document, "btn-pit", Rc::clone(&state), |st| {
        if st.sim.can_request_pit() {
            let comp = st.sim.tire_choice;
            st.sim.request_pit(comp);
        }
    });
    bind_button(&document, "btn-restart", Rc::clone(&state), |st| {
        st.sim.reset_race();
        st.sim.start_from_grid();
    });

    if let Some(el) = document.get_element_by_id("status-line") {
        el.set_text_content(Some("Vello WebGPU ready — click Start Race or press Enter."));
    }

    let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let g = Rc::clone(&f);
    let win_loop = window.clone();
    let doc_loop = document.clone();

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move |ts: f64| {
        let mut st = state.borrow_mut();
        let dt = if st.last_ts <= 0.0 {
            1.0 / 60.0
        } else {
            ((ts - st.last_ts) / 1000.0).clamp(0.001, 0.05)
        };
        st.last_ts = ts;
        let input = st.input;
        st.sim.step(dt, input, f64::from(width), f64::from(height));

        let mut img_scene = record::Scene::new();
        {
            let WasmState {
                sim,
                resources,
                font_cx,
                layout_cx,
                ..
            } = &mut *st;
            render_race_canvas(
                sim,
                resources,
                font_cx,
                layout_cx,
                &mut img_scene,
                Size::new(f64::from(width), f64::from(height)),
            );
        }

        if let (Ok(mut rend), Ok(mut vscene)) =
            (renderer.try_borrow_mut(), vello_scene.try_borrow_mut())
        {
            vscene.reset();
            let mut sink = VelloSink {
                scene: &mut vscene,
                bounds: Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
            };
            record::replay(&img_scene, &mut sink);
            let params = vello::RenderParams {
                base_color: Color::from_rgb8(0x11, 0x11, 0x11),
                width,
                height,
                antialiasing_method: vello::AaConfig::Area,
            };
            if rend
                .render_to_texture(&device, &queue, &vscene, &vello_view, &params)
                .is_ok()
                && let wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) = surface.get_current_texture()
            {
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("blit-enc"),
                });
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("blit-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    pass.set_pipeline(&blit_pipeline);
                    pass.set_bind_group(0, &blit_bg, &[]);
                    pass.draw(0..4, 0..1);
                }
                queue.submit(Some(enc.finish()));
                queue.present(frame);
            }
        }

        st.ui_tick = st.ui_tick.wrapping_add(1);
        if st.ui_tick.is_multiple_of(10) {
            sync_dom_readout(&doc_loop, &st.sim);
        }

        if let Some(cb) = f.borrow().as_ref() {
            let _ = win_loop.request_animation_frame(cb.as_ref().unchecked_ref());
        }
    }) as Box<dyn FnMut(f64)>));

    if let Some(cb) = g.borrow().as_ref() {
        let _ = window.request_animation_frame(cb.as_ref().unchecked_ref());
    }
    Ok(())
}

fn sync_dom_readout(doc: &web_sys::Document, sim: &WeekendSim) {
    if let Some(el) = doc.get_element_by_id("tower-body") {
        let lines: Vec<String> = sim
            .cars
            .iter()
            .map(|c| {
                format!(
                    "P{} {:<4} [{}] L{}/{}",
                    c.rank,
                    c.name,
                    if c.compound == 1 { "W" } else { "S" },
                    c.lap.clamp(1, sim.total_laps),
                    sim.total_laps
                )
            })
            .collect();
        el.set_text_content(Some(&lines.join("\n")));
    }
    if let Some(el) = doc.get_element_by_id("radio-body") {
        el.set_text_content(Some(&format!(
            "{}\n{} · Target {} km/h\n{}",
            sim.radio_msg, sim.weather_label, sim.target_kmh, sim.ruling
        )));
    }
    if let Some(el) = doc.get_element_by_id("status-line") {
        let active = sim.rt.metrics.values().filter(|&&v| v > 0).count();
        el.set_text_content(Some(&format!(
            "{} · {} / 30 languages active · Camera: {} · AI: {}",
            sim.session.name(),
            active,
            sim.camera.label(),
            if sim.auto_drive { "ON" } else { "OFF" }
        )));
    }
}

fn bind_button(
    doc: &web_sys::Document,
    id: &str,
    state: Rc<RefCell<WasmState>>,
    mut action: impl FnMut(&mut WasmState) + 'static,
) {
    if let Some(el) = doc.get_element_by_id(id) {
        let cb = Closure::wrap(Box::new(move || {
            if let Ok(mut st) = state.try_borrow_mut() {
                action(&mut st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn bind_keyboard(window: &web_sys::Window, state: Rc<RefCell<WasmState>>) {
    for (event_name, pressed) in [("keydown", true), ("keyup", false)] {
        let st_clone = Rc::clone(&state);
        let cb = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
            let Ok(mut st) = st_clone.try_borrow_mut() else {
                return;
            };
            match ev.code().as_str() {
                "KeyW" | "ArrowUp" => {
                    st.input.throttle = pressed;
                    ev.prevent_default();
                }
                "KeyS" | "ArrowDown" => {
                    st.input.brake = pressed;
                    ev.prevent_default();
                }
                "KeyA" | "ArrowLeft" => {
                    st.input.left = pressed;
                    ev.prevent_default();
                }
                "KeyD" | "ArrowRight" => {
                    st.input.right = pressed;
                    ev.prevent_default();
                }
                "Space" => {
                    st.input.handbrake = pressed;
                    ev.prevent_default();
                }
                "Enter" if pressed && !ev.repeat() => {
                    st.sim.start_from_grid();
                }
                "KeyP" if pressed && !ev.repeat() && st.sim.can_request_pit() => {
                    let comp = st.sim.tire_choice;
                    st.sim.request_pit(comp);
                }
                "KeyR" if pressed && !ev.repeat() => {
                    st.sim.reset_race();
                    st.sim.start_from_grid();
                }
                _ => {}
            }
        }) as Box<dyn FnMut(KeyboardEvent)>);
        let _ = window.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

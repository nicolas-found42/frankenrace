//! Pure-Rust WebAssembly + WebGPU + Vello runner for the GitHub Pages secondary target.
//! Zero authored JavaScript or TypeScript.

use std::cell::RefCell;
use std::rc::Rc;

use frankenrace_render::{MapFetchRequest, RenderResources, render_race_canvas};
use frankenrace_sim::{
    CityFilter, GameFilter, GamepadInput, GarageSetup, InputState, ROSTER, WORLD_UNITS_PER_METER,
    WeekendSim, car_catalog, track_catalog,
};
use imaging::{
    BlurredRoundedRect, ClipRef, FillRef, GeometryRef, GlyphRunRef, GroupRef, PaintSink,
    StrokeRef, record,
};
use masonry::kurbo::{Rect, Size};
use masonry::parley::{FontContext, LayoutContext};
use masonry::peniko::{BlendMode, Color, Fill};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Gamepad, GamepadButton, GamepadMappingType, HtmlCanvasElement, HtmlInputElement,
    HtmlOptionElement, HtmlSelectElement, KeyboardEvent, Response,
};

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
    track_city_filter: CityFilter,
    garage_slot: usize,
    garage_filter: GameFilter,
    garage_query: String,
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

    let mut sim = WeekendSim::new(true)?;
    let default_mc3 = track_catalog().default_route_id.clone();
    sim.set_track(&default_mc3);
    let state = Rc::new(RefCell::new(WasmState {
        sim,
        resources: RenderResources::new(),
        input: InputState::default(),
        font_cx: FontContext::new(),
        layout_cx: LayoutContext::new(),
        last_ts: 0.0,
        ui_tick: 0,
        track_city_filter: CityFilter::All,
        garage_slot: 0,
        garage_filter: GameFilter::All,
        garage_query: String::new(),
    }));

    bind_keyboard(&window, &document, Rc::clone(&state));
    bind_track_controls(&document, Rc::clone(&state));
    bind_garage_controls(&document, Rc::clone(&state));
    {
        let st = state.borrow();
        sync_track_dom(&document, &st);
        sync_garage_dom(&document, &st);
    }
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
        let input = if doc_loop.has_focus().unwrap_or(false)
            && !doc_loop.hidden()
            && !editing_field(&doc_loop)
        {
            let mut input = st.input;
            input.gamepad = poll_gamepad(&win_loop);
            input
        } else {
            st.input = InputState::default();
            st.input
        };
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

        let pending_fetches = st.resources.car_sprites.take_pending_car_fetches();
        let pending_map_fetches = st.resources.map_tiles.take_pending_fetches();
        drop(st);
        for (car_id, rel_file) in pending_fetches {
            spawn_car_sprite_fetch(win_loop.clone(), Rc::clone(&state), car_id, rel_file);
        }
        for req in pending_map_fetches {
            spawn_map_asset_fetch(win_loop.clone(), Rc::clone(&state), req);
        }
        let mut st = state.borrow_mut();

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

fn poll_gamepad(window: &web_sys::Window) -> Option<GamepadInput> {
    let pads = window.navigator().get_gamepads().ok()?;
    pads.iter().find_map(|slot| {
        let pad: Gamepad = slot.dyn_into().ok()?;
        if !pad.connected() || pad.mapping() != GamepadMappingType::Standard {
            return None;
        }
        // W3C Standard Gamepad layout: left-stick X, left trigger, right trigger.
        let steer = pad.axes().get(0).as_f64()?;
        let buttons = pad.buttons();
        let left_trigger: GamepadButton = buttons.get(6).dyn_into().ok()?;
        let right_trigger: GamepadButton = buttons.get(7).dyn_into().ok()?;
        Some(GamepadInput::from_standard_axes(
            steer,
            left_trigger.value(),
            right_trigger.value(),
        ))
    })
}

fn editing_field(doc: &web_sys::Document) -> bool {
    doc.active_element()
        .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA"))
}

fn bind_keyboard(
    window: &web_sys::Window,
    doc: &web_sys::Document,
    state: Rc<RefCell<WasmState>>,
) {
    for (event_name, pressed) in [("keydown", true), ("keyup", false)] {
        let st_clone = Rc::clone(&state);
        let doc_clone = doc.clone();
        let cb = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
            let Ok(mut st) = st_clone.try_borrow_mut() else {
                return;
            };
            if editing_field(&doc_clone) {
                st.input = InputState::default();
                return;
            }
            match ev.code().as_str() {
                "KeyW" | "ArrowUp" => {
                    st.input.throttle = pressed;
                    ev.prevent_default();
                }
                "KeyB" => {
                    st.input.reverse = pressed;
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
    let cb = Closure::wrap(Box::new(move || {
        state.borrow_mut().input = InputState::default();
    }) as Box<dyn FnMut()>);
    let _ = window.add_event_listener_with_callback("blur", cb.as_ref().unchecked_ref());
    cb.forget();
}

fn spawn_map_asset_fetch(
    window: web_sys::Window,
    state: Rc<RefCell<WasmState>>,
    req: MapFetchRequest,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let url = req.relative_url();
        let ok = async {
            let resp_val = JsFuture::from(window.fetch_with_str(&url)).await.ok()?;
            let resp: Response = resp_val.dyn_into().ok()?;
            if !resp.ok() {
                return None;
            }
            let buf_promise = resp.array_buffer().ok()?;
            let buf_val = JsFuture::from(buf_promise).await.ok()?;
            let bytes = js_sys::Uint8Array::new(&buf_val).to_vec();
            Some(bytes)
        }
        .await;

        if let Ok(mut st) = state.try_borrow_mut() {
            match ok {
                Some(bytes) => {
                    st.resources.map_tiles.insert_fetched_bytes(&req, &bytes);
                }
                None => {
                    st.resources.map_tiles.mark_fetch_failed(req);
                }
            }
        }
    });
}

fn sync_track_dom(doc: &web_sys::Document, st: &WasmState) {
    let cat = track_catalog();
    let active_id = &st.sim.active_route_id;
    let matches = cat.filter_routes(st.track_city_filter);

    if let Some(el) = doc
        .get_element_by_id("track-route")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        el.set_inner_html("");
        for &idx in &matches {
            let rt = &cat.routes[idx];
            if let Ok(opt_el) = doc.create_element("option")
                && let Ok(opt) = opt_el.dyn_into::<HtmlOptionElement>()
            {
                opt.set_value(&rt.id);
                opt.set_text(&rt.short_display());
                if &rt.id == active_id {
                    opt.set_selected(true);
                }
                let _ = el.add_with_html_option_element(&opt);
            }
        }
    }

    if let Some(info) = doc.get_element_by_id("track-info") {
        let rt = st.sim.active_route();
        let city = st
            .sim
            .active_city()
            .map_or("Classic Circuit", |c| c.name.as_str());
        info.set_text_content(Some(&format!(
            "{city} · {} · {:.2} km · {}",
            rt.name,
            rt.length_m / 1000.0,
            rt.source_badge()
        )));
    }
}

fn bind_track_controls(doc: &web_sys::Document, state: Rc<RefCell<WasmState>>) {
    if let Some(el) = doc.get_element_by_id("track-city") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(sel) = d_c
                .get_element_by_id("track-city")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                let cf = CityFilter::from_slug(&sel.value());
                st.track_city_filter = cf;
                if let Some(slug) = cf.slug()
                    && st.sim.active_route().city_id != slug
                {
                    let cat = track_catalog();
                    let matches = cat.filter_routes(cf);
                    if let Some(&first_idx) = matches.first() {
                        let id = cat.routes[first_idx].id.clone();
                        st.sim.set_track(&id);
                    }
                }
                sync_track_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(el) = doc.get_element_by_id("track-route") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(sel) = d_c
                .get_element_by_id("track-route")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                st.sim.set_track(&sel.value());
                sync_track_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let d_prev = doc.clone();
    bind_button(doc, "btn-route-prev", Rc::clone(&state), move |st| {
        let f = st.track_city_filter;
        st.sim.cycle_track(f, -1);
        sync_track_dom(&d_prev, st);
    });
    let d_next = doc.clone();
    bind_button(doc, "btn-route-next", Rc::clone(&state), move |st| {
        let f = st.track_city_filter;
        st.sim.cycle_track(f, 1);
        sync_track_dom(&d_next, st);
    });
}

fn spawn_car_sprite_fetch(
    window: web_sys::Window,
    state: Rc<RefCell<WasmState>>,
    car_id: String,
    rel_file: String,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let url = format!("./cars/{rel_file}");
        let ok = async {
            let resp_val = JsFuture::from(window.fetch_with_str(&url)).await.ok()?;
            let resp: Response = resp_val.dyn_into().ok()?;
            if !resp.ok() {
                return None;
            }
            let buf_promise = resp.array_buffer().ok()?;
            let buf_val = JsFuture::from(buf_promise).await.ok()?;
            let bytes = js_sys::Uint8Array::new(&buf_val).to_vec();
            Some(bytes)
        }
        .await;

        if let Ok(mut st) = state.try_borrow_mut() {
            match ok {
                Some(bytes) => {
                    st.resources.car_sprites.insert_car_webp(&car_id, &bytes);
                }
                None => {
                    st.resources.car_sprites.mark_car_fetch_failed(&car_id);
                }
            }
        }
    });
}

fn sync_garage_dom(doc: &web_sys::Document, st: &WasmState) {
    let cat = car_catalog();
    let slot = st.garage_slot.min(ROSTER.len() - 1);
    let current_id = &st.sim.car_models[slot];
    let matches = cat.filter_indices(st.garage_filter, &st.garage_query);

    if let Some(el) = doc
        .get_element_by_id("garage-car")
        .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
    {
        el.set_inner_html("");
        let mut included_current = false;
        for &idx in matches.iter().take(250) {
            let car = &cat.cars[idx];
            if let Ok(opt_el) = doc.create_element("option")
                && let Ok(opt) = opt_el.dyn_into::<HtmlOptionElement>()
            {
                opt.set_value(&car.id);
                opt.set_text(&car.short_display());
                if &car.id == current_id {
                    opt.set_selected(true);
                    included_current = true;
                }
                let _ = el.add_with_html_option_element(&opt);
            }
        }
        if !included_current && let Some(car) = cat.by_id(current_id)
            && let Ok(opt_el) = doc.create_element("option")
            && let Ok(opt) = opt_el.dyn_into::<HtmlOptionElement>()
        {
            opt.set_value(&car.id);
            opt.set_text(&format!("* {}", car.short_display()));
            opt.set_selected(true);
            let _ = el.add_with_html_option_element(&opt);
        }
    }

    let spec = st.sim.car_model_for(ROSTER[slot]);
    if let Some(img) = doc.get_element_by_id("garage-preview") {
        let _ = img.set_attribute("src", &format!("./cars/{}", spec.file));
        let _ = img.set_attribute("alt", &format!("{} top-down sprite", spec.name));
        let (canvas_w, canvas_h) = spec.draw_dimensions();
        let canvas_w_m = canvas_w / WORLD_UNITS_PER_METER;
        let canvas_h_m = canvas_h / WORLD_UNITS_PER_METER;
        let fit = (7.0 / canvas_w_m).min(3.5 / canvas_h_m).min(1.0);
        let bay_width_pct = canvas_w_m * fit / 7.0 * 100.0;
        let bay_height_factor = canvas_w_m * fit / 3.5;
        let aspect_ratio = canvas_w / canvas_h;
        let _ = img.set_attribute(
            "style",
            &format!(
                "--bay-width: {bay_width_pct:.3}%; --bay-height-factor: {bay_height_factor:.5}; --car-aspect: {aspect_ratio:.5};"
            ),
        );
    }
    if let Some(info) = doc.get_element_by_id("garage-info") {
        let running_gear = spec.running_gear();
        let mass_label = if running_gear.is_motorcycle {
            format!(
                "{:.0} kg base · {:.0} kg with rider",
                running_gear.mass_kg,
                running_gear.operating_mass_kg(),
            )
        } else {
            format!("{:.0} kg", running_gear.mass_kg)
        };
        let shown = matches.len().min(250);
        let note = if matches.len() > 250 {
            format!(
                "showing first {shown} of {} matches — refine search",
                matches.len()
            )
        } else if matches.len() == 1 {
            "1 match".to_owned()
        } else {
            format!("{} matches", matches.len())
        };
        info.set_text_content(Some(&format!(
            "{} · {} · {} · {mass_label} · {:.0} kW · {} gears · {} · {note}",
            ROSTER[slot],
            spec.name,
            running_gear.exterior_dimensions_label(),
            running_gear.power_kw,
            running_gear.gear_count,
            running_gear.source,
        )));
    }
    sync_tuning_dom(doc, st);
}

fn sync_tuning_dom(doc: &web_sys::Document, st: &WasmState) {
    let slot = st.garage_slot.min(ROSTER.len() - 1);
    let setup = st.sim.slot_setup(slot);
    let gear = st.sim.effective_running_gear_for_slot(slot);
    let susp = gear.effective_suspension();
    let is_fwd = gear.front_drive_fraction > 0.5;

    let set_text = |id: &str, text: &str| {
        if let Some(el) = doc.get_element_by_id(id) {
            el.set_text_content(Some(text));
        }
    };
    let set_val = |id: &str, val: f64| {
        if let Some(inp) = doc
            .get_element_by_id(id)
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            inp.set_value(&format!("{val:.2}"));
        }
    };

    set_text("btn-abs", &format!("ABS: {}", setup.assists.abs_mode.label()));
    let tcs_txt = if setup.assists.tcs_clamped() == 0 {
        "TCS: OFF".to_string()
    } else {
        format!("TCS: {}", setup.assists.tcs_clamped())
    };
    set_text("btn-tcs", &tcs_txt);
    set_text(
        "btn-asm",
        if setup.assists.asm_enabled { "ASM: ON" } else { "ASM: OFF" },
    );

    if let Some(wrap) = doc.get_element_by_id("tune-sliders") {
        let _ = wrap.set_attribute(
            "class",
            if gear.is_motorcycle { "garage-stack hidden" } else { "garage-stack" },
        );
    }

    set_val("tune-spring-f", setup.front_spring_scale);
    set_val("tune-spring-r", setup.rear_spring_scale);
    set_val("tune-arb-f", setup.front_stabilizer);
    set_val("tune-arb-r", setup.rear_stabilizer);
    set_val("tune-camber-f", setup.camber_front_deg);
    set_val("tune-camber-r", setup.camber_rear_deg);
    set_val("tune-toe-f", setup.toe_front_deg);
    set_val("tune-toe-r", setup.toe_rear_deg);

    set_text(
        "val-spring-f",
        &format!(
            "{:.1} kN/m ({:.0}%)",
            susp.front_spring_rate_n_m / 1000.0,
            setup.front_spring_scale * 100.0
        ),
    );
    set_text(
        "val-spring-r",
        &format!(
            "{:.1} kN/m ({:.0}%)",
            susp.rear_spring_rate_n_m / 1000.0,
            setup.rear_spring_scale * 100.0
        ),
    );
    set_text(
        "val-arb",
        &format!("{:.1} / {:.1}", setup.front_stabilizer, setup.rear_stabilizer),
    );
    set_text(
        "val-camber",
        &format!("-{:.1}° / -{:.1}°", setup.camber_front_deg, setup.camber_rear_deg),
    );
    set_text(
        "val-toe",
        &format!("{:+.2}° / {:+.2}°", setup.toe_front_deg, setup.toe_rear_deg),
    );

    let (lsd_i, lsd_a, lsd_d) = if is_fwd {
        set_text("lbl-lsd", "Front LSD (I/A/D)");
        (setup.lsd_front_initial, setup.lsd_front_accel, setup.lsd_front_decel)
    } else {
        set_text("lbl-lsd", "Rear LSD (I/A/D)");
        (setup.lsd_rear_initial, setup.lsd_rear_accel, setup.lsd_rear_decel)
    };
    set_val("tune-lsd-init", lsd_i);
    set_val("tune-lsd-accel", lsd_a);
    set_val("tune-lsd-decel", lsd_d);
    set_text("val-lsd", &format!("{lsd_i:.0} / {lsd_a:.0} / {lsd_d:.0}"));

    if let Some(wrap) = doc.get_element_by_id("tune-awd-wrap") {
        let _ = wrap.set_attribute(
            "class",
            if gear.is_awd() { "tune-field" } else { "tune-field hidden" },
        );
    }
    set_val("tune-awd-split", setup.awd_front_pct);
    let f_pct = setup.awd_front_pct.round() as i32;
    set_text("val-awd", &format!("{f_pct}% F / {}% R", 100 - f_pct));
}

fn bind_range_slider(
    doc: &web_sys::Document,
    id: &'static str,
    state: Rc<RefCell<WasmState>>,
    apply: impl Fn(&mut GarageSetup, bool, f64) + 'static,
) {
    if let Some(el) = doc.get_element_by_id(id) {
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(inp) = d_c
                .get_element_by_id(id)
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                && let Ok(val) = inp.value().parse::<f64>()
                && let Ok(mut st) = state.try_borrow_mut()
            {
                let slot = st.garage_slot.min(ROSTER.len() - 1);
                let is_fwd = st.sim.effective_running_gear_for_slot(slot).front_drive_fraction > 0.5;
                let mut setup = st.sim.slot_setup(slot);
                apply(&mut setup, is_fwd, val);
                setup.customized = true;
                st.sim.set_slot_setup(slot, setup);
                sync_tuning_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn bind_tuning_controls(doc: &web_sys::Document, state: Rc<RefCell<WasmState>>) {
    let d_abs = doc.clone();
    bind_button(doc, "btn-abs", Rc::clone(&state), move |st| {
        let s = st.garage_slot.min(ROSTER.len() - 1);
        let mut a = st.sim.slot_assists[s];
        a.abs_mode = a.abs_mode.next();
        st.sim.set_slot_assists(s, a);
        sync_tuning_dom(&d_abs, st);
    });
    let d_tcs = doc.clone();
    bind_button(doc, "btn-tcs", Rc::clone(&state), move |st| {
        let s = st.garage_slot.min(ROSTER.len() - 1);
        let mut a = st.sim.slot_assists[s];
        a.tcs_level = (a.tcs_clamped() + 1) % 6;
        st.sim.set_slot_assists(s, a);
        sync_tuning_dom(&d_tcs, st);
    });
    let d_asm = doc.clone();
    bind_button(doc, "btn-asm", Rc::clone(&state), move |st| {
        let s = st.garage_slot.min(ROSTER.len() - 1);
        let mut a = st.sim.slot_assists[s];
        a.asm_enabled = !a.asm_enabled;
        st.sim.set_slot_assists(s, a);
        sync_tuning_dom(&d_asm, st);
    });
    let d_rst = doc.clone();
    bind_button(doc, "btn-tune-reset", Rc::clone(&state), move |st| {
        let s = st.garage_slot.min(ROSTER.len() - 1);
        st.sim.reset_slot_setup(s);
        sync_tuning_dom(&d_rst, st);
    });

    bind_range_slider(doc, "tune-spring-f", Rc::clone(&state), |s, _, v| s.front_spring_scale = v);
    bind_range_slider(doc, "tune-spring-r", Rc::clone(&state), |s, _, v| s.rear_spring_scale = v);
    bind_range_slider(doc, "tune-arb-f", Rc::clone(&state), |s, _, v| s.front_stabilizer = v);
    bind_range_slider(doc, "tune-arb-r", Rc::clone(&state), |s, _, v| s.rear_stabilizer = v);
    bind_range_slider(doc, "tune-camber-f", Rc::clone(&state), |s, _, v| s.camber_front_deg = v);
    bind_range_slider(doc, "tune-camber-r", Rc::clone(&state), |s, _, v| s.camber_rear_deg = v);
    bind_range_slider(doc, "tune-toe-f", Rc::clone(&state), |s, _, v| s.toe_front_deg = v);
    bind_range_slider(doc, "tune-toe-r", Rc::clone(&state), |s, _, v| s.toe_rear_deg = v);
    bind_range_slider(doc, "tune-lsd-init", Rc::clone(&state), |s, fwd, v| {
        if fwd { s.lsd_front_initial = v; } else { s.lsd_rear_initial = v; }
    });
    bind_range_slider(doc, "tune-lsd-accel", Rc::clone(&state), |s, fwd, v| {
        if fwd { s.lsd_front_accel = v; } else { s.lsd_rear_accel = v; }
    });
    bind_range_slider(doc, "tune-lsd-decel", Rc::clone(&state), |s, fwd, v| {
        if fwd { s.lsd_front_decel = v; } else { s.lsd_rear_decel = v; }
    });
    bind_range_slider(doc, "tune-awd-split", state, |s, _, v| s.awd_front_pct = v);
}

fn bind_garage_controls(doc: &web_sys::Document, state: Rc<RefCell<WasmState>>) {
    if let Some(el) = doc.get_element_by_id("garage-slot") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(sel) = d_c
                .get_element_by_id("garage-slot")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                && let Ok(slot) = sel.value().parse::<usize>()
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                st.garage_slot = slot.min(ROSTER.len() - 1);
                sync_garage_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(el) = doc.get_element_by_id("garage-game") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(sel) = d_c
                .get_element_by_id("garage-game")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                st.garage_filter = GameFilter::from_slug(&sel.value());
                sync_garage_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(el) = doc.get_element_by_id("garage-search") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(inp) = d_c
                .get_element_by_id("garage-search")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                st.garage_query = inp.value();
                sync_garage_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    if let Some(el) = doc.get_element_by_id("garage-car") {
        let st_c = Rc::clone(&state);
        let d_c = doc.clone();
        let cb = Closure::wrap(Box::new(move || {
            if let Some(sel) = d_c
                .get_element_by_id("garage-car")
                .and_then(|e| e.dyn_into::<HtmlSelectElement>().ok())
                && let Ok(mut st) = st_c.try_borrow_mut()
            {
                let slot = st.garage_slot.min(ROSTER.len() - 1);
                st.sim.set_car_model(slot, &sel.value());
                sync_garage_dom(&d_c, &st);
            }
        }) as Box<dyn FnMut()>);
        let _ = el.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    let d_prev = doc.clone();
    bind_button(doc, "btn-car-prev", Rc::clone(&state), move |st| {
        let slot = st.garage_slot.min(ROSTER.len() - 1);
        let filter = st.garage_filter;
        st.sim.cycle_slot_model(slot, filter, -1);
        sync_garage_dom(&d_prev, st);
    });
    let d_next = doc.clone();
    bind_button(doc, "btn-car-next", Rc::clone(&state), move |st| {
        let slot = st.garage_slot.min(ROSTER.len() - 1);
        let filter = st.garage_filter;
        st.sim.cycle_slot_model(slot, filter, 1);
        sync_garage_dom(&d_next, st);
    });
    let d_shuf = doc.clone();
    bind_button(doc, "btn-car-shuffle", Rc::clone(&state), move |st| {
        let filter = st.garage_filter;
        st.sim.shuffle_grid_models(filter);
        sync_garage_dom(&d_shuf, st);
    });
    bind_tuning_controls(doc, state);
}

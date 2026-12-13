//! Headless composited UI/UX screenshot harness for Frankenrace Desktop (Metal 3D + Masonry + Vello).
//!
//! Renders real composited screenshots offscreen (100% headless & muted, zero OS windows)
//! across Lab, Garage, Race, overlays, and narrow/wide viewports, pumping Masonry's
//! `CanvasSizeChanged` action cycle so the Vello HUD and telemetry plots render faithfully.
//!
//! Usage:
//!   cargo run -p frankenrace-app --example ui_capture -- --out-dir <dir>

use std::cell::RefCell;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use frankenrace_render3d::{FrankenraceRenderer, shared_stage_3d};
use frankenrace_sim::{InputState, LAB_FIXED_DT};
use frankenrace_ui::theme::frankenrace_property_set;
use frankenrace_ui::{
    AppState, GarageSubTab, LAB_DOCK_HEIGHT_PX, PIT_WALL_WIDTH_PX, PitTab, SharedControl, app_view,
};
use masonry::app::{RenderRoot, RenderRootOptions, RenderRootSignal, VisualLayerKind, WindowSizePolicy};
use masonry::core::{ErasedAction, PointerEvent, PointerInfo, PointerState, PointerType, ScrollDelta, WidgetId};
use masonry::dpi::PhysicalSize;
use masonry::imaging::Painter;
use masonry::imaging::record::{Scene, replay_transformed};
use masonry::kurbo::{Affine, Rect};
use masonry::peniko::Color;
use xilem::core::{DynMessage, MessageCtx, MessageResult, ProxyError, RawProxy, SendMessage, View, ViewId, ViewPathTracker};
use xilem::{MasonryRoot, ViewCtx};

#[derive(Debug)]
struct NoopProxy;

impl RawProxy for NoopProxy {
    fn send_message(&self, _path: Arc<[ViewId]>, _message: SendMessage) -> Result<(), ProxyError> {
        Ok(())
    }

    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

fn create_headless_metal() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .expect("Metal GPU adapter");
        let want = wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING;
        let required_features = adapter.features() & want;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("frankenrace-ui-capture-metal"),
                required_features,
                required_limits: adapter.limits(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .expect("Metal GPU device");
        (adapter, device, queue)
    })
}

fn set_viewport_for_state(state: &mut AppState, width: u32, height: u32) {
    state.window_width = f64::from(width);
    let rail_w = if state.pit_wall_open && !state.is_rail_overlay() {
        PIT_WALL_WIDTH_PX
    } else {
        0.0
    };
    let bar_h = if state.sim.is_lab_mode() {
        LAB_DOCK_HEIGHT_PX
    } else {
        0.0
    };
    state.viewport = (
        (f64::from(width) - rail_w).max(320.0),
        (f64::from(height) - bar_h).max(240.0),
    );
}

fn render_state_image(
    renderer: &mut FrankenraceRenderer,
    runtime: &Arc<xilem::tokio::runtime::Runtime>,
    state: &mut AppState,
    width: u32,
    height: u32,
    scroll_rail_y: f64,
) -> image::RgbaImage {
    set_viewport_for_state(state, width, height);
    state.advance_fixed_frame(1.0 / 60.0);

    let snap = shared_stage_3d()
        .lock()
        .expect("stage lock")
        .latest
        .clone();

    let actions: Rc<RefCell<Vec<(ErasedAction, WidgetId)>>> = Rc::new(RefCell::new(Vec::new()));
    let actions_sink = Rc::clone(&actions);

    let mut view_ctx = ViewCtx::new(Arc::new(NoopProxy), Arc::clone(runtime));
    let mut root_view = MasonryRoot::new(app_view(state));
    let (initial_root, mut view_state) = root_view.build(&mut view_ctx, state);

    let mut render_root = RenderRoot::new(
        initial_root.0.new_widget.erased(),
        move |sig| {
            if let RenderRootSignal::Action(action, widget_id) = sig {
                actions_sink.borrow_mut().push((action, widget_id));
            }
        },
        RenderRootOptions {
            default_properties: frankenrace_property_set().into(),
            use_system_fonts: true,
            size_policy: WindowSizePolicy::User,
            size: PhysicalSize::new(width, height),
            scale_factor: 1.0,
            test_font: None,
        },
    );

    // Pump layout -> CanvasSizeChanged -> rebuild -> redraw so Vello HUD & canvases paint!
    let mut visual_layers = render_root.redraw().0;
    for _pass in 0..4 {
        let batch: Vec<(ErasedAction, WidgetId)> = actions.borrow_mut().drain(..).collect();
        if batch.is_empty() {
            break;
        }
        let mut need_logic_rebuild = false;
        let mut need_canvas_rebuild = false;
        for (action, widget_id) in batch {
            let Some(path) = view_ctx.get_id_path(widget_id).cloned() else {
                continue;
            };
            let mut msg_ctx = MessageCtx::new(
                std::mem::take(view_ctx.environment()),
                path,
                DynMessage(action),
            );
            let res = root_view.message(&mut view_state, &mut msg_ctx, &mut render_root, state);
            *view_ctx.environment() = msg_ctx.finish().0;
            match res {
                MessageResult::Action(()) => need_logic_rebuild = true,
                MessageResult::RequestRebuild => need_canvas_rebuild = true,
                MessageResult::Nop | MessageResult::Stale => {}
            }
        }
        if need_logic_rebuild {
            let next_view = MasonryRoot::new(app_view(state));
            next_view.rebuild(&root_view, &mut view_state, &mut view_ctx, &mut render_root, state);
            root_view = next_view;
        } else if need_canvas_rebuild {
            root_view.rebuild(&root_view, &mut view_state, &mut view_ctx, &mut render_root, state);
        }
        visual_layers = render_root.redraw().0;
    }

    if scroll_rail_y.abs() > 0.5 && state.pit_wall_open {
        let ps = PointerState {
            position: masonry::dpi::PhysicalPosition::new(
                f64::from(width) - 160.0,
                f64::from(height) * 0.5,
            ),
            ..Default::default()
        };
        let wheel_ev = PointerEvent::Scroll(masonry::core::PointerScrollEvent {
            pointer: PointerInfo {
                pointer_id: None,
                persistent_device_id: None,
                pointer_type: PointerType::Mouse,
            },
            delta: ScrollDelta::PixelDelta(masonry::dpi::PhysicalPosition::new(0.0, scroll_rail_y)),
            state: ps,
        });
        let _ = render_root.handle_pointer_event(wheel_ev);
        visual_layers = render_root.redraw().0;
    }

    let root_layer = visual_layers.root_layer().expect("root layer");
    let VisualLayerKind::Scene(root_scene) = &root_layer.kind else {
        panic!("expected Scene root layer");
    };

    let mut composed = Scene::new();
    {
        let mut painter = Painter::new(&mut composed);
        painter.fill_rect(
            Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
            Color::TRANSPARENT,
        );
        replay_transformed(root_scene, &mut composed, Affine::IDENTITY);
    }

    let rgba = renderer
        .render_composited_rgba8(&snap, &mut composed, width, height)
        .expect("render composited frame");
    image::RgbaImage::from_raw(width, height, rgba).expect("rgba image")
}

fn render_state_to_png(
    renderer: &mut FrankenraceRenderer,
    runtime: &Arc<xilem::tokio::runtime::Runtime>,
    state: &mut AppState,
    width: u32,
    height: u32,
    scroll_rail_y: f64,
    out_path: &Path,
) {
    let img = render_state_image(renderer, runtime, state, width, height, scroll_rail_y);
    img.save(out_path).expect("save screenshot");
    println!("Captured {}", out_path.display());
}

fn save_cluster_closeup(
    renderer: &mut FrankenraceRenderer,
    runtime: &Arc<xilem::tokio::runtime::Runtime>,
    state: &mut AppState,
    out_path: &Path,
) {
    let full = render_state_image(renderer, runtime, state, 1360, 820, 0.0);
    let (vw, vh) = state.viewport;
    let lab_mode = state.sim.is_lab_mode();
    let sc: f64 = if vw < 760.0 { 286.0 / 308.0 } else { 1.0 };
    let cl_w = (308.0 * sc).round();
    let cl_h = (134.0 * sc).round();
    let cl_x = (vw - cl_w - 16.0).max(8.0);
    let cl_y = if lab_mode {
        vh - cl_h - 14.0
    } else {
        vh - cl_h - 49.0
    };
    let pod_total = (88.0 * sc).round() + (6.0 * sc).round();
    let total_w = if cl_x - pod_total >= 8.0 {
        cl_w + pod_total
    } else {
        cl_w
    };
    let left_x = if cl_x - pod_total >= 8.0 {
        cl_x - pod_total
    } else {
        cl_x
    };
    let pad = 12.0;
    let x0 = (left_x - pad).max(0.0).floor() as u32;
    let y0 = (cl_y - pad).max(0.0).floor() as u32;
    let cw = ((total_w + pad * 2.0).ceil() as u32).min(1360 - x0);
    let ch = ((cl_h + pad * 2.0).ceil() as u32).min(820 - y0);
    let cropped = image::imageops::crop_imm(&full, x0, y0, cw, ch).to_image();
    let zoomed = image::imageops::resize(
        &cropped,
        cw * 3,
        ch * 3,
        image::imageops::FilterType::CatmullRom,
    );
    zoomed.save(out_path).expect("save closeup screenshot");
    println!("Captured closeup {}", out_path.display());
}

fn step_lab_with_input(state: &mut AppState, ticks: usize, input: InputState) {
    for _ in 0..ticks {
        state.visual3d.record_fixed_step(&state.sim);
        let (vw, vh) = state.viewport;
        state.sim.step_fixed(LAB_FIXED_DT, input, vw.max(320.0), vh.max(240.0));
    }
}

fn new_headless_state() -> AppState {
    let control = Arc::new(Mutex::new(SharedControl::default()));
    let mut state = AppState::new(true, control).expect("AppState");
    if !state.sim.audio.is_muted() {
        state.sim.audio.toggle_mute();
    }
    state.visual3d.time_of_day_hours = 11.0;
    state.visual3d.auto_time_cycle = false;
    state
}

fn drive_lab_ticks(state: &mut AppState, ticks: usize, throttle: bool, left: bool) {
    let input = InputState {
        throttle,
        left,
        ..Default::default()
    };
    for _ in 0..ticks {
        state.visual3d.record_fixed_step(&state.sim);
        let (vw, vh) = state.viewport;
        state.sim.step_fixed(LAB_FIXED_DT, input, vw.max(320.0), vh.max(240.0));
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let mut out_dir = PathBuf::from("ui_captures");
    while let Some(arg) = args.next() {
        if arg == "--out-dir"
            && let Some(dir) = args.next()
        {
            out_dir = PathBuf::from(dir);
        }
    }
    fs::create_dir_all(&out_dir).expect("create out dir");

    let runtime = Arc::new(xilem::tokio::runtime::Runtime::new().expect("tokio runtime"));
    let (adapter, device, queue) = create_headless_metal();
    let mut renderer = FrankenraceRenderer::create_shared(adapter, device, queue).expect("renderer");

    // 1. Lab default (1360x820): flattened sections, sanitized scenario title, expanded 10s trace deck, HUD tach auto-hidden
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        set_viewport_for_state(&mut state, 1360, 820);
        state.sim.start_lab_scenario("susp_twist_ditch_10");
        drive_lab_ticks(&mut state, 220, true, false);
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("01_lab_default_1360x820.png"),
        );
    }

    // 2. Lab HUD Tachometer visible (1360x820): sidebar telemetry collapsed -> bottom-right GT4/MC3/Enthusia cluster active
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        state.lab_open_telemetry = false;
        state.lab_open_camera = true;
        set_viewport_for_state(&mut state, 1360, 820);
        state.sim.start_lab_scenario("low_speed_120mm_kerb");
        let rec_dir = state.sim.start_lab_recording().ok();
        drive_lab_ticks(&mut state, 240, true, true);
        let _ = state.sim.drop_lab_marker();
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("02_lab_hud_tach_1360x820.png"),
        );
        let _ = state.sim.stop_lab_recording(false);
        if let Some(dir) = rec_dir {
            let _ = fs::remove_dir_all(dir);
        }
    }

    // 3. Garage Catalog (1360x820): Dealership top banner, unobstructed 3D showroom floor, inline filter + 16-row table
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Garage);
        state.garage_subtab = GarageSubTab::Catalog;
        state.visual3d.showroom_scene_id = Some("ss_shibuya".into());
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("03_garage_catalog_1360x820.png"),
        );
    }

    // 4. Garage Tuning (1360x820): calibrated ruler tracks, bipolar 0.00° Toe sliders, ABS|TCS|ASM toggles
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Garage);
        state.garage_subtab = GarageSubTab::Tuning;
        let mut setup = state.sim.slot_setup(0);
        setup.toe_front_deg = -0.25;
        setup.toe_rear_deg = 0.20;
        setup.customized = true;
        state.sim.set_slot_setup(0, setup);
        state.visual3d.showroom_scene_id = Some("ss_sanmarco".into());
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("04_garage_tuning_1360x820.png"),
        );
    }

    // 5. Garage Showroom (1360x820): 4 camera presets, beveled backdrop tiles, Chassis Homologation Plaque
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Garage);
        state.garage_subtab = GarageSubTab::Showroom;
        state.visual3d.showroom_scene_id = Some("ss_times".into());
        state.visual3d.orbit_yaw_rad = 0.56;
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("05_garage_showroom_1360x820.png"),
        );
    }

    // 6. Race Grid Overlay (1360x820): chamfered P1-P4 leaderboard, amber START GRAND PRIX, Timing Tower hidden
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Race);
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("06_race_grid_overlay_1360x820.png"),
        );
    }

    // 7. Race Countdown 5-Lamp Gantry (1360x820)
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Race);
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.sim.start_from_grid();
        set_viewport_for_state(&mut state, 1360, 820);
        for _ in 0..40 {
            state.tick_frame();
        }
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("07_race_countdown_gantry_1360x820.png"),
        );
    }

    // 8. Race Live HUD & Unified Cluster (1360x820)
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Race);
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.sim.start_from_grid();
        state.sim.auto_drive = true;
        set_viewport_for_state(&mut state, 1360, 820);
        for _ in 0..240 {
            state.advance_fixed_frame(1.0 / 60.0);
        }
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("08_race_live_hud_1360x820.png"),
        );
    }

    // 9. Race Collapsed Pit Wall tab (1360x820)
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Race);
        state.pit_wall_open = false;
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.sim.start_from_grid();
        state.sim.auto_drive = true;
        set_viewport_for_state(&mut state, 1360, 820);
        for _ in 0..240 {
            state.advance_fixed_frame(1.0 / 60.0);
        }
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1360,
            820,
            0.0,
            &out_dir.join("09_race_collapsed_1360x820.png"),
        );
    }

    // 10. Narrow Responsive Slide-Over Overlay (<1280px, 1024x680)
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        set_viewport_for_state(&mut state, 1024, 680);
        drive_lab_ticks(&mut state, 160, true, false);
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            1024,
            680,
            0.0,
            &out_dir.join("10_narrow_overlay_1024x680.png"),
        );
    }

    // 11. Tachometer 3x Closeup — Idle / Low Cruise (~2000-2800 RPM)
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        state.lab_open_telemetry = false;
        set_viewport_for_state(&mut state, 1360, 820);
        step_lab_with_input(&mut state, 90, InputState::default());
        save_cluster_closeup(
            &mut renderer,
            &runtime,
            &mut state,
            &out_dir.join("11_tachometer_idle_closeup.png"),
        );
    }

    // 12. Tachometer 3x Closeup — High RPM / Redline Shift Zone + Throttle Load
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        state.lab_open_telemetry = false;
        set_viewport_for_state(&mut state, 1360, 820);
        let redline = state
            .sim
            .cars
            .iter()
            .position(|c| c.is_player)
            .map(|i| state.sim.effective_running_gear(state.sim.cars[i].name).redline_rpm)
            .unwrap_or(8000.0);
        let throttle_input = InputState {
            throttle: true,
            ..Default::default()
        };
        let mut best_rpm = 0.0_f64;
        for t in 0..900 {
            let cur_rpm = state
                .sim
                .cars
                .iter()
                .find(|c| c.is_player)
                .map(|p| p.dynamics.rpm)
                .unwrap_or(0.0);
            let input = InputState {
                throttle: true,
                right: cur_rpm >= redline * 0.86,
                ..Default::default()
            };
            step_lab_with_input(&mut state, 1, input);
            if let Some(p) = state.sim.cars.iter().find(|c| c.is_player) {
                best_rpm = best_rpm.max(p.dynamics.rpm);
                if t > 60 && p.dynamics.rpm >= redline * 0.90 {
                    state.control.lock().expect("ctrl").input = input;
                    break;
                }
            }
            if t == 899 {
                state.control.lock().expect("ctrl").input = throttle_input;
            }
        }
        save_cluster_closeup(
            &mut renderer,
            &runtime,
            &mut state,
            &out_dir.join("12_tachometer_redline_closeup.png"),
        );
    }

    // 13. Tachometer 3x Closeup — Hard Threshold Braking + ABS Engagement
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Lab);
        state.lab_open_telemetry = false;
        set_viewport_for_state(&mut state, 1360, 820);
        step_lab_with_input(
            &mut state,
            320,
            InputState {
                throttle: true,
                ..Default::default()
            },
        );
        let brake_input = InputState {
            brake: true,
            left: true,
            ..Default::default()
        };
        step_lab_with_input(&mut state, 35, brake_input);
        state.control.lock().expect("ctrl").input = brake_input;
        save_cluster_closeup(
            &mut renderer,
            &runtime,
            &mut state,
            &out_dir.join("13_tachometer_braking_closeup.png"),
        );
    }

    // Unscored layout and lighting holdouts. Run a real GP through classification and replay.
    {
        let mut state = new_headless_state();
        state.switch_tab(PitTab::Race);
        set_viewport_for_state(&mut state, 960, 620);
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            960,
            620,
            0.,
            &out_dir.join("14_grid_minimum.png"),
        );
        state.visual3d.time_of_day_hours = 22.;
        state.sim.auto_drive = true;
        state.sim.start_from_grid();
        for _ in 0..720 {
            state.advance_fixed_frame(1. / 60.);
        }
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            960,
            620,
            0.,
            &out_dir.join("15_night_minimum.png"),
        );
        for _ in 0..18000 {
            if state.sim.ended {
                break;
            }
            state.sim.step(1. / 60., InputState::default(), 960., 620.);
        }
        assert!(state.sim.ended, "Expected a finished race");
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            960,
            620,
            0.,
            &out_dir.join("16_classification.png"),
        );
        state.sim.open_replay();
        assert!(state.sim.replay_open);
        state.sim.seek_replay(12_000.);
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            960,
            620,
            0.,
            &out_dir.join("17_replay.png"),
        );
        state.switch_tab(PitTab::Garage);
        state.garage_slot = 1;
        render_state_to_png(
            &mut renderer,
            &runtime,
            &mut state,
            960,
            620,
            0.,
            &out_dir.join("18_garage_minimum.png"),
        );
    }
}

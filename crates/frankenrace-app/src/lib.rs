//! Frankenrace native desktop application runner (Xilem/Masonry/Vello).

#[cfg(target_os = "macos")]
mod macos_wheel;

mod desktop {
    use std::sync::{Arc, Mutex};

    use frankenrace_render3d::FrankenraceRenderer;
    use frankenrace_ui::theme::frankenrace_property_set;
    use frankenrace_ui::{AppState, KeyCommand, SharedControl, app_view, scale_camera_stick};
    use masonry::dpi::LogicalSize;
    use masonry::peniko::Color;
    use masonry_winit::app::{AppDriver, MasonryState, MasonryUserEvent, WgpuLimits};
    use winit::application::ApplicationHandler;
    use winit::error::EventLoopError;
    use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow};
    use winit::keyboard::{KeyCode, PhysicalKey};
    use xilem::{EventLoop, WindowOptions, Xilem};

    struct FrankenraceApp {
        masonry_state: MasonryState,
        app_driver: Box<dyn AppDriver>,
        control: Arc<Mutex<SharedControl>>,
        #[cfg(target_os = "macos")]
        focused: bool,
        #[cfg(target_os = "macos")]
        wheel: Option<super::macos_wheel::RacingWheel>,
        #[cfg(target_os = "macos")]
        prev_right_stick_pressed: bool,
        shift_held: bool,
        cursor_pos_logical: Option<(f64, f64)>,
        dragging_camera: bool,
        scale_factor: f64,
    }

    impl FrankenraceApp {
        fn handle_key(&mut self, code: KeyCode, state: ElementState, repeat: bool) -> bool {
            let pressed = state == ElementState::Pressed;
            if matches!(code, KeyCode::ShiftLeft | KeyCode::ShiftRight) {
                self.shift_held = pressed;
                return false;
            }
            let Ok(mut ctrl) = self.control.lock() else {
                return false;
            };
            if code == KeyCode::Escape && pressed && !repeat {
                ctrl.commands.push(KeyCommand::Back);
                return true;
            }
            if ctrl.ui_capturing_keys {
                ctrl.input = Default::default();
                if pressed && !repeat && code == KeyCode::Enter {
                    ctrl.commands.push(KeyCommand::StartGrid);
                }
                return false;
            }
            match code {
                KeyCode::KeyW | KeyCode::ArrowUp => {
                    ctrl.input.throttle = pressed;
                    true
                }
                KeyCode::KeyB => {
                    ctrl.input.reverse = pressed;
                    true
                }
                KeyCode::KeyS | KeyCode::ArrowDown => {
                    ctrl.input.brake = pressed;
                    true
                }
                KeyCode::KeyA | KeyCode::ArrowLeft => {
                    ctrl.input.left = pressed;
                    true
                }
                KeyCode::KeyD | KeyCode::ArrowRight => {
                    ctrl.input.right = pressed;
                    true
                }
                KeyCode::Space => {
                    ctrl.input.handbrake = pressed;
                    true
                }
                KeyCode::KeyH if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::ToggleHud);
                    true
                }
                KeyCode::KeyM if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::ToggleMute);
                    true
                }
                KeyCode::KeyP if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::CallPit);
                    true
                }
                KeyCode::KeyR if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::Restart);
                    true
                }
                KeyCode::Tab if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::TogglePitWall);
                    true
                }
                KeyCode::KeyC if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::CycleCamera);
                    true
                }
                KeyCode::Digit1 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabRecToggle);
                    true
                }
                KeyCode::Digit2 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabMarker);
                    true
                }
                KeyCode::Digit3 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabReset);
                    true
                }
                KeyCode::Digit4 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabPauseToggle);
                    true
                }
                KeyCode::Digit5 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabStepTick);
                    true
                }
                KeyCode::Digit6 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabSlowMoCycle);
                    true
                }
                KeyCode::Digit7 if pressed && !repeat => {
                    ctrl.commands.push(KeyCommand::LabBookmarkSpot);
                    true
                }
                KeyCode::Digit8 if pressed && !repeat => {
                    ctrl.commands.push(if self.shift_held {
                        KeyCommand::LabPrevItem
                    } else {
                        KeyCommand::LabNextItem
                    });
                    true
                }
                _ => false,
            }
        }
    }

    #[cfg(target_os = "macos")]
    struct GamepadPoll {
        driving: frankenrace_sim::GamepadInput,
        cam_stick_x: f32,
        cam_stick_y: f32,
        right_stick_pressed: bool,
    }

    #[cfg(target_os = "macos")]
    fn poll_gamepad() -> Option<GamepadPoll> {
        use objc2_game_controller::GCController;

        // These read-only GameController methods run on winit's main thread.
        unsafe {
            let controllers = GCController::controllers();
            let pad = controllers
                .iter()
                .find_map(|controller| controller.extendedGamepad())?;
            let right_stick = pad.rightThumbstick();
            let (cam_stick_x, cam_stick_y) = scale_camera_stick(
                right_stick.xAxis().value(),
                right_stick.yAxis().value(),
            );
            let right_stick_pressed = pad
                .rightThumbstickButton()
                .is_some_and(|button| button.isPressed());
            Some(GamepadPoll {
                driving: frankenrace_sim::GamepadInput::from_standard_axes(
                    f64::from(pad.leftThumbstick().xAxis().value()),
                    f64::from(pad.leftTrigger().value()),
                    f64::from(pad.rightTrigger().value()),
                ),
                cam_stick_x,
                cam_stick_y,
                right_stick_pressed,
            })
        }
    }

    impl ApplicationHandler<MasonryUserEvent> for FrankenraceApp {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if let Some(monitor) = event_loop.primary_monitor() {
                self.scale_factor = monitor.scale_factor();
            }
            self.masonry_state
                .handle_resumed(event_loop, self.app_driver.as_mut());
        }

        fn suspended(&mut self, event_loop: &ActiveEventLoop) {
            #[cfg(target_os = "macos")]
            {
                self.focused = false;
                self.prev_right_stick_pressed = false;
                if let Some(wheel) = &mut self.wheel {
                    wheel.set_active(false);
                }
            }
            if let Ok(mut ctrl) = self.control.lock() {
                ctrl.input = Default::default();
                ctrl.cam_stick_x = 0.0;
                ctrl.cam_stick_y = 0.0;
            }
            self.masonry_state.handle_suspended(event_loop);
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.masonry_state.handle_about_to_wait(event_loop);
            let wakeup = self.masonry_state.next_timer_wakeup();
            event_loop.set_control_flow(wakeup.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            window_id: winit::window::WindowId,
            event: WindowEvent,
        ) {
            match &event {
                WindowEvent::Focused(focused) => {
                    #[cfg(target_os = "macos")]
                    {
                        self.focused = *focused;
                        if !focused && let Some(wheel) = &mut self.wheel {
                            wheel.set_active(false);
                        }
                    }
                    if !focused {
                        self.dragging_camera = false;
                        #[cfg(target_os = "macos")]
                        {
                            self.prev_right_stick_pressed = false;
                        }
                        if let Ok(mut ctrl) = self.control.lock() {
                            ctrl.input = Default::default();
                            ctrl.cam_stick_x = 0.0;
                            ctrl.cam_stick_y = 0.0;
                        }
                    }
                }
                WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                    self.scale_factor = (*scale_factor).max(0.5);
                }
                WindowEvent::Resized(phys_size) => {
                    if let Ok(mut ctrl) = self.control.lock() {
                        ctrl.window_width = f64::from(phys_size.width) / self.scale_factor.max(0.5);
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let lx = position.x / self.scale_factor.max(0.5);
                    let ly = position.y / self.scale_factor.max(0.5);
                    if let Some((px, py)) = self.cursor_pos_logical
                        && self.dragging_camera
                        && let Ok(mut ctrl) = self.control.lock()
                    {
                        if ctrl.lab_drag_enabled {
                            ctrl.cam_drag_dx += (lx - px) as f32;
                            ctrl.cam_drag_dy += (ly - py) as f32;
                        } else {
                            self.dragging_camera = false;
                        }
                    }
                    self.cursor_pos_logical = Some((lx, ly));
                }
                WindowEvent::CursorLeft { .. } => {
                    self.dragging_camera = false;
                    self.cursor_pos_logical = None;
                }
                WindowEvent::MouseInput {
                    state,
                    button: MouseButton::Left,
                    ..
                } => {
                    if *state == ElementState::Pressed {
                        if let Some((lx, ly)) = self.cursor_pos_logical
                            && let Ok(ctrl) = self.control.lock()
                        {
                            let (sw, sh) = ctrl.stage_bounds_px;
                            self.dragging_camera =
                                ctrl.lab_drag_enabled && lx >= 0.0 && ly >= 0.0 && lx <= sw && ly <= sh;
                        }
                    } else {
                        self.dragging_camera = false;
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_dx, dy) => *dy,
                        MouseScrollDelta::PixelDelta(pos) => {
                            (pos.y / (32.0 * self.scale_factor.max(0.5))) as f32
                        }
                    };
                    if scroll.abs() > 1e-4
                        && let Some((lx, ly)) = self.cursor_pos_logical
                        && let Ok(mut ctrl) = self.control.lock()
                    {
                        let (sw, sh) = ctrl.stage_bounds_px;
                        if ctrl.lab_drag_enabled && lx >= 0.0 && ly >= 0.0 && lx <= sw && ly <= sh
                        {
                            ctrl.cam_scroll_delta += scroll;
                        }
                    }
                }
                WindowEvent::KeyboardInput {
                    event: key_ev,
                    is_synthetic: false,
                    ..
                } => {
                    let text_input_focused = self.masonry_state.roots().any(|root| {
                        root.focused_widget()
                            .and_then(|id| root.get_widget(id))
                            .is_some_and(|w| w.downcast::<masonry::widgets::TextInput>().is_some())
                    });
                    if !text_input_focused
                        && let PhysicalKey::Code(code) = key_ev.physical_key
                        && self.handle_key(code, key_ev.state, key_ev.repeat)
                    {
                        return;
                    }
                }
                _ => {}
            }

            self.masonry_state.handle_window_event(
                event_loop,
                window_id,
                event,
                self.app_driver.as_mut(),
            );
        }

        fn user_event(&mut self, event_loop: &ActiveEventLoop, event: MasonryUserEvent) {
            // Xilem delivers the simulation's timer ticks as async actions.
            #[cfg(target_os = "macos")]
            if matches!(&event, MasonryUserEvent::AsyncAction(..))
                && let Ok(mut ctrl) = self.control.lock()
            {
                let active = self.focused && !ctrl.ui_capturing_keys;
                let wheel_input = self.wheel.as_mut().and_then(|wheel| {
                    wheel.set_active(active);
                    wheel.input()
                });
                let pad = self.focused.then(poll_gamepad).flatten();
                ctrl.input.gamepad = if active {
                    wheel_input.or_else(|| pad.as_ref().map(|p| p.driving))
                } else {
                    None
                };
                if let Some(p) = pad {
                    ctrl.cam_stick_x = p.cam_stick_x;
                    ctrl.cam_stick_y = p.cam_stick_y;
                    if p.right_stick_pressed && !self.prev_right_stick_pressed {
                        ctrl.commands.push(KeyCommand::ResetCamera);
                    }
                    self.prev_right_stick_pressed = p.right_stick_pressed;
                } else {
                    ctrl.cam_stick_x = 0.0;
                    ctrl.cam_stick_y = 0.0;
                    self.prev_right_stick_pressed = false;
                }
            }
            self.masonry_state
                .handle_user_event(event_loop, event, self.app_driver.as_mut());
        }

        fn device_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            device_id: winit::event::DeviceId,
            event: winit::event::DeviceEvent,
        ) {
            self.masonry_state.handle_device_event(
                event_loop,
                device_id,
                event,
                self.app_driver.as_mut(),
            );
        }

        fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
            self.masonry_state
                .handle_new_events(event_loop, cause, self.app_driver.as_mut());
        }

        fn exiting(&mut self, event_loop: &ActiveEventLoop) {
            self.masonry_state.handle_exiting(event_loop);
        }

        fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
            self.masonry_state.handle_memory_warning(event_loop);
        }
    }

    pub(super) fn build_desktop_driver_and_windows(
        state: AppState,
        send_event: impl Fn(MasonryUserEvent) -> Result<(), MasonryUserEvent> + Send + Sync + 'static,
    ) -> (Box<dyn AppDriver>, Vec<masonry_winit::app::NewWindow>) {
        let window_options = WindowOptions::new("Frankenrace — 30-Language Native Motorsport")
            .with_initial_inner_size(LogicalSize::new(1360.0, 820.0))
            .with_min_inner_size(LogicalSize::new(960.0, 620.0));

        let xilem = Xilem::new_simple(state, app_view, window_options)
            .with_default_base_color(Color::TRANSPARENT);
        let (driver, windows) = xilem.into_driver_and_windows(send_event);
        (Box::new(driver), windows)
    }

    pub fn run_desktop() -> Result<(), EventLoopError> {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let state = AppState::new(false, Arc::clone(&control))
            .expect("Failed to initialize Frankenrace 30-language runtime hub");

        let event_loop = EventLoop::with_user_event().build()?;
        let proxy = event_loop.create_proxy();
        let (driver, windows) = build_desktop_driver_and_windows(state, move |ev| {
            proxy.send_event(ev).map_err(|err| err.0)
        });
        let mut masonry_state = MasonryState::new::<FrankenraceRenderer>(
            event_loop.create_proxy(),
            event_loop.owned_display_handle(),
            windows,
            frankenrace_property_set(),
        );
        masonry_state.set_wgpu_device_options(
            wgpu::Features::TEXTURE_BINDING_ARRAY
                | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING,
            WgpuLimits::Adapter,
        );

        let mut app = FrankenraceApp {
            masonry_state,
            app_driver: driver,
            control,
            #[cfg(target_os = "macos")]
            focused: false,
            #[cfg(target_os = "macos")]
            wheel: super::macos_wheel::RacingWheel::new(),
            #[cfg(target_os = "macos")]
            prev_right_stick_pressed: false,
            shift_held: false,
            cursor_pos_logical: None,
            dragging_camera: false,
            scale_factor: 1.0,
        };
        event_loop.run_app(&mut app)
    }
}

pub use desktop::run_desktop;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use frankenrace_render3d::{FrankenraceRenderer, shared_stage_3d};
    use frankenrace_ui::theme::frankenrace_property_set;
    use frankenrace_ui::{AppState, SharedControl};
    use masonry::app::{RenderRoot, RenderRootOptions, VisualLayerKind, WindowSizePolicy};
    use masonry::dpi::PhysicalSize;
    use masonry::imaging::record::{Scene, replay_transformed};
    use masonry::kurbo::{Affine, Rect};

    // These tests publish snapshots and capture markers to the same stage bridge.
    static STAGE_TEST_LOCK: Mutex<()> = Mutex::new(());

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
                    label: Some("frankenrace-app-test-metal"),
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

    fn has_baked_3d_cars() -> bool {
        frankenrace_render3d::asset_format::find_assets3d_dir()
            .is_some_and(|dir| dir.join("cars").is_dir())
    }

    #[test]
    fn desktop_compositor_shows_3d_scene_through_masonry_ui() {
        if !has_baked_3d_cars() {
            eprintln!("skipping: assets3d/cars not present");
            return;
        }
        let _stage_guard = STAGE_TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.sim.start_from_grid();
        state.visual3d.time_of_day_hours = 10.5;
        state.visual3d.auto_time_cycle = false;
        state.viewport = (1012.0, 820.0);
        for _ in 0..30 {
            state.tick_frame();
        }
        let snap = shared_stage_3d()
            .lock()
            .expect("stage lock")
            .latest
            .clone();

        let (_driver, mut windows) =
            super::desktop::build_desktop_driver_and_windows(state, |_| Ok(()));
        let win = windows.remove(0);

        let width = 1360u32;
        let height = 820u32;
        let mut render_root = RenderRoot::new(
            win.root_widget,
            |_| {},
            RenderRootOptions {
                default_properties: frankenrace_property_set().into(),
                use_system_fonts: true,
                size_policy: WindowSizePolicy::User,
                size: PhysicalSize::new(width, height),
                scale_factor: 1.0,
                test_font: None,
            },
        );
        let (visual_layers, _) = render_root.redraw();
        let root_layer = visual_layers.root_layer().expect("root layer");
        let VisualLayerKind::Scene(root_scene) = &root_layer.kind else {
            panic!("expected Scene root layer");
        };

        // Replicate masonry_winit's exact composition in event_loop_runner.rs:
        // fill full window with `window.base_color`, then replay root_scene.
        let mut composed = Scene::new();
        {
            let mut painter = imaging::Painter::new(&mut composed);
            painter.fill_rect(
                Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
                win.base_color,
            );
            replay_transformed(root_scene, &mut composed, Affine::IDENTITY);
        }

        let (adapter, device, queue) = create_headless_metal();
        let mut renderer =
            FrankenraceRenderer::create_shared(adapter, device, queue).expect("renderer");
        let rgba = renderer
            .render_composited_rgba8(&snap, &mut composed, width, height)
            .expect("render composited frame");

        if let Ok(out_path) = std::env::var("FRANKENRACE_TEST_OUT") {
            let img = image::RgbaImage::from_raw(width, height, rgba.clone()).expect("image");
            img.save(&out_path).expect("save test screenshot");
        }

        // Sample the central 3D stage region (away from HUD cards and right Pit Wall rail)
        let mut non_bg_pixels = 0usize;
        let mut total_pixels = 0usize;
        let mut luma_sum = 0.0f64;
        let mut luma_sq_sum = 0.0f64;
        for y in 200..540 {
            for x in 260..760 {
                let idx = ((y * width + x) * 4) as usize;
                let (r, g, b) = (rgba[idx], rgba[idx + 1], rgba[idx + 2]);
                if r.abs_diff(0x1d) > 3 || g.abs_diff(0x1d) > 3 || b.abs_diff(0x1d) > 3 {
                    non_bg_pixels += 1;
                }
                let luma = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
                luma_sum += luma;
                luma_sq_sum += luma * luma;
                total_pixels += 1;
            }
        }
        let non_bg_ratio = non_bg_pixels as f64 / total_pixels as f64;
        let mean_luma = luma_sum / total_pixels as f64;
        let variance = (luma_sq_sum / total_pixels as f64) - mean_luma * mean_luma;

        assert!(
            non_bg_ratio > 0.5,
            "3D viewport occluded by Masonry base_color ({:?}): only {:.1}% non-#1d1d1d pixels (mean_luma={:.1}, var={:.1})",
            win.base_color,
            non_bg_ratio * 100.0,
            mean_luma,
            variance
        );
        assert!(
            variance > 50.0,
            "3D viewport looks flat/blank (mean_luma={:.1}, var={:.1})",
            mean_luma,
            variance
        );
    }

    #[test]
    fn lab_mode_renders_freeroam_and_bottom_bar() {
        if !has_baked_3d_cars() {
            eprintln!("skipping: assets3d/cars not present");
            return;
        }
        let _stage_guard = STAGE_TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        state.switch_tab(frankenrace_ui::PitTab::Lab);
        assert!(state.sim.is_lab_mode());
        assert_eq!(state.sim.cars.len(), 1, "Lab default is solo free roam");
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.visual3d.time_of_day_hours = 10.5;
        state.visual3d.auto_time_cycle = false;
        state.viewport = (1012.0, 786.0);
        for _ in 0..20 {
            state.sim.step_fixed(
                frankenrace_sim::LAB_FIXED_DT,
                frankenrace_sim::InputState {
                    throttle: true,
                    ..Default::default()
                },
                1012.0,
                786.0,
            );
        }
        state.tick_frame();

        let snap = shared_stage_3d().lock().unwrap().latest.clone();
        let (_driver, mut windows) =
            super::desktop::build_desktop_driver_and_windows(state, |_| Ok(()));
        let win = windows.remove(0);

        let width = 1360u32;
        let height = 820u32;
        let mut render_root = RenderRoot::new(
            win.root_widget,
            |_| {},
            RenderRootOptions {
                default_properties: frankenrace_property_set().into(),
                use_system_fonts: true,
                size_policy: WindowSizePolicy::User,
                size: PhysicalSize::new(width, height),
                scale_factor: 1.0,
                test_font: None,
            },
        );
        let (visual_layers, _) = render_root.redraw();
        let root_layer = visual_layers.root_layer().expect("root layer");
        let VisualLayerKind::Scene(root_scene) = &root_layer.kind else {
            panic!("expected Scene root layer");
        };
        let mut composed = Scene::new();
        {
            let mut painter = imaging::Painter::new(&mut composed);
            painter.fill_rect(
                Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
                win.base_color,
            );
            replay_transformed(root_scene, &mut composed, Affine::IDENTITY);
        }

        let (adapter, device, queue) = create_headless_metal();
        let mut renderer =
            FrankenraceRenderer::create_shared(adapter, device, queue).expect("renderer");
        let rgba = renderer
            .render_composited_rgba8(&snap, &mut composed, width, height)
            .expect("render composited lab frame");
        assert_eq!(rgba.len(), (width * height * 4) as usize);

        if let Ok(out_path) = std::env::var("FRANKENRACE_LAB_TEST_OUT") {
            let img = image::RgbaImage::from_raw(width, height, rgba.clone()).expect("image");
            img.save(&out_path).expect("save lab screenshot");
        }

        // Verify central 3D stage renders pixels cleanly in Lab mode
        let mut non_bg = 0usize;
        let mut total = 0usize;
        for y in 200..540 {
            for x in 260..760 {
                let idx = ((y * width + x) * 4) as usize;
                let (r, g, b) = (rgba[idx], rgba[idx + 1], rgba[idx + 2]);
                if r.abs_diff(0x1d) > 3 || g.abs_diff(0x1d) > 3 || b.abs_diff(0x1d) > 3 {
                    non_bg += 1;
                }
                total += 1;
            }
        }
        assert!(
            non_bg * 2 > total,
            "Lab 3D viewport unexpectedly occluded ({non_bg}/{total})"
        );
    }

    #[test]
    fn lab_recording_e2e_captures_mp4_jpgs_telemetry_and_report() {
        if !has_baked_3d_cars() {
            eprintln!("skipping: assets3d/cars not present");
            return;
        }
        let _stage_guard = STAGE_TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        state.switch_tab(frankenrace_ui::PitTab::Lab);
        state.sim.set_track("san-diego/sd_circuit_med_bay_race01");
        state.viewport = (1012.0, 786.0);

        let (adapter, device, queue) = create_headless_metal();
        let mut renderer =
            FrankenraceRenderer::create_shared(adapter, device, queue).expect("renderer");

        state.start_lab_recording();
        let session_dir = state
            .sim
            .lab_recorder
            .as_ref()
            .expect("lab recorder active")
            .session_dir
            .clone();

        let stage = shared_stage_3d();
        for i in 0..45u32 {
            if let Ok(mut ctrl) = state.control.lock() {
                ctrl.input = frankenrace_sim::InputState {
                    throttle: true,
                    left: (15..28).contains(&i),
                    right: (29..41).contains(&i),
                    ..Default::default()
                };
                if i == 22 {
                    ctrl.commands.push(frankenrace_ui::KeyCommand::LabMarker);
                }
            }
            // Advance 1/30 s per frame -> 4 ticks at 120 Hz -> 180 total ticks (1.5 s)
            state.advance_fixed_frame(1.0 / 30.0);

            let snap = stage.lock().expect("capture stage").latest.clone();
            let mut empty_hud = Scene::new();
            let rgba = renderer
                .render_composited_rgba8(&snap, &mut empty_hud, 1280, 720)
                .expect("headless render");
            let (sim_tick, render_frame, is_marker) = {
                let mut bridge = stage.lock().expect("capture stage");
                (
                    bridge.capture_sim_tick,
                    bridge.capture_render_frame,
                    std::mem::take(&mut bridge.capture_marker_pending),
                )
            };
            let encoder = state.capture_encoder.as_ref().expect("capture encoder");
            // The live renderer drops frames when the queue fills. This test verifies the
            // recorder's output with a complete input sequence on any encoder speed.
            assert!(
                encoder.lock().expect("encoder lock").send_blocking(
                    frankenrace_render3d::CaptureFrameMsg {
                        sim_tick,
                        render_frame,
                        is_marker,
                        width: 1280,
                        height: 720,
                        rgba,
                    },
                ),
                "encoder disconnected at tick {sim_tick}"
            );
        }

        // Stop encoder + finalize recorder synchronously, then generate report synchronously
        state.stop_lab_recording(false);

        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/lab_report.py");
        let out = std::process::Command::new("uv")
            .arg("run")
            .arg(&script)
            .arg(&session_dir)
            .output()
            .expect("invoke uv run lab_report.py");
        assert!(
            out.status.success(),
            "lab_report.py failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        for req in [
            "session.json",
            "channels.json",
            "telemetry.jsonl",
            "telemetry.csv",
            "inputs.jsonl",
            "timing.jsonl",
            "events.jsonl",
            "session.mp4",
            "summary.md",
            "overview.png",
            "storyboard.png",
        ] {
            let p = session_dir.join(req);
            assert!(p.is_file(), "Missing expected session artifact: {}", p.display());
            assert!(
                std::fs::metadata(&p).unwrap().len() > 0,
                "Empty session artifact: {}",
                p.display()
            );
        }

        let jpg_count = std::fs::read_dir(session_dir.join("frames"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jpg"))
            .count();
        assert!(jpg_count >= 5, "Expected >= 5 JPG keyframes, got {jpg_count}");
        assert!(
            state.quick_inspector.events.iter().any(|e| e.kind == "user_marker"),
            "Expected Quick Inspector to load user_marker event"
        );
        assert!(
            state.quick_inspector.decoded_frame.is_some(),
            "Expected Quick Inspector to decode keyframe JPG into ImageBrush"
        );

        if let Ok(copy_dir) = std::env::var("FRANKENRACE_KEEP_LAB_REPORT_DIR") {
            let dst = std::path::PathBuf::from(copy_dir);
            let _ = std::fs::create_dir_all(&dst);
            for f in ["summary.md", "overview.png", "storyboard.png"] {
                let _ = std::fs::copy(session_dir.join(f), dst.join(f));
            }
        }
        let _ = std::fs::remove_dir_all(&session_dir);
    }

    #[test]
    fn proving_ground_renders_cleanly_on_headless_metal() {
        if !has_baked_3d_cars() {
            eprintln!("skipping: assets3d/cars not present");
            return;
        }
        let _stage_guard = STAGE_TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        state.switch_tab(frankenrace_ui::PitTab::Lab);
        assert!(state.sim.start_lab_spot("pg_5surface_matrix"));
        state.visual3d.time_of_day_hours = 11.0;
        state.visual3d.auto_time_cycle = false;
        state.viewport = (1012.0, 786.0);
        for _ in 0..10 {
            state.advance_fixed_frame(1.0 / 30.0);
        }
        let snap = shared_stage_3d().lock().unwrap().latest.clone();
        let (adapter, device, queue) = create_headless_metal();
        let mut renderer =
            FrankenraceRenderer::create_shared(adapter, device, queue).expect("renderer");
        let mut empty_hud = Scene::new();
        let rgba = renderer
            .render_composited_rgba8(&snap, &mut empty_hud, 1280, 720)
            .expect("render proving ground");
        assert_eq!(rgba.len(), 1280 * 720 * 4);
        if let Ok(out_path) = std::env::var("FRANKENRACE_PG_TEST_OUT") {
            let img = image::RgbaImage::from_raw(1280, 720, rgba).expect("image");
            img.save(&out_path).expect("save proving ground screenshot");
        }
    }
}

//! Frankenrace native desktop application runner (Xilem/Masonry/Vello).

#[cfg(target_os = "macos")]
mod macos_wheel;

mod desktop {
    use std::sync::{Arc, Mutex};

    use frankenrace_render3d::FrankenraceRenderer;
    use frankenrace_ui::{AppState, KeyCommand, SharedControl, app_view};
    use masonry::dpi::LogicalSize;
    use masonry::theme::default_property_set;
    use masonry_winit::app::{AppDriver, MasonryState, MasonryUserEvent, WgpuLimits};
    use winit::application::ApplicationHandler;
    use winit::error::EventLoopError;
    use winit::event::{ElementState, WindowEvent};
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
    }

    impl FrankenraceApp {
        fn handle_key(&self, code: KeyCode, state: ElementState, repeat: bool) -> bool {
            let pressed = state == ElementState::Pressed;
            let Ok(mut ctrl) = self.control.lock() else {
                return false;
            };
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
                _ => false,
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn poll_gamepad() -> Option<frankenrace_sim::GamepadInput> {
        use objc2_game_controller::GCController;

        // These read-only GameController methods run on winit's main thread.
        unsafe {
            let controllers = GCController::controllers();
            let pad = controllers
                .iter()
                .find_map(|controller| controller.extendedGamepad())?;
            Some(frankenrace_sim::GamepadInput::from_standard_axes(
                f64::from(pad.leftThumbstick().xAxis().value()),
                f64::from(pad.leftTrigger().value()),
                f64::from(pad.rightTrigger().value()),
            ))
        }
    }

    impl ApplicationHandler<MasonryUserEvent> for FrankenraceApp {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            self.masonry_state
                .handle_resumed(event_loop, self.app_driver.as_mut());
        }

        fn suspended(&mut self, event_loop: &ActiveEventLoop) {
            #[cfg(target_os = "macos")]
            {
                self.focused = false;
                if let Some(wheel) = &mut self.wheel {
                    wheel.set_active(false);
                }
            }
            if let Ok(mut ctrl) = self.control.lock() {
                ctrl.input = Default::default();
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
                    if !focused && let Ok(mut ctrl) = self.control.lock() {
                        ctrl.input = Default::default();
                    }
                }
                WindowEvent::KeyboardInput {
                    event: key_ev,
                    is_synthetic: false,
                    ..
                } => {
                    if let PhysicalKey::Code(code) = key_ev.physical_key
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
                ctrl.input.gamepad = if active {
                    wheel_input.or_else(poll_gamepad)
                } else {
                    None
                };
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

    pub fn run_desktop() -> Result<(), EventLoopError> {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let state = AppState::new(false, Arc::clone(&control))
            .expect("Failed to initialize Frankenrace 30-language runtime hub");

        let window_options = WindowOptions::new("Frankenrace — 30-Language Native Motorsport")
            .with_initial_inner_size(LogicalSize::new(1360.0, 820.0))
            .with_min_inner_size(LogicalSize::new(960.0, 620.0));

        let xilem = Xilem::new_simple(state, app_view, window_options);
        let event_loop = EventLoop::with_user_event().build()?;
        let proxy = event_loop.create_proxy();
        let (driver, windows) =
            xilem.into_driver_and_windows(move |ev| proxy.send_event(ev).map_err(|err| err.0));
        let mut masonry_state = MasonryState::new::<FrankenraceRenderer>(
            event_loop.create_proxy(),
            event_loop.owned_display_handle(),
            windows,
            default_property_set(),
        );
        masonry_state.set_wgpu_device_options(
            wgpu::Features::TEXTURE_BINDING_ARRAY
                | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING,
            WgpuLimits::Adapter,
        );

        let mut app = FrankenraceApp {
            masonry_state,
            app_driver: Box::new(driver),
            control,
            #[cfg(target_os = "macos")]
            focused: false,
            #[cfg(target_os = "macos")]
            wheel: super::macos_wheel::RacingWheel::new(),
        };
        event_loop.run_app(&mut app)
    }
}

pub use desktop::run_desktop;

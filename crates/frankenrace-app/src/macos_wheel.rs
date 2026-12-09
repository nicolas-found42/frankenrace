//! Apple racing wheel input. The worker owns the wheel and its exclusive acquisition.

use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use frankenrace_sim::GamepadInput;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, ProtocolObject};
use objc2_game_controller::{
    GCAxisElement, GCAxisInput, GCButtonElement, GCLinearInput, GCRacingWheel,
};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(8);
const DISCOVERY_INTERVAL: Duration = Duration::from_millis(100);
const MAX_SAMPLE_AGE: Duration = Duration::from_millis(100);

enum Command {
    Enable(u64),
    Disable,
    Stop,
}

#[derive(Clone, Copy)]
struct Sample {
    session: u64,
    timestamp: Instant,
    input: GamepadInput,
}

pub(super) struct RacingWheel {
    commands: mpsc::Sender<Command>,
    sample: Arc<Mutex<Option<Sample>>>,
    latest: Option<Sample>,
    worker: Option<JoinHandle<()>>,
    active: bool,
    session: u64,
}

impl RacingWheel {
    pub(super) fn new() -> Option<Self> {
        // macOS 13 introduced the class. Look it up before calling any wheel API,
        // so older macOS releases can still use the existing gamepad path.
        AnyClass::get(c"GCRacingWheel")?;
        let (commands, receiver) = mpsc::channel();
        let sample = Arc::new(Mutex::new(None));
        let output = Arc::clone(&sample);
        let worker = thread::Builder::new()
            .name("racing-wheel".to_owned())
            .spawn(move || read_wheel(receiver, &output))
            .ok()?;
        Some(Self {
            commands,
            sample,
            latest: None,
            worker: Some(worker),
            active: false,
            session: 0,
        })
    }

    pub(super) fn set_active(&mut self, active: bool) {
        if active != self.active {
            self.active = active;
            self.session = self.session.wrapping_add(1);
            self.latest = None;
            let _ = self.commands.send(if active {
                Command::Enable(self.session)
            } else {
                Command::Disable
            });
        }
    }

    pub(super) fn input(&mut self) -> Option<GamepadInput> {
        if !self.active {
            return None;
        }
        if let Ok(output) = self.sample.try_lock() {
            self.latest = *output;
        }
        self.latest
            .as_ref()
            .filter(|sample| {
                sample.session == self.session && sample.timestamp.elapsed() < MAX_SAMPLE_AGE
            })
            .map(|sample| sample.input)
    }
}

impl Drop for RacingWheel {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(worker) = self.worker.take() {
            // Drop runs at application exit, outside the frame loop.
            let _ = worker.join();
        }
    }
}

#[derive(Default)]
struct Acquisition {
    wheel: Option<Retained<GCRacingWheel>>,
    last_search: Option<Instant>,
}

impl Acquisition {
    fn release(&mut self) {
        if let Some(wheel) = self.wheel.take() {
            // SAFETY: this worker owns all calls to this wheel's acquisition API.
            unsafe {
                if wheel.isAcquired() {
                    wheel.relinquishDevice();
                }
            }
        }
    }

    fn sample(&mut self) -> Option<GamepadInput> {
        // SAFETY: the controller class was checked before spawning. All wheel
        // objects are captured, read and released on this worker thread.
        unsafe {
            if self.wheel.as_ref().is_some_and(|wheel| !wheel.isAcquired()) {
                self.release();
                self.last_search = None;
            }
            if self
                .last_search
                .is_none_or(|last| last.elapsed() >= DISCOVERY_INTERVAL)
            {
                self.last_search = Some(Instant::now());
                let connected = GCRacingWheel::connectedRacingWheels();
                if self
                    .wheel
                    .as_ref()
                    .is_some_and(|wheel| !connected.containsObject(wheel))
                {
                    self.release();
                }
                // The framework returns an unordered set. While selecting a
                // new device, use the gamepad fallback if the choice is ambiguous.
                if self.wheel.is_none()
                    && connected.len() == 1
                    && let Some(wheel) = connected.iter().next()
                    && wheel.acquireDeviceWithError().is_ok()
                {
                    self.wheel = Some(wheel);
                }
            }
            let profile = self.wheel.as_ref()?.wheelInput().capture();
            let (Some(steering), Some(accelerator), Some(brake)) = (
                profile.wheel().absoluteInput(),
                profile.acceleratorPedal(),
                profile.brakePedal(),
            ) else {
                self.release();
                return None;
            };
            // The SDK declares pressedInput as both GCPressedStateInput and
            // GCLinearInput. The generated Rust type erases that composition.
            let accelerator = Retained::cast_unchecked::<ProtocolObject<dyn GCLinearInput>>(
                accelerator.pressedInput(),
            );
            let brake =
                Retained::cast_unchecked::<ProtocolObject<dyn GCLinearInput>>(brake.pressedInput());
            Some(GamepadInput::from_wheel_axes(
                f64::from(steering.value()),
                f64::from(accelerator.value()),
                f64::from(brake.value()),
            ))
        }
    }
}

fn read_wheel(receiver: mpsc::Receiver<Command>, output: &Mutex<Option<Sample>>) {
    use mpsc::RecvTimeoutError;

    let mut acquisition = Acquisition::default();
    let mut session = None;
    loop {
        let command = if session.is_some() {
            receiver.recv_timeout(SAMPLE_INTERVAL)
        } else {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match command {
            Ok(Command::Enable(generation)) => session = Some(generation),
            Ok(Command::Disable) => {
                session = None;
                autoreleasepool(|_| acquisition.release());
                acquisition.last_search = None;
            }
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }

        let sample = session.and_then(|session| {
            let timestamp = Instant::now();
            autoreleasepool(|_| acquisition.sample()).map(|input| Sample {
                session,
                timestamp,
                input,
            })
        });
        if let Ok(mut output) = output.lock() {
            *output = sample;
        }
    }
    autoreleasepool(|_| acquisition.release());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_connected_wheel_returns_no_sample() {
        if AnyClass::get(c"GCRacingWheel").is_none() {
            assert!(RacingWheel::new().is_none());
            return;
        }
        thread::spawn(|| {
            autoreleasepool(|_| {
                // SAFETY: wheel availability was checked, and no device is acquired here.
                if unsafe { GCRacingWheel::connectedRacingWheels().is_empty() } {
                    let mut acquisition = Acquisition::default();
                    assert_eq!(acquisition.sample(), None);
                    assert!(acquisition.wheel.is_none());
                    println!("Native racing-wheel discovery ran with no connected wheel");
                }
            });
        })
        .join()
        .expect("macOS wheel discovery should run on the input worker");
    }

    #[test]
    fn a_previous_focus_session_cannot_supply_input() {
        let (commands, _receiver) = mpsc::channel();
        let mut wheel = RacingWheel {
            commands,
            sample: Arc::new(Mutex::new(None)),
            latest: None,
            worker: None,
            active: false,
            session: 0,
        };
        wheel.set_active(true);
        let input = GamepadInput::from_wheel_axes(0.3, 0.2, 0.1);
        *wheel.sample.lock().unwrap() = Some(Sample {
            session: wheel.session,
            timestamp: Instant::now(),
            input,
        });
        assert_eq!(wheel.input(), Some(input));
        wheel.set_active(false);
        assert_eq!(wheel.input(), None);
        wheel.set_active(true);
        assert_eq!(wheel.input(), None);
    }
}

use serde::{Deserialize, Serialize};

pub const TRACK_N: usize = 320;
pub const SECTOR_COUNT: usize = 6;
pub const CP_INDICES: [i32; 6] = [0, 53, 107, 160, 213, 267];
pub const ROAD_HALF_W: f64 = 88.0;
pub const CAR_LEN: f64 = 46.0;
pub const CAR_WID: f64 = 24.0;
pub const MAX_SPEED: f64 = 635.0;
pub const MAX_KMH: f64 = 240.0;
pub const KMH_PER_UNIT: f64 = 3.6 / crate::car_catalog::WORLD_UNITS_PER_METER;
pub const COUNTDOWN_SECONDS: f64 = 3.25;
pub const YELLOW_SPEED_CAP: f64 = 430.0;
pub const CLEAR_SPEED_CAP: f64 = 999.0;
pub const WORLD_BOUNDS: [f64; 4] = [-2080.0, -1730.0, 4200.0, 3400.0];
pub const ROSTER: [&str; 4] = ["YOU", "NOVA", "APEX", "VOLT"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Practice,
    Qualifying,
    GrandPrix,
}

impl SessionKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Practice => "Practice",
            Self::Qualifying => "Qualifying",
            Self::GrandPrix => "Grand Prix",
        }
    }
    pub fn code(self) -> i32 {
        match self {
            Self::Practice => 0,
            Self::Qualifying => 1,
            Self::GrandPrix => 2,
        }
    }
    pub fn laps(self) -> i32 {
        match self {
            Self::GrandPrix => 3,
            _ => 1,
        }
    }
    pub fn allow_pit(self) -> bool {
        self == Self::GrandPrix
    }
    pub fn records_round(self) -> bool {
        self == Self::GrandPrix
    }
    pub fn next(self) -> Self {
        match self {
            Self::Practice => Self::Qualifying,
            Self::Qualifying => Self::GrandPrix,
            Self::GrandPrix => Self::GrandPrix,
        }
    }
    pub fn next_label(self) -> &'static str {
        match self {
            Self::Practice => "Begin qualifying ->",
            Self::Qualifying => "Start Grand Prix ->",
            Self::GrandPrix => "Race again ->",
        }
    }
    pub fn clear_on_next(self) -> bool {
        self == Self::GrandPrix
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraView {
    Follow,
    Wide,
    Stand,
    Entry,
    Exit,
    Pursuit,
    Service,
}

impl CameraView {
    pub const ALL: [Self; 7] = [
        Self::Follow,
        Self::Wide,
        Self::Stand,
        Self::Entry,
        Self::Exit,
        Self::Pursuit,
        Self::Service,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Follow => "Driver aerial",
            Self::Wide => "Whole circuit",
            Self::Stand => "Pit grandstand",
            Self::Entry => "Pit entry",
            Self::Exit => "Pit exit",
            Self::Pursuit => "Rotating pursuit",
            Self::Service => "Car close-up",
        }
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightMode {
    Day,
    Dusk,
    Night,
}

impl LightMode {
    pub const ALL: [Self; 3] = [Self::Day, Self::Dusk, Self::Night];
    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Daylight",
            Self::Dusk => "Dusk",
            Self::Night => "Floodlights",
        }
    }
    pub fn level(self) -> f32 {
        match self {
            Self::Day => 0.0,
            Self::Dusk => 0.55,
            Self::Night => 1.0,
        }
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherMode {
    Session,
    Dry,
    Rain,
}

impl WeatherMode {
    pub const ALL: [Self; 3] = [Self::Session, Self::Dry, Self::Rain];
    pub fn label(self) -> &'static str {
        match self {
            Self::Session => "Weekend forecast",
            Self::Dry => "Dry",
            Self::Rain => "Steady rain",
        }
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RacePhase {
    Countdown,
    Racing,
    Finished,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InputState {
    pub reverse: bool,
    pub left: bool,
    pub right: bool,
    pub throttle: bool,
    pub brake: bool,
    pub handbrake: bool,
    pub gamepad: Option<GamepadInput>,
}

impl InputState {
    pub(crate) fn active_gamepad(self) -> Option<GamepadInput> {
        if self.left || self.right || self.throttle || self.brake || self.handbrake {
            return None;
        }
        self.gamepad
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GamepadInput {
    pub(crate) wheel: bool,
    pub(crate) steer: f64,
    pub(crate) throttle: f64,
    pub(crate) brake: f64,
}

impl GamepadInput {
    /// Wheel profiles already normalize and dead-zone their physical axes.
    pub fn from_wheel_axes(steer: f64, accelerator: f64, brake: f64) -> Self {
        fn clamp_axis(value: f64, lower: f64) -> f64 {
            if value.is_finite() {
                value.clamp(lower, 1.0)
            } else {
                0.0
            }
        }
        Self {
            wheel: true,
            steer: clamp_axis(steer, -1.0),
            throttle: clamp_axis(accelerator, 0.0),
            brake: clamp_axis(brake, 0.0),
        }
    }

    pub fn from_standard_axes(steer: f64, left_trigger: f64, right_trigger: f64) -> Self {
        const STICK_DEADZONE: f64 = 0.12;
        const TRIGGER_DEADZONE: f64 = 0.05;
        fn scale(value: f64, deadzone: f64) -> f64 {
            if value.is_finite() {
                ((value - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
        Self {
            wheel: false,
            steer: scale(steer.abs(), STICK_DEADZONE).copysign(steer),
            throttle: scale(right_trigger, TRIGGER_DEADZONE),
            brake: scale(left_trigger, TRIGGER_DEADZONE),
        }
    }
}

#[cfg(test)]
mod gamepad_tests {
    use super::*;

    #[test]
    fn deadzones_and_invalid_values_return_to_neutral() {
        let neutral = GamepadInput::from_standard_axes(0.0, 0.0, 0.0);
        assert_eq!(GamepadInput::from_standard_axes(-0.1, 0.04, -1.0), neutral);
        assert_eq!(
            GamepadInput::from_standard_axes(f64::NAN, f64::INFINITY, f64::NEG_INFINITY),
            neutral
        );
    }

    #[test]
    fn steering_and_both_pedals_keep_their_analog_values() {
        let gamepad = GamepadInput::from_standard_axes(-0.56, 0.525, 0.7625);
        assert!((gamepad.steer + 0.5).abs() < 1e-9);
        assert!((gamepad.brake - 0.5).abs() < 1e-9);
        assert!((gamepad.throttle - 0.75).abs() < 1e-9);
        let full = GamepadInput::from_standard_axes(1.2, 2.0, 1.0);
        assert_eq!((full.steer, full.brake, full.throttle), (1.0, 1.0, 1.0));
    }

    #[test]
    fn wheel_uses_native_axis_ranges_without_gamepad_deadzones() {
        let wheel = GamepadInput::from_wheel_axes(-0.01, 0.03, 0.02);
        assert_eq!(
            (wheel.steer, wheel.throttle, wheel.brake),
            (-0.01, 0.03, 0.02)
        );
        let bounded = GamepadInput::from_wheel_axes(-2.0, f64::NAN, 2.0);
        assert_eq!(
            (bounded.steer, bounded.throttle, bounded.brake),
            (-1.0, 0.0, 1.0)
        );
    }

    #[test]
    fn held_digital_input_takes_priority_until_released() {
        let mut input = InputState {
            gamepad: Some(GamepadInput::from_standard_axes(0.5, 0.4, 0.6)),
            reverse: true,
            ..Default::default()
        };
        assert_eq!(input.active_gamepad(), input.gamepad);
        input.handbrake = true;
        assert!(input.active_gamepad().is_none());
        input.handbrake = false;
        assert_eq!(input.active_gamepad(), input.gamepad);
        input.gamepad = None;
        assert!(input.active_gamepad().is_none());
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CarDef {
    pub name: &'static str,
    pub color: [u8; 3],
    pub is_player: bool,
}

pub const CAR_DEFS: [CarDef; 4] = [
    CarDef {
        name: "APEX",
        color: [0x00, 0xd4, 0xff],
        is_player: false,
    },
    CarDef {
        name: "VOLT",
        color: [0xff, 0xb7, 0x03],
        is_player: false,
    },
    CarDef {
        name: "NOVA",
        color: [0x38, 0xef, 0x7d],
        is_player: false,
    },
    CarDef {
        name: "YOU",
        color: [0xff, 0x2a, 0x54],
        is_player: true,
    },
];

#[derive(Debug, Clone)]
pub struct CarState {
    pub name: &'static str,
    pub color: [u8; 3],
    pub is_player: bool,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub vx: f64,
    pub vy: f64,
    pub ang_vel: f64,
    pub wheel_angle: f64,
    pub speed: f64,
    pub v_fwd: f64,
    pub v_lat: f64,
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub handbrake: bool,
    pub braking_visual: bool,
    pub on_grass: bool,
    pub grip: f64,
    pub drift_level: f64,
    pub dynamics: crate::dynamics::DynamicsState,
    pub prev_rl_x: f64,
    pub prev_rl_y: f64,
    pub prev_rr_x: f64,
    pub prev_rr_y: f64,
    pub has_prev_skid: bool,
    pub prev_wheel_pos: [[f64; 2]; 4],
    pub wheel_skidding: [bool; 4],
    pub seg_idx: i32,
    pub s: f64,
    pub lat: f64,
    pub lap: i32,
    pub next_cp: i32,
    pub lap_start_time: f64,
    pub best_lap: f64,
    pub last_lap_time: f64,
    pub progress: f64,
    pub rank: i32,
    pub finished: bool,
    pub finish_time: f64,
    pub finish_rank: i32,
    // Driving / Pit / Suspension state
    pub compound: i32,
    pub wanted: i32,
    pub pit_phase: i32,
    pub phase_since: f64,
    pub wear: f64,
    pub stops: i32,
    pub pit_anchor: f64,
    pub pit_start_lat: f64,
    pub plan_at: f64,
    pub stall_index: i32,
    pub ai_ticks: u32,
    pub ai_orders: u32,
    pub(crate) ai_blocked_since_s: Option<f64>,
    pub(crate) ai_reverse_until_s: Option<f64>,
    pub body_roll: f64,
    pub heave: f64,
    pub impact_at: f64,
    pub impact_gain: f64,
    pub on_kerb_last: bool,
    pub roof_signal: i32,
    // Full 3D world-mesh coupling (`*_bnd.pck` / GT4 `RNW4`)
    pub elev_m: f64,
    pub road_pitch_rad: f64,
    pub road_roll_rad: f64,
    pub ref_elev_m: f64,
    pub ref_pitch_rad: f64,
    pub ref_roll_rad: f64,
    pub road_plane_initialized: bool,
    pub wheel_road_heights_m: [f64; 4],
    pub surface_id: u32,
    pub surface_name: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonRound {
    pub order: Vec<String>,
    pub samples: Vec<(String, i32, i32, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonFile {
    pub version: i32,
    pub rounds: Vec<SeasonRound>,
}

impl Default for SeasonFile {
    fn default() -> Self {
        Self {
            version: 2,
            rounds: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StandingRow {
    pub place: i32,
    pub name: String,
    pub points: i32,
    pub wins: i32,
    pub values: [i32; 5],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LapRecord {
    pub label: String,
    pub samples: Vec<[i32; 4]>, // [bin, kmh, throttle%, brake%]
}

#[derive(Debug, Clone)]
pub struct DiaryEvent {
    pub ms: i32,
    pub text: String,
    pub lap: i32,
}

#[derive(Debug, Clone)]
pub struct CompletedSession {
    pub session: SessionKind,
    pub splits: usize,
    pub order: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Rng {
    seed: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { seed }
    }
    pub fn next_f64(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(self.seed) / 4294967296.0
    }
}

pub fn sector_of(station: f64) -> usize {
    ((station * SECTOR_COUNT as f64 / TRACK_N as f64).floor() as isize)
        .clamp(0, (SECTOR_COUNT - 1) as isize) as usize
}

pub fn wrap_delta(from: f64, to: f64, period: f64) -> f64 {
    let mut d = to - from;
    if d > period * 0.5 {
        d -= period;
    }
    if d < -period * 0.5 {
        d += period;
    }
    d
}

pub fn format_time(sec: f64) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return "--:--.--".into();
    }
    let cs = (sec * 100.0).round() as u64;
    let mins = cs / 6000;
    let s = (cs / 100) % 60;
    let h = cs % 100;
    format!("{mins:02}:{s:02}.{h:02}")
}

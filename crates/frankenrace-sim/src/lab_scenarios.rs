//! Physics Lab scripted scenarios (20 M1 + 11 M2) and static obstacle spots (`assets/lab/spots.json`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use crate::WORLD_UNITS_PER_METER;
use crate::types::{CarState, InputState};
use crate::vehicle::AbsMode;

pub const DEFAULT_SPOTS_JSON: &str = include_str!("../../../assets/lab/spots.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabSpotSpec {
    pub id: String,
    pub name: String,
    pub category: String, // "real_map" | "proving_ground" | "user"
    pub route_id: String,
    #[serde(default)]
    pub station_s: Option<f64>,
    #[serde(default)]
    pub lateral_m: f64,
    #[serde(default)]
    pub heading_offset_rad: f64,
    #[serde(default)]
    pub x_m: Option<f64>,
    #[serde(default)]
    pub z_m: Option<f64>,
    #[serde(default)]
    pub heading_rad: Option<f64>,
    #[serde(default)]
    pub speed_mps: f64,
    #[serde(default)]
    pub spawn_parked_cars: usize,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotsFile {
    pub spots: Vec<LabSpotSpec>,
}

pub fn spots_file_path() -> PathBuf {
    let candidates = [
        PathBuf::from("assets/lab/spots.json"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/lab/spots.json"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists() || p.parent().is_some_and(Path::is_dir))
        .unwrap_or_else(|| PathBuf::from("assets/lab/spots.json"))
}

pub fn load_spots() -> Vec<LabSpotSpec> {
    let path = spots_file_path();
    if let Ok(raw) = std::fs::read_to_string(&path)
        && let Ok(parsed) = serde_json::from_str::<SpotsFile>(&raw)
    {
        return parsed.spots;
    }
    serde_json::from_str::<SpotsFile>(DEFAULT_SPOTS_JSON)
        .map(|f| f.spots)
        .unwrap_or_default()
}

pub fn save_spots(spots: &[LabSpotSpec]) -> Result<(), String> {
    let path = spots_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create spots dir: {e}"))?;
    }
    let body = serde_json::to_string_pretty(&SpotsFile {
        spots: spots.to_vec(),
    })
    .map_err(|e| format!("serialize spots: {e}"))?;
    std::fs::write(&path, body).map_err(|e| format!("write {}: {e}", path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScenarioKind {
    // Milestone 1 (20 scenarios on straight/curved roads or flat pad)
    Coastdown,
    LaunchAndQuarterMile,
    Brake100To0AbsToggle,
    StepSteer80,
    SineSteerSweep,
    LiftOffAndBrakeInTurn,
    Fmvss126SineWithDwell,
    NhtsaFishhook,
    NhtsaJTurn,
    Iso7975BrakeInTurnMatrix,
    Iso9816PowerOffInTurn,
    Iso13674OnCentreWeave,
    ThrottleOnInTurn,
    Handbrake180Spin,
    ReverseSlalomBrake,
    TrailBrakingEntry,
    CarToCarMpdbAemdb,
    TopSpeedVmax,
    GearShiftTransient,
    TireThermalBrakeSnubs,
    // Milestone 2 (11 scenarios requiring proving ground zones/features)
    SkidpadR40,
    LaneChangeIso3888_2,
    CurbJumpBump,
    SurfaceTransitionSplitMu,
    BarrierImpact,
    Slalom18m30m,
    Iso12021CrosswindImpulse,
    Fmvss135HillHoldStart,
    LowSpeed120mmKerbClimb,
    TwoWheelOff76mmDropoff,
    Wet8mmAquaplaningTrough,
    // Suspension Obstacle Course scenarios
    SuspChirpSweep60,
    SuspWashboard35,
    SuspSpeedHumps30,
    SuspTwistDitch10,
    SuspWashboardBrake80,
    CalLaunch402m,
}

#[derive(Debug, Clone)]
pub struct LabScenarioSpec {
    pub kind: ScenarioKind,
    pub id: &'static str,
    pub name: &'static str,
    pub milestone: u8,
    pub route_id: &'static str,
    pub station_s: f64,
    pub spawn_pose: Option<[f64; 3]>,
    pub initial_speed_mps: f64,
    pub duration_limit_s: f64,
    pub description: &'static str,
}

pub const M1_STRAIGHT_ROUTE: &str = "san-diego/sd_circuit_med_bay_race01";
pub const M1_STRAIGHT_STATION: f64 = 195.0;
pub const M1_TURN_STATION: f64 = 65.0;
pub const PROVING_GROUND_ROUTE: &str = "proving-ground/flat_pad";

pub fn all_scenarios() -> Vec<LabScenarioSpec> {
    vec![
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Coastdown,
            id: "coastdown",
            name: "Coastdown 120->20",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 120.0 / 3.6,
            duration_limit_s: 25.0,
            description: "Neutral coastdown 120->20 km/h to fit aero drag & rolling resistance",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::LaunchAndQuarterMile,
            id: "launch_0_100_qmile_roll80_120",
            name: "Launch 0-100 & 1/4mi",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 0.0,
            duration_limit_s: 20.0,
            description: "Standing WOT launch: 0-100 km/h, 400 m trap, 80-120 km/h roll-on",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Brake100To0AbsToggle,
            id: "brake_100_0_abs",
            name: "Brake 100-0 (ABS)",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 100.0 / 3.6,
            duration_limit_s: 8.0,
            description: "Full panic brake from 100 km/h to stop; measures distance, peak decel & lock",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::StepSteer80,
            id: "step_steer_80",
            name: "Step Steer 80 km/h",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 5.0,
            description: "ISO 7401 step steer (0.35) at 80 km/h; yaw rise time & overshoot",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::SineSteerSweep,
            id: "sine_steer_sweep",
            name: "Sine Steer 0.2-2 Hz",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 10.0,
            description: "Frequency sweep 0.2..2.0 Hz at 80 km/h; yaw gain & phase lag",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::LiftOffAndBrakeInTurn,
            id: "lift_off_brake_in_turn",
            name: "Lift-Off & Brake Turn",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_TURN_STATION,
            initial_speed_mps: 75.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Hold turn then lift throttle and trail brake; measures transient yaw kick",
        },
        LabScenarioSpec {
            spawn_pose: Some([40.0, -40.0, 0.0]),
            kind: ScenarioKind::Fmvss126SineWithDwell,
            id: "fmvss126_sine_with_dwell",
            name: "FMVSS 126 Sine-Dwell",
            milestone: 1,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 5.5,
            description: "0.7 Hz sine with 500 ms dwell at second peak at 80 km/h (ESC/yaw stability)",
        },
        LabScenarioSpec {
            spawn_pose: Some([40.0, -40.0, 0.0]),
            kind: ScenarioKind::NhtsaFishhook,
            id: "nhtsa_fishhook",
            name: "NHTSA Fishhook",
            milestone: 1,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 80.5 / 3.6,
            duration_limit_s: 5.5,
            description: "Rapid steer + counter-steer on roll-rate reversal at 80.5 km/h",
        },
        LabScenarioSpec {
            spawn_pose: Some([40.0, -40.0, 0.0]),
            kind: ScenarioKind::NhtsaJTurn,
            id: "nhtsa_j_turn",
            name: "NHTSA J-Turn",
            milestone: 1,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 5.0,
            description: "High-rate J-turn step lock at 80 km/h; inside-wheel unloading & peak ay",
        },
        LabScenarioSpec {
            spawn_pose: Some([40.0, -40.0, 0.0]),
            kind: ScenarioKind::Iso7975BrakeInTurnMatrix,
            id: "iso7975_brake_in_turn",
            name: "ISO 7975 Brake-Turn",
            milestone: 1,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 72.0 / 3.6,
            duration_limit_s: 5.5,
            description: "Establish turn then apply stepped 60% brake; yaw tightening & ABS response",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Iso9816PowerOffInTurn,
            id: "iso9816_power_off_turn",
            name: "ISO 9816 Power-Off",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 60.0 / 3.6,
            duration_limit_s: 5.5,
            description: "Steady turn under power followed by abrupt throttle cut",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Iso13674OnCentreWeave,
            id: "iso13674_on_centre_weave",
            name: "ISO 13674 Weave",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 100.0 / 3.6,
            duration_limit_s: 12.0,
            description: "0.2 Hz low-amplitude weave at 100 km/h; on-centre linearity & deadband",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::ThrottleOnInTurn,
            id: "throttle_on_in_turn",
            name: "Throttle-On in Turn",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 52.0 / 3.6,
            duration_limit_s: 5.5,
            description: "Steady cornering followed by 100% WOT step; diff lock & inside spin",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Handbrake180Spin,
            id: "handbrake_180_spin",
            name: "Handbrake 180 Spin",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 60.0 / 3.6,
            duration_limit_s: 4.5,
            description: "60 km/h handbrake lock & counter-steer; tests zero-omega slip singularity",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::ReverseSlalomBrake,
            id: "reverse_slalom_brake",
            name: "Reverse Slalom/Brake",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 0.0,
            duration_limit_s: 8.0,
            description: "Reverse acceleration, 0.4 Hz sine steer & stop; catches reverse sign bugs",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::TrailBrakingEntry,
            id: "trail_braking_entry",
            name: "Trail-Braking Entry",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 110.0 / 3.6,
            duration_limit_s: 5.0,
            description: "90% brake bleed-off into progressive turn-in; friction-circle handoff",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::CarToCarMpdbAemdb,
            id: "car_to_car_mpdb",
            name: "Car-to-Car 50% Impact",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 50.0 / 3.6,
            duration_limit_s: 4.0,
            description: "50% lateral overlap collision vs parked/oncoming target; KE & impulse check",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::TopSpeedVmax,
            id: "top_speed_vmax",
            name: "Top-Speed Vmax Run",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 100.0 / 3.6,
            duration_limit_s: 16.0,
            description: "WOT top-speed run checking aero drag, downforce & high-omega stability",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::GearShiftTransient,
            id: "gear_shift_transient",
            name: "Gear-Shift Transient",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 20.0 / 3.6,
            duration_limit_s: 12.0,
            description: "WOT upshifts then 85% brake downshifts; jerk & clutch impulse check",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::TireThermalBrakeSnubs,
            id: "tire_thermal_snubs",
            name: "Thermal & Brake Snubs",
            milestone: 1,
            route_id: M1_STRAIGHT_ROUTE,
            station_s: M1_STRAIGHT_STATION,
            initial_speed_mps: 100.0 / 3.6,
            duration_limit_s: 14.0,
            description: "Repeated high-load snubs & cornering warm-up; tread temp & brake check",
        },
        // Milestone 2 (Proving Ground)
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::SkidpadR40,
            id: "skidpad_r40",
            name: "Skidpad R=40m Ramp",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 10.0,
            initial_speed_mps: 35.0 / 3.6,
            duration_limit_s: 18.0,
            description: "ISO 4138 constant-radius 40 m skidpad with rising speed; understeer gradient",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::LaneChangeIso3888_2,
            id: "lane_change_iso3888_2",
            name: "ISO 3888-2 Moose Test",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 30.0,
            initial_speed_mps: 72.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Double lane change swerve through ISO cone corridor on Proving Ground",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::CurbJumpBump,
            id: "curb_jump_bump",
            name: "Curb / Jump / Bumps",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 50.0,
            initial_speed_mps: 70.0 / 3.6,
            duration_limit_s: 7.0,
            description: "Drive across ski-jump crest, Belgian pave & washboard lane",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::SurfaceTransitionSplitMu,
            id: "surface_transition_split_mu",
            name: "Split-Mu & Transition",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 70.0,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Brake across ceramic/basalt split-mu boundary; yaw deviation",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::BarrierImpact,
            id: "barrier_impact",
            name: "Barrier Impact 30 deg",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 90.0,
            initial_speed_mps: 70.0 / 3.6,
            duration_limit_s: 4.0,
            description: "Controlled barrier contact checking restitution, impulse & zero tunneling",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Slalom18m30m,
            id: "slalom_18m_30m",
            name: "18m Periodic Slalom",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 110.0,
            initial_speed_mps: 65.0 / 3.6,
            duration_limit_s: 9.0,
            description: "Periodic 0.55 Hz weave around 18 m cone line; roll-yaw coupling",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Iso12021CrosswindImpulse,
            id: "iso12021_crosswind",
            name: "ISO 12021 Crosswind",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 130.0,
            initial_speed_mps: 100.0 / 3.6,
            duration_limit_s: 6.0,
            description: "100 km/h cruise entering 20 m/s lateral wind zone; CoP yaw drift",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Fmvss135HillHoldStart,
            id: "fmvss135_20pct_hill",
            name: "FMVSS 135 20% Hill",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 150.0,
            initial_speed_mps: 0.0,
            duration_limit_s: 14.0,
            description: "10s static hold on 20% grade then uphill launch; low-speed creep & rollback",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::LowSpeed120mmKerbClimb,
            id: "low_speed_120mm_kerb",
            name: "120mm Kerb Climb",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 170.0,
            initial_speed_mps: 7.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Oblique sub-10 km/h climb over 120 mm kerb; snagging & normal impulse",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::TwoWheelOff76mmDropoff,
            id: "two_wheel_off_76mm",
            name: "76mm Drop-Off Recovery",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 190.0,
            initial_speed_mps: 72.0 / 3.6,
            duration_limit_s: 5.5,
            description: "Right wheels off 76 mm drop onto gravel then steer back onto asphalt",
        },
        LabScenarioSpec {
            spawn_pose: None,
            kind: ScenarioKind::Wet8mmAquaplaningTrough,
            id: "wet_8mm_aquaplaning",
            name: "8mm Aquaplaning Trough",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 210.0,
            initial_speed_mps: 85.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Enter 8 mm standing water trough at 85 km/h; hydrodynamic grip drop",
        },
        LabScenarioSpec {
            spawn_pose: Some([-230.0, -462.25, 0.0]),
            kind: ScenarioKind::SuspChirpSweep60,
            id: "susp_chirp_sweep_60",
            name: "Susp Chirp Sweep 60 km/h",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 60.0 / 3.6,
            duration_limit_s: 14.5,
            description: "Course A Lane A1: 60 m pitch train + 120 m 8.0->0.6 m chirp at 60 km/h",
        },
        LabScenarioSpec {
            spawn_pose: Some([-225.0, -454.75, 0.0]),
            kind: ScenarioKind::SuspWashboard35,
            id: "susp_washboard_35",
            name: "Susp Washboard 35 km/h",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 35.0 / 3.6,
            duration_limit_s: 14.5,
            description: "Course A Lane A2: 13 Hz symmetric + staggered wheel-hop washboard at 35 km/h",
        },
        LabScenarioSpec {
            spawn_pose: Some([-215.0, -447.25, 0.0]),
            kind: ScenarioKind::SuspSpeedHumps30,
            id: "susp_speed_humps_30",
            name: "Susp Humps & Cleats 30",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 30.0 / 3.6,
            duration_limit_s: 22.5,
            description: "Course A Lane A3: Watts hump, haversine hump, 90 mm table & SAE J2730 cleats",
        },
        LabScenarioSpec {
            spawn_pose: Some([-195.0, -42.5, std::f64::consts::PI]),
            kind: ScenarioKind::SuspTwistDitch10,
            id: "susp_twist_ditch_10",
            name: "Susp Twist Ditch 10 km/h",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 10.0 / 3.6,
            duration_limit_s: 20.0,
            description: "Course B North: 10 km/h crawl over 160 mm staggered cross-axle Twist Ditch",
        },
        LabScenarioSpec {
            spawn_pose: Some([15.0, 410.0, -std::f64::consts::FRAC_PI_2]),
            kind: ScenarioKind::SuspWashboardBrake80,
            id: "susp_washboard_brake_80",
            name: "Washboard ABS Brake 80",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 80.0 / 3.6,
            duration_limit_s: 6.0,
            description: "Course C West: 80 km/h ABS stop across 50 m 0.75 m corrugated braking zone",
        },
        LabScenarioSpec {
            spawn_pose: Some([-175.0, -390.0, 0.0]),
            kind: ScenarioKind::CalLaunch402m,
            id: "cal_launch_402m",
            name: "Calibration 402m Launch",
            milestone: 2,
            route_id: PROVING_GROUND_ROUTE,
            station_s: 0.0,
            initial_speed_mps: 0.0,
            duration_limit_s: 18.0,
            description: "Standing WOT launch from Calibration Bay past 50/100/200/402.3 m markers",
        },
    ]
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScenarioMetrics {
    pub scenario_id: String,
    pub completed: bool,
    pub human_took_over: bool,
    pub duration_s: f64,
    pub start_speed_kmh: f64,
    pub peak_speed_kmh: f64,
    pub end_speed_kmh: f64,
    pub peak_lat_g: f64,
    pub peak_long_g: f64,
    pub peak_yaw_rate_rad_s: f64,
    pub max_beta_deg: f64,
    pub distance_m: f64,
    pub time_0_100_s: Option<f64>,
    pub quarter_mile_s: Option<f64>,
    pub time_80_120_s: Option<f64>,
    pub stop_dist_100_0_m: Option<f64>,
    pub yaw_overshoot_pct: Option<f64>,
    pub max_residual_n: f64,
    pub max_temp_c: f64,
    pub extra: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub struct LabScenarioRunner {
    pub active: Option<LabScenarioSpec>,
    pub elapsed_s: f64,
    pub phase: String,
    pub completed: bool,
    pub human_took_over: bool,
    pub target_speed_mps: Option<f64>,
    pub target_steer: Option<f64>,
    pub start_pos_m: [f64; 2],
    pub prev_pos_m: [f64; 2],
    pub metrics: ScenarioMetrics,
    t_80_start: Option<f64>,
    brake_start_dist_m: Option<f64>,
    steady_yaw_sum: f64,
    steady_yaw_n: u32,
}

impl Default for LabScenarioRunner {
    fn default() -> Self {
        Self {
            active: None,
            elapsed_s: 0.0,
            phase: "Free Roam".into(),
            completed: false,
            human_took_over: false,
            target_speed_mps: None,
            target_steer: None,
            start_pos_m: [0.0; 2],
            prev_pos_m: [0.0; 2],
            metrics: ScenarioMetrics::default(),
            t_80_start: None,
            brake_start_dist_m: None,
            steady_yaw_sum: 0.0,
            steady_yaw_n: 0,
        }
    }
}

impl LabScenarioRunner {
    pub fn start(&mut self, spec: LabScenarioSpec, start_pos_m: [f64; 2]) {
        self.metrics = ScenarioMetrics {
            scenario_id: spec.id.to_string(),
            start_speed_kmh: spec.initial_speed_mps * 3.6,
            ..Default::default()
        };
        self.active = Some(spec);
        self.elapsed_s = 0.0;
        self.phase = "Init".into();
        self.completed = false;
        self.human_took_over = false;
        self.target_speed_mps = None;
        self.target_steer = None;
        self.start_pos_m = start_pos_m;
        self.prev_pos_m = start_pos_m;
        self.t_80_start = None;
        self.brake_start_dist_m = None;
        self.steady_yaw_sum = 0.0;
        self.steady_yaw_n = 0;
    }

    pub fn clear(&mut self) {
        self.active = None;
        self.phase = "Free Roam".into();
        self.completed = false;
        self.human_took_over = false;
        self.target_speed_mps = None;
        self.target_steer = None;
    }

    pub fn has_manual_input(input: InputState) -> bool {
        if input.left || input.right || input.throttle || input.brake || input.handbrake || input.reverse {
            return true;
        }
        if let Some(pad) = input.gamepad {
            return pad.steer.abs() > 0.04 || pad.throttle > 0.04 || pad.brake > 0.04;
        }
        false
    }

    /// Evaluates open/closed-loop scripted controls for the active scenario at `dt`.
    /// Returns `(override_input, env_wind_mps, env_water_depth_mm, abs_override)`.
    pub fn step_controls(
        &mut self,
        car: &CarState,
        dt: f64,
        manual_input: InputState,
    ) -> (Option<InputState>, [f64; 2], f64, Option<AbsMode>) {
        let Some(spec) = self.active.clone() else {
            return (None, [0.0; 2], 0.0, None);
        };
        if !self.human_took_over && Self::has_manual_input(manual_input) {
            self.human_took_over = true;
            self.metrics.human_took_over = true;
            self.phase = "Human Takeover".into();
        }
        self.elapsed_s += dt;
        let t = self.elapsed_s;
        let speed_mps = car.speed / WORLD_UNITS_PER_METER;
        let speed_kmh = speed_mps * 3.6;

        // Update running metrics
        let pos_m = [car.x / WORLD_UNITS_PER_METER, car.y / WORLD_UNITS_PER_METER];
        self.metrics.distance_m += (pos_m[0] - self.prev_pos_m[0]).hypot(pos_m[1] - self.prev_pos_m[1]);
        self.prev_pos_m = pos_m;
        self.metrics.duration_s = t;
        self.metrics.end_speed_kmh = speed_kmh;
        self.metrics.peak_speed_kmh = self.metrics.peak_speed_kmh.max(speed_kmh);
        self.metrics.peak_lat_g = self.metrics.peak_lat_g.max((car.dynamics.ay_mps2 / 9.81).abs());
        self.metrics.peak_long_g = self.metrics.peak_long_g.max((car.dynamics.ax_mps2 / 9.81).abs());
        self.metrics.peak_yaw_rate_rad_s = self.metrics.peak_yaw_rate_rad_s.max(car.ang_vel.abs());
        let beta_deg = car.v_lat.atan2(car.v_fwd.abs().max(1.0)).abs().to_degrees();
        if speed_mps > 3.0 {
            self.metrics.max_beta_deg = self.metrics.max_beta_deg.max(beta_deg);
        }
        for w in &car.dynamics.wheels {
            self.metrics.max_temp_c = self.metrics.max_temp_c.max(w.temp_c);
        }

        if self.metrics.time_0_100_s.is_none() && speed_kmh >= 100.0 {
            self.metrics.time_0_100_s = Some(t);
        }
        if self.metrics.quarter_mile_s.is_none() && self.metrics.distance_m >= 402.336 {
            self.metrics.quarter_mile_s = Some(t);
        }
        if self.t_80_start.is_none() && speed_kmh >= 80.0 {
            self.t_80_start = Some(t);
        }
        if self.metrics.time_80_120_s.is_none()
            && let Some(t80) = self.t_80_start
            && speed_kmh >= 120.0
        {
            self.metrics.time_80_120_s = Some(t - t80);
        }

        if self.human_took_over || self.completed {
            return (None, [0.0; 2], 0.0, None);
        }

        if t >= spec.duration_limit_s {
            self.completed = true;
            self.metrics.completed = true;
            self.phase = "Complete (time limit)".into();
            return (None, [0.0; 2], 0.0, None);
        }

        let mut steer = 0.0f64;
        let mut throttle = 0.0f64;
        let mut brake = 0.0f64;
        let mut handbrake = false;
        let mut reverse = false;
        let mut wind = [0.0f64; 2];
        let mut water_depth_mm = 0.0f64;
        let abs_override = None;

        match spec.kind {
            ScenarioKind::Coastdown => {
                self.phase = "Coasting".into();
                if speed_kmh <= 20.0 {
                    self.completed = true;
                    self.metrics.completed = true;
                    self.phase = "Complete (<20 km/h)".into();
                }
            }
            ScenarioKind::LaunchAndQuarterMile => {
                self.phase = "WOT Launch".into();
                throttle = 1.0;
                if self.metrics.distance_m >= 420.0 {
                    self.completed = true;
                    self.metrics.completed = true;
                    self.phase = "Complete (>400m)".into();
                }
            }
            ScenarioKind::Brake100To0AbsToggle => {
                if self.brake_start_dist_m.is_none() {
                    self.brake_start_dist_m = Some(self.metrics.distance_m);
                }
                self.phase = "Full Braking".into();
                brake = 1.0;
                if speed_mps < 0.15 {
                    if let Some(d0) = self.brake_start_dist_m {
                        self.metrics.stop_dist_100_0_m = Some(self.metrics.distance_m - d0);
                    }
                    self.completed = true;
                    self.metrics.completed = true;
                    self.phase = "Stopped".into();
                }
            }
            ScenarioKind::StepSteer80 => {
                if t < 0.6 {
                    self.phase = "Stabilize 80 km/h".into();
                    throttle = speed_hold_throttle(speed_mps, 80.0 / 3.6);
                } else {
                    self.phase = "Step Steer 0.35".into();
                    steer = 0.35;
                    throttle = speed_hold_throttle(speed_mps, 80.0 / 3.6);
                    if t > 3.5 {
                        self.steady_yaw_sum += car.ang_vel.abs();
                        self.steady_yaw_n += 1;
                    }
                    if t >= 4.8 && self.steady_yaw_n > 0 {
                        let ss = self.steady_yaw_sum / f64::from(self.steady_yaw_n);
                        if ss > 1e-4 {
                            self.metrics.yaw_overshoot_pct = Some(
                                ((self.metrics.peak_yaw_rate_rad_s - ss) / ss * 100.0).max(0.0),
                            );
                        }
                    }
                }
            }
            ScenarioKind::SineSteerSweep => {
                let freq = 0.2 + 1.8 * (t / spec.duration_limit_s).clamp(0.0, 1.0);
                self.phase = format!("Sine {freq:.2} Hz");
                steer = 0.30 * (TAU * freq * t).sin();
                throttle = speed_hold_throttle(speed_mps, 80.0 / 3.6);
            }
            ScenarioKind::LiftOffAndBrakeInTurn => {
                if t < 1.8 {
                    self.phase = "Corner Entry Power".into();
                    steer = 0.35;
                    throttle = 0.55;
                } else if t < 3.0 {
                    self.phase = "Lift-Off".into();
                    steer = 0.35;
                } else {
                    self.phase = "Brake In Turn".into();
                    steer = 0.35;
                    brake = 0.65;
                }
            }
            ScenarioKind::Fmvss126SineWithDwell => {
                // 0.7 Hz period = 1.4286 s; dwell 500 ms at second peak (t ~ 1.57..2.07 s)
                let t_steer = t - 0.5;
                throttle = if t < 0.5 {
                    speed_hold_throttle(speed_mps, 80.0 / 3.6)
                } else {
                    0.0
                };
                if t_steer < 0.0 {
                    self.phase = "Coast Entry".into();
                } else if t_steer < 1.0714 {
                    self.phase = "Sine Cycle 1".into();
                    steer = 0.75 * (TAU * 0.7 * t_steer).sin();
                } else if t_steer < 1.5714 {
                    self.phase = "Dwell Peak 2".into();
                    steer = -0.75;
                } else if t_steer < 1.9286 {
                    self.phase = "Return Zero".into();
                    let u = (t_steer - 1.5714) / (1.9286 - 1.5714);
                    steer = -0.75 * (1.0 - u);
                } else {
                    self.phase = "Post-Steer Damping".into();
                    steer = 0.0;
                }
            }
            ScenarioKind::NhtsaFishhook => {
                if t < 0.4 {
                    self.phase = "Approach".into();
                } else if t < 1.15 {
                    self.phase = "Steer Right".into();
                    steer = 0.85;
                } else {
                    self.phase = "Counter-Steer Hold".into();
                    steer = -0.85;
                }
            }
            ScenarioKind::NhtsaJTurn => {
                if t < 0.4 {
                    self.phase = "Approach".into();
                } else {
                    self.phase = "J-Turn Hold".into();
                    steer = 0.90;
                }
            }
            ScenarioKind::Iso7975BrakeInTurnMatrix => {
                if t < 1.5 {
                    self.phase = "Steady Turn".into();
                    steer = 0.30;
                    throttle = speed_hold_throttle(speed_mps, 72.0 / 3.6);
                } else {
                    self.phase = "Stepped Brake 60%".into();
                    steer = 0.30;
                    brake = 0.60;
                    if speed_mps < 0.2 {
                        self.completed = true;
                        self.metrics.completed = true;
                    }
                }
            }
            ScenarioKind::Iso9816PowerOffInTurn => {
                if t < 2.0 {
                    self.phase = "Powered Turn".into();
                    steer = 0.36;
                    throttle = 0.65;
                } else {
                    self.phase = "Power-Off Coast".into();
                    steer = 0.36;
                    throttle = 0.0;
                }
            }
            ScenarioKind::Iso13674OnCentreWeave => {
                self.phase = "0.2 Hz Weave".into();
                steer = 0.12 * (TAU * 0.2 * t).sin();
                throttle = speed_hold_throttle(speed_mps, 100.0 / 3.6);
            }
            ScenarioKind::ThrottleOnInTurn => {
                if t < 1.8 {
                    self.phase = "Steady Turn".into();
                    steer = 0.38;
                    throttle = 0.25;
                } else {
                    self.phase = "100% WOT Step".into();
                    steer = 0.38;
                    throttle = 1.0;
                }
            }
            ScenarioKind::Handbrake180Spin => {
                if t < 0.5 {
                    self.phase = "Entry".into();
                } else if t < 1.3 {
                    self.phase = "Handbrake Lock".into();
                    steer = 0.70;
                    handbrake = true;
                } else {
                    self.phase = "Release & Counter".into();
                    steer = -0.55;
                }
            }
            ScenarioKind::ReverseSlalomBrake => {
                if t < 2.5 {
                    self.phase = "Reverse Accel".into();
                    reverse = true;
                    throttle = 0.70;
                } else if t < 5.0 {
                    self.phase = "Reverse Sine".into();
                    reverse = true;
                    throttle = 0.35;
                    steer = 0.35 * (TAU * 0.4 * (t - 2.5)).sin();
                } else {
                    self.phase = "Reverse Brake".into();
                    brake = 1.0;
                    if speed_mps < 0.15 {
                        self.completed = true;
                        self.metrics.completed = true;
                    }
                }
            }
            ScenarioKind::TrailBrakingEntry => {
                if t < 1.2 {
                    self.phase = "Threshold Brake".into();
                    brake = 0.90;
                } else if t < 2.4 {
                    self.phase = "Bleed-Off Turn-In".into();
                    let u = (t - 1.2) / 1.2;
                    brake = 0.90 * (1.0 - u);
                    steer = 0.55 * u;
                } else {
                    self.phase = "Apex Hold".into();
                    steer = 0.55;
                    throttle = 0.35;
                }
            }
            ScenarioKind::CarToCarMpdbAemdb => {
                self.phase = "50% Offset Approach".into();
                if t < 1.8 {
                    throttle = speed_hold_throttle(speed_mps, 50.0 / 3.6);
                }
            }
            ScenarioKind::TopSpeedVmax => {
                self.phase = "Vmax Full Throttle".into();
                throttle = 1.0;
            }
            ScenarioKind::GearShiftTransient => {
                if t < 6.5 {
                    self.phase = "WOT Upshifts".into();
                    throttle = 1.0;
                } else {
                    self.phase = "Hard-Brake Downshifts".into();
                    brake = 0.85;
                    if speed_mps < 5.0 {
                        self.completed = true;
                        self.metrics.completed = true;
                    }
                }
            }
            ScenarioKind::TireThermalBrakeSnubs => {
                let cycle = t % 2.5;
                if cycle < 1.4 {
                    self.phase = "Snub Accel".into();
                    throttle = 1.0;
                    steer = 0.12 * (t * 2.0).sin();
                } else {
                    self.phase = "Snub Brake".into();
                    brake = 0.75;
                }
            }
            ScenarioKind::SkidpadR40 => {
                self.phase = "R=40m Speed Ramp".into();
                let target_v = (35.0 / 3.6 + t * 1.4).min(30.0);
                throttle = speed_hold_throttle(speed_mps, target_v);
                steer = (2.65 / 40.0 / 0.46 * (1.0 + 0.02 * speed_mps)).clamp(0.15, 0.95);
            }
            ScenarioKind::LaneChangeIso3888_2 => {
                self.phase = "ISO 3888-2 Swerve".into();
                throttle = speed_hold_throttle(speed_mps, 72.0 / 3.6);
                if t > 0.8 && t < 1.5 {
                    steer = 0.48;
                } else if (1.5..2.3).contains(&t) {
                    steer = -0.58;
                } else if (2.3..3.0).contains(&t) {
                    steer = 0.25;
                }
            }
            ScenarioKind::CurbJumpBump => {
                self.phase = "Jump / Bump Traversal".into();
                throttle = speed_hold_throttle(speed_mps, 75.0 / 3.6);
            }
            ScenarioKind::SurfaceTransitionSplitMu => {
                if t < 1.2 {
                    self.phase = "Split-Mu Approach".into();
                    throttle = speed_hold_throttle(speed_mps, 80.0 / 3.6);
                } else {
                    self.phase = "Split-Mu Brake".into();
                    brake = 0.85;
                }
            }
            ScenarioKind::BarrierImpact => {
                self.phase = "30 deg Wall Approach".into();
                throttle = speed_hold_throttle(speed_mps, 70.0 / 3.6);
            }
            ScenarioKind::Slalom18m30m => {
                self.phase = "18m Periodic Slalom".into();
                throttle = speed_hold_throttle(speed_mps, 65.0 / 3.6);
                steer = 0.45 * (TAU * 0.55 * t).sin();
            }
            ScenarioKind::Iso12021CrosswindImpulse => {
                throttle = speed_hold_throttle(speed_mps, 100.0 / 3.6);
                if self.metrics.distance_m >= 50.0 && self.metrics.distance_m <= 80.0 {
                    self.phase = "20 m/s Crosswind Zone".into();
                    let (sa, ca) = car.angle.sin_cos();
                    wind = [-sa * 20.0, ca * 20.0];
                } else {
                    self.phase = "Calm Baseline".into();
                }
            }
            ScenarioKind::Fmvss135HillHoldStart => {
                if t < 5.0 {
                    self.phase = "20% Grade Hold".into();
                    handbrake = true;
                } else {
                    self.phase = "Hill Start Climb".into();
                    throttle = 0.65;
                }
            }
            ScenarioKind::LowSpeed120mmKerbClimb => {
                self.phase = "Low-Speed Kerb Climb".into();
                throttle = speed_hold_throttle(speed_mps, 7.0 / 3.6);
            }
            ScenarioKind::TwoWheelOff76mmDropoff => {
                if t < 1.5 {
                    self.phase = "Drop Shoulder".into();
                    throttle = speed_hold_throttle(speed_mps, 72.0 / 3.6);
                } else if t < 2.2 {
                    self.phase = "Remount Steer".into();
                    steer = 0.35;
                    throttle = 0.35;
                } else {
                    self.phase = "Stabilize".into();
                    steer = -0.22;
                }
            }
            ScenarioKind::Wet8mmAquaplaningTrough => {
                self.phase = "8mm Standing Water".into();
                water_depth_mm = 8.0;
                throttle = 0.85;
            }
            ScenarioKind::SuspChirpSweep60 => {
                self.phase = "Pitch + Chirp 60 km/h".into();
                throttle = speed_hold_throttle(speed_mps, 60.0 / 3.6);
            }
            ScenarioKind::SuspWashboard35 => {
                self.phase = "Wheel-Hop Washboard 35 km/h".into();
                throttle = speed_hold_throttle(speed_mps, 35.0 / 3.6);
            }
            ScenarioKind::SuspSpeedHumps30 => {
                self.phase = "Humps & Cleats 30 km/h".into();
                throttle = speed_hold_throttle(speed_mps, 30.0 / 3.6);
            }
            ScenarioKind::SuspTwistDitch10 => {
                self.phase = "Twist Ditch 10 km/h".into();
                throttle = speed_hold_throttle(speed_mps, 10.0 / 3.6);
            }
            ScenarioKind::SuspWashboardBrake80 => {
                if t < 1.5 {
                    self.phase = "Washboard Entry 80 km/h".into();
                    throttle = speed_hold_throttle(speed_mps, 80.0 / 3.6);
                } else {
                    self.phase = "Washboard ABS Brake".into();
                    brake = 0.85;
                    if self.brake_start_dist_m.is_none() {
                        self.brake_start_dist_m = Some(self.metrics.distance_m);
                    }
                    if speed_kmh <= 2.0 {
                        if let Some(d0) = self.brake_start_dist_m {
                            self.metrics.stop_dist_100_0_m = Some(self.metrics.distance_m - d0);
                        }
                        self.completed = true;
                        self.metrics.completed = true;
                    }
                }
            }
            ScenarioKind::CalLaunch402m => {
                self.phase = "402.3m WOT Launch".into();
                throttle = 1.0;
                if self.metrics.distance_m >= 415.0 {
                    self.completed = true;
                    self.metrics.completed = true;
                }
            }
        }

        self.target_steer = Some(steer);
        let script_input = InputState {
            reverse,
            left: false,
            right: false,
            throttle: false,
            brake: false,
            handbrake,
            gamepad: Some(crate::GamepadInput::from_wheel_axes(steer, throttle, brake)),
        };
        (Some(script_input), wind, water_depth_mm, abs_override)
    }
}

fn speed_hold_throttle(speed_mps: f64, target_mps: f64) -> f64 {
    let err = target_mps - speed_mps;
    let ff = (0.11 + 0.004 * target_mps).clamp(0.11, 0.20);
    if err < -0.10 {
        0.0
    } else {
        (ff + err * 0.75).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DIJON_ROUTE_ID, LAB_FIXED_DT, LabRecorder, RecordedInputTick, WeekendSim};
    use std::fs::File;
    use std::io::{BufRead, BufReader};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn lab_mode_fixed_timestep_determinism_and_force_ledger_hold() {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("frankenrace-lab-det-{nonce}"));

        let mut sim1 = WeekendSim::new(true).expect("sim1");
        sim1.enter_lab_mode();
        assert!(sim1.start_lab_scenario("step_steer_80"));
        sim1.lab_recorder = Some(LabRecorder::start(&sim1, &sim1.lab, Some(&root)).expect("rec"));

        for _ in 0..600 {
            sim1.step_fixed(LAB_FIXED_DT, InputState::default(), 1012.0, 820.0);
        }
        let p1 = sim1.player();
        let end_pose_1 = (p1.x, p1.y, p1.angle, p1.v_fwd);
        assert!(p1.x.is_finite() && p1.y.is_finite());
        let max_res = sim1.scenario_runner.metrics.max_residual_n;
        assert!(max_res < 5000.0, "force-ledger residual too high: {max_res} N");

        let session_dir = sim1
            .stop_lab_recording(false)
            .expect("stop")
            .expect("dir");
        assert!(session_dir.join("telemetry.jsonl").is_file());
        assert!(session_dir.join("telemetry.csv").is_file());
        assert!(session_dir.join("channels.json").is_file());
        assert!(session_dir.join("events.jsonl").is_file());
        assert!(session_dir.join("metrics.json").is_file());

        // Replay exact inputs.jsonl on a brand new WeekendSim
        let f = File::open(session_dir.join("inputs.jsonl")).expect("inputs");
        let inputs: Vec<RecordedInputTick> = BufReader::new(f)
            .lines()
            .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
            .collect();
        assert_eq!(inputs.len(), 600);

        let mut sim2 = WeekendSim::new(true).expect("sim2");
        sim2.enter_lab_mode();
        assert!(sim2.start_lab_scenario("step_steer_80"));
        for rec in &inputs {
            sim2.step_fixed_replay(LAB_FIXED_DT, rec, 1012.0, 820.0);
        }
        let p2 = sim2.player();
        let pos_err = (p2.x - end_pose_1.0).hypot(p2.y - end_pose_1.1) / WORLD_UNITS_PER_METER;
        let hdg_err = (p2.angle - end_pose_1.2).abs();
        let spd_err = (p2.v_fwd - end_pose_1.3).abs() / WORLD_UNITS_PER_METER;
        assert!(pos_err < 1e-9, "pos_err={pos_err}");
        assert!(hdg_err < 1e-9, "hdg_err={hdg_err}");
        assert!(spd_err < 1e-9, "spd_err={spd_err}");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn all_20_m1_scenarios_run_headlessly_without_nan() {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let m1: Vec<_> = all_scenarios().into_iter().filter(|s| s.milestone == 1).collect();
        assert_eq!(m1.len(), 20);
        let mut sim = WeekendSim::new(true).expect("sim");
        sim.enter_lab_mode();
        for sc in &m1 {
            assert!(sim.start_lab_scenario(sc.id), "start {}", sc.id);
            for _ in 0..180 {
                sim.step_fixed(LAB_FIXED_DT, InputState::default(), 1012.0, 820.0);
                let p = sim.player();
                assert!(
                    p.x.is_finite() && p.y.is_finite() && p.angle.is_finite() && p.speed.is_finite(),
                    "NaN in scenario {}",
                    sc.id
                );
            }
        }
    }

    #[test]
    fn all_15_m1_spots_spawn_on_valid_ground_and_dijon_free_roam_works() {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let spots: Vec<_> = load_spots()
            .into_iter()
            .filter(|s| s.category == "real_map")
            .collect();
        assert_eq!(spots.len(), 15);
        let mut sim = WeekendSim::new(true).expect("sim");
        sim.enter_lab_mode();
        for sp in &spots {
            assert!(sim.start_lab_spot(&sp.id), "spot {} failed", sp.id);
            sim.step_fixed(LAB_FIXED_DT, InputState::default(), 1012.0, 820.0);
            let p = sim.player();
            assert!(p.elev_m.is_finite(), "non-finite elev on {}", sp.id);
            assert!(
                !crate::surface_material(p.surface_id).is_water,
                "spot {} spawned on water",
                sp.id
            );
        }

        // Dijon free roam uses circuit barriers cleanly
        assert!(sim.set_track(DIJON_ROUTE_ID));
        assert!(sim.free_roam);
        for _ in 0..60 {
            sim.step_fixed(
                LAB_FIXED_DT,
                InputState {
                    throttle: true,
                    left: true,
                    ..Default::default()
                },
                1012.0,
                820.0,
            );
            assert!(sim.player().x.is_finite());
        }
    }

    #[test]
    fn all_31_scenarios_and_37_spots_run_cleanly_on_proving_ground() {
        let all = all_scenarios();
        assert_eq!(all.len(), 37, "expected 20 M1 + 17 M2/suspension/calibration scenarios");
        let spots = load_spots();
        assert!(spots.len() >= 42, "expected >=42 static spots, got {}", spots.len());

        let mut sim = WeekendSim::new(true).expect("sim");
        sim.enter_lab_mode();

        // Run all 11 M2 Proving Ground scenarios for 180 ticks (1.5 s)
        for spec in all.iter().filter(|s| s.milestone == 2) {
            assert!(
                sim.start_lab_scenario(spec.id),
                "M2 scenario {} failed to start",
                spec.id
            );
            for _ in 0..180 {
                sim.step_fixed(LAB_FIXED_DT, InputState::default(), 1012.0, 820.0);
                let p = sim.player();
                assert!(p.x.is_finite() && p.y.is_finite() && p.elev_m.is_finite());
                assert!(p.speed.is_finite());
            }
        }

        // Verify all 22 Proving Ground static spots spawn cleanly on non-water ground
        for sp in spots.iter().filter(|s| s.category == "proving_ground") {
            assert!(sim.start_lab_spot(&sp.id), "PG spot {} failed", sp.id);
            sim.step_fixed(LAB_FIXED_DT, InputState::default(), 1012.0, 820.0);
            let p = sim.player();
            assert!(p.elev_m.is_finite(), "non-finite elev on {}", sp.id);
            assert!(
                !crate::surface_material(p.surface_id).is_water,
                "PG spot {} spawned directly on water",
                sp.id
            );
        }

        // Verify 3-level spiral garage multi-deck sampling at (+220 + 28, +180)
        let pg_col = sim
            .world_collider
            .as_ref()
            .expect("proving ground collider present");
        let low = pg_col.sample_ground(248.0, 180.0, 0.2).expect("ground deck");
        let mid = pg_col.sample_ground(248.0, 180.0, 3.6).expect("level 1 deck");
        let top = pg_col.sample_ground(248.0, 180.0, 7.1).expect("level 2 deck");
        assert!(mid.height_m > low.height_m + 2.0, "mid={}, low={}", mid.height_m, low.height_m);
        assert!(top.height_m > mid.height_m + 2.0, "top={}, mid={}", top.height_m, mid.height_m);
    }

    #[test]
    fn crosswind_deflects_trajectory_and_8mm_water_reduces_grip() {
        let scale = WORLD_UNITS_PER_METER;
        let mk_tick = |tick: u64, throttle: bool, wind: [f64; 2], water_mm: f64| RecordedInputTick {
            tick,
            t_s: tick as f64 * LAB_FIXED_DT,
            reverse: false,
            left: false,
            right: false,
            throttle,
            brake: false,
            handbrake: false,
            gamepad: None,
            script_active: false,
            crosswind_world_mps: wind,
            water_depth_mm: water_mm,
            scenario_id: None,
            spot_id: None,
            reset_triggered: false,
        };
        let mut sim_calm = WeekendSim::new(true).expect("sim");
        sim_calm.enter_lab_mode();
        assert!(sim_calm.start_lab_spot("pg_crosswind_alley"));
        for k in 0..240u64 {
            let rec = mk_tick(k, false, [0.0, 0.0], 0.0);
            sim_calm.step_fixed_replay(LAB_FIXED_DT, &rec, 1012.0, 820.0);
        }

        let mut sim_wind = WeekendSim::new(true).expect("sim");
        sim_wind.enter_lab_mode();
        assert!(sim_wind.start_lab_spot("pg_crosswind_alley"));
        for k in 0..240u64 {
            let a = sim_wind.player().angle;
            let wind = [-a.sin() * 20.0, a.cos() * 20.0];
            let rec = mk_tick(k, false, wind, 0.0);
            sim_wind.step_fixed_replay(LAB_FIXED_DT, &rec, 1012.0, 820.0);
        }
        let d_lat = ((sim_wind.player().x - sim_calm.player().x) / scale)
            .hypot((sim_wind.player().y - sim_calm.player().y) / scale);
        assert!(
            d_lat > 0.10,
            "20 m/s crosswind should cause >0.1m deflection, got {d_lat:.4}m"
        );

        // 8 mm aquaplaning water reduces achievable speed / traction vs dry at equal WOT
        let mut sim_dry = WeekendSim::new(true).expect("sim");
        sim_dry.enter_lab_mode();
        assert!(sim_dry.start_lab_spot("pg_aquaplaning_straight"));
        let mut sim_wet = WeekendSim::new(true).expect("sim");
        sim_wet.enter_lab_mode();
        assert!(sim_wet.start_lab_spot("pg_aquaplaning_straight"));
        for k in 0..240u64 {
            let dry_rec = mk_tick(k, true, [0.0, 0.0], 0.0);
            let wet_rec = mk_tick(k, true, [0.0, 0.0], 8.0);
            sim_dry.step_fixed_replay(LAB_FIXED_DT, &dry_rec, 1012.0, 820.0);
            sim_wet.step_fixed_replay(LAB_FIXED_DT, &wet_rec, 1012.0, 820.0);
        }
        assert!(
            sim_wet.player().speed < sim_dry.player().speed - 1.0,
            "8 mm standing water ({:.2}) should lose traction/speed vs dry ({:.2})",
            sim_wet.player().speed,
            sim_dry.player().speed
        );
    }

    #[test]
    fn five_game_representative_cars_replay_deterministically_with_pure_game_specs() {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mk_tick = |tick: u64| RecordedInputTick {
            tick,
            t_s: tick as f64 * LAB_FIXED_DT,
            reverse: false,
            left: (40..70).contains(&tick),
            right: (75..105).contains(&tick),
            throttle: tick < 95,
            brake: tick >= 95,
            handbrake: false,
            gamepad: None,
            script_active: false,
            crosswind_world_mps: [0.0, 0.0],
            water_depth_mm: 0.0,
            scenario_id: None,
            spot_id: None,
            reset_triggered: false,
        };
        for car_id in [
            "gran-turismo-4/gt4_bmw_0010",
            "gran-turismo/gt_simulation_n180n",
            "ford-racing-2/mustang_68",
            "midnight-club-los-angeles/mcla_vp_am_vantage_07",
            "midnight-club-3-remix/mc3_vp_350z_04",
        ] {
            let mut sim_a = WeekendSim::new(true).expect("sim_a");
            sim_a.enter_lab_mode();
            sim_a.set_car_model(0, car_id);
            assert_eq!(sim_a.car_model_for("YOU").id, car_id);
            let mut sim_b = WeekendSim::new(true).expect("sim_b");
            sim_b.enter_lab_mode();
            sim_b.set_car_model(0, car_id);
            assert_eq!(sim_b.car_model_for("YOU").id, car_id);

            for tick in 0..120u64 {
                let rec = mk_tick(tick);
                sim_a.step_fixed_replay(LAB_FIXED_DT, &rec, 1012.0, 820.0);
                sim_b.step_fixed_replay(LAB_FIXED_DT, &rec, 1012.0, 820.0);
                let pa = sim_a.player();
                assert!(pa.x.is_finite() && pa.y.is_finite() && pa.speed.is_finite());
            }
            let pos_err = (sim_a.player().x - sim_b.player().x)
                .hypot(sim_a.player().y - sim_b.player().y);
            assert!(pos_err < 1e-9, "non-deterministic replay for {car_id}: {pos_err}");
        }
    }

    #[test]
    fn fmvss126_uses_proving_ground_pad_and_speed_hold_avoids_overshoot() {
        let sc = all_scenarios()
            .into_iter()
            .find(|s| s.id == "fmvss126_sine_with_dwell")
            .expect("fmvss126 scenario");
        assert_eq!(sc.route_id, PROVING_GROUND_ROUTE);
        assert!(sc.spawn_pose.is_some());

        // Above target by >0.10 m/s cuts throttle cleanly to 0 instead of overshooting
        assert_eq!(speed_hold_throttle(30.0 / 3.6 + 0.15, 30.0 / 3.6), 0.0);
        // Low-speed 7 km/h climb holds positive drive torque without sagging short of obstacles
        let climb_drive = speed_hold_throttle(7.0 / 3.6 - 0.10, 7.0 / 3.6);
        assert!(
            climb_drive > 0.15,
            "7 km/h slight underspeed must apply >=0.15 throttle to overcome drag, got {climb_drive}"
        );
    }
}

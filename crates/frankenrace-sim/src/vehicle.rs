//! Dimensional inputs to the planar chassis model. Published fields take precedence
//! over donor-game data. Unmeasured quantities retain the estimates described in
//! evidence/vehicle-physics.md.
use crate::chassis_suspension::SuspensionSpec;
use crate::driveline::{AwdControlSpec, AxleDiffSpec, DiffKind, DrivetrainInertiaSpec, TurboSpec};
use crate::motorcycle::{GASOLINE_KG_PER_L, RIDER_CG_HEIGHT_M, RIDER_MASS_KG};
use crate::tire::TireSpec;
use crate::{CarModelSpec, mc3_handling_catalog};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

/// Speed-sensitive rear-axle steering law (such as Toyota Dual-Mode 4WS).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
pub struct RearSteering {
    pub max_angle_rad: f64,
    pub counter_phase_end_mps: f64,
    pub crossover_speed_mps: f64,
    pub in_phase_full_mps: f64,
}

impl RearSteering {
    pub(crate) fn is_valid(self) -> bool {
        self.max_angle_rad.is_finite()
            && self.max_angle_rad > 0.0
            && self.max_angle_rad < std::f64::consts::FRAC_PI_4
            && self.counter_phase_end_mps.is_finite()
            && self.crossover_speed_mps.is_finite()
            && self.in_phase_full_mps.is_finite()
            && self.counter_phase_end_mps >= 0.0
            && self.counter_phase_end_mps < self.crossover_speed_mps
            && self.crossover_speed_mps < self.in_phase_full_mps
    }

    pub fn rear_angle_rad(self, front_steer_rad: f64, front_lock_rad: f64, speed_mps: f64) -> f64 {
        if !self.is_valid()
            || !front_steer_rad.is_finite()
            || !front_lock_rad.is_finite()
            || front_lock_rad <= 0.0
            || !speed_mps.is_finite()
        {
            return 0.0;
        }
        let steer_fraction = (front_steer_rad / front_lock_rad).clamp(-1.0, 1.0);
        let speed = speed_mps.abs();
        let phase = if speed <= self.counter_phase_end_mps {
            -1.0
        } else if speed < self.crossover_speed_mps {
            -(self.crossover_speed_mps - speed)
                / (self.crossover_speed_mps - self.counter_phase_end_mps)
        } else if speed < self.in_phase_full_mps {
            (speed - self.crossover_speed_mps)
                / (self.in_phase_full_mps - self.crossover_speed_mps)
        } else {
            1.0
        };
        (steer_fraction * phase * self.max_angle_rad).clamp(-self.max_angle_rad, self.max_angle_rad)
    }
}

/// Bounds of the forward variator, as input RPM divided by output RPM.
#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize)]
pub struct CvtRange {
    pub min_ratio: f64,
    pub max_ratio: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize)]
pub struct GearsetReduction {
    layout: GearsetLayout,
    ratio: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum GearsetLayout {
    Series,
    UpperGears,
    MiddleGears,
}

/// Player-selectable ABS override mode (defaults to each vehicle's stock spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AbsMode {
    #[default]
    Stock,
    On,
    Off,
}

impl AbsMode {
    pub fn next(self) -> Self {
        match self {
            Self::Stock => Self::On,
            Self::On => Self::Off,
            Self::Off => Self::Stock,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stock => "STOCK",
            Self::On => "ON",
            Self::Off => "OFF",
        }
    }

    pub fn resolve(self, stock: [bool; 2]) -> [bool; 2] {
        match self {
            Self::Stock => stock,
            Self::On => [true, true],
            Self::Off => [false, false],
        }
    }
}

/// Player-selectable electronic driver assists (`TCS`, `ASM`, and `ABS` override).
/// Default is completely off (`tcs_level = 0`, `asm_enabled = false`, `abs_mode = Stock`)
/// so every stock profile and benchmark matches published manufacturer behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, serde::Serialize)]
pub struct DriverAssists {
    /// Traction Control System level (`0` = OFF, `1..=5` = progressively tighter slip intervention).
    pub tcs_level: u8,
    /// Active Stability Management (counter-yaw outside-front brake & throttle trim on oversteer).
    pub asm_enabled: bool,
    /// ABS override (`Stock`, `On`, or `Off`).
    pub abs_mode: AbsMode,
}

impl DriverAssists {
    pub fn tcs_clamped(self) -> u8 {
        self.tcs_level.min(5)
    }
}

/// Per-car player tuning garage overrides wired directly into `RunningGear`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
pub struct GarageSetup {
    pub assists: DriverAssists,
    /// Multiplier on stock front spring rate (`0.50..=2.00`).
    pub front_spring_scale: f64,
    /// Multiplier on stock rear spring rate (`0.50..=2.00`).
    pub rear_spring_scale: f64,
    /// Front/rear anti-roll bar stiffness (`0.0..=7.0`, GT4 stabilizer scale).
    pub front_stabilizer: f64,
    pub rear_stabilizer: f64,
    /// Front/rear static negative camber magnitude in degrees (`0.0..=4.5`).
    pub camber_front_deg: f64,
    pub camber_rear_deg: f64,
    /// Front/rear static toe-in per wheel in degrees (`-0.5..=0.5`).
    pub toe_front_deg: f64,
    pub toe_rear_deg: f64,
    /// Front & rear LSD parameters (`0.0..=60.0`, GT4 LSD scale).
    pub lsd_front_initial: f64,
    pub lsd_front_accel: f64,
    pub lsd_front_decel: f64,
    pub lsd_rear_initial: f64,
    pub lsd_rear_accel: f64,
    pub lsd_rear_decel: f64,
    /// AWD center differential default front torque percentage (`10.0..=50.0`).
    pub awd_front_pct: f64,
    /// True once any mechanical tuning slider has been modified from stock.
    pub customized: bool,
}

impl GarageSetup {
    pub fn from_gear(gear: &RunningGear, assists: DriverAssists) -> Self {
        let susp = gear.effective_suspension();
        let awd_pct = gear
            .awd_control
            .map_or(gear.front_drive_fraction, |awd| awd.front_default)
            * 100.0;
        Self {
            assists,
            front_spring_scale: 1.0,
            rear_spring_scale: 1.0,
            front_stabilizer: susp.front_stabilizer.clamp(0.0, 7.0),
            rear_stabilizer: susp.rear_stabilizer.clamp(0.0, 7.0),
            camber_front_deg: susp.camber_front_deg.clamp(0.0, 4.5),
            camber_rear_deg: susp.camber_rear_deg.clamp(0.0, 4.5),
            toe_front_deg: susp.toe_front_rad.to_degrees().clamp(-0.5, 0.5),
            toe_rear_deg: susp.toe_rear_rad.to_degrees().clamp(-0.5, 0.5),
            lsd_front_initial: gear.front_diff.initial.clamp(0.0, 60.0),
            lsd_front_accel: gear.front_diff.accel.clamp(0.0, 60.0),
            lsd_front_decel: gear.front_diff.decel.clamp(0.0, 60.0),
            lsd_rear_initial: gear.rear_diff.initial.clamp(0.0, 60.0),
            lsd_rear_accel: gear.rear_diff.accel.clamp(0.0, 60.0),
            lsd_rear_decel: gear.rear_diff.decel.clamp(0.0, 60.0),
            awd_front_pct: awd_pct.clamp(10.0, 50.0),
            customized: false,
        }
    }

    pub fn apply_to(&self, gear: &mut RunningGear) {
        gear.assists = DriverAssists {
            tcs_level: self.assists.tcs_clamped(),
            asm_enabled: self.assists.asm_enabled,
            abs_mode: self.assists.abs_mode,
        };
        if !self.customized || gear.is_motorcycle {
            return;
        }
        let mut susp = gear.effective_suspension();
        susp.front_spring_rate_n_m *= self.front_spring_scale.clamp(0.5, 2.0);
        susp.rear_spring_rate_n_m *= self.rear_spring_scale.clamp(0.5, 2.0);
        susp.front_stabilizer = self.front_stabilizer.clamp(0.0, 7.0);
        susp.rear_stabilizer = self.rear_stabilizer.clamp(0.0, 7.0);
        susp.camber_front_deg = self.camber_front_deg.clamp(0.0, 4.5);
        susp.camber_rear_deg = self.camber_rear_deg.clamp(0.0, 4.5);
        susp.toe_front_rad = self.toe_front_deg.clamp(-0.5, 0.5).to_radians();
        susp.toe_rear_rad = self.toe_rear_deg.clamp(-0.5, 0.5).to_radians();
        gear.suspension = Some(susp);

        let tune_diff = |diff: &mut AxleDiffSpec, init: f64, acc: f64, dec: f64| {
            let init = init.clamp(0.0, 60.0);
            let acc = acc.clamp(0.0, 60.0);
            let dec = dec.clamp(0.0, 60.0);
            diff.initial = init;
            diff.accel = acc;
            diff.decel = dec;
            if init == 0.0 && acc == 0.0 && dec == 0.0 {
                if diff.kind != DiffKind::ActiveYaw {
                    diff.kind = DiffKind::Open;
                }
            } else if diff.kind == DiffKind::Open {
                diff.kind = DiffKind::Mechanical;
            }
        };
        if gear.front_drive_fraction > 0.01
            || self.lsd_front_initial > 0.0
            || self.lsd_front_accel > 0.0
            || self.lsd_front_decel > 0.0
        {
            tune_diff(
                &mut gear.front_diff,
                self.lsd_front_initial,
                self.lsd_front_accel,
                self.lsd_front_decel,
            );
        }
        if gear.front_drive_fraction < 0.99
            || self.lsd_rear_initial > 0.0
            || self.lsd_rear_accel > 0.0
            || self.lsd_rear_decel > 0.0
        {
            tune_diff(
                &mut gear.rear_diff,
                self.lsd_rear_initial,
                self.lsd_rear_accel,
                self.lsd_rear_decel,
            );
        }
        if gear.is_awd() {
            let frac = (self.awd_front_pct.clamp(10.0, 50.0)) / 100.0;
            gear.front_drive_fraction = frac;
            if let Some(awd) = gear.awd_control.as_mut() {
                awd.front_default = frac;
                awd.front_min = awd.front_min.min(frac);
                awd.front_max = awd.front_max.max(frac);
            } else {
                gear.awd_control = Some(AwdControlSpec {
                    awd_type: 2,
                    front_min: frac.min(0.10),
                    front_max: frac.max(0.50),
                    front_default: frac,
                });
            }
        }
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct RunningGear {
    #[serde(skip)]
    pub forza: Option<crate::forza::Handling>,
    pub source: &'static str,
    pub length_m: f64,
    pub width_m: f64,
    /// Nominal overall vehicle height as defined by the selected source (metres).
    pub height_m: Option<f64>,
    pub height_source: Option<&'static str>,
    pub visible_width_m: f64,
    pub wheelbase_m: f64,
    /// Front bumper-to-axle share of the total front and rear overhang.
    pub front_overhang_fraction: Option<f64>,
    pub front_overhang_source: Option<&'static str>,
    /// Nominal front wheel-center spacing. Absent when the selected sources omit it.
    pub front_track_m: Option<f64>,
    pub rear_track_m: f64,
    /// Maximum virtual front axle-center steering angle in radians.
    pub steering_lock_rad: f64,
    /// Optional speed-sensitive rear-axle steering law.
    pub rear_steering: Option<RearSteering>,
    pub mass_kg: f64,
    pub is_motorcycle: bool,
    pub motorcycle_fuel_l: f64,
    pub motorcycle_fluids_and_battery_kg: f64,
    pub front_weight: f64,
    pub cg_height_m: f64,
    pub front_drive_fraction: f64,
    /// Fixed-reduction electric traction, including fuel-cell-powered motors.
    pub electric_drive: bool,
    /// An explicitly configured continuously variable forward Drive range.
    pub cvt: Option<CvtRange>,
    /// Combined forward tractive limit for a Toyota power-split driveline.
    pub hybrid: Option<&'static crate::hybrid::HybridEnvelope>,
    pub power_kw: f64,
    pub power_rpm: f64,
    pub torque_nm: f64,
    pub torque_curve: &'static [[f64; 2]],
    pub torque_rpm: f64,
    pub redline_rpm: f64,
    pub gears: [f64; 8],
    pub gear_count: usize,
    pub final_drive: f64,
    /// Additional in-series reduction or an alternate output-shaft final drive.
    pub gearset_reduction: Option<GearsetReduction>,
    /// Mechanical ratio before the final drive. Zero represents no powered reverse.
    /// Power-split hybrids use their separate motor envelope in reverse.
    pub reverse_ratio: f64,
    pub lift_area_m2: f64,
    /// Front and rear lift coefficient × area in m², positive toward the road.
    pub axle_lift_area_m2: Option<[f64; 2]>,
    pub tire_radius_m: f64,
    pub drag_area_m2: f64,
    pub rolling_coeff: f64,
    pub road_load: Option<[f64; 3]>,
    /// Forward road speed at which the factory governor cuts propulsion, in m/s.
    pub governed_speed_mps: Option<f64>,
    pub tire_mu: f64,
    /// Effective pavement service-braking coefficient fitted to a straight stop.
    pub service_brake_mu: Option<f64>,
    /// Stock forward-axis brake force ceilings in N: front, rear and rear parking brake.
    pub brake_force_caps_n: Option<[f64; 3]>,
    /// Lateral peak coefficient, with the longitudinal coefficient as fallback.
    pub lateral_mu: Option<f64>,
    /// Front and rear load-normalized lateral force slopes in rad⁻¹.
    pub cornering_stiffness_per_load: [f64; 2],
    /// Optional explicit per-axle suspension springs, dampers, ARBs, camber, and toe.
    pub suspension: Option<SuspensionSpec>,
    /// Optional explicit front/rear tire geometry and surface response multipliers.
    pub tires: Option<TireSpec>,
    /// Front and rear axle differentials (Open, Helical, Mechanical, Viscous, ActiveYaw).
    pub front_diff: AxleDiffSpec,
    pub rear_diff: AxleDiffSpec,
    /// Optional dynamic AWD center torque-distribution controller (ATTESA E-TS, ACD, VCD).
    pub awd_control: Option<AwdControlSpec>,
    /// Optional turbocharger boost spool and lag parameters.
    pub turbo: Option<TurboSpec>,
    /// Optional rotating wheel/flywheel inertia and per-car engine braking scale.
    pub drivetrain_inertia: Option<DrivetrainInertiaSpec>,
    /// Per-axle ABS availability `[front, rear]`.
    pub abs_enabled: [bool; 2],
    /// Player-selectable electronic driver assists (`TCS`, `ASM`, `ABS` override).
    pub assists: DriverAssists,
    /// Speed-deployed rear active-wing downforce area in m² (above 100 km/h).
    pub active_wing_rear_area_m2: f64,
    /// Ground-effect fan suction downforce in N (e.g., Chaparral 2J).
    pub fan_downforce_n: f64,
    /// Mass-concentration yaw inertia multiplier relative to a uniform rectangle (default 1.0).
    pub yaw_inertia_scale: f64,
    pub drive_efficiency: f64,
    pub shift_time_s: f64,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct Fields {
    length_m: Option<f64>,
    width_m: Option<f64>,
    height_m: Option<f64>,
    height_source: Option<String>,
    width_with_mirrors_m: Option<f64>,
    wheelbase_m: Option<f64>,
    front_overhang_fraction: Option<f64>,
    front_overhang_source: Option<String>,
    front_track_m: Option<f64>,
    rear_track_m: Option<f64>,
    steering_lock_rad: Option<f64>,
    rear_steering: Option<RearSteering>,
    mass_kg: Option<f64>,
    motorcycle_fuel_l: Option<f64>,
    motorcycle_fluids_and_battery_kg: Option<f64>,
    front_weight: Option<f64>,
    cg_height_m: Option<f64>,
    front_drive_fraction: Option<f64>,
    electric_drive: Option<bool>,
    cvt: Option<CvtRange>,
    power_kw: Option<f64>,
    power_rpm: Option<f64>,
    torque_nm: Option<f64>,
    torque_curve: Option<Vec<[f64; 2]>>,
    torque_rpm: Option<f64>,
    redline_rpm: Option<f64>,
    gears: Option<Vec<f64>>,
    gear_count: Option<usize>,
    final_drive: Option<f64>,
    gearset_reduction: Option<GearsetReduction>,
    reverse_ratio: Option<f64>,
    lift_area_m2: Option<f64>,
    axle_lift_area_m2: Option<[f64; 2]>,
    tire_radius_m: Option<f64>,
    road_load: Option<[f64; 3]>,
    governed_speed_mps: Option<f64>,
    drag_area_m2: Option<f64>,
    tire_mu: Option<f64>,
    service_brake_mu: Option<f64>,
    front_brake_torque_nm: Option<f64>,
    rear_brake_torque_nm: Option<f64>,
    handbrake_torque_nm: Option<f64>,
    front_tire_radius_m: Option<f64>,
    rear_tire_radius_m: Option<f64>,
    lateral_mu: Option<f64>,
    suspension: Option<SuspensionSpec>,
    tires: Option<TireSpec>,
    front_diff: Option<AxleDiffSpec>,
    rear_diff: Option<AxleDiffSpec>,
    awd_control: Option<AwdControlSpec>,
    turbo: Option<TurboSpec>,
    drivetrain_inertia: Option<DrivetrainInertiaSpec>,
    abs_enabled: Option<[bool; 2]>,
    active_wing_rear_area_m2: Option<f64>,
    fan_downforce_n: Option<f64>,
    yaw_inertia_scale: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct Profile {
    source: String,
    #[serde(flatten)]
    values: Fields,
    #[serde(default)]
    estimated: Fields,
}

type Profiles = HashMap<String, Profile>;

fn mc3_drivetrains() -> &'static HashMap<String, Fields> {
    static DRIVETRAINS: OnceLock<HashMap<String, Fields>> = OnceLock::new();
    DRIVETRAINS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/mc3_drivetrain.json"))
            .expect("MC3 native drivetrain types")
    })
}

fn donor() -> &'static Profiles {
    static PROFILES: OnceLock<Profiles> = OnceLock::new();
    PROFILES.get_or_init(|| {
        let mut rows: Profiles =
            serde_json::from_str(include_str!("../../../assets/gt_stock.json"))
                .expect("Gran Turismo specifications");
        let additional: Profiles =
            serde_json::from_str(include_str!("../../../assets/additional_stock.json"))
                .expect("additional vehicle specifications");
        rows.extend(additional);
        rows
    })
}

#[derive(Debug, Deserialize)]
struct MeshGeometry {
    length_m: f64,
    visible_width_m: f64,
    body_width_no_mirrors_m: f64,
    height_m: f64,
    front_tire_radius_3d_m: Option<f64>,
    rear_tire_radius_3d_m: Option<f64>,
    front_tire_width_3d_m: Option<f64>,
    rear_tire_width_3d_m: Option<f64>,
}

fn mesh_geometries() -> &'static HashMap<String, MeshGeometry> {
    static GEOMS: OnceLock<HashMap<String, MeshGeometry>> = OnceLock::new();
    GEOMS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/cars/mesh_geometry.json"))
            .expect("3D mesh geometry manifest")
    })
}

#[derive(Debug, Deserialize)]
struct TwinMember {
    car_id: String,
    is_canonical: bool,
}

#[derive(Debug, Deserialize)]
struct TwinFamily {
    canonical_id: String,
    members: Vec<TwinMember>,
}

#[derive(Debug, Deserialize)]
struct CanonicalTwinsManifest {
    families: Vec<TwinFamily>,
}

fn canonical_twin_map() -> &'static HashMap<String, String> {
    static TWINS: OnceLock<HashMap<String, String>> = OnceLock::new();
    TWINS.get_or_init(|| {
        let manifest: CanonicalTwinsManifest =
            serde_json::from_str(include_str!("../../../assets/cars/canonical_twins.json"))
                .expect("canonical twins manifest");
        let mut map = HashMap::new();
        for fam in manifest.families {
            for member in fam.members {
                if !member.is_canonical {
                    map.insert(member.car_id, fam.canonical_id.clone());
                }
            }
        }
        map
    })
}

#[derive(Debug, Deserialize)]
struct DrivetrainDefaults {
    front_weight: f64,
    front_hz: f64,
    rear_hz: f64,
    ride_height_front_m: f64,
    ride_height_rear_m: f64,
}

#[derive(Debug, Deserialize)]
struct PerGameCalibration {
    power_kw_scale: f64,
    drag_area_scale: f64,
    tire_mu_scale: f64,
    mass_kg_scale: f64,
}

#[derive(Debug, Deserialize)]
struct CalibrationModel {
    gt4_frontal_drag_coeff: f64,
    suv_pickup_ride_height_m: f64,
    drivetrain_defaults: HashMap<String, DrivetrainDefaults>,
    per_game: HashMap<String, PerGameCalibration>,
}

fn calibration_model() -> &'static CalibrationModel {
    static CAL: OnceLock<CalibrationModel> = OnceLock::new();
    CAL.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/cars/calibration_model.json"))
            .expect("cross-game calibration model")
    })
}

struct DonorFieldFlags {
    has_spec_length: bool,
    has_spec_width: bool,
    has_spec_mass: bool,
    has_spec_front_weight: bool,
    has_spec_drag: bool,
    has_spec_torque: bool,
}

fn field_is_present<T>(row: &Profile, pick: impl Fn(&Fields) -> Option<&T>) -> bool {
    pick(&row.values).is_some() || pick(&row.estimated).is_some()
}

impl Fields {
    pub(crate) fn valid_forza(&self) -> bool {
        self.gears
            .as_ref()
            .is_some_and(|g| (1..=8).contains(&g.len()) && g.iter().all(|v| *v > 0.))
            && self
                .torque_curve
                .as_ref()
                .is_some_and(|c| c.len() >= 2 && c.windows(2).all(|w| w[1][0] > w[0][0]))
            && [
                self.mass_kg,
                self.wheelbase_m,
                self.power_kw,
                self.redline_rpm,
                self.final_drive,
                self.tire_radius_m,
            ]
            .iter()
            .all(|v| v.is_some_and(|v| v > 0.))
    }
}

impl RunningGear {
    fn assemble_raw(car: &CarModelSpec) -> (Self, DonorFieldFlags) {
        let catalog = mc3_handling_catalog();
        let mc3 = catalog.by_mc3_code(&car.code);
        let donor_handling = catalog.handling_for_car(car);
        let mut v = Self {
            forza: None,
            source: if mc3.is_some() {
                "MC3 game data + estimates"
            } else {
                "Class estimate"
            },
            length_m: car.length_m,
            width_m: car.width_m,
            height_m: None,
            height_source: None,
            visible_width_m: car.width_m,
            mass_kg: donor_handling.mass_kg,
            is_motorcycle: car.is_bike(),
            motorcycle_fuel_l: 0.0,
            motorcycle_fluids_and_battery_kg: 0.0,
            wheelbase_m: car.length_m * 0.60,
            front_overhang_fraction: None,
            front_overhang_source: None,
            front_track_m: None,
            rear_track_m: 0.0,
            steering_lock_rad: mc3.map_or(crate::dynamics::STEER_LIMIT_RAD, |row| {
                (0.42 + 0.08 * row.turn_const).clamp(0.36, 0.62)
            }),
            rear_steering: None,
            front_weight: 0.52,
            cg_height_m: 0.50,
            front_drive_fraction: mc3_drivetrains()
                .get(&car.id)
                .and_then(|config| config.front_drive_fraction)
                .unwrap_or(0.0),
            electric_drive: false,
            cvt: None,
            hybrid: crate::hybrid::for_catalog_id(&car.id),
            power_kw: donor_handling.hp_base * 0.745699872,
            power_rpm: donor_handling.opt_rpm.max(1500.),
            torque_nm: 0.0,
            torque_curve: &[],
            torque_rpm: 0.0,
            redline_rpm: mc3.map_or(0.0, |row| row.max_rpm),
            gears: [0.; 8],
            gear_count: donor_handling.num_gears.clamp(1, 8) as usize,
            final_drive: 3.70,
            gearset_reduction: None,
            reverse_ratio: -1.0,
            lift_area_m2: mc3.map_or(0.0, |row| {
                ((row.downforce - 0.825).max(0.0) * 0.45).clamp(0.0, 0.30)
            }),
            axle_lift_area_m2: None,
            tire_radius_m: 0.32,
            drag_area_m2: mc3.map_or(0.66 * car.width_m / 1.8, |row| {
                if car.is_bike() {
                    (0.42 + 0.25 * row.drag).clamp(0.42, 0.78)
                } else {
                    (row.drag * 3.1).clamp(0.45, 1.15)
                }
            }),
            rolling_coeff: 0.013,
            road_load: None,
            governed_speed_mps: None,
            tire_mu: mc3.map_or(1.0, |row| (row.friction_mult / 0.85).clamp(0.85, 1.35)),
            service_brake_mu: mc3.map(|row| (row.brake_decel / 9.81 * 0.68).clamp(0.82, 1.30)),
            brake_force_caps_n: None,
            lateral_mu: None,
            cornering_stiffness_per_load: [9.0; 2],
            suspension: None,
            tires: None,
            front_diff: AxleDiffSpec::default(),
            rear_diff: AxleDiffSpec::default(),
            awd_control: None,
            turbo: None,
            drivetrain_inertia: None,
            abs_enabled: [true, true],
            assists: DriverAssists::default(),
            active_wing_rear_area_m2: 0.0,
            fan_downforce_n: 0.0,
            yaw_inertia_scale: mc3.map_or(1.0, |row| {
                (1.15 - 0.16 * (row.yaw_damp - 1.2)).clamp(0.65, 1.35)
            }),
            drive_efficiency: 0.90,
            shift_time_s: 0.25,
        };
        let mut flags = DonorFieldFlags {
            has_spec_length: false,
            has_spec_width: false,
            has_spec_mass: mc3.is_some(),
            has_spec_front_weight: false,
            has_spec_drag: false,
            has_spec_torque: false,
        };
        if let Some(row) = donor().get(&car.id) {
            flags.has_spec_length = field_is_present(row, |f| f.length_m.as_ref());
            flags.has_spec_width = field_is_present(row, |f| f.width_m.as_ref());
            flags.has_spec_mass |= field_is_present(row, |f| f.mass_kg.as_ref());
            flags.has_spec_front_weight = field_is_present(row, |f| f.front_weight.as_ref());
            flags.has_spec_drag = field_is_present(row, |f| f.drag_area_m2.as_ref());
            flags.has_spec_torque = field_is_present(row, |f| f.torque_nm.as_ref());
            v.source = &row.source;
            v.overlay(&row.estimated);
            v.overlay(&row.values);
            if let Some(curve) = row
                .values
                .torque_curve
                .as_deref()
                .or(row.estimated.torque_curve.as_deref())
            {
                v.torque_curve = curve;
            }
        }
        if v.is_motorcycle || v.length_m <= v.wheelbase_m {
            v.front_overhang_fraction = None;
            v.front_overhang_source = None;
        }
        if v.redline_rpm <= 0.0 {
            v.redline_rpm = (1.08 * v.power_rpm).max(v.torque_rpm);
        }
        v.electric_drive &= v.gear_count == 1;
        if v.electric_drive {
            v.cvt = None;
        } else if let Some(cvt) = v.cvt {
            // The fixed gear slot is the launch ratio. Drive uses the live CVT ratio.
            v.gear_count = 1;
            v.gears = [0.0; 8];
            v.gears[0] = cvt.max_ratio;
        }
        let power_to_torque = v.power_kw * (30_000.0 / std::f64::consts::PI);
        if v.torque_nm <= 0.0 {
            v.torque_nm = 1.12 * power_to_torque / v.power_rpm;
        }
        if v.electric_drive && v.torque_curve.is_empty() {
            // Preserve the class torque and power ceilings when no motor map is
            // available. Their intersection sets the estimated base speed.
            v.power_rpm = (power_to_torque / v.torque_nm).min(v.redline_rpm);
            v.torque_rpm = 0.0;
        } else if !v.electric_drive && v.torque_rpm <= 0.0 {
            v.torque_rpm = 0.72 * v.power_rpm;
        }
        if v.gears[0] == 0.0 {
            for (i, ratio) in v.gears[..v.gear_count].iter_mut().enumerate() {
                let fraction = i as f64 / (v.gear_count - 1).max(1) as f64;
                *ratio = 3.5 * (0.80_f64 / 3.5).powf(fraction);
            }
        }
        if !v.is_motorcycle && v.rear_track_m <= 0.0 {
            v.rear_track_m = 0.86 * v.width_m;
        }
        if v.is_motorcycle {
            v.reverse_ratio = 0.0;
        } else if v.reverse_ratio < 0.0 {
            v.reverse_ratio = v.gears[0];
        }
        (v, flags)
    }

    #[cfg(test)]
    pub(crate) fn for_model_raw(car: &CarModelSpec) -> Self {
        Self::assemble_raw(car).0
    }

    fn apply_mesh_geometry(&mut self, car: &CarModelSpec, flags: &DonorFieldFlags, cal: &CalibrationModel) {
        let Some(mg) = mesh_geometries().get(&car.id) else {
            return;
        };
        if !self.is_motorcycle {
            if !flags.has_spec_length && mg.length_m.is_finite() && mg.length_m > 1.0 {
                self.length_m = mg.length_m;
            }
            if !flags.has_spec_width {
                if mg.body_width_no_mirrors_m.is_finite() && mg.body_width_no_mirrors_m > 0.5 {
                    self.width_m = mg.body_width_no_mirrors_m;
                }
                if mg.visible_width_m.is_finite() && mg.visible_width_m >= self.width_m {
                    self.visible_width_m = mg.visible_width_m;
                }
            }
            if self.height_m.is_none() && mg.height_m.is_finite() && mg.height_m > 0.3 {
                self.height_m = Some(mg.height_m);
                self.height_source = Some("donor 3D mesh bounds");
            }
            if self.tires.is_none()
                && let (Some(rf), Some(rr), Some(wf), Some(wr)) = (
                    mg.front_tire_radius_3d_m,
                    mg.rear_tire_radius_3d_m,
                    mg.front_tire_width_3d_m,
                    mg.rear_tire_width_3d_m,
                )
                && (0.15..=0.55).contains(&rf)
                && (0.15..=0.55).contains(&rr)
                && (0.10..=0.45).contains(&wf)
                && (0.10..=0.45).contains(&wr)
            {
                let spec = TireSpec {
                    front_width_m: wf,
                    rear_width_m: wr,
                    front_radius_m: rf,
                    rear_radius_m: rr,
                    wet_grip_scale: 0.80,
                    grass_grip_scale: 0.53,
                };
                if spec.is_valid() {
                    self.tires = Some(spec);
                    self.tire_radius_m = if self.front_drive_fraction > 0.5 { rf } else { rr };
                }
            }
            if !flags.has_spec_drag && self.width_m > 0.3 {
                let h = self.effective_height_m();
                if h > 0.3 {
                    self.drag_area_m2 = cal.gt4_frontal_drag_coeff * self.width_m * h;
                }
            }
            if !flags.has_spec_width && donor().get(&car.id).and_then(|d| d.values.rear_track_m.or(d.estimated.rear_track_m)).is_none() {
                self.rear_track_m = 0.86 * self.width_m;
            }
        }
    }

    fn apply_calibration(&mut self, car: &CarModelSpec, flags: &DonorFieldFlags, cal: &CalibrationModel) {
        if let Some(pg) = cal.per_game.get(&car.game) {
            if pg.power_kw_scale.is_finite() && (pg.power_kw_scale - 1.0).abs() > 1e-6 {
                self.power_kw *= pg.power_kw_scale;
                if self.torque_curve.is_empty() {
                    if flags.has_spec_torque {
                        self.torque_nm *= pg.power_kw_scale;
                    } else if !self.electric_drive && self.power_rpm > 0.0 {
                        let p2t = self.power_kw * (30_000.0 / std::f64::consts::PI);
                        self.torque_nm = 1.12 * p2t / self.power_rpm;
                    }
                }
            }
            if !self.is_motorcycle && !flags.has_spec_drag && pg.drag_area_scale.is_finite() {
                self.drag_area_m2 *= pg.drag_area_scale;
            }
            if pg.tire_mu_scale.is_finite() {
                self.tire_mu *= pg.tire_mu_scale;
            }
            if !self.is_motorcycle && pg.mass_kg_scale.is_finite() {
                self.mass_kg *= pg.mass_kg_scale;
            }
        }
        if !self.is_motorcycle {
            let dt_key = if self.front_drive_fraction >= 0.85 {
                "fwd"
            } else if self.front_drive_fraction <= 0.15 {
                "rwd"
            } else {
                "awd"
            };
            if let Some(dd) = cal.drivetrain_defaults.get(dt_key) {
                if !flags.has_spec_front_weight {
                    self.front_weight = dd.front_weight;
                }
                if self.suspension.is_none() {
                    let is_suv_or_pickup = matches!(car.vehicle_class.as_str(), "suv" | "pickup")
                        || (self.effective_height_m() > 1.65 && self.width_m > 1.85);
                    let rh_f = if is_suv_or_pickup { cal.suv_pickup_ride_height_m } else { dd.ride_height_front_m };
                    let rh_r = if is_suv_or_pickup { cal.suv_pickup_ride_height_m } else { dd.ride_height_rear_m };
                    let m = self.operating_mass_kg().max(200.0);
                    let fw = self.front_weight.clamp(0.25, 0.75);
                    let wf = std::f64::consts::TAU * dd.front_hz;
                    let wr = std::f64::consts::TAU * dd.rear_hz;
                    let spec = SuspensionSpec {
                        front_spring_rate_n_m: 0.5 * m * fw * wf * wf,
                        rear_spring_rate_n_m: 0.5 * m * (1.0 - fw) * wr * wr,
                        front_stabilizer: 1.0,
                        rear_stabilizer: 1.0,
                        damper_bound_front: 2.0,
                        damper_rebound_front: 3.0,
                        damper_bound_rear: 2.0,
                        damper_rebound_rear: 3.0,
                        camber_front_deg: 0.5,
                        camber_rear_deg: 0.5,
                        toe_front_rad: 0.0,
                        toe_rear_rad: 0.0,
                        ride_height_front_m: rh_f,
                        ride_height_rear_m: rh_r,
                    };
                    if spec.is_valid() {
                        self.suspension = Some(spec);
                    }
                }
            }
        }
    }

    pub(crate) fn for_model(car: &CarModelSpec) -> Self {
        let cal = calibration_model();
        let (mut local, flags) = Self::assemble_raw(car);
        if let Some(pack) = crate::forza::pack()
            && let Some(id) = pack.identities.get(&car.id)
        {
            let stock = &pack.profiles[id];
            local.overlay(&stock.fields);
            local.source = "FM4 stock data + estimates";
            local.torque_curve = stock.fields.torque_curve.as_deref().unwrap_or_default();
            local.shift_time_s = stock.shift_s;
            local.drive_efficiency = stock.efficiency;
            local.forza = Some(crate::forza::Handling {
                tire: &pack.compounds[&stock.compound],
                steer_rate: Some(stock.steer_rate),
                steering: Some(stock.steering),
                center: stock.center,
                clutch: stock.clutch,
                first_efficiency: stock.first_efficiency,
                high_speed_brake_mu: stock.high_speed_brake_mu,
                launch_rpm: Some(stock.launch_rpm),
                spin_up: stock.spin_up,
                torque_end_rpm: local
                    .torque_curve
                    .last()
                    .filter(|point| point[1] == 0. && point[0] > local.redline_rpm)
                    .map(|point| point[0]),
                hz: pack.hz,
                aero: pack.aero.as_ref(),
            });
            return local;
        }
        local.apply_mesh_geometry(car, &flags, cal);
        if let Some(canon_id) = canonical_twin_map().get(&car.id)
            && let Some(canon_car) = crate::car_catalog().by_id(canon_id)
            && canon_car.id != car.id
        {
            let mut merged = Self::for_model(canon_car);
            merged.visible_width_m = local.visible_width_m.max(merged.width_m);
            return merged;
        }
        local.apply_calibration(car, &flags, cal);
        if !local.is_motorcycle
            && let Some(pack) = crate::forza::pack()
        {
            local.forza = pack.for_grip(local.tire_mu);
        }
        local
    }

    pub fn exterior_dimensions_label(&self) -> String {
        match self.height_m {
            Some(height) => format!("{:.3} × {:.3} × {height:.3}\u{a0}m", self.length_m, self.width_m),
            None => format!("{:.2} m × {:.2} m", self.length_m, self.width_m),
        }
    }

    /// The vehicle mass used by the solver and contacts, with a nominal rider on bikes.
    pub fn operating_mass_kg(&self) -> f64 {
        if self.is_motorcycle {
            self.mass_kg
                + self.motorcycle_fuel_l * GASOLINE_KG_PER_L
                + self.motorcycle_fluids_and_battery_kg
                + RIDER_MASS_KG
        } else {
            self.mass_kg
        }
    }

    pub fn operating_cg_height_m(&self) -> f64 {
        if self.is_motorcycle {
            let operating_mass = self.operating_mass_kg();
            self.cg_height_m
                + RIDER_MASS_KG / operating_mass * (RIDER_CG_HEIGHT_M - self.cg_height_m)
        } else {
            self.cg_height_m
        }
    }

    /// Planar chassis yaw inertia scaled by layout mass concentration, also used by the contact solver.
    pub fn yaw_inertia_kg_m2(&self) -> f64 {
        let scale = if self.yaw_inertia_scale.is_finite() && self.yaw_inertia_scale > 0.2 {
            self.yaw_inertia_scale
        } else {
            1.0
        };
        scale * self.operating_mass_kg() * (self.length_m.powi(2) + self.width_m.powi(2)) / 12.0
    }

    pub fn effective_suspension(&self) -> SuspensionSpec {
        self.suspension
            .filter(SuspensionSpec::is_valid)
            .unwrap_or_else(|| SuspensionSpec::default_for_chassis(self.operating_mass_kg(), self.front_weight))
    }

    pub fn effective_tires(&self) -> TireSpec {
        self.tires
            .filter(TireSpec::is_valid)
            .unwrap_or_else(|| TireSpec::default_with_radius(self.tire_radius_m))
    }

    pub fn effective_drivetrain_inertia(&self) -> DrivetrainInertiaSpec {
        self.drivetrain_inertia
            .filter(DrivetrainInertiaSpec::is_valid)
            .unwrap_or_default()
    }

    pub fn effective_front_track_m(&self) -> f64 {
        self.front_track_m
            .filter(|t| t.is_finite() && *t > 0.2)
            .unwrap_or(0.86 * self.width_m)
    }

    pub fn effective_height_m(&self) -> f64 {
        self.height_m
            .filter(|h| h.is_finite() && *h > 0.3)
            .unwrap_or(1.35)
    }

    pub fn is_awd(&self) -> bool {
        !self.is_motorcycle
            && (self.awd_control.is_some()
                || (self.front_drive_fraction > 0.05 && self.front_drive_fraction < 0.95))
    }

    /// Signed forward distance from the center of mass to the rectangular body midpoint.
    pub fn body_center_offset_m(&self) -> f64 {
        let Some(front_share) = self.front_overhang_fraction else {
            return 0.0;
        };
        let total_overhang = self.length_m - self.wheelbase_m;
        if self.is_motorcycle || total_overhang <= 0.0 || !(front_share > 0.0 && front_share < 1.0) {
            return 0.0;
        }
        // The rear axle lies front_weight * wheelbase behind the CG, and the
        // bumpers extend past each axle according to the measured overhang share.
        (0.5 - self.front_weight) * self.wheelbase_m + (front_share - 0.5) * total_overhang
    }

    pub fn body_center_m(&self, cg_m: [f64; 2], heading_rad: f64) -> [f64; 2] {
        let offset = self.body_center_offset_m();
        if offset == 0.0 {
            return cg_m;
        }
        let (sin, cos) = heading_rad.sin_cos();
        [cg_m[0] + offset * cos, cg_m[1] + offset * sin]
    }

    /// Nominal front wheel centers in the ground plane, positive then negative body-lateral offset.
    pub fn front_wheel_centers_m(&self, cg_m: [f64; 2], heading_rad: f64) -> Option<[[f64; 2]; 2]> {
        let half_track = 0.5 * self.front_track_m?;
        let front_arm = self.wheelbase_m * (1.0 - self.front_weight);
        let (sin, cos) = heading_rad.sin_cos();
        let axle = [cg_m[0] + front_arm * cos, cg_m[1] + front_arm * sin];
        Some([half_track, -half_track].map(|offset| [axle[0] - offset * sin, axle[1] + offset * cos]))
    }

    /// Ideal no-slip steering with a fixed rear axle, positive then negative body-lateral side.
    pub fn ideal_front_steer_angles_rad(&self, axle_steer_rad: f64) -> Option<[f64; 2]> {
        let half_track_over_wheelbase = 0.5 * self.front_track_m? / self.wheelbase_m;
        let (sin, cos) = axle_steer_rad.sin_cos();
        Some([
            sin.atan2(cos - half_track_over_wheelbase * sin),
            sin.atan2(cos + half_track_over_wheelbase * sin),
        ])
    }

    pub(crate) fn fixed_drive_ratio(&self, gear_index: usize) -> f64 {
        let final_drive = match self.gearset_reduction {
            Some(GearsetReduction {
                layout: GearsetLayout::Series,
                ratio,
            }) => self.final_drive * ratio,
            Some(GearsetReduction {
                layout: GearsetLayout::UpperGears,
                ratio,
            }) if gear_index >= 4 => ratio,
            Some(GearsetReduction {
                layout: GearsetLayout::MiddleGears,
                ratio,
            }) if (2..=3).contains(&gear_index) => ratio,
            _ => self.final_drive,
        };
        self.gears[gear_index] * final_drive
    }

    pub(crate) fn forward_drive_ratio(&self, gear_index: usize, cvt_ratio: Option<f64>) -> f64 {
        cvt_ratio.map_or_else(
            || self.fixed_drive_ratio(gear_index),
            |ratio| ratio * self.final_drive,
        )
    }

    pub(crate) fn reverse_drive_ratio(&self) -> f64 {
        let final_drive = match self.gearset_reduction {
            Some(GearsetReduction {
                layout: GearsetLayout::Series,
                ratio,
            }) => self.final_drive * ratio,
            Some(GearsetReduction { ratio, .. }) => ratio,
            None => self.final_drive,
        };
        self.reverse_ratio * final_drive
    }

    pub(crate) fn has_powered_reverse(&self) -> bool {
        self.reverse_ratio > 0.0 || self.hybrid.is_some()
    }

    fn overlay(&mut self, f: &'static Fields) {
        let cvt = f.cvt.filter(|range| {
            range.min_ratio.is_finite()
                && range.max_ratio.is_finite()
                && range.min_ratio > 0.0
                && range.max_ratio > range.min_ratio
        });
        let fixed_replacement = self.cvt.is_some()
            && cvt.is_none()
            && (f.gears.is_some()
                || f.gear_count.is_some_and(|count| count > 1)
                || f.electric_drive == Some(true)
                || f.gearset_reduction.is_some_and(|model| model.ratio >= 0.5));
        if fixed_replacement {
            self.cvt = None;
        }
        let changes_gearset = fixed_replacement
            || f.final_drive.is_some_and(|ratio| ratio != self.final_drive)
            || f.gear_count.is_some_and(|count| count != self.gear_count)
            || f.gears.as_ref().is_some_and(|ratios| {
                self.gears.get(..self.gear_count) != Some(ratios.as_slice())
            })
            || cvt.is_some();
        if changes_gearset {
            self.gearset_reduction = None;
            // A reverse gear carried over from a different transmission is unknown.
            self.reverse_ratio = -1.0;
        }
        if let Some(reduction) = f.gearset_reduction.filter(|model| model.ratio >= 0.5) {
            self.gearset_reduction = Some(reduction);
        }
        macro_rules! apply {
            ($($field:ident),+) => { $(if let Some(value) = f.$field { self.$field = value; })+ };
        }
        apply!(
            length_m,
            width_m,
            wheelbase_m,
            rear_track_m,
            mass_kg,
            motorcycle_fuel_l,
            motorcycle_fluids_and_battery_kg,
            front_weight,
            cg_height_m,
            front_drive_fraction,
            electric_drive,
            power_kw,
            power_rpm,
            torque_nm,
            torque_rpm,
            redline_rpm,
            final_drive,
            reverse_ratio,
            tire_radius_m,
            drag_area_m2,
            tire_mu
        );
        if let Some(total) = f.lift_area_m2 {
            self.lift_area_m2 = total;
            self.axle_lift_area_m2 = None;
        }
        if let (Some(height), Some(source)) = (f.height_m, f.height_source.as_deref())
            && height.is_finite() && height > 0.0 && !source.trim().is_empty()
        {
            self.height_m = Some(height);
            self.height_source = Some(source);
        }
        if let Some(areas) = f.axle_lift_area_m2 {
            self.lift_area_m2 = areas[0] + areas[1];
            self.axle_lift_area_m2 = Some(areas);
        }
        if let Some(load) = f.road_load {
            self.road_load = Some(load);
        }
        if let Some(front_share) = f.front_overhang_fraction {
            self.front_overhang_fraction =
                (front_share > 0.0 && front_share < 1.0).then_some(front_share);
            self.front_overhang_source = self
                .front_overhang_fraction
                .and(f.front_overhang_source.as_deref());
        }
        if let Some(track) = f.front_track_m.filter(|value| value.is_finite() && *value > 0.0) {
            self.front_track_m = Some(track);
        }
        if let Some(lock) = f
            .steering_lock_rad
            .filter(|lock| *lock > 0.0 && *lock < std::f64::consts::FRAC_PI_2)
        {
            self.steering_lock_rad = lock;
        }
        if let Some(rear) = f.rear_steering.filter(|rear| rear.is_valid()) {
            self.rear_steering = Some(rear);
        }
        if let Some(cvt) = cvt {
            self.cvt = Some(cvt);
        }
        if let Some(speed) = f
            .governed_speed_mps
            .filter(|speed| speed.is_finite() && *speed > 0.0)
        {
            self.governed_speed_mps = Some(speed);
        }
        if let Some(mu) = f.lateral_mu {
            self.lateral_mu = Some(mu);
        }
        if let Some(mu) = f.service_brake_mu.filter(|mu| mu.is_finite() && *mu > 0.0) {
            self.service_brake_mu = Some(mu);
        }
        if let Some(susp) = f.suspension.filter(SuspensionSpec::is_valid) {
            self.suspension = Some(susp);
        }
        if let Some(tires) = f.tires.filter(TireSpec::is_valid) {
            self.tires = Some(tires);
        }
        if let Some(diff) = f.front_diff.filter(AxleDiffSpec::is_valid) {
            self.front_diff = diff;
        }
        if let Some(diff) = f.rear_diff.filter(AxleDiffSpec::is_valid) {
            self.rear_diff = diff;
        }
        if let Some(awd) = f.awd_control.filter(AwdControlSpec::is_valid) {
            self.awd_control = Some(awd);
        }
        if let Some(turbo) = f.turbo.filter(TurboSpec::is_valid) {
            self.turbo = Some(turbo);
        }
        if let Some(inertia) = f.drivetrain_inertia.filter(DrivetrainInertiaSpec::is_valid) {
            self.drivetrain_inertia = Some(inertia);
        }
        if let Some(abs) = f.abs_enabled {
            self.abs_enabled = abs;
        }
        if let Some(area) = f
            .active_wing_rear_area_m2
            .filter(|v| v.is_finite() && *v >= 0.0)
        {
            self.active_wing_rear_area_m2 = area;
        }
        if let Some(fan) = f.fan_downforce_n.filter(|v| v.is_finite() && *v >= 0.0) {
            self.fan_downforce_n = fan;
        }
        if let Some(scale) = f
            .yaw_inertia_scale
            .filter(|v| v.is_finite() && (0.4..=1.5).contains(v))
        {
            self.yaw_inertia_scale = scale;
        }
        if !self.is_motorcycle
            && let (Some(front), Some(rear), Some(parking), Some(front_radius), Some(rear_radius)) = (
                f.front_brake_torque_nm,
                f.rear_brake_torque_nm,
                f.handbrake_torque_nm,
                f.front_tire_radius_m,
                f.rear_tire_radius_m,
            )
            && [front, rear, parking, front_radius, rear_radius]
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
        {
            // A qualified row describes two wheels on each axle. Radius and
            // brake torque come from the same source and construction.
            let caps = [
                2.0 * front / front_radius,
                2.0 * rear / rear_radius,
                2.0 * parking / rear_radius,
            ];
            if caps.iter().all(|cap| cap.is_finite()) && (caps[0] + caps[1]).is_finite() {
                self.brake_force_caps_n = Some(caps);
            }
        }
        if f.power_kw.is_some()
            || f.torque_nm.is_some()
            || f.power_rpm.is_some()
            || f.torque_rpm.is_some()
        {
            self.torque_curve = &[];
        }
        if let Some(w) = f.width_with_mirrors_m.or(f.width_m) {
            self.visible_width_m = w;
        }
        if let Some(count) = f.gear_count {
            if count != self.gear_count {
                self.gears = [0.; 8];
            }
            self.gear_count = count;
        }
        if let Some(ratios) = &f.gears {
            self.gear_count = ratios.len();
            self.gears[..ratios.len()].copy_from_slice(ratios);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car_catalog;

    #[test]
    fn exterior_height_needs_a_source_and_only_changes_the_body_dimensions() {
        let mut gear = car_catalog()
            .by_id("gran-turismo-4/gt4_mazd0013")
            .unwrap()
            .running_gear();
        let initial = gear;
        for (height, source) in [
            (Some(1.32), None),
            (None, Some("dimension sheet")),
            (Some(1.32), Some(" ")),
            (Some(0.0), Some("dimension sheet")),
            (Some(f64::NAN), Some("dimension sheet")),
        ] {
            gear.overlay(Box::leak(Box::new(Fields {
                height_m: height,
                height_source: source.map(str::to_owned),
                ..Fields::default()
            })));
            assert_eq!((gear.height_m, gear.height_source), (initial.height_m, initial.height_source));
        }
        gear.overlay(Box::leak(Box::new(Fields {
            height_m: Some(1.32),
            height_source: Some("dimension sheet".into()),
            ..Fields::default()
        })));
        assert_eq!((gear.height_m, gear.height_source), (Some(1.32), Some("dimension sheet")));
        assert!(gear.exterior_dimensions_label().ends_with("× 1.320\u{a0}m"));
        assert_eq!(gear.operating_cg_height_m(), initial.operating_cg_height_m());
        assert_eq!(gear.yaw_inertia_kg_m2(), initial.yaw_inertia_kg_m2());
        assert_eq!(gear.drag_area_m2, initial.drag_area_m2);
        gear.height_m = None;
        assert_eq!(gear.exterior_dimensions_label().matches('×').count(), 1);
    }

    #[test]
    fn sourced_body_reach_is_measured_from_the_same_cg_as_wheel_and_steering_geometry() {
        let mut gear = car_catalog()
            .by_id("gran-turismo/gt_simulation_ccrcn")
            .unwrap()
            .running_gear();
        gear.front_overhang_fraction = None;
        gear.length_m = 4.535;
        gear.wheelbase_m = 2.444;
        gear.front_weight = 0.52;
        let cg = [12.0, -3.0];
        assert_eq!(gear.body_center_m(cg, 0.4), cg);
        let before = gear.front_wheel_centers_m(cg, std::f64::consts::FRAC_PI_2);
        let steer_before = gear.ideal_front_steer_angles_rad(0.3);

        // Chevrolet L104 and L105, with the existing modeled axle load.
        gear.front_overhang_fraction = Some(1.056 / (1.056 + 1.035));
        let offset = gear.body_center_offset_m();
        let front = (1.0 - gear.front_weight) * gear.wheelbase_m + 1.056;
        let rear = gear.front_weight * gear.wheelbase_m + 1.035;
        assert!((offset + gear.length_m * 0.5 - front).abs() < 1e-12);
        assert!((gear.length_m * 0.5 - offset - rear).abs() < 1e-12);
        let body = gear.body_center_m(cg, std::f64::consts::FRAC_PI_2);
        assert!((body[0] - cg[0]).abs() < 1e-12);
        assert!((body[1] - cg[1] - offset).abs() < 1e-12);
        assert_eq!(gear.front_wheel_centers_m(cg, std::f64::consts::FRAC_PI_2), before);
        assert_eq!(gear.ideal_front_steer_angles_rad(0.3), steer_before);
        assert_eq!(gear.ideal_front_steer_angles_rad(-0.3), steer_before.map(|x| [-x[1], -x[0]]));

        let track = frankenrace_runtimes::ffi::c_build_track();
        let mut centered = crate::physics::create_car(&track, crate::CAR_DEFS[0], 0);
        centered.throttle = 0.8;
        centered.steer = 0.2;
        let mut shifted = centered.clone();
        let mut legacy = gear;
        legacy.front_overhang_fraction = None;
        for _ in 0..120 {
            crate::dynamics::advance(&mut centered, &legacy, 1.0, false, 0.0, f64::INFINITY, 1.0 / 120.0);
            crate::dynamics::advance(&mut shifted, &gear, 1.0, false, 0.0, f64::INFINITY, 1.0 / 120.0);
        }
        assert_eq!((centered.x, centered.y, centered.angle, centered.vx, centered.vy, centered.wheel_angle),
                   (shifted.x, shifted.y, shifted.angle, shifted.vx, shifted.vy, shifted.wheel_angle));

        gear.front_overhang_fraction = Some(0.5);
        assert!((gear.body_center_offset_m() - (0.5 - gear.front_weight) * gear.wheelbase_m).abs() < 1e-12);
        gear.front_overhang_fraction = Some(1.0);
        assert_eq!(gear.body_center_offset_m(), 0.0);
        gear.front_overhang_fraction = Some(0.5);
        gear.length_m = gear.wheelbase_m;
        assert_eq!(gear.body_center_offset_m(), 0.0);
    }

    #[test]
    fn sourced_front_track_resolves_both_wheels_and_mirrored_steer() {
        let mut gear = RunningGear::for_model_raw(
            car_catalog().by_id("midnight-club-3-remix/mc3_vp_350z_04").unwrap(),
        );
        assert_eq!(gear.front_track_m, Some(1.537141));
        let start = [12.0, -3.0];
        let [positive, negative] = gear.front_wheel_centers_m(start, std::f64::consts::FRAC_PI_2).unwrap();
        let front_arm = (1.0 - gear.front_weight) * gear.wheelbase_m;
        assert!((positive[0] - (12.0 - 1.537141 / 2.0)).abs() < 1e-12);
        assert!((negative[0] - (12.0 + 1.537141 / 2.0)).abs() < 1e-12);
        assert!((positive[1] - (-3.0 + front_arm)).abs() < 1e-12);
        assert_eq!(gear.ideal_front_steer_angles_rad(0.0), Some([0.0, 0.0]));
        let [inside, outside] = gear.ideal_front_steer_angles_rad(gear.steering_lock_rad).unwrap();
        assert!(inside > gear.steering_lock_rad && outside < gear.steering_lock_rad);
        assert!(inside.to_degrees() > 28.0 && outside.to_degrees() > 22.0);
        assert_eq!(gear.ideal_front_steer_angles_rad(-gear.steering_lock_rad), Some([-outside, -inside]));

        gear.front_track_m = None;
        assert!(gear.front_wheel_centers_m(start, 0.0).is_none());
        assert!(gear.ideal_front_steer_angles_rad(0.0).is_none());
    }

    #[test]
    fn operating_mass_includes_a_rider_for_all_motorcycle_classes() {
        let catalog = car_catalog();
        for id in [
            "midnight-club-los-angeles/mcla_vpd_duc_1098_07",
            "midnight-club-3-remix/mc3_vp_kwz_cop_98",
            "midnight-club-3-remix/mc3_vp_cuevito_99",
            "midnight-club-3-remix/mc3_vp_delegance_03",
            "midnight-club-3-remix/mc3_vp_skully_01",
        ] {
            let mut bike = catalog.by_id(id).unwrap().running_gear();
            bike.mass_kg = 200.0;
            bike.motorcycle_fuel_l = 10.0;
            bike.motorcycle_fluids_and_battery_kg = 3.0;
            assert_eq!(bike.reverse_ratio, 0.0);
            assert!((bike.operating_mass_kg() - 285.4).abs() < 1e-9);
        }
        let car = catalog
            .by_id("gran-turismo-4/gt4_mazd0013")
            .unwrap()
            .running_gear();
        assert_eq!(car.operating_mass_kg(), car.mass_kg);
    }

    #[test]
    fn every_profile_resolves_to_a_driveable_catalog_entry() {
        let catalog = car_catalog();
        for id in donor().keys().chain(mc3_drivetrains().keys()) {
            assert!(catalog.by_id(id).is_some(), "unknown catalog ID {id}");
        }
        for car in &catalog.cars {
            let v = car.running_gear();
            let positive = [
                v.length_m,
                v.width_m,
                v.wheelbase_m,
                v.mass_kg,
                v.power_kw,
                v.power_rpm,
                v.torque_nm,
                v.redline_rpm,
                v.tire_radius_m,
                v.final_drive,
            ];
            assert!(
                positive.iter().all(|x| x.is_finite() && *x > 0.),
                "{}",
                car.id
            );
            assert!((0.0..=1.0).contains(&v.front_drive_fraction));
            assert!((0.0..1.0).contains(&v.front_weight));
            assert!(
                v.torque_rpm.is_finite()
                    && (v.torque_rpm > 0.
                        || ((v.electric_drive || (v.forza.is_some() && v.cvt.is_some()))
                            && v.torque_rpm == 0.)),
                "{}",
                car.id
            );
            assert!((1..=v.gears.len()).contains(&v.gear_count), "{}", car.id);
            assert!(v.reverse_ratio.is_finite() && v.reverse_ratio >= 0.0, "{}", car.id);
            assert!(
                v.gears[..v.gear_count]
                    .iter()
                    .all(|x| x.is_finite() && *x > 0.),
                "{}",
                car.id
            );
            assert!(
                v.torque_curve.windows(2).all(|w| w[0][0] < w[1][0]),
                "{}",
                car.id
            );
            assert!(
                v.torque_curve
                    .iter()
                    .all(|p| p[0].is_finite() && p[1].is_finite() && p[1] >= 0.)
            );
        }
    }

    #[test]
    fn gt4_fixed_gear_conflicts_resolve_in_selected_inputs() {
        let catalog = car_catalog();
        for (id, native, final_drive) in [
            (
                "gran-turismo-4/gt4_fiat0004",
                &[3.8, 2.235, 1.52, 1.156, 0.914][..],
                3.176,
            ),
            (
                "gran-turismo-4/gt4_tvr_0007",
                &[3.73, 2.95, 1.95, 1.34, 1.0][..],
                3.73,
            ),
            (
                "gran-turismo-4/gt4_niss0092",
                &[3.382, 2.013, 1.312, 1.0][..],
                4.111,
            ),
        ] {
            let row = &donor()[id].values;
            assert_eq!(row.gear_count, Some(native.len()), "{id}");
            assert_eq!(row.gears.as_deref(), Some(native), "{id}");
            let active = catalog.by_id(id).unwrap().running_gear();
            assert_eq!(active.gear_count, native.len(), "{id}");
            assert_eq!(&active.gears[..active.gear_count], native, "{id}");
            let top = native.len() - 1;
            assert_eq!(
                active.fixed_drive_ratio(top),
                native[top] * final_drive,
                "{id}"
            );
        }
    }

    #[test]
    fn gt4_native_variator_uses_two_bounds_and_preserves_mechanical_reverse() {
        let levels = [
            ("gt4_hond0029", 0.407, 2.367, 5.777, 4.226),
            ("gt4_mits0013", 0.445, 2.316, 5.219, 2.588),
            ("gt4_mits0014", 0.445, 2.319, 5.219, 2.588),
        ];
        let mut donor_ids: Vec<_> = donor()
            .iter()
            .filter_map(|(id, row)| row.values.cvt.map(|_| id.as_str()))
            .collect();
        donor_ids.sort_unstable();
        assert_eq!(
            donor_ids,
            levels.map(|(code, ..)| format!("gran-turismo-4/{code}"))
        );

        for (code, minimum, maximum, final_drive, reverse) in levels {
            let id = format!("gran-turismo-4/{code}");
            let spec = car_catalog().by_id(&id).unwrap().running_gear();
            let range = spec.cvt.expect("type-1 stock CVT");
            assert_eq!((range.min_ratio, range.max_ratio), (minimum, maximum));
            assert_eq!(spec.gear_count, 1);
            assert_eq!(spec.gears[0], maximum);
            assert_eq!(spec.final_drive, final_drive);
            assert_eq!(spec.reverse_ratio, reverse);
            assert_eq!(spec.reverse_drive_ratio(), reverse * final_drive);
            assert!(spec.hybrid.is_none() && !spec.electric_drive);
        }
    }

    #[test]
    fn explicit_fixed_transmissions_supersede_a_donor_variator() {
        let jazz = car_catalog()
            .by_id("gran-turismo-4/gt4_hond0029")
            .unwrap()
            .running_gear();
        let launch_ratio = jazz.gears[0];
        for electric in [false, true] {
            let mut replacement = jazz;
            replacement.overlay(Box::leak(Box::new(Fields {
                gears: Some(vec![launch_ratio]),
                electric_drive: Some(electric),
                ..Fields::default()
            })));
            assert!(replacement.cvt.is_none());
            assert_eq!(replacement.reverse_ratio, -1.0);
            assert_eq!(replacement.electric_drive, electric);
            assert_eq!(replacement.fixed_drive_ratio(0), launch_ratio * jazz.final_drive);
        }

        let mut metadata = jazz;
        metadata.overlay(Box::leak(Box::new(Fields {
            gear_count: Some(1),
            final_drive: Some(5.8),
            ..Fields::default()
        })));
        assert!(metadata.cvt.is_some());

        let mut drive = jazz;
        drive.overlay(Box::leak(Box::new(Fields {
            cvt: Some(CvtRange { min_ratio: 0.427, max_ratio: 2.561 }),
            gear_count: Some(1),
            gears: Some(vec![2.561]),
            reverse_ratio: Some(2.689),
            ..Fields::default()
        })));
        assert_eq!(drive.cvt.unwrap().max_ratio, 2.561);
        assert_eq!(drive.reverse_ratio, 2.689);
    }

    #[test]
    fn mtrc_uses_the_donor_motor_map_and_fixed_reduction() {
        let catalog = car_catalog();
        let mtrc = catalog
            .by_id("gran-turismo-4/gt4_toyt0030")
            .unwrap()
            .running_gear();
        assert!(mtrc.electric_drive);
        assert_eq!(mtrc.gear_count, 1);
        assert!((mtrc.gears[0] * mtrc.final_drive - 2.968).abs() < 1e-9);
        assert!((mtrc.power_kw - 195.905256).abs() < 1e-6);
        assert_eq!(mtrc.redline_rpm, 7500.0);
        assert_eq!(mtrc.torque_curve.len(), 15);
        assert_eq!(mtrc.torque_curve[0], [0.0, mtrc.torque_nm]);
        assert_eq!(mtrc.torque_rpm, 0.0);
        let nike = catalog
            .by_id("gran-turismo-4/gt4_nike0001")
            .unwrap()
            .running_gear();
        assert!(!nike.electric_drive);
    }

    #[test]
    fn axle_lift_overlays_preserve_signed_moments_until_total_replacement() {
        let mut gear = car_catalog().by_id("gran-turismo-4/gt4_mazd0013").unwrap().running_gear();
        assert!(gear.axle_lift_area_m2.is_some());
        gear.overlay(Box::leak(Box::new(Fields {
            axle_lift_area_m2: Some([0.125, -0.125]),
            ..Fields::default()
        })));
        assert_eq!(gear.axle_lift_area_m2, Some([0.125, -0.125]));
        assert_eq!(gear.lift_area_m2, 0.0);
        gear.overlay(Box::leak(Box::new(Fields {
            lift_area_m2: Some(0.35),
            ..Fields::default()
        })));
        assert_eq!(gear.axle_lift_area_m2, None);
        assert_eq!(gear.lift_area_m2, 0.35);
    }

    #[test]
    fn gearset_overlay_keeps_identical_components_and_replaces_conflicts() {
        let catalog = car_catalog();
        let active: Vec<_> = catalog
            .cars
            .iter()
            .map(|car| (&car.id, car.running_gear()))
            .filter(|(_, gear)| gear.gearset_reduction.is_some())
            .collect();
        assert_eq!(active.iter().filter(|(id, _)| id.starts_with("gran-turismo-4/")).count(), 22);
        for (_, gear) in active {
            assert!((1..gear.gear_count)
                .all(|i| gear.fixed_drive_ratio(i - 1) > gear.fixed_drive_ratio(i)));
        }
        let honda = catalog
            .by_id("gran-turismo-4/gt4_hond0057")
            .unwrap()
            .running_gear();
        let mut matching = honda;
        matching.overlay(Box::leak(Box::new(Fields {
            final_drive: Some(honda.final_drive),
            gears: Some(honda.gears[..honda.gear_count].to_vec()),
            gear_count: Some(honda.gear_count),
            ..Fields::default()
        })));
        assert_eq!(matching.fixed_drive_ratio(5), honda.fixed_drive_ratio(5));
        let mut replacement = honda;
        replacement.overlay(Box::leak(Box::new(Fields {
            final_drive: Some(3.9),
            reverse_ratio: Some(2.7),
            ..Fields::default()
        })));
        assert!(replacement.gearset_reduction.is_none());
        assert_eq!(replacement.fixed_drive_ratio(5), honda.gears[5] * 3.9);
        assert_eq!(replacement.reverse_drive_ratio(), 2.7 * 3.9);
    }

    #[test]
    fn gt4_stock_brake_limits_use_two_wheels_and_their_own_axle_radii() {
        let catalog = car_catalog();
        let enrolled = catalog.cars.iter().filter(|car| {
            car.id.starts_with("gran-turismo-4/") && car.running_gear().brake_force_caps_n.is_some()
        });
        assert_eq!(enrolled.count(), 730);
        let m3 = catalog.by_id("gran-turismo-4/gt4_bmw_0003").unwrap().running_gear();
        let [front, rear, parking] = m3.brake_force_caps_n.unwrap();
        for (actual, expected) in [
            (front, 2.0 * 5879.99951171875 / 0.32309997),
            (rear, 2.0 * 3723.99951171875 / 0.33659998),
            (parking, 2.0 * 5879.99951171875 / 0.33659998),
        ] {
            assert!((actual - expected).abs() < 0.005);
        }
        let viper = catalog.by_id("midnight-club-3-remix/mc3_vp_viper_03").unwrap().running_gear();
        assert_eq!(viper.brake_force_caps_n, None);
        assert!(viper.service_brake_mu.is_some_and(|mu| mu > 0.85));
    }

    #[test]
    fn every_selected_car_launches_and_brakes_with_finite_motion() {
        let mut rt = frankenrace_runtimes::Runtimes::new(None).expect("runtimes");
        let track = rt.build_track();
        let parked = crate::physics::create_car(&track, crate::CAR_DEFS[3], 0);
        for model in &car_catalog().cars {
            let gear = model.running_gear();
            let mut car = parked.clone();
            car.throttle = 1.0;
            for _ in 0..120 {
                crate::dynamics::advance(&mut car, &gear, 1., false, 0., f64::INFINITY, 1. / 60.);
            }
            assert!(
                car.v_fwd > 0. && car.speed.is_finite(),
                "{} launch",
                model.id
            );
            let launch_speed = car.speed;
            car.throttle = 0.;
            car.brake = 1.;
            car.steer = 0.2;
            for _ in 0..60 {
                crate::dynamics::advance(&mut car, &gear, 1., false, 0., f64::INFINITY, 1. / 60.);
            }
            assert!(
                car.speed < launch_speed
                    && car.x.is_finite()
                    && car.y.is_finite()
                    && car.angle.is_finite()
                    && car.dynamics.rpm.is_finite(),
                "{} braking",
                model.id
            );
        }
    }

    #[test]
    fn comparison_cars_use_the_intended_configuration_and_units() {
        let z = RunningGear::for_model_raw(
            car_catalog().by_id("midnight-club-3-remix/mc3_vp_350z_04").unwrap(),
        );
        assert_eq!(z.gear_count, 6);
        assert_eq!(z.gears[0], 3.5);
        assert!((z.mass_kg - 1420.0).abs() < 0.05 && (z.power_kw - 695.0 * 0.745699872).abs() < 0.5);
        let aston = car_catalog()
            .by_id("midnight-club-los-angeles/mcla_vp_am_vantage_07")
            .unwrap();
        let gear = aston.running_gear();
        assert!(gear.width_m <= gear.visible_width_m && gear.visible_width_m <= aston.width_m + 0.01);
        let (x, y) = aston.draw_dimensions();
        let scale = crate::WORLD_UNITS_PER_METER * aston.canvas_m;
        assert!((x / scale * aston.length_m - gear.length_m).abs() < 1e-10);
        assert!((2.0 * y / scale * aston.width_m - gear.visible_width_m).abs() < 1e-10);
        assert!((crate::KMH_PER_UNIT * crate::WORLD_UNITS_PER_METER - 3.6).abs() < 1e-12);
    }

    #[test]
    fn rear_steering_validates_bounds_and_interpolates_phase_symmetrically() {
        let valid = RearSteering {
            max_angle_rad: 5.0_f64.to_radians(),
            counter_phase_end_mps: 10.0 / 3.6,
            crossover_speed_mps: 40.0 / 3.6,
            in_phase_full_mps: 70.0 / 3.6,
        };
        assert!(valid.is_valid());

        for bad in [
            RearSteering { max_angle_rad: 0.0, ..valid },
            RearSteering { max_angle_rad: -0.05, ..valid },
            RearSteering { max_angle_rad: std::f64::consts::FRAC_PI_4, ..valid },
            RearSteering { max_angle_rad: f64::NAN, ..valid },
            RearSteering { counter_phase_end_mps: -1.0, ..valid },
            RearSteering { crossover_speed_mps: valid.counter_phase_end_mps, ..valid },
            RearSteering { in_phase_full_mps: valid.crossover_speed_mps, ..valid },
            RearSteering { in_phase_full_mps: f64::INFINITY, ..valid },
        ] {
            assert!(!bad.is_valid(), "expected invalid rear steering: {bad:?}");
            assert_eq!(bad.rear_angle_rad(0.5, 0.5, 1.0), 0.0);
        }

        // Invalid overlays must be ignored rather than corrupting RunningGear.
        let mut gear = car_catalog()
            .by_id("gran-turismo-4/gt4_toyt0049")
            .unwrap()
            .running_gear();
        let original = gear.rear_steering.expect("ST183 Celica 4WS");
        gear.overlay(Box::leak(Box::new(Fields {
            rear_steering: Some(RearSteering { max_angle_rad: -0.1, ..valid }),
            ..Fields::default()
        })));
        assert_eq!(gear.rear_steering, Some(original));

        // Guard rails on non-finite or non-positive inputs.
        assert_eq!(valid.rear_angle_rad(f64::NAN, 0.5, 1.0), 0.0);
        assert_eq!(valid.rear_angle_rad(0.5, 0.0, 1.0), 0.0);
        assert_eq!(valid.rear_angle_rad(0.5, 0.5, f64::INFINITY), 0.0);

        // Full counter-phase at low speed (including reverse via speed.abs()) and clamping.
        let lock = 0.58;
        assert!((valid.rear_angle_rad(lock, lock, 0.0) + valid.max_angle_rad).abs() < 1e-12);
        assert!((valid.rear_angle_rad(lock * 2.0, lock, -2.0) + valid.max_angle_rad).abs() < 1e-12);
        assert!((valid.rear_angle_rad(-lock, lock, 2.0) - valid.max_angle_rad).abs() < 1e-12);

        // Zero rear angle at crossover; midpoint counter/in-phase; full in-phase above upper knee.
        assert!(valid.rear_angle_rad(lock, lock, valid.crossover_speed_mps).abs() < 1e-12);
        let mid_low = 0.5 * (valid.counter_phase_end_mps + valid.crossover_speed_mps);
        let mid_high = 0.5 * (valid.crossover_speed_mps + valid.in_phase_full_mps);
        assert!((valid.rear_angle_rad(lock, lock, mid_low) + 0.5 * valid.max_angle_rad).abs() < 1e-12);
        assert!((valid.rear_angle_rad(lock, lock, mid_high) - 0.5 * valid.max_angle_rad).abs() < 1e-12);
        assert!((valid.rear_angle_rad(lock, lock, 30.0) - valid.max_angle_rad).abs() < 1e-12);
    }

    #[test]
    fn all_canonical_twins_have_identical_physics() {
        let catalog = car_catalog();
        let manifest: CanonicalTwinsManifest =
            serde_json::from_str(include_str!("../../../assets/cars/canonical_twins.json"))
                .expect("canonical_twins.json");
        let mut pairs_checked = 0usize;
        for fam in manifest.families {
            let canon = catalog.by_id(&fam.canonical_id).unwrap().running_gear();
            for m in fam.members {
                if m.is_canonical {
                    continue;
                }
                let twin = catalog.by_id(&m.car_id).unwrap().running_gear();
                assert_eq!(twin.mass_kg, canon.mass_kg, "{} mass", m.car_id);
                assert_eq!(twin.front_weight, canon.front_weight, "{} fw", m.car_id);
                assert_eq!(twin.cg_height_m, canon.cg_height_m, "{} cg", m.car_id);
                assert_eq!(twin.wheelbase_m, canon.wheelbase_m, "{} wb", m.car_id);
                assert_eq!(twin.front_track_m, canon.front_track_m, "{} ft", m.car_id);
                assert_eq!(twin.rear_track_m, canon.rear_track_m, "{} rt", m.car_id);
                assert_eq!(twin.length_m, canon.length_m, "{} L", m.car_id);
                assert_eq!(twin.width_m, canon.width_m, "{} W", m.car_id);
                assert_eq!(twin.effective_height_m(), canon.effective_height_m(), "{} H", m.car_id);
                assert_eq!(twin.front_drive_fraction, canon.front_drive_fraction, "{} dt", m.car_id);
                assert_eq!(twin.power_kw, canon.power_kw, "{} P", m.car_id);
                assert_eq!(twin.torque_nm, canon.torque_nm, "{} T", m.car_id);
                assert_eq!(twin.redline_rpm, canon.redline_rpm, "{} redline", m.car_id);
                assert_eq!(twin.final_drive, canon.final_drive, "{} fd", m.car_id);
                assert_eq!(twin.gears[..twin.gear_count], canon.gears[..canon.gear_count], "{} gears", m.car_id);
                assert_eq!(twin.drag_area_m2, canon.drag_area_m2, "{} CdA", m.car_id);
                assert_eq!(twin.lift_area_m2, canon.lift_area_m2, "{} ClA", m.car_id);
                assert_eq!(twin.tire_mu, canon.tire_mu, "{} mu", m.car_id);
                assert_eq!(twin.brake_force_caps_n, canon.brake_force_caps_n, "{} brakes", m.car_id);
                assert_eq!(twin.effective_suspension(), canon.effective_suspension(), "{} susp", m.car_id);
                assert_eq!(twin.effective_tires(), canon.effective_tires(), "{} tires", m.car_id);
                pairs_checked += 1;
            }
        }
        assert!(pairs_checked >= 80, "expected >=80 verified twin merges, got {pairs_checked}");
    }

    #[test]
    fn generation_and_body_style_splits_never_merge() {
        let map = canonical_twin_map();
        let catalog = car_catalog();
        // R32 != R33 != R34
        assert_eq!(map.get("gran-turismo/gt_simulation_nr32n").map(String::as_str), Some("gran-turismo-4/gt4_niss0078"));
        assert_eq!(map.get("gran-turismo/gt_simulation_nr33n").map(String::as_str), Some("gran-turismo-4/gt4_niss0069"));
        assert_eq!(map.get("midnight-club-los-angeles/mcla_vp_nsn_skyline_99").map(String::as_str), Some("gran-turismo-4/gt4_niss0046"));
        let r32 = catalog.by_id("gran-turismo/gt_simulation_nr32n").unwrap().running_gear();
        let r34 = catalog.by_id("midnight-club-los-angeles/mcla_vp_nsn_skyline_99").unwrap().running_gear();
        assert_ne!(r32.wheelbase_m, r34.wheelbase_m);
        // Golf IV R32 != Mk5 2008 R32
        assert_eq!(map.get("midnight-club-3-remix/mc3_vp_golfr32_04").map(String::as_str), Some("gran-turismo-4/gt4_vw_0007"));
        assert!(!map.contains_key("midnight-club-los-angeles/mcla_vp_vw_golf_07"));
        // 350Z Coupe != Roadster
        assert_eq!(map.get("midnight-club-3-remix/mc3_vp_350z_04").map(String::as_str), Some("gran-turismo-4/gt4_niss0004"));
        assert_eq!(map.get("midnight-club-los-angeles/mcla_vp_nsn_350z_06").map(String::as_str), Some("gran-turismo-4/gt4_niss0032"));
        assert_ne!(
            catalog.by_id("midnight-club-3-remix/mc3_vp_350z_04").unwrap().running_gear().mass_kg,
            catalog.by_id("midnight-club-los-angeles/mcla_vp_nsn_350z_06").unwrap().running_gear().mass_kg,
        );
    }

    #[test]
    fn mc3_awd_cars_have_nonzero_front_drive_fraction() {
        let catalog = car_catalog();
        #[derive(Deserialize)]
        struct Mc3DtRec {
            native_drivetrain_type: u8,
        }
        let records: HashMap<String, Mc3DtRec> =
            serde_json::from_str(include_str!("../../../assets/mc3_drivetrain.json")).unwrap();
        let awd_ids: Vec<_> = records
            .into_iter()
            .filter(|(_, r)| matches!(r.native_drivetrain_type, 2 | 3))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(awd_ids.len(), 21);
        for id in awd_ids {
            let gear = catalog.by_id(&id).unwrap().running_gear();
            assert!(
                gear.is_awd() && gear.front_drive_fraction > 0.15 && gear.front_drive_fraction < 0.85,
                "{id} fell back to non-AWD ({})",
                gear.front_drive_fraction
            );
        }
    }

    #[test]
    fn mcla_axle_mode_3_awd_cars_have_nonzero_front_drive_fraction() {
        let catalog = car_catalog();
        for id in [
            "midnight-club-los-angeles/mcla_vp_vw_golf_07",
            "midnight-club-los-angeles/mcla_vp_mit_eclipse_99",
        ] {
            let gear = catalog.by_id(id).unwrap().running_gear();
            assert!(
                gear.is_awd() && gear.front_drive_fraction > 0.15 && gear.front_drive_fraction < 0.85,
                "{id} fell back to non-AWD ({})",
                gear.front_drive_fraction
            );
        }
    }

    #[test]
    fn fr2_cars_have_active_brake_force_caps() {
        let catalog = car_catalog();
        for c in catalog.cars.iter().filter(|c| c.game == "ford-racing-2") {
            let gear = c.running_gear();
            let caps = gear.brake_force_caps_n.expect(&c.id);
            assert!(caps.iter().all(|v| v.is_finite() && *v > 500.0), "{}", c.id);
        }
    }

    #[test]
    fn no_car_in_catalog_has_nan_or_unphysical_bounds() {
        let catalog = car_catalog();
        for c in &catalog.cars {
            let g = c.running_gear();
            assert!(g.effective_height_m().is_finite() && g.effective_height_m() > 0.5, "{}", c.id);
            assert!(g.width_m.is_finite() && g.width_m > 0.3 && g.width_m <= g.visible_width_m + 1e-4, "{} W={} vis={}", c.id, g.width_m, g.visible_width_m);
            assert!(g.drag_area_m2.is_finite() && g.drag_area_m2 > 0.1 && g.drag_area_m2 < 3.0, "{}", c.id);
            assert!(g.tire_mu.is_finite() && (0.7..=1.5).contains(&g.tire_mu), "{} mu={}", c.id, g.tire_mu);
            assert!(g.effective_suspension().is_valid(), "{}", c.id);
            assert!(g.effective_tires().is_valid(), "{}", c.id);
        }
    }
}

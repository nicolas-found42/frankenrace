//! Flat, dry vehicle-model benchmarks. Run with --help for the protocol.
#[path = "support/recovery.rs"]
mod recovery;
#[path = "support/vehicle_test_references.rs"]
mod vehicle_test_references;
#[path = "support/vehicle_test_supplemental.rs"]
mod vehicle_test_supplemental;
use vehicle_test_supplemental::{
    NO_SUPPLEMENTAL, RECOVERY_METRICS, Supplemental, SupplementalReference,
};

use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, CarState, WORLD_UNITS_PER_METER, car_catalog,
    dynamics::{STEER_LIMIT_RAD, advance},
    physics::{create_car, norm_angle},
    vehicle::CvtRange,
};
use serde::Serialize;
use std::{
    error::Error,
    f64::consts::{FRAC_PI_2, TAU},
    fs::File,
    io::{BufWriter, Write},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use vehicle_test_references::{
    NISSAN, ONE_FOOT_METRICS, Reference, THREE_MPH_METRICS, additional_reference, reference,
};

const MPH: f64 = 0.44704;
const SKIDPAD_CONTROL_DT_S: f64 = 1.0 / 120.0;
const FOOT_M: f64 = 0.3048;
const QUARTER_MILE_M: f64 = 1320.0 * FOOT_M;
const TRAP_LENGTH_M: f64 = 66.0 * FOOT_M;
const GRAVITY: f64 = 9.80665;
const STOP_SPEED_MPS: f64 = 0.1;
const ROLLING_START_MPS: f64 = 80.0 / 3.6;
const ROLLING_END_MPS: f64 = 120.0 / 3.6;
const PREBRAKE_SPEED_MPS: f64 = 135.0 / 3.6;
const TERMINAL_BLOCK_S: f64 = 10.0;
const TERMINAL_MAX_BLOCKS: u32 = 18;
const TERMINAL_MAX_SPAN_MPH: f64 = 1.0;
const TERMINAL_MAX_MEAN_CHANGE_MPH: f64 = 0.10;
const USAGE: &str =
    "Usage: vehicle_test [--all | --car ID ...] [--shard INDEX/TOTAL] [--dt SECONDS] [--payload-kg KG | --test-mass-kg KG [--test-front-fraction FRACTION]] [--lateral-mu COEFFICIENT] [--skidpad-start chained|tangent] [--top-speed] [--trace-csv PATH]
Defaults: 2004 Nissan 350Z asset; 120 Hz. --all runs the full catalog.
Summary JSON goes to stdout. Unreached speed and distance targets are null.
Controls run on a flat, dry, homogeneous plane at grip 1 with no draft or track speed cap.
Payload adds distributed body mass with the existing static front weight fraction.
The default is 0 kg. Yaw inertia scales with total mass and the original body dimensions.
Test mass sets total operating mass, including modeled occupants and fluids. An optional
static front weight fraction sets the longitudinal CG for that condition. The existing
CG height, inertia model, axle hardware, tires and road-load coefficients still apply.
Launch: full throttle from rest using native shifts, timed from the first command
with zero rollout. The runner interpolates the 400 m finish, quarter-mile exit speed
and speed-trap line crossings. It reports time to travel 1 ft and the average speed over the final
66 ft separately. Separate 1-ft rollout comparisons start the simulated clock at the
first foot of motion when the published panel specifies this convention. A documented
3-mph rollout comparison starts at the first interpolated 3 mph crossing. Both keep
the simulated quarter-mile finish at 1320 ft from rest. Period trap timing windows
are unverified.
Brake: initialize separate 60, 70 and 100 mph states from the launch, then apply full brakes
with zero throttle. Stops end at the interpolated crossing of 0.1 m/s.
Rolling 80–120 km/h uses the two interpolated speed crossings on the full-throttle
run with the game's shifts. For 120–0 km/h, braking begins at 135 km/h and distance
starts at the descending 120 km/h crossing. An unreached setup speed gives null.
A measured recovery starts at full throttle below 80 km/h in the stated gear.
During that run only, an upshift is permitted at the engine limit. Both speed
gates use interpolation, with time recorded in seconds.
Vehicles with a published 200 km/h comparison also report time from rest to 200 km/h
and time to brake from that exact speed, excluding the accelerator-to-brake transition.
Skidpad: 8–24 m/s in 0.25 m/s increments on a 200-ft-diameter circle with
steering and speed feedback. A published 300-ft result also runs 8–30 m/s in both
directions at 300 ft and averages the two timing-derived roadholding readings.
The controller and lap qualification sample at 120 Hz. The requested timestep
limits physics-step size within each interval. The default chained start carries
the last qualifying lap into the next trial. Tangent independently initializes each
trial at target speed on the circle tangent, with yaw rate set to speed / radius
in the direction of travel and fresh controller and powertrain state.
A result needs a complete revolution after warmup with radius and speed each within
2% of target. The highest qualifying speed is controller- and sweep-dependent.
Top speed (optional): full throttle from rest on an unlimited straight. Two
consecutive 10 s blocks must span at most 1 mph together and differ by at most
0.10 mph in mean speed. The run times out at 180 s. CSV terminal samples are at
approximately 10 Hz, with a sample at each block end.
Reference deltas are simulated minus published. Reference metadata identifies claims,
representative or adjacent specifications, and the published timing protocol.";

#[derive(Serialize)]
struct Metric {
    name: &'static str,
    unit: &'static str,
    value: Option<f64>,
    reference: Option<ComparisonReference>,
    delta: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    additional_references: Vec<ReferenceComparison>,
}

#[derive(Serialize)]
struct ReferenceComparison {
    reference: ComparisonReference,
    delta: Option<f64>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ComparisonReference {
    Curated(Reference),
    Supplemental(SupplementalReference),
}

impl ComparisonReference {
    fn value(&self) -> f64 {
        match self {
            Self::Curated(reference) => reference.value,
            Self::Supplemental(reference) => reference.value,
        }
    }
}

#[derive(Clone, Copy)]
struct State {
    x: f64,
    y: f64,
    speed: f64,
}

impl State {
    fn read(car: &CarState) -> Self {
        Self {
            x: car.x / WORLD_UNITS_PER_METER,
            y: car.y / WORLD_UNITS_PER_METER,
            speed: car.speed / WORLD_UNITS_PER_METER,
        }
    }
}

#[derive(Serialize)]
struct CircleLap {
    target_speed_mps: f64,
    initial_state: SkidpadInitialState,
    mean_speed_mps: f64,
    mean_radius_m: f64,
    max_radius_error_m: f64,
    max_speed_error_mps: f64,
    lateral_g: f64,
    lap_time_s: f64,
    timed_lap_g: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum SkidpadStart {
    Chained,
    Tangent,
}

#[derive(Serialize)]
struct SkidpadInitialState {
    position_m: [f64; 2],
    speed_mps: f64,
    heading_rad: f64,
    yaw_rate_rad_s: f64,
    road_wheel_angle_rad: f64,
    speed_integral: f64,
    steer_integral: f64,
}

#[derive(Serialize)]
struct BidirectionalSkidpad {
    counterclockwise: Option<CircleLap>,
    clockwise: Option<CircleLap>,
}

impl BidirectionalSkidpad {
    fn lateral_g(&self) -> Option<f64> {
        Some(
            (self.counterclockwise.as_ref()?.timed_lap_g + self.clockwise.as_ref()?.timed_lap_g)
                / 2.0,
        )
    }
}

struct Skidpad {
    radius_m: f64,
    max_speed_mps: f64,
    turn_sign: f64,
    yaw_damping: f64,
    steering_scale: f64,
    trace_name: &'static str,
    start: SkidpadStart,
}

#[derive(Default)]
struct LapAccum {
    progress: f64,
    samples: u32,
    speed_sum: f64,
    radius_sum: f64,
    lateral_g_sum: f64,
    max_radius_error: f64,
    max_speed_error: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum TerminalStop {
    StableWindow,
    TimeLimit,
}

struct SpeedBlock {
    sum_mph: f64,
    minimum_mph: f64,
    maximum_mph: f64,
    lowest_gear: usize,
    highest_gear: usize,
}

impl SpeedBlock {
    fn new() -> Self {
        Self {
            sum_mph: 0.0,
            minimum_mph: f64::INFINITY,
            maximum_mph: f64::NEG_INFINITY,
            lowest_gear: usize::MAX,
            highest_gear: 0,
        }
    }

    fn sample(&mut self, speed_mph: f64, gear: usize) {
        self.sum_mph += speed_mph;
        self.minimum_mph = self.minimum_mph.min(speed_mph);
        self.maximum_mph = self.maximum_mph.max(speed_mph);
        self.lowest_gear = self.lowest_gear.min(gear);
        self.highest_gear = self.highest_gear.max(gear);
    }
}

#[derive(Serialize)]
struct TerminalWindow {
    duration_s: f64,
    mean_mph: f64,
    minimum_mph: f64,
    maximum_mph: f64,
    mean_change_mph: f64,
    lowest_gear: usize,
    highest_gear: usize,
}

impl TerminalWindow {
    fn read(previous: &SpeedBlock, current: &SpeedBlock, ticks: u32, dt: f64) -> Self {
        let n = f64::from(ticks);
        Self {
            duration_s: 2.0 * n * dt,
            mean_mph: (previous.sum_mph + current.sum_mph) / (2.0 * n),
            minimum_mph: previous.minimum_mph.min(current.minimum_mph),
            maximum_mph: previous.maximum_mph.max(current.maximum_mph),
            mean_change_mph: (current.sum_mph - previous.sum_mph) / n,
            lowest_gear: previous.lowest_gear.min(current.lowest_gear),
            highest_gear: previous.highest_gear.max(current.highest_gear),
        }
    }

    fn settled(&self) -> bool {
        self.maximum_mph - self.minimum_mph <= TERMINAL_MAX_SPAN_MPH
            && self.mean_change_mph.abs() <= TERMINAL_MAX_MEAN_CHANGE_MPH
    }
}

#[derive(Serialize)]
struct TerminalRun {
    stop: TerminalStop,
    horizon_s: f64,
    elapsed_s: f64,
    distance_m: f64,
    peak_observed_mph: f64,
    vehicle_governor_mph: Option<f64>,
    window: TerminalWindow,
}

#[derive(Serialize)]
struct Report<'a> {
    car_id: &'a str,
    dt_s: f64,
    added_payload_kg: f64,
    operating_mass_kg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    test_load: Option<TestLoadReport>,
    physical_profile: &'static str,
    steering_lock_rad: f64,
    rpm_source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    cvt_forward_ratio: Option<CvtRange>,
    longitudinal_mu: f64,
    lateral_mu: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    lateral_mu_override: Option<f64>,
    time_to_one_foot_s: Option<f64>,
    time_to_three_mph_s: Option<f64>,
    protocol: &'static str,
    metrics: Vec<Metric>,
    skidpad_start: SkidpadStart,
    skidpad: Option<CircleLap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skidpad_300_ft: Option<BidirectionalSkidpad>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_speed: Option<TerminalRun>,
}

fn interpolate(previous: f64, current: f64, fraction: f64) -> f64 {
    previous + (current - previous) * fraction
}

fn rising_crossing(previous: f64, current: f64, threshold: f64) -> Option<f64> {
    (previous < threshold && current >= threshold)
        .then(|| (threshold - previous) / (current - previous))
}

fn brake_from(car: &CarState, speed_mps: f64) -> CarState {
    let mut start = car.clone();
    start.x = 0.0;
    start.vx = speed_mps * WORLD_UNITS_PER_METER;
    start.v_fwd = start.vx;
    start.speed = start.vx;
    start.throttle = 0.0;
    start.brake = 1.0;
    start
}

struct VehicleTrace<'a> {
    writer: &'a mut BufWriter<File>,
    operating_mass_kg: f64,
    front_fraction: f64,
}

fn trace_row(
    trace: &mut Option<VehicleTrace<'_>>,
    id: &str,
    section: &str,
    target_speed: f64,
    t: f64,
    car: &CarState,
) -> std::io::Result<()> {
    if let Some(trace) = trace {
        let writer = &mut trace.writer;
        let state = State::read(car);
        let d = &car.dynamics;
        write!(
            writer,
            "{id},{section},{target_speed:.3},{t:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{:.6},{:.6},{:.6},{:.6}",
            state.x,
            state.y,
            state.speed,
            car.v_fwd / WORLD_UNITS_PER_METER,
            car.v_lat / WORLD_UNITS_PER_METER,
            car.angle,
            car.ang_vel,
            car.steer,
            car.wheel_angle,
            car.throttle,
            car.brake,
            d.rpm,
            d.gear,
            d.ax_mps2,
            d.ay_mps2,
            d.front_slip_rad,
            d.rear_slip_rad
        )?;
        write!(
            writer,
            ",{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}",
            d.front_axle.load_n,
            d.front_axle.longitudinal_n,
            d.front_axle.lateral_n,
            d.rear_axle.load_n,
            d.rear_axle.longitudinal_n,
            d.rear_axle.lateral_n,
            d.drive_request_n,
        )?;
        for channel in [
            d.cvt_ratio,
            d.selected_overall_ratio,
            d.wheel_implied_input_rpm,
        ] {
            write!(writer, ",")?;
            if let Some(value) = channel {
                write!(writer, "{value:.6}")?;
            }
        }
        writeln!(
            writer,
            ",{:.6},{:.6},{:.6},{:.6}",
            d.front_axle.aero_load_n,
            d.rear_axle.aero_load_n,
            trace.operating_mass_kg,
            trace.front_fraction
        )?;
    }
    Ok(())
}

fn metric(
    id: &str,
    name: &'static str,
    unit: &'static str,
    value: Option<f64>,
    supplemental: &Supplemental,
) -> Metric {
    let curated_secondary = additional_reference(id, name).map(ComparisonReference::Curated);
    let mut supplements = supplemental
        .get(id, name)
        .iter()
        .cloned()
        .map(ComparisonReference::Supplemental);
    let reference = reference(id, name)
        .map(ComparisonReference::Curated)
        .or_else(|| {
            if curated_secondary.is_none() {
                supplements.next()
            } else {
                None
            }
        });
    let delta = value.zip(reference.as_ref()).map(|(v, r)| v - r.value());
    let additional_references = curated_secondary
        .into_iter()
        .chain(supplements)
        .map(|reference| ReferenceComparison {
            delta: value.map(|v| v - reference.value()),
            reference,
        })
        .collect();
    Metric {
        name,
        unit,
        value,
        reference,
        delta,
        additional_references,
    }
}

#[derive(Serialize)]
struct TestLoadReport {
    catalog_operating_mass_kg: f64,
    total_mass_kg: f64,
    catalog_front_fraction: f64,
    applied_front_fraction: f64,
    specified_front_fraction: Option<f64>,
}

#[derive(Clone, Copy)]
struct RunOptions<'a> {
    supplemental: &'a Supplemental,
    dt: f64,
    added_payload_kg: Option<f64>,
    test_mass_kg: Option<f64>,
    test_front_fraction: Option<f64>,
    lateral_mu_override: Option<f64>,
    measure_top_speed: bool,
    skidpad_start: SkidpadStart,
}

impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            supplemental: &NO_SUPPLEMENTAL,
            dt: 1.0 / 120.0,
            added_payload_kg: None,
            test_mass_kg: None,
            test_front_fraction: None,
            lateral_mu_override: None,
            measure_top_speed: false,
            skidpad_start: SkidpadStart::Chained,
        }
    }
}

fn run(
    id: &str,
    initial: &CarState,
    options: RunOptions<'_>,
    trace: &mut Option<BufWriter<File>>,
) -> Result<Report<'static>, Box<dyn Error>> {
    let spec = car_catalog()
        .by_id(id)
        .ok_or_else(|| format!("unknown car asset ID {id}"))?;
    run_with_gear(
        spec.id.as_str(),
        spec.running_gear(),
        initial,
        options,
        trace,
    )
}

fn run_with_gear(
    id: &'static str,
    mut gear: frankenrace_sim::vehicle::RunningGear,
    initial: &CarState,
    options: RunOptions<'_>,
    trace: &mut Option<BufWriter<File>>,
) -> Result<Report<'static>, Box<dyn Error>> {
    let RunOptions {
        supplemental,
        dt,
        added_payload_kg,
        test_mass_kg,
        test_front_fraction,
        lateral_mu_override,
        measure_top_speed,
        skidpad_start,
    } = options;
    let has_reference = |name| {
        reference(id, name).is_some()
            || additional_reference(id, name).is_some()
            || !supplemental.get(id, name).is_empty()
    };
    let metric = |name, unit, value| metric(id, name, unit, value, supplemental);
    let test_load = if let Some(total_mass_kg) = test_mass_kg {
        if added_payload_kg.is_some() {
            return Err("--payload-kg and --test-mass-kg are mutually exclusive".into());
        }
        let catalog_operating_mass_kg = gear.operating_mass_kg();
        let body_mass_kg = total_mass_kg - (catalog_operating_mass_kg - gear.mass_kg);
        if !body_mass_kg.is_finite() || body_mass_kg <= 0.0 {
            return Err(format!("{id}: test mass must leave a positive vehicle body mass").into());
        }
        let catalog_front_fraction = gear.front_weight;
        gear.mass_kg = body_mass_kg;
        if let Some(front) = test_front_fraction {
            if !(front > 0.0 && front < 1.0) {
                return Err("--test-front-fraction must be strictly between 0 and 1".into());
            }
            gear.front_weight = front;
        }
        Some(TestLoadReport {
            catalog_operating_mass_kg,
            total_mass_kg,
            catalog_front_fraction,
            applied_front_fraction: gear.front_weight,
            specified_front_fraction: test_front_fraction,
        })
    } else {
        if test_front_fraction.is_some() {
            return Err("--test-front-fraction requires --test-mass-kg".into());
        }
        gear.mass_kg += added_payload_kg.unwrap_or(0.0);
        None
    };
    if let Some(mu) = lateral_mu_override {
        gear.lateral_mu = Some(mu);
    }
    let mut vehicle_trace = trace.as_mut().map(|writer| VehicleTrace {
        writer,
        operating_mass_kg: gear.operating_mass_kg(),
        front_fraction: gear.front_weight,
    });
    let trace = &mut vehicle_trace;
    let integrate =
        |car: &mut CarState, dt| advance(car, &gear, 1.0, false, 0.0, f64::INFINITY, dt);
    let step = |car: &mut CarState| integrate(car, dt);
    let skidpad_steps = (SKIDPAD_CONTROL_DT_S / dt).ceil() as usize;
    let skidpad_step_s = SKIDPAD_CONTROL_DT_S / skidpad_steps as f64;
    let skidpad_step = |car: &mut CarState| {
        for _ in 0..skidpad_steps {
            integrate(car, skidpad_step_s);
        }
    };

    let mut car = initial.clone();
    car.throttle = 1.0;
    let compare_high_speed = has_reference("0–200 km/h") || has_reference("200–0 km/h");
    let thresholds = [
        30.0 * MPH,
        60.0 * MPH,
        70.0 * MPH,
        100.0 * MPH,
        100.0 / 3.6,
        200.0 / 3.6,
    ];
    let threshold_count = thresholds.len() - usize::from(!compare_high_speed);
    let mut times = [None; 6];
    let mut quarter = None;
    let mut trap_entry_s = None;
    let mut standing_400_m_s = None;
    let mut brake_start = [None, None, None, None];
    let mut prebrake_start = None;
    let mut rolling_times = [None; 2];
    let mut time_to_one_foot_s = None;
    let mut time_to_three_mph_s = None;
    trace_row(trace, id, "launch", 0.0, 0.0, &car)?;
    for tick in 1..=((60.0 / dt).ceil() as u32) {
        let last = State::read(&car);
        step(&mut car);
        let now = State::read(&car);
        let time = tick as f64 * dt;
        trace_row(trace, id, "launch", 0.0, time, &car)?;

        for (i, &threshold) in thresholds[..threshold_count].iter().enumerate() {
            if let (None, Some(fraction)) =
                (times[i], rising_crossing(last.speed, now.speed, threshold))
            {
                times[i] = Some(time - (1.0 - fraction) * dt);
                let brake_index = match i {
                    1..=3 => Some(i - 1),
                    5 => Some(3),
                    _ => None,
                };
                if let Some(brake_index) = brake_index {
                    brake_start[brake_index] = Some(brake_from(&car, threshold));
                }
            }
        }

        for (gate, speed) in rolling_times
            .iter_mut()
            .zip([ROLLING_START_MPS, ROLLING_END_MPS])
        {
            if gate.is_none()
                && let Some(fraction) = rising_crossing(last.speed, now.speed, speed)
            {
                *gate = Some(time - (1.0 - fraction) * dt);
            }
        }
        if prebrake_start.is_none()
            && rising_crossing(last.speed, now.speed, PREBRAKE_SPEED_MPS).is_some()
        {
            prebrake_start = Some(brake_from(&car, PREBRAKE_SPEED_MPS));
        }
        for (crossing, distance_m) in [
            (&mut time_to_one_foot_s, FOOT_M),
            (&mut trap_entry_s, QUARTER_MILE_M - TRAP_LENGTH_M),
            (&mut standing_400_m_s, 400.0),
        ] {
            if crossing.is_none()
                && let Some(fraction) = rising_crossing(last.x, now.x, distance_m)
            {
                *crossing = Some(time - (1.0 - fraction) * dt);
            }
        }
        if time_to_three_mph_s.is_none()
            && let Some(fraction) = rising_crossing(last.speed, now.speed, 3.0 * MPH)
        {
            time_to_three_mph_s = Some(time - (1.0 - fraction) * dt);
        }
        if let (None, Some(fraction)) = (quarter, rising_crossing(last.x, now.x, QUARTER_MILE_M)) {
            quarter = Some((
                time - (1.0 - fraction) * dt,
                interpolate(last.speed, now.speed, fraction),
            ));
        }
        if times[..threshold_count].iter().all(Option::is_some) && quarter.is_some() {
            break;
        }
    }

    let mut stop_distance = [None, None, None];
    let mut high_speed_stop_time = None;
    let mut stop_from_120_kmh_m = None;
    for (i, (start, target_speed)) in brake_start
        .into_iter()
        .chain([prebrake_start])
        .zip([
            60.0 * MPH,
            70.0 * MPH,
            100.0 * MPH,
            200.0 / 3.6,
            PREBRAKE_SPEED_MPS,
        ])
        .enumerate()
    {
        let Some(mut braking) = start else { continue };
        let mut gate_position = None;
        trace_row(trace, id, "brake", target_speed, 0.0, &braking)?;
        for tick in 1..=((30.0 / dt).ceil() as u32) {
            let last = State::read(&braking);
            let last_speed = braking.vx / WORLD_UNITS_PER_METER;
            step(&mut braking);
            trace_row(trace, id, "brake", target_speed, tick as f64 * dt, &braking)?;
            let now = State::read(&braking);
            let forward_speed = braking.vx / WORLD_UNITS_PER_METER;
            if target_speed == PREBRAKE_SPEED_MPS
                && gate_position.is_none()
                && let Some(fraction) =
                    rising_crossing(-last_speed, -forward_speed, -ROLLING_END_MPS)
            {
                gate_position = Some(interpolate(last.x, now.x, fraction));
            }
            if forward_speed <= STOP_SPEED_MPS {
                let fraction = (last_speed - STOP_SPEED_MPS) / (last_speed - forward_speed);
                let stop_position = interpolate(last.x, now.x, fraction);
                if let Some(distance) = stop_distance.get_mut(i) {
                    *distance = Some(stop_position);
                } else if target_speed == PREBRAKE_SPEED_MPS {
                    stop_from_120_kmh_m = gate_position.map(|start| stop_position - start);
                } else {
                    high_speed_stop_time = Some((tick as f64 - 1.0 + fraction) * dt);
                }
                break;
            }
        }
    }

    let skidpad_200_ft = skidpad(
        id,
        initial,
        skidpad_step,
        SKIDPAD_CONTROL_DT_S,
        trace,
        Skidpad {
            radius_m: 100.0 * FOOT_M,
            max_speed_mps: 24.0,
            turn_sign: 1.0,
            yaw_damping: 0.0,
            steering_scale: STEER_LIMIT_RAD / gear.steering_lock_rad,
            trace_name: "skidpad",
            start: skidpad_start,
        },
    )?;
    let mut metrics = vec![
        metric("0–30 mph", "s", times[0]),
        metric("0–60 mph", "s", times[1]),
        metric("0–100 mph", "s", times[3]),
        metric("0–100 km/h", "s", times[4]),
        metric(
            "80–120 km/h",
            "s",
            rolling_times[0]
                .zip(rolling_times[1])
                .map(|(start, end)| end - start),
        ),
        metric("standing 400 m", "s", standing_400_m_s),
        metric("quarter-mile elapsed", "s", quarter.map(|(time, _)| time)),
        metric(
            "quarter-mile exit speed",
            "mph",
            quarter.map(|(_, speed)| speed / MPH),
        ),
        metric(
            "quarter-mile final 66-ft average",
            "mph",
            quarter
                .zip(trap_entry_s)
                .and_then(|((exit_s, _), entry_s)| {
                    (exit_s > entry_s).then(|| TRAP_LENGTH_M / (exit_s - entry_s) / MPH)
                }),
        ),
        metric("60–0 mph", "ft", stop_distance[0].map(|m| m / FOOT_M)),
        metric("70–0 mph", "ft", stop_distance[1].map(|m| m / FOOT_M)),
        metric("100–0 mph", "ft", stop_distance[2].map(|m| m / FOOT_M)),
        metric("120–0 km/h", "m", stop_from_120_kmh_m),
        metric(
            "200-ft skidpad",
            "g",
            skidpad_200_ft.as_ref().map(|lap| lap.lateral_g),
        ),
    ];
    let finish_times = [times[1], times[3], quarter.map(|(time, _)| time)];
    for (index, name) in RECOVERY_METRICS.into_iter().enumerate() {
        if has_reference(name) {
            let elapsed = recovery::measure(initial, &gear, index + 3, dt, |time, car| {
                trace_row(trace, id, name, ROLLING_END_MPS, time, car)
            })?;
            metrics.push(metric(name, "s", elapsed));
        }
    }
    for (names, time_origin) in [
        (ONE_FOOT_METRICS, time_to_one_foot_s),
        (THREE_MPH_METRICS, time_to_three_mph_s),
    ] {
        for (name, time) in names.into_iter().zip(finish_times) {
            if has_reference(name) {
                let timed = time.zip(time_origin).map(|(finish, start)| finish - start);
                metrics.push(metric(name, "s", timed));
            }
        }
    }
    if compare_high_speed {
        metrics.push(metric("0–200 km/h", "s", times[5]));
        metrics.push(metric("200–0 km/h", "s", high_speed_stop_time));
    }
    let skidpad_300_ft = if has_reference("300-ft skidpad") {
        let mut lap = |turn_sign, trace_name| {
            skidpad(
                id,
                initial,
                skidpad_step,
                SKIDPAD_CONTROL_DT_S,
                trace,
                Skidpad {
                    radius_m: 150.0 * FOOT_M,
                    max_speed_mps: 30.0,
                    turn_sign,
                    yaw_damping: 0.4,
                    steering_scale: STEER_LIMIT_RAD / gear.steering_lock_rad,
                    trace_name,
                    start: skidpad_start,
                },
            )
        };
        let laps = BidirectionalSkidpad {
            counterclockwise: lap(1.0, "skidpad-300-ft-ccw")?,
            clockwise: lap(-1.0, "skidpad-300-ft-cw")?,
        };
        metrics.push(metric("300-ft skidpad", "g", laps.lateral_g()));
        Some(laps)
    } else {
        None
    };
    let top_speed = if measure_top_speed {
        let run = terminal_run(
            id,
            initial,
            step,
            dt,
            gear.governed_speed_mps.map(|speed| speed / MPH),
            trace,
        )?;
        let settled_mph =
            matches!(run.stop, TerminalStop::StableWindow).then_some(run.window.mean_mph);
        metrics.push(metric("top speed", "mph", settled_mph));
        Some(run)
    } else {
        None
    };
    Ok(Report {
        car_id: id,
        dt_s: dt,
        added_payload_kg: added_payload_kg.unwrap_or(0.0),
        operating_mass_kg: gear.operating_mass_kg(),
        test_load,
        physical_profile: gear.source,
        steering_lock_rad: gear.steering_lock_rad,
        rpm_source: if gear.hybrid.is_some() {
            "estimated engine rpm from Toyota power-split envelope"
        } else if gear.electric_drive {
            "wheel-coupled motor RPM"
        } else {
            "modeled engine RPM"
        },
        cvt_forward_ratio: gear.cvt,
        longitudinal_mu: gear.tire_mu,
        lateral_mu: gear.lateral_mu.unwrap_or(gear.tire_mu),
        lateral_mu_override,
        time_to_one_foot_s,
        time_to_three_mph_s,
        protocol: USAGE,
        metrics,
        skidpad_start,
        skidpad: skidpad_200_ft,
        skidpad_300_ft,
        top_speed,
    })
}

fn terminal_run(
    id: &str,
    initial: &CarState,
    step: impl Fn(&mut CarState),
    dt: f64,
    vehicle_governor_mph: Option<f64>,
    trace: &mut Option<VehicleTrace<'_>>,
) -> std::io::Result<TerminalRun> {
    let mut car = initial.clone();
    car.throttle = 1.0;
    let ticks_per_block = (TERMINAL_BLOCK_S / dt).floor() as u32;
    let trace_stride = (0.1 / dt).round().max(1.0) as u32;
    let horizon_s = f64::from(TERMINAL_MAX_BLOCKS * ticks_per_block) * dt;
    let mut previous = None;
    let mut peak = 0.0_f64;
    trace_row(trace, id, "top-speed", 0.0, 0.0, &car)?;
    for block in 0..TERMINAL_MAX_BLOCKS {
        let mut current = SpeedBlock::new();
        for tick in 1..=ticks_per_block {
            step(&mut car);
            let speed_mph = car.speed / WORLD_UNITS_PER_METER / MPH;
            current.sample(speed_mph, car.dynamics.gear);
            peak = peak.max(speed_mph);
            let total_ticks = block * ticks_per_block + tick;
            if total_ticks.is_multiple_of(trace_stride) || tick == ticks_per_block {
                trace_row(
                    trace,
                    id,
                    "top-speed",
                    0.0,
                    f64::from(total_ticks) * dt,
                    &car,
                )?;
            }
        }

        if let Some(previous) = previous {
            let window = TerminalWindow::read(&previous, &current, ticks_per_block, dt);
            let stable = window.settled();
            if stable || block + 1 == TERMINAL_MAX_BLOCKS {
                return Ok(TerminalRun {
                    stop: if stable {
                        TerminalStop::StableWindow
                    } else {
                        TerminalStop::TimeLimit
                    },
                    horizon_s,
                    elapsed_s: f64::from((block + 1) * ticks_per_block) * dt,
                    distance_m: (car.x - initial.x) / WORLD_UNITS_PER_METER,
                    peak_observed_mph: peak,
                    vehicle_governor_mph,
                    window,
                });
            }
        }
        previous = Some(current);
    }
    unreachable!("terminal run compares at least two complete blocks")
}

fn skidpad(
    id: &str,
    initial: &CarState,
    step: impl Fn(&mut CarState),
    dt: f64,
    trace: &mut Option<VehicleTrace<'_>>,
    pad: Skidpad,
) -> std::io::Result<Option<CircleLap>> {
    let mut best = None;
    let mut seed = initial.clone();
    seed.x = pad.radius_m * WORLD_UNITS_PER_METER;
    seed.angle = pad.turn_sign * FRAC_PI_2;
    seed.vy = pad.turn_sign * 8.0 * WORLD_UNITS_PER_METER;
    seed.v_fwd = seed.vy.abs();
    seed.speed = seed.v_fwd;
    let mut seed_speed_integral = 0.12;
    let mut seed_steer_integral = 0.17 * pad.turn_sign * (100.0 * FOOT_M / pad.radius_m);
    let steer_limits = if pad.turn_sign > 0.0 {
        (-0.3, 1.0)
    } else {
        (-1.0, 0.3)
    };
    for trial in 0..=((pad.max_speed_mps - 8.0) / 0.25) as u32 {
        let target = 8.0 + 0.25 * trial as f64;
        let mut car = seed.clone();
        if pad.start == SkidpadStart::Tangent {
            car.y = 0.0;
            car.vx = 0.0;
            car.vy = pad.turn_sign * target * WORLD_UNITS_PER_METER;
            car.v_fwd = car.vy.abs();
            car.v_lat = 0.0;
            car.speed = car.v_fwd;
            car.ang_vel = pad.turn_sign * target / pad.radius_m;
            car.wheel_angle = seed_steer_integral;
        }
        let timeout = 8.0 + 2.0 * TAU * pad.radius_m / target;
        let mut speed_integral = seed_speed_integral;
        let mut steer_integral = seed_steer_integral;
        let initial_state = SkidpadInitialState {
            position_m: [car.x / WORLD_UNITS_PER_METER, car.y / WORLD_UNITS_PER_METER],
            speed_mps: car.speed / WORLD_UNITS_PER_METER,
            heading_rad: car.angle,
            yaw_rate_rad_s: car.ang_vel,
            road_wheel_angle_rad: car.wheel_angle,
            speed_integral,
            steer_integral,
        };
        let mut acc = LapAccum::default();
        trace_row(trace, id, pad.trace_name, target, 0.0, &car)?;
        for tick in 1..=((timeout / dt).ceil() as u32) {
            let before = State::read(&car);
            let azimuth = before.y.atan2(before.x);
            let radial_error = before.x.hypot(before.y) - pad.radius_m;
            let course = car.vy.atan2(car.vx);
            let target_course =
                azimuth + pad.turn_sign * (FRAC_PI_2 + (0.10 * radial_error).atan());
            steer_integral = (steer_integral + pad.turn_sign * 0.018 * radial_error * dt)
                .clamp(steer_limits.0, steer_limits.1);
            let target_yaw_rate = pad.turn_sign * before.speed / pad.radius_m;
            let steering_demand = steer_integral
                + 2.1 * norm_angle(target_course - course)
                + pad.yaw_damping * (target_yaw_rate - car.ang_vel);
            car.steer = (steering_demand * pad.steering_scale).clamp(-1.0, 1.0);
            let speed_error = target - before.speed;
            speed_integral = (speed_integral + 0.24 * speed_error * dt).clamp(-0.3, 1.0);
            let effort = 0.55 * speed_error + speed_integral;
            car.throttle = effort.clamp(0.0, 1.0);
            car.brake = (-effort).clamp(0.0, 1.0);
            step(&mut car);

            let elapsed = tick as f64 * dt;
            trace_row(trace, id, pad.trace_name, target, elapsed, &car)?;
            let now = State::read(&car);
            let radius = now.x.hypot(now.y);
            let radius_error = (radius - pad.radius_m).abs();
            let speed_error = (now.speed - target).abs();
            let sweep = pad.turn_sign * norm_angle(now.y.atan2(now.x) - azimuth);
            if elapsed < 4.0
                || radius_error > 0.02 * pad.radius_m
                || speed_error > 0.02 * target
                || sweep <= 0.0
            {
                acc = LapAccum::default();
                continue;
            }

            acc.samples += 1;
            acc.progress += sweep;
            acc.speed_sum += now.speed;
            acc.radius_sum += radius;
            acc.lateral_g_sum += car.dynamics.ay_mps2 / GRAVITY;
            acc.max_radius_error = acc.max_radius_error.max(radius_error);
            acc.max_speed_error = acc.max_speed_error.max(speed_error);
            if acc.progress >= TAU {
                if pad.start == SkidpadStart::Chained {
                    seed = car;
                    seed_speed_integral = speed_integral;
                    seed_steer_integral = steer_integral;
                }
                let samples = f64::from(acc.samples);
                let lap_time_s = (samples - (acc.progress - TAU) / sweep) * dt;
                best = Some(CircleLap {
                    target_speed_mps: target,
                    initial_state,
                    mean_speed_mps: acc.speed_sum / samples,
                    mean_radius_m: acc.radius_sum / samples,
                    max_radius_error_m: acc.max_radius_error,
                    max_speed_error_mps: acc.max_speed_error,
                    lateral_g: (acc.lateral_g_sum / samples).abs(),
                    lap_time_s,
                    timed_lap_g: (TAU / lap_time_s).powi(2) * pad.radius_m / GRAVITY,
                });
                break;
            }
        }
    }
    Ok(best)
}

fn parse_shard(spec: &str) -> Result<(usize, usize), Box<dyn Error>> {
    let (index_str, total_str) = spec
        .split_once('/')
        .ok_or("--shard requires INDEX/TOTAL (for example 0/5)")?;
    let index: usize = index_str
        .parse()
        .map_err(|_| "--shard INDEX must be a non-negative integer")?;
    let total: usize = total_str
        .parse()
        .map_err(|_| "--shard TOTAL must be a positive integer")?;
    if total == 0 || index >= total {
        return Err(format!("--shard {spec} requires TOTAL >= 1 and 0 <= INDEX < TOTAL").into());
    }
    Ok((index, total))
}

fn shard_ids(ids: Vec<String>, shard: Option<(usize, usize)>) -> Vec<String> {
    let Some((index, total)) = shard else {
        return ids;
    };
    ids.into_iter()
        .enumerate()
        .filter_map(|(i, id)| (i % total == index).then_some(id))
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut ids = Vec::new();
    let mut all = false;
    let mut shard = None;
    let mut options = RunOptions::default();
    let mut trace = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--car" => ids.push(args.next().ok_or("--car requires an ID")?),
            "--all" => all = true,
            "--shard" => {
                shard = Some(parse_shard(
                    &args.next().ok_or("--shard requires INDEX/TOTAL")?,
                )?);
            }
            "--dt" => options.dt = args.next().ok_or("--dt requires seconds")?.parse::<f64>()?,
            "--top-speed" => options.measure_top_speed = true,
            "--skidpad-start" => {
                options.skidpad_start = match args.next().as_deref() {
                    Some("chained") => SkidpadStart::Chained,
                    Some("tangent") => SkidpadStart::Tangent,
                    _ => return Err("--skidpad-start requires chained or tangent".into()),
                };
            }
            "--payload-kg" => {
                let added_payload_kg = args
                    .next()
                    .ok_or("--payload-kg requires kg")?
                    .parse::<f64>()?;
                if !added_payload_kg.is_finite() || added_payload_kg < 0.0 {
                    return Err("--payload-kg must be finite and nonnegative".into());
                }
                options.added_payload_kg = Some(added_payload_kg);
            }
            "--test-mass-kg" => {
                options.test_mass_kg =
                    Some(args.next().ok_or("--test-mass-kg requires kg")?.parse()?);
            }
            "--test-front-fraction" => {
                options.test_front_fraction = Some(
                    args.next()
                        .ok_or("--test-front-fraction requires a fraction")?
                        .parse()?,
                );
            }
            "--lateral-mu" => {
                let coefficient = args
                    .next()
                    .ok_or("--lateral-mu requires a coefficient")?
                    .parse::<f64>()?;
                if !coefficient.is_finite() || coefficient <= 0.0 {
                    return Err("--lateral-mu must be finite and positive".into());
                }
                options.lateral_mu_override = Some(coefficient);
            }
            "--trace-csv" => {
                let path = args.next().ok_or("--trace-csv requires a path")?;
                let mut writer = BufWriter::new(File::create(path)?);
                writeln!(
                    writer,
                    "car_id,scenario,target_speed_mps,time_s,x_m,y_m,speed_mps,v_fwd_mps,v_lat_mps,heading_rad,yaw_rate_rad_s,steer,road_wheel_angle_rad,throttle,brake,rpm,gear,ax_mps2,ay_mps2,front_slip_rad,rear_slip_rad,model_front_axle_load_n,model_front_axle_longitudinal_force_n,model_front_axle_lateral_force_n,model_rear_axle_load_n,model_rear_axle_longitudinal_force_n,model_rear_axle_lateral_force_n,model_drive_request_n,cvt_input_output_ratio,selected_overall_ratio,wheel_implied_input_rpm,model_front_aero_load_n,model_rear_aero_load_n,operating_mass_kg,static_front_fraction"
                )?;
                trace = Some(writer);
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(format!("unknown argument {arg:?}; see --help").into()),
        }
    }
    if !(0.001..=0.02).contains(&options.dt) {
        return Err("--dt must be between 0.001 and 0.02 seconds".into());
    }
    if all && !ids.is_empty() {
        return Err("--all and --car are mutually exclusive".into());
    }
    if all {
        ids.extend(car_catalog().cars.iter().map(|car| car.id.clone()));
    } else if ids.is_empty() {
        ids.push(NISSAN.to_owned());
    }
    ids = shard_ids(ids, shard);
    if ids.is_empty() {
        println!("[]");
        return Ok(());
    }

    let supplemental = Supplemental::embedded()?;
    options.supplemental = &supplemental;
    let mut runtimes = Runtimes::new(None)?;
    let track = runtimes.build_track();
    let mut initial = create_car(&track, CAR_DEFS[3], 0);
    initial.x = 0.0;
    initial.y = 0.0;
    initial.angle = 0.0;
    let reports = if trace.is_none() && ids.len() > 1 {
        let workers = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(ids.len());
        let next = AtomicUsize::new(0);
        let mut ordered: Vec<Option<Result<Report<'static>, String>>> =
            (0..ids.len()).map(|_| None).collect();
        thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut local = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            if i >= ids.len() {
                                break;
                            }
                            let res = run(&ids[i], &initial, options, &mut None)
                                .map_err(|err| err.to_string());
                            local.push((i, res));
                        }
                        local
                    })
                })
                .collect();
            for handle in handles {
                for (i, res) in handle.join().expect("vehicle_test worker thread panicked") {
                    ordered[i] = Some(res);
                }
            }
        });
        ordered
            .into_iter()
            .map(|slot| slot.expect("every vehicle index was processed"))
            .collect::<Result<Vec<_>, _>>()
            .map_err(Box::<dyn Error>::from)?
    } else {
        ids.iter()
            .map(|id| run(id, &initial, options, &mut trace))
            .collect::<Result<Vec<_>, _>>()?
    };
    if let Some(writer) = &mut trace {
        writer.flush()?;
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplemental_only_skidpad_and_rollout_run_their_own_protocols() {
        // Synthetic source tests scenario selection, never a published comparison.
        let panel = |source_id, url, timing, elapsed, pad| {
            serde_json::json!({
                "car_id": "midnight-club-3-remix/mc3_vp_350z_04",
                "source_test_id": source_id, "source": url, "source_region": "US",
                "test_model_year": 2004, "test_gear_count": 6, "transmission": "manual",
                "model_match": "synthetic exact fixture", "match_scope": "same_configuration",
                "configuration": "synthetic fixture", "published": "test fixture",
                "protocol": "synthetic rollout and 300-ft skidpad", "timing": timing,
                "independent": true, "endpoints": [
                    {"metric":"0–60 mph","unit":"s","value":elapsed},
                    {"metric":"300-ft skidpad","unit":"g","value":pad},
                ]
            })
        };
        let fixture = serde_json::json!({"schema": 1, "panels": [
            panel("fixture:1", "https://example.org/panel-1", "one_foot_rollout", 7.7, 0.82),
            panel("fixture:2", "https://example.org/panel-2", "one_foot_rollout", 7.9, 0.80),
        ]});
        let catalog = Supplemental::parse(&fixture.to_string()).unwrap();
        assert!(reference(NISSAN, "300-ft skidpad").is_none());
        assert!(additional_reference(NISSAN, "300-ft skidpad").is_none());
        let report = run(
            "midnight-club-3-remix/mc3_vp_350z_04",
            &initial_car(),
            RunOptions {
                supplemental: &catalog,
                ..RunOptions::default()
            },
            &mut None,
        )
        .unwrap();
        let find = |name| {
            report
                .metrics
                .iter()
                .find(|metric| metric.name == name)
                .unwrap()
        };
        let raw = find("0–60 mph");
        let rollout = find(ONE_FOOT_METRICS[0]);
        assert!(raw.reference.is_some());
        assert_eq!(rollout.reference.as_ref().unwrap().value(), 7.7);
        assert_eq!(rollout.additional_references[0].reference.value(), 7.9);
        assert_eq!(rollout.delta, rollout.value.map(|value| value - 7.7));
        assert_eq!(
            rollout.value.unwrap(),
            raw.value.unwrap() - report.time_to_one_foot_s.unwrap()
        );
        let pad = find("300-ft skidpad");
        assert_eq!(pad.reference.as_ref().unwrap().value(), 0.82);
        assert_eq!(pad.additional_references[0].reference.value(), 0.80);
        assert_eq!(pad.additional_references.len(), 1);
        assert!(report.skidpad_300_ft.is_some());
    }

    fn initial_car() -> CarState {
        let mut runtimes = Runtimes::new(None).expect("load default track");
        let track = runtimes.build_track();
        create_car(&track, CAR_DEFS[3], 0)
    }

    #[test]
    fn absolute_test_load_preserves_catalog_and_optional_axle_share() {
        let initial = initial_car();
        let spec = car_catalog().by_id(NISSAN).unwrap().running_gear();
        let base = spec.operating_mass_kg();
        for (change, specified_front) in [(-50.0, None), (0.0, None), (75.0, Some(0.48))] {
            let options = RunOptions {
                test_mass_kg: Some(base + change),
                test_front_fraction: specified_front,
                ..RunOptions::default()
            };
            let report = run(NISSAN, &initial, options, &mut None).unwrap();
            let load = report.test_load.unwrap();
            assert_eq!(report.operating_mass_kg, base + change);
            assert_eq!(load.total_mass_kg, report.operating_mass_kg);
            assert_eq!(load.catalog_operating_mass_kg, base);
            assert_eq!(load.catalog_front_fraction, spec.front_weight);
            assert_eq!(load.specified_front_fraction, specified_front);
            assert_eq!(
                load.applied_front_fraction,
                specified_front.unwrap_or(spec.front_weight)
            );
        }
        let options = RunOptions {
            added_payload_kg: Some(75.0),
            ..RunOptions::default()
        };
        let legacy = run(NISSAN, &initial, options, &mut None).unwrap();
        assert!(legacy.test_load.is_none());
        assert_eq!(legacy.operating_mass_kg, base + 75.0);
    }

    #[test]
    fn absolute_test_load_includes_motorcycle_rider_and_fluids_once() {
        let bike = "midnight-club-3-remix/mc3_vp_aprilia_mille_04";
        let gear = car_catalog().by_id(bike).unwrap().running_gear();
        let nonbody = gear.operating_mass_kg() - gear.mass_kg;
        assert!(nonbody > 0.0);
        let initial = initial_car();
        let options = |total| RunOptions {
            test_mass_kg: Some(total),
            ..RunOptions::default()
        };
        assert!(run(bike, &initial, options(nonbody), &mut None).is_err());
        let total = gear.operating_mass_kg() + 18.0;
        let loaded = run(bike, &initial, options(total), &mut None).unwrap();
        assert!((loaded.operating_mass_kg - total).abs() < 1e-9);
    }

    #[test]
    fn rejects_invalid_or_conflicting_test_conditions() {
        let initial = initial_car();
        let baseline = RunOptions::default();
        let with_mass = RunOptions {
            test_mass_kg: Some(1600.0),
            ..baseline
        };
        for options in [
            RunOptions {
                test_front_fraction: Some(0.5),
                ..baseline
            },
            RunOptions {
                added_payload_kg: Some(0.0),
                ..with_mass
            },
            RunOptions {
                test_mass_kg: Some(f64::NAN),
                ..baseline
            },
            RunOptions {
                test_mass_kg: Some(-10.0),
                ..baseline
            },
            RunOptions {
                test_front_fraction: Some(0.0),
                ..with_mass
            },
            RunOptions {
                test_front_fraction: Some(1.0),
                ..with_mass
            },
            RunOptions {
                test_front_fraction: Some(f64::NAN),
                ..with_mass
            },
        ] {
            assert!(run(NISSAN, &initial, options, &mut None).is_err());
        }
    }

    // These published controls were measured with the bundled tires at 240 Hz.
    // An optional local tire pack must not redefine the reference fixture.
    fn run_bundled(
        id: &str,
        initial: &CarState,
        options: RunOptions<'_>,
        trace: &mut Option<BufWriter<File>>,
    ) -> Result<Report<'static>, Box<dyn Error>> {
        let model = car_catalog().by_id(id).unwrap();
        let mut gear = model.running_gear();
        gear.forza = None;
        run_with_gear(model.id.as_str(), gear, initial, options, trace)
    }

    #[test]
    fn documented_cl_rollout_subtracts_only_the_interpolated_three_mph_origin() {
        let mut initial = initial_car();
        (initial.x, initial.y, initial.angle) = (0.0, 0.0, 0.0);
        let report = run_bundled(
            "gran-turismo-4/gt4_acra0009",
            &initial,
            RunOptions::default(),
            &mut None,
        )
        .expect("run CL Type-S benchmark");
        let t3 = report.time_to_three_mph_s.expect("3 mph crossing");
        let tfoot = report.time_to_one_foot_s.expect("one-foot crossing");
        assert!((t3 - 0.342277).abs() < 1e-5, "unexpected CL 3-mph rollout: {t3}");
        assert!((t3 * 120.0 - (t3 * 120.0).round()).abs() > 0.01);
        assert!(tfoot > t3);
        let find = |name| report.metrics.iter().find(|item| item.name == name);
        for (name, base, published) in [
            (THREE_MPH_METRICS[0], "0–60 mph", 5.9),
            (THREE_MPH_METRICS[1], "0–100 mph", 15.2),
            (THREE_MPH_METRICS[2], "quarter-mile elapsed", 14.6),
        ] {
            let measured = find(name).expect("rollout endpoint");
            let raw = find(base).expect("standing endpoint");
            assert!(raw.reference.is_none());
            assert_eq!(measured.reference.as_ref().unwrap().value(), published);
            assert!((measured.value.unwrap() - (raw.value.unwrap() - t3)).abs() < 1e-10);
        }
        assert!(ONE_FOOT_METRICS.iter().all(|name| find(name).is_none()));
        assert!(
            THREE_MPH_METRICS
                .iter()
                .all(|name| reference("gran-turismo-4/gt4_ford0011", name).is_none())
        );
    }

    #[test]
    fn standing_400_metres_finishes_before_the_quarter_mile() {
        let mut initial = initial_car();
        (initial.x, initial.y, initial.angle) = (0.0, 0.0, 0.0);
        let report = run(
            "gran-turismo-4/gt4_hond0073",
            &initial,
            RunOptions::default(),
            &mut None,
        )
        .unwrap();
        let value = |name| {
            report.metrics.iter().find(|m| m.name == name).unwrap().value.unwrap()
        };
        let delta_s = value("quarter-mile elapsed") - value("standing 400 m");
        let exit_mps = value("quarter-mile exit speed") * MPH;
        // The NSX is accelerating over the final 2.336 m of this run.
        assert!((delta_s * exit_mps - (QUARTER_MILE_M - 400.0)).abs() < 0.01);
    }

    #[test]
    fn skidpad_controller_keeps_its_cadence_when_reporting_timestep_changes() {
        let id = "gran-turismo-4/gt4_mazd0013";
        let initial = initial_car();
        let run_lap = |dt| {
            run_bundled(
                id,
                &initial,
                RunOptions {
                    dt,
                    ..RunOptions::default()
                },
                &mut None,
            )
            .expect("run vehicle benchmark")
            .skidpad
            .expect("qualifying skidpad lap")
        };
        let coarse = run_lap(1.0 / 120.0);
        let fine = run_lap(1.0 / 240.0);
        assert_eq!(coarse.target_speed_mps, fine.target_speed_mps);
        assert!((coarse.lateral_g - fine.lateral_g).abs() < 1e-9);
    }

    #[test]
    fn tangent_starts_reproduce_mazda_orbit_and_ford_gt_skidpad_control() {
        let mut initial = initial_car();
        (initial.x, initial.y, initial.angle) = (0.0, 0.0, 0.0);
        let benchmark = |id, dt, skidpad_start| {
            let options = RunOptions {
                dt,
                skidpad_start,
                ..RunOptions::default()
            };
            run_bundled(id, &initial, options, &mut None).expect("run vehicle benchmark")
        };
        let mazda = "gran-turismo-4/gt4_mazd0013";
        let chained = benchmark(mazda, 1.0 / 120.0, SkidpadStart::Chained)
            .skidpad
            .unwrap();
        let coarse = benchmark(mazda, 1.0 / 120.0, SkidpadStart::Tangent)
            .skidpad
            .unwrap();
        let fine = benchmark(mazda, 1.0 / 240.0, SkidpadStart::Tangent)
            .skidpad
            .unwrap();
        assert_eq!(chained.target_speed_mps, 18.75);
        assert_eq!(coarse.target_speed_mps, 18.75);
        assert_eq!(coarse.target_speed_mps, fine.target_speed_mps);
        assert!((coarse.lateral_g - fine.lateral_g).abs() < 1e-9);
        assert!((coarse.initial_state.speed_mps - coarse.target_speed_mps).abs() < 1e-9);
        assert!(
            (coarse.initial_state.yaw_rate_rad_s - coarse.target_speed_mps / (100.0 * FOOT_M))
                .abs()
                < 1e-9
        );

        let ford = "gran-turismo-4/gt4_ford0006";
        let report = benchmark(ford, 1.0 / 120.0, SkidpadStart::Tangent);
        let laps = report.skidpad_300_ft.expect("bidirectional 300-ft result");
        let published = reference(ford, "300-ft skidpad").expect("instrumented Ford GT result");
        assert_eq!(published.value, 0.94);
        assert!((laps.lateral_g().unwrap() - 0.891).abs() < 0.008);
        for (lap, sign) in [(laps.counterclockwise, 1.0), (laps.clockwise, -1.0)] {
            let lap = lap.expect("qualifying lap");
            let start = lap.initial_state;
            assert!((start.position_m[0] - 150.0 * FOOT_M).abs() < 1e-9);
            assert_eq!(start.position_m[1], 0.0);
            assert_eq!(start.heading_rad, sign * FRAC_PI_2);
            assert!(
                (start.yaw_rate_rad_s - sign * lap.target_speed_mps / (150.0 * FOOT_M)).abs()
                    < 1e-9
            );
        }
    }

    fn turning_paths(
        initial: &CarState,
        spec: &frankenrace_sim::vehicle::RunningGear,
        direction: f64,
    ) -> [f64; 2] {
        const DT: f64 = 1.0 / 240.0;
        let mut car = initial.clone();
        (car.x, car.y, car.angle) = (0.0, 0.0, 0.0);
        car.steer = direction;
        car.vx = WORLD_UNITS_PER_METER;
        car.speed = car.vx;
        car.v_fwd = car.vx;
        let mut integral = 0.0;
        let mut sweep = 0.0;
        let mut lengths = [0.0; 2];
        let points = |car: &CarState| {
            let (sin, cos) = car.angle.sin_cos();
            let state = State::read(car);
            let rear = -spec.front_weight * spec.wheelbase_m;
            let front_centers = spec
                .front_wheel_centers_m([state.x, state.y], car.angle)
                .expect("turning fixture needs a sourced front track");
            let outside = front_centers[usize::from(direction > 0.0)];
            [
                (state.x + rear * cos, state.y + rear * sin),
                (outside[0], outside[1]),
            ]
        };

        for tick in 0..(60 * 240) {
            let before = points(&car);
            let heading = car.angle;
            let speed_error = 1.0 - State::read(&car).speed;
            integral = (integral + 0.4 * speed_error * DT).clamp(-0.2, 0.6);
            let effort = integral + 0.55 * speed_error;
            car.throttle = effort.clamp(0.0, 1.0);
            car.brake = (-effort).clamp(0.0, 1.0);
            advance(&mut car, spec, 1.0, false, 0.0, f64::INFINITY, DT);
            if tick < 12 * 240 {
                continue;
            }

            assert!(speed_error.abs() < 0.005);
            assert!((car.wheel_angle - direction * spec.steering_lock_rad).abs() < 1e-9);
            let step = direction * norm_angle(car.angle - heading);
            assert!(step > 0.0);
            let fraction = ((TAU - sweep) / step).min(1.0);
            for (length, (a, b)) in lengths.iter_mut().zip(before.into_iter().zip(points(&car))) {
                *length += (b.0 - a.0).hypot(b.1 - a.1) * fraction;
            }
            sweep += step;
            if sweep >= TAU {
                return lengths.map(|length| length / TAU);
            }
        }
        panic!("fixed-steer test did not complete a full circle")
    }

    #[test]
    fn measured_350z_steering_lock_matches_low_speed_turn_geometry() {
        let initial = initial_car();
        let mut spec = car_catalog().by_id(NISSAN).unwrap().running_gear();
        let calibrated = spec.steering_lock_rad;
        assert!((calibrated - 0.69813).abs() < 0.0001);
        for lock in [STEER_LIMIT_RAD, calibrated] {
            spec.steering_lock_rad = lock;
            let rear_geometric = spec.wheelbase_m / lock.tan();
            let outer_geometric = spec
                .wheelbase_m
                .hypot(rear_geometric + spec.front_track_m.unwrap() / 2.0);
            let counterclockwise = turning_paths(&initial, &spec, 1.0);
            let clockwise = turning_paths(&initial, &spec, -1.0);
            for (radii, direction) in [(counterclockwise, "CCW"), (clockwise, "CW")] {
                let [rear_radius, outer_radius] = radii;
                println!(
                    "{lock:.5} rad {direction}: rear radius {rear_radius:.4}/{rear_geometric:.4} m; \
                     outer front tire center diameter {:.4}/{:.4} m (integrated/geometric)",
                    2.0 * outer_radius,
                    2.0 * outer_geometric,
                );
                assert!((rear_radius - rear_geometric).abs() < 0.08);
                assert!((outer_radius - outer_geometric).abs() < 0.08);
            }
            for (ccw, cw) in counterclockwise.into_iter().zip(clockwise) {
                assert!((ccw - cw).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn terminal_window_preserves_oscillation_and_gears() {
        let initial = initial_car();
        let step = |car: &mut CarState| {
            let high = car.dynamics.gear == 4;
            let speed = if high { 151.0 } else { 150.2 };
            car.dynamics.gear = if high { 5 } else { 4 };
            car.speed = speed * MPH * WORLD_UNITS_PER_METER;
        };
        let run = terminal_run("fixture", &initial, step, 0.02, None, &mut None).unwrap();
        assert!(matches!(run.stop, TerminalStop::StableWindow));
        assert_eq!(run.elapsed_s, 20.0);
        assert_eq!((run.window.lowest_gear, run.window.highest_gear), (4, 5));
        assert!((run.window.minimum_mph - 150.2).abs() < 1e-9);
        assert!((run.window.maximum_mph - 151.0).abs() < 1e-9);
        assert!((run.window.mean_mph - 150.6).abs() < 1e-9);
    }

    #[test]
    fn terminal_run_times_out_when_the_mean_keeps_rising() {
        let initial = initial_car();
        let step = |car: &mut CarState| {
            car.speed += 0.01 * MPH * WORLD_UNITS_PER_METER;
        };
        let run = terminal_run("fixture", &initial, step, 0.02, None, &mut None).unwrap();
        assert!(matches!(run.stop, TerminalStop::TimeLimit));
        assert_eq!(run.horizon_s, 180.0);
        assert_eq!(run.elapsed_s, run.horizon_s);
        assert!(run.window.mean_change_mph > TERMINAL_MAX_MEAN_CHANGE_MPH);
        assert!(run.peak_observed_mph > run.window.mean_mph);
    }

    #[test]
    fn parse_and_partition_shards_cover_full_catalog_disjointly() {
        assert_eq!(parse_shard("0/5").unwrap(), (0, 5));
        assert_eq!(parse_shard("4/5").unwrap(), (4, 5));
        assert!(parse_shard("5/5").is_err());
        assert!(parse_shard("0/0").is_err());
        assert!(parse_shard("abc").is_err());

        let all_ids: Vec<String> = car_catalog().cars.iter().map(|c| c.id.clone()).collect();
        let mut combined = Vec::new();
        for index in 0..5 {
            combined.extend(shard_ids(all_ids.clone(), Some((index, 5))));
        }
        assert_eq!(combined.len(), all_ids.len());
        let unique: std::collections::HashSet<&str> =
            combined.iter().map(String::as_str).collect();
        assert_eq!(unique.len(), all_ids.len());
    }
}

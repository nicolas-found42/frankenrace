//! Flat, dry vehicle-model benchmarks. Run with --help for the protocol.
#[path = "support/vehicle_test_references.rs"]
mod vehicle_test_references;

use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, CarState, WORLD_UNITS_PER_METER, car_catalog,
    dynamics::advance,
    physics::{create_car, norm_angle},
};
use serde::Serialize;
use std::{
    error::Error,
    f64::consts::{FRAC_PI_2, TAU},
    fs::File,
    io::{BufWriter, Write},
};

use vehicle_test_references::{NISSAN, Reference, reference};

const MPH: f64 = 0.44704;
const FOOT_M: f64 = 0.3048;
const QUARTER_MILE_M: f64 = 1320.0 * FOOT_M;
const TRAP_LENGTH_M: f64 = 66.0 * FOOT_M;
const GRAVITY: f64 = 9.80665;
const USAGE: &str =
    "Usage: vehicle_test [--car ID]... [--dt SECONDS] [--lateral-mu COEFFICIENT] [--trace-csv PATH]
Defaults: 2004 Nissan 350Z asset; 120 Hz. Summary JSON goes to stdout.
Controls run on a flat, dry, homogeneous plane at grip 1 with no draft or speed cap.
Launch: full throttle from rest using native shifts, timed from the first command
with zero rollout. The runner interpolates quarter-mile exit speed and speed-trap
line crossings. It reports time to travel 1 ft and the average speed over the final
66 ft separately. The referenced articles' period speed windows are unverified.
Brake: initialize separate 60, 70 and 100 mph states from the launch, then apply full brakes
with zero throttle. Distance ends at the first speed at or below 0.1 m/s.
Skidpad: 8–24 m/s in 0.25 m/s increments on a 200-ft-diameter circle with
steering and speed feedback. A published 300-ft result also runs 8–30 m/s in both
directions at 300 ft and averages the two timing-derived roadholding readings.
Each trial starts from the last qualifying lap.
A result needs a complete revolution after warmup with radius and speed each within
2% of target. The highest qualifying speed is controller- and sweep-dependent.
Reference deltas are simulated minus published. Reference metadata identifies claims,
representative or adjacent specifications, and the published timing protocol.";

#[derive(Serialize)]
struct Metric {
    name: &'static str,
    unit: &'static str,
    value: Option<f64>,
    reference: Option<Reference>,
    delta: Option<f64>,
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
    mean_speed_mps: f64,
    mean_radius_m: f64,
    max_radius_error_m: f64,
    max_speed_error_mps: f64,
    lateral_g: f64,
    lap_time_s: f64,
    timed_lap_g: f64,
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
    trace_name: &'static str,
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
struct Report<'a> {
    car_id: &'a str,
    dt_s: f64,
    physical_profile: &'static str,
    longitudinal_mu: f64,
    lateral_mu: f64,
    time_to_one_foot_s: Option<f64>,
    protocol: &'static str,
    metrics: Vec<Metric>,
    skidpad: Option<CircleLap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skidpad_300_ft: Option<BidirectionalSkidpad>,
}

fn interpolate(previous: f64, current: f64, fraction: f64) -> f64 {
    previous + (current - previous) * fraction
}

fn rising_crossing(previous: f64, current: f64, threshold: f64) -> Option<f64> {
    (previous < threshold && current >= threshold)
        .then(|| (threshold - previous) / (current - previous))
}

fn trace_row(
    trace: &mut Option<BufWriter<File>>,
    id: &str,
    section: &str,
    target_speed: f64,
    t: f64,
    car: &CarState,
) -> std::io::Result<()> {
    if let Some(writer) = trace {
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
        writeln!(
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
    }
    Ok(())
}

fn metric(id: &str, name: &'static str, unit: &'static str, value: Option<f64>) -> Metric {
    let reference = reference(id, name);
    let delta = value.zip(reference.as_ref()).map(|(v, r)| v - r.value);
    Metric {
        name,
        unit,
        value,
        reference,
        delta,
    }
}

fn run(
    id: &str,
    initial: &CarState,
    dt: f64,
    lateral_mu_override: Option<f64>,
    trace: &mut Option<BufWriter<File>>,
) -> Result<Report<'static>, Box<dyn Error>> {
    let spec = car_catalog()
        .by_id(id)
        .ok_or_else(|| format!("unknown car asset ID {id}"))?;
    let id = spec.id.as_str();
    let mut gear = spec.running_gear();
    if let Some(mu) = lateral_mu_override {
        gear.lateral_mu = Some(mu);
    }
    let step = |car: &mut CarState| advance(car, &gear, 1.0, false, 0.0, f64::INFINITY, dt);

    let mut car = initial.clone();
    car.throttle = 1.0;
    let thresholds = [30.0 * MPH, 60.0 * MPH, 70.0 * MPH, 100.0 * MPH, 100.0 / 3.6];
    let mut times = [None; 5];
    let mut quarter = None;
    let mut trap_entry_s = None;
    let mut brake_start = [None, None, None];
    let mut time_to_one_foot_s = None;
    trace_row(trace, id, "launch", 0.0, 0.0, &car)?;
    for tick in 1..=((60.0 / dt).ceil() as u32) {
        let last = State::read(&car);
        step(&mut car);
        let now = State::read(&car);
        let time = tick as f64 * dt;
        trace_row(trace, id, "launch", 0.0, time, &car)?;

        for (i, threshold) in thresholds.into_iter().enumerate() {
            if let (None, Some(fraction)) =
                (times[i], rising_crossing(last.speed, now.speed, threshold))
            {
                times[i] = Some(time - (1.0 - fraction) * dt);
                if (1..=3).contains(&i) {
                    let mut start = car.clone();
                    start.x = 0.0;
                    start.vx = threshold * WORLD_UNITS_PER_METER;
                    start.v_fwd = start.vx;
                    start.speed = start.vx;
                    start.throttle = 0.0;
                    start.brake = 1.0;
                    brake_start[i - 1] = Some(start);
                }
            }
        }

        if let (None, Some(fraction)) = (time_to_one_foot_s, rising_crossing(last.x, now.x, FOOT_M))
        {
            time_to_one_foot_s = Some(time - (1.0 - fraction) * dt);
        }
        if let (None, Some(fraction)) = (
            trap_entry_s,
            rising_crossing(last.x, now.x, QUARTER_MILE_M - TRAP_LENGTH_M),
        ) {
            trap_entry_s = Some(time - (1.0 - fraction) * dt);
        }
        if let (None, Some(fraction)) = (quarter, rising_crossing(last.x, now.x, QUARTER_MILE_M)) {
            quarter = Some((
                time - (1.0 - fraction) * dt,
                interpolate(last.speed, now.speed, fraction),
            ));
        }
        if times.iter().all(Option::is_some) && quarter.is_some() {
            break;
        }
    }

    let mut stop_distance = [None, None, None];
    for (i, (start, target_mph)) in brake_start.into_iter().zip([60.0, 70.0, 100.0]).enumerate() {
        let Some(mut braking) = start else { continue };
        let target_speed = target_mph * MPH;
        trace_row(trace, id, "brake", target_speed, 0.0, &braking)?;
        for tick in 1..=((30.0 / dt).ceil() as u32) {
            let last = State::read(&braking);
            let last_speed = braking.vx / WORLD_UNITS_PER_METER;
            step(&mut braking);
            trace_row(trace, id, "brake", target_speed, tick as f64 * dt, &braking)?;
            let now = State::read(&braking);
            let forward_speed = braking.vx / WORLD_UNITS_PER_METER;
            if forward_speed <= 0.1 {
                let fraction = (last_speed - 0.1) / (last_speed - forward_speed);
                stop_distance[i] = Some(interpolate(last.x, now.x, fraction));
                break;
            }
        }
    }

    let skidpad_200_ft = skidpad(
        id,
        initial,
        step,
        dt,
        trace,
        Skidpad {
            radius_m: 100.0 * FOOT_M,
            max_speed_mps: 24.0,
            turn_sign: 1.0,
            yaw_damping: 0.0,
            trace_name: "skidpad",
        },
    )?;
    let mut metrics = vec![
        metric(id, "0–30 mph", "s", times[0]),
        metric(id, "0–60 mph", "s", times[1]),
        metric(id, "0–100 mph", "s", times[3]),
        metric(id, "0–100 km/h", "s", times[4]),
        metric(
            id,
            "quarter-mile elapsed",
            "s",
            quarter.map(|(time, _)| time),
        ),
        metric(
            id,
            "quarter-mile exit speed",
            "mph",
            quarter.map(|(_, speed)| speed / MPH),
        ),
        metric(
            id,
            "quarter-mile final 66-ft average",
            "mph",
            quarter
                .zip(trap_entry_s)
                .and_then(|((exit_s, _), entry_s)| {
                    (exit_s > entry_s).then(|| TRAP_LENGTH_M / (exit_s - entry_s) / MPH)
                }),
        ),
        metric(id, "60–0 mph", "ft", stop_distance[0].map(|m| m / FOOT_M)),
        metric(id, "70–0 mph", "ft", stop_distance[1].map(|m| m / FOOT_M)),
        metric(id, "100–0 mph", "ft", stop_distance[2].map(|m| m / FOOT_M)),
        metric(
            id,
            "200-ft skidpad",
            "g",
            skidpad_200_ft.as_ref().map(|lap| lap.lateral_g),
        ),
    ];
    let skidpad_300_ft = if reference(id, "300-ft skidpad").is_some() {
        let mut lap = |turn_sign, trace_name| {
            skidpad(
                id,
                initial,
                step,
                dt,
                trace,
                Skidpad {
                    radius_m: 150.0 * FOOT_M,
                    max_speed_mps: 30.0,
                    turn_sign,
                    yaw_damping: 0.4,
                    trace_name,
                },
            )
        };
        let laps = BidirectionalSkidpad {
            counterclockwise: lap(1.0, "skidpad-300-ft-ccw")?,
            clockwise: lap(-1.0, "skidpad-300-ft-cw")?,
        };
        metrics.push(metric(id, "300-ft skidpad", "g", laps.lateral_g()));
        Some(laps)
    } else {
        None
    };
    Ok(Report {
        car_id: id,
        dt_s: dt,
        physical_profile: gear.source,
        longitudinal_mu: gear.tire_mu,
        lateral_mu: gear.lateral_mu.unwrap_or(gear.tire_mu),
        time_to_one_foot_s,
        protocol: USAGE,
        metrics,
        skidpad: skidpad_200_ft,
        skidpad_300_ft,
    })
}

fn skidpad(
    id: &str,
    initial: &CarState,
    step: impl Fn(&mut CarState),
    dt: f64,
    trace: &mut Option<BufWriter<File>>,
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
        let timeout = 8.0 + 2.0 * TAU * pad.radius_m / target;
        let mut speed_integral = seed_speed_integral;
        let mut steer_integral = seed_steer_integral;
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
            car.steer = (steer_integral
                + 2.1 * norm_angle(target_course - course)
                + pad.yaw_damping * (target_yaw_rate - car.ang_vel))
                .clamp(-1.0, 1.0);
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
                seed = car;
                seed_speed_integral = speed_integral;
                seed_steer_integral = steer_integral;
                let samples = f64::from(acc.samples);
                let lap_time_s = (samples - (acc.progress - TAU) / sweep) * dt;
                best = Some(CircleLap {
                    target_speed_mps: target,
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

fn main() -> Result<(), Box<dyn Error>> {
    let mut ids = Vec::new();
    let mut dt = 1.0 / 120.0;
    let mut lateral_mu_override = None;
    let mut trace = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--car" => ids.push(args.next().ok_or("--car requires an ID")?),
            "--dt" => dt = args.next().ok_or("--dt requires seconds")?.parse::<f64>()?,
            "--lateral-mu" => {
                let coefficient = args
                    .next()
                    .ok_or("--lateral-mu requires a coefficient")?
                    .parse::<f64>()?;
                if !coefficient.is_finite() || coefficient <= 0.0 {
                    return Err("--lateral-mu must be finite and positive".into());
                }
                lateral_mu_override = Some(coefficient);
            }
            "--trace-csv" => {
                let path = args.next().ok_or("--trace-csv requires a path")?;
                let mut writer = BufWriter::new(File::create(path)?);
                writeln!(
                    writer,
                    "car_id,scenario,target_speed_mps,time_s,x_m,y_m,speed_mps,v_fwd_mps,v_lat_mps,heading_rad,yaw_rate_rad_s,steer,road_wheel_angle_rad,throttle,brake,rpm,gear,ax_mps2,ay_mps2,front_slip_rad,rear_slip_rad,model_front_axle_load_n,model_front_axle_longitudinal_force_n,model_front_axle_lateral_force_n,model_rear_axle_load_n,model_rear_axle_longitudinal_force_n,model_rear_axle_lateral_force_n,model_drive_request_n"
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
    if !(0.001..=0.02).contains(&dt) {
        return Err("--dt must be between 0.001 and 0.02 seconds".into());
    }
    if ids.is_empty() {
        ids.push(NISSAN.to_owned());
    }

    let mut runtimes = Runtimes::new(None)?;
    let track = runtimes.build_track();
    let mut initial = create_car(&track, CAR_DEFS[3], 0);
    initial.x = 0.0;
    initial.y = 0.0;
    initial.angle = 0.0;
    let reports = ids
        .iter()
        .map(|id| run(id, &initial, dt, lateral_mu_override, &mut trace))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(writer) = &mut trace {
        writer.flush()?;
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}

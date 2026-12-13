//! Offline comparison against a pinned two-second real-car trace.
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, WORLD_UNITS_PER_METER,
    dynamics::{STEER_LIMIT_RAD, advance},
    physics::{create_car, norm_angle},
    vehicle::RunningGear,
};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    f64::consts::TAU,
    fs::File,
    io::{BufWriter, Read, Write},
    path::PathBuf,
};

const FIXTURE: &str = include_str!("../../../evidence/fixtures/stanford-grandsport.json");
const HELP: &str = "Usage: stanford_replay [--input prepared.json] [--trace-csv comparison.csv] [--empirical-tires]\nDefaults to the pinned 1963 Corvette Grand Sport fixture. --empirical-tires selects the experimental chassis 004 lateral fit. Refer to evidence/stanford-replay.md.";

#[derive(Deserialize)]
struct Fixture {
    attribution: String,
    dataset: String,
    license: String,
    source_csv: String,
    start_ms: u32,
    end_ms: u32,
    sample_ms: u32,
    chassis: Chassis,
    steering_handwheel_left_right_deg: Vec<[f64; 3]>,
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chassis {
    wheelbase: f64,
    track_front: Option<f64>,
    track_rear: f64,
    mass: f64,
    mass_front: f64,
    #[serde(rename = "rollingCircumferenceRL")]
    left_rear_circumference: f64,
    #[serde(rename = "rollingCircumferenceRR")]
    right_rear_circumference: f64,
    diff_ratio: f64,
    gear_ratio1: f64,
    gear_ratio2: f64,
    gear_ratio3: f64,
    gear_ratio4: f64,
}

impl Chassis {
    fn running_gear(&self) -> RunningGear {
        let rear_circumference =
            (self.left_rear_circumference + self.right_rear_circumference) / 2.0;
        RunningGear {
            forza: None,
            source: "Stanford Revs Corvette 004; measured setup and explicit estimates",
            length_m: 4.4,
            width_m: 1.8,
            height_m: None,
            height_source: None,
            visible_width_m: 1.8,
            wheelbase_m: self.wheelbase,
            front_overhang_fraction: None,
            front_overhang_source: None,
            front_track_m: self.track_front,
            rear_track_m: self.track_rear,
            steering_lock_rad: STEER_LIMIT_RAD,
            rear_steering: None,
            mass_kg: self.mass,
            is_motorcycle: false,
            motorcycle_fuel_l: 0.0,
            motorcycle_fluids_and_battery_kg: 0.0,
            front_weight: self.mass_front / self.mass,
            cg_height_m: 0.50,
            front_drive_fraction: 0.0,
            electric_drive: false,
            cvt: None,
            hybrid: None,
            power_kw: 362.0,
            power_rpm: 6000.0,
            // Torque derived at the published peak-power point. Torque at other RPM is estimated.
            torque_nm: 362_000.0 * 60.0 / (TAU * 6000.0),
            torque_rpm: 6000.0,
            redline_rpm: 6600.0,
            torque_curve: &[],
            gears: [
                self.gear_ratio1,
                self.gear_ratio2,
                self.gear_ratio3,
                self.gear_ratio4,
                0.0,
                0.0,
                0.0,
                0.0,
            ],
            gear_count: 4,
            final_drive: self.diff_ratio,
            gearset_reduction: None,
            reverse_ratio: 3.0,
            lift_area_m2: 0.0,
            axle_lift_area_m2: None,
            tire_radius_m: rear_circumference / TAU,
            drag_area_m2: 0.70,
            road_load: None,
            governed_speed_mps: None,
            rolling_coeff: 0.013,
            tire_mu: 1.0,
            service_brake_mu: None,
            brake_force_caps_n: None,
            lateral_mu: None,
            cornering_stiffness_per_load: [9.0; 2],
            suspension: None,
            tires: None,
            front_diff: frankenrace_sim::driveline::AxleDiffSpec::default(),
            rear_diff: frankenrace_sim::driveline::AxleDiffSpec::default(),
            awd_control: None,
            turbo: None,
            drivetrain_inertia: None,
            abs_enabled: [false, false], // 1963 Corvette Grand Sport race car has no ABS
            assists: frankenrace_sim::DriverAssists::default(),
            active_wing_rear_area_m2: 0.0,
            fan_downforce_n: 0.0,
            yaw_inertia_scale: 1.0,
            drive_efficiency: 0.90,
            shift_time_s: 0.25,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    handwheel_angle: f64,
    throttle: f64,
    brake: f64,
    clutch: f64,
    engine_speed: f64,
    #[serde(rename = "vxCG")]
    vx_cg: f64,
    #[serde(rename = "vyCG")]
    vy_cg: f64,
    #[serde(rename = "axCG")]
    ax_cg: f64,
    #[serde(rename = "ayCG")]
    ay_cg: f64,
    yaw_angle: f64,
    yaw_rate: f64,
    latitude: f64,
    longitude: f64,
}

impl Sample {
    fn estimated_gear(&self, gear: &RunningGear) -> usize {
        let rpm_at_final_drive =
            self.vx_cg.abs() * 60.0 * gear.final_drive / (TAU * gear.tire_radius_m);
        gear.gears[..gear.gear_count]
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (self.engine_speed - rpm_at_final_drive * *a)
                    .abs()
                    .total_cmp(&(self.engine_speed - rpm_at_final_drive * *b).abs())
            })
            .map_or(1, |(i, _)| i + 1)
    }
}

fn road_wheel_angle(handwheel_deg: f64, calibration: &[[f64; 3]]) -> Result<f64, String> {
    let pair = calibration
        .windows(2)
        .find(|pair| (pair[0][0]..=pair[1][0]).contains(&handwheel_deg))
        .ok_or_else(|| format!("handwheel angle {handwheel_deg}° outside measured calibration"))?;
    let [hand0, left0, right0] = pair[0];
    let [hand1, left1, right1] = pair[1];
    let part = (handwheel_deg - hand0) / (hand1 - hand0);
    let left = left0 + (left1 - left0) * part;
    let right = right0 + (right1 - right0) * part;
    Ok(((left + right) / 2.0).to_radians())
}

struct LocalFrame {
    latitude_rad: f64,
    longitude_rad: f64,
    yaw_rad: f64,
}

impl LocalFrame {
    fn position(&self, sample: &Sample) -> (f64, f64) {
        // Small local tangent plane using WGS84 meridional and prime vertical radii.
        const SEMI_MAJOR_M: f64 = 6_378_137.0;
        const ECCENTRICITY_SQUARED: f64 = 0.006_694_379_990_14;
        let (sin_lat, cos_lat) = self.latitude_rad.sin_cos();
        let q = 1.0 - ECCENTRICITY_SQUARED * sin_lat.powi(2);
        let north = (sample.latitude.to_radians() - self.latitude_rad)
            * SEMI_MAJOR_M
            * (1.0 - ECCENTRICITY_SQUARED)
            / q.powf(1.5);
        let west = (self.longitude_rad - sample.longitude.to_radians()) * SEMI_MAJOR_M * cos_lat
            / q.sqrt();
        let (sin_yaw, cos_yaw) = self.yaw_rad.sin_cos();
        (
            north * cos_yaw + west * sin_yaw,
            -north * sin_yaw + west * cos_yaw,
        )
    }
}

#[derive(Default, Serialize)]
struct Metric {
    measured_min: f64,
    measured_max: f64,
    simulated_min: f64,
    simulated_max: f64,
    measured_final: f64,
    simulated_final: f64,
    bias: f64,
    rmse: f64,
    max_absolute_error: f64,
    residual_p05_p50_p95: [f64; 3],
    #[serde(skip)]
    residuals: Vec<f64>,
}

impl Metric {
    fn push(&mut self, count: usize, observed: f64, predicted: f64) {
        if count == 1 {
            self.measured_min = observed;
            self.measured_max = observed;
            self.simulated_min = predicted;
            self.simulated_max = predicted;
        }
        self.measured_min = self.measured_min.min(observed);
        self.measured_max = self.measured_max.max(observed);
        self.simulated_min = self.simulated_min.min(predicted);
        self.simulated_max = self.simulated_max.max(predicted);
        self.measured_final = observed;
        self.simulated_final = predicted;
        let error = predicted - observed;
        self.residuals.push(error);
        self.bias += (error - self.bias) / count as f64;
        self.rmse += (error * error - self.rmse) / count as f64;
        self.max_absolute_error = self.max_absolute_error.max(error.abs());
    }

    fn finish(mut self) -> Self {
        self.rmse = self.rmse.sqrt();
        self.residuals.sort_unstable_by(f64::total_cmp);
        self.residual_p05_p50_p95 = [0.05, 0.50, 0.95].map(|quantile| {
            let rank = quantile * (self.residuals.len() - 1) as f64;
            let lo = rank.floor() as usize;
            let hi = rank.ceil() as usize;
            self.residuals[lo] + (rank - lo as f64) * (self.residuals[hi] - self.residuals[lo])
        });
        self
    }
}

const METRIC_NAMES: [&str; 8] = [
    "forward_speed_mps",
    "lateral_speed_mps",
    "yaw_rate_deg_s",
    "heading_change_deg",
    "longitudinal_acceleration_mps2",
    "lateral_acceleration_mps2",
    "forward_position_m",
    "lateral_position_m",
];

fn run(
    fixture: Fixture,
    csv: Option<PathBuf>,
    empirical_tires: bool,
) -> Result<(), Box<dyn Error>> {
    let mut gear = fixture.chassis.running_gear();
    if empirical_tires {
        if fixture.dataset != "https://purl.stanford.edu/tt103jr6546"
            || !fixture
                .source_csv
                .strip_prefix("https://stacks.stanford.edu/file/druid:tt103jr6546/")
                .is_some_and(|name| name.ends_with("_grandsport.csv") && !name.contains('/'))
        {
            return Err(
                "--empirical-tires requires a Stanford Corvette Grand Sport 004 fixture".into(),
            );
        }
        // See scripts/stanford/fit_stanford_004.py and evidence/stanford-replay.md.
        gear.cornering_stiffness_per_load = [13.981807515971747, 16.587090175394106];
        gear.lateral_mu = Some(1.079781412195874);
    }
    let mut trace = csv.map(File::create).transpose()?.map(BufWriter::new);
    if let Some(writer) = &mut trace {
        write!(
            writer,
            "elapsed_s,handwheel_deg,road_wheel_command_deg,simulated_road_wheel_deg,throttle_pct,brake_pct,clutch_pct,measured_rpm,simulated_rpm,simulated_gear"
        )?;
        for metric in METRIC_NAMES {
            write!(
                writer,
                ",measured_{metric},simulated_{metric},residual_{metric}"
            )?;
        }
        writeln!(writer)?;
    }

    let first = fixture.samples.first().ok_or("empty trace")?;
    let dt = f64::from(fixture.sample_ms) / 1000.0;
    let sample_count = fixture.samples.len();
    if sample_count < 2
        || !(0.001..=0.02).contains(&dt)
        || u64::from(fixture.start_ms) + (sample_count - 1) as u64 * u64::from(fixture.sample_ms)
            != u64::from(fixture.end_ms)
        || fixture
            .samples
            .iter()
            .any(|row| row.brake != 0.0 || row.clutch != 0.0)
    {
        return Err(
            "expected a uniformly sampled trace with neither brake nor clutch engaged".into(),
        );
    }

    let initial_gear = first.estimated_gear(&gear);
    let frame = LocalFrame {
        latitude_rad: first.latitude.to_radians(),
        longitude_rad: first.longitude.to_radians(),
        yaw_rad: first.yaw_angle.to_radians(),
    };
    let mut runtimes = Runtimes::new(None)?;
    let track = runtimes.build_track();
    let mut car = create_car(&track, CAR_DEFS[3], 0);
    (car.x, car.y, car.angle) = (0.0, 0.0, 0.0);
    car.vx = first.vx_cg * WORLD_UNITS_PER_METER;
    car.vy = first.vy_cg * WORLD_UNITS_PER_METER;
    car.v_fwd = car.vx;
    car.v_lat = car.vy;
    car.speed = car.vx.hypot(car.vy);
    car.ang_vel = first.yaw_rate.to_radians();
    car.wheel_angle = road_wheel_angle(
        first.handwheel_angle,
        &fixture.steering_handwheel_left_right_deg,
    )?;
    car.dynamics.gear = initial_gear;
    car.dynamics.rpm = first.engine_speed;
    let mut metrics = std::array::from_fn::<_, 8, _>(|_| Metric::default());
    let mut model_shift_count = 0;
    let mut final_position_error_m = 0.0;
    let mut position_error_checkpoints = Vec::new();

    for (index, pair) in fixture.samples.windows(2).enumerate() {
        // Supply previous row's recorded commands over the interval and score at its end.
        let input = &pair[0];
        let measured = &pair[1];
        let angle = road_wheel_angle(
            input.handwheel_angle,
            &fixture.steering_handwheel_left_right_deg,
        )?;
        car.steer = angle / gear.steering_lock_rad;
        car.throttle = input.throttle / 100.0;
        car.brake = input.brake / 100.0;
        let prior_gear = car.dynamics.gear;
        advance(&mut car, &gear, 1.0, false, 0.0, f64::INFINITY, dt);
        model_shift_count += u32::from(car.dynamics.gear != prior_gear);

        let (x, y) = frame.position(measured);
        let observed = [
            measured.vx_cg,
            measured.vy_cg,
            measured.yaw_rate,
            norm_angle(measured.yaw_angle.to_radians() - frame.yaw_rad).to_degrees(),
            measured.ax_cg,
            measured.ay_cg,
            x,
            y,
        ];
        let predicted = [
            car.v_fwd / WORLD_UNITS_PER_METER,
            car.v_lat / WORLD_UNITS_PER_METER,
            car.ang_vel.to_degrees(),
            car.angle.to_degrees(),
            car.dynamics.ax_mps2,
            car.dynamics.ay_mps2,
            car.x / WORLD_UNITS_PER_METER,
            car.y / WORLD_UNITS_PER_METER,
        ];
        if !predicted.iter().all(|value| value.is_finite()) {
            return Err(format!("non-finite simulation state at sample {}", index + 1).into());
        }
        final_position_error_m = (predicted[6] - observed[6]).hypot(predicted[7] - observed[7]);
        let elapsed_ms = (index + 1) as u64 * u64::from(fixture.sample_ms);
        if elapsed_ms.is_multiple_of(500) || index + 2 == sample_count {
            position_error_checkpoints.push(serde_json::json!({
                "elapsed_s": elapsed_ms as f64 / 1000.0,
                "position_error_m": final_position_error_m
            }));
        }
        for ((metric, measured), predicted) in metrics.iter_mut().zip(observed).zip(predicted) {
            metric.push(index + 1, measured, predicted);
        }
        if let Some(writer) = &mut trace {
            write!(
                writer,
                "{:.3},{:.3},{:.6},{:.6},{:.3},{:.3},{:.3},{:.0},{:.3},{}",
                (index + 1) as f64 * dt,
                input.handwheel_angle,
                angle.to_degrees(),
                car.wheel_angle.to_degrees(),
                input.throttle,
                input.brake,
                input.clutch,
                measured.engine_speed,
                car.dynamics.rpm,
                car.dynamics.gear,
            )?;
            for (measured, simulated) in observed.into_iter().zip(predicted) {
                write!(
                    writer,
                    ",{measured:.6},{simulated:.6},{:.6}",
                    simulated - measured
                )?;
            }
            writeln!(writer)?;
        }
    }

    if let Some(writer) = &mut trace {
        writer.flush()?;
    }
    let errors: std::collections::BTreeMap<_, _> = METRIC_NAMES
        .into_iter()
        .zip(metrics)
        .map(|(name, metric)| (name, metric.finish()))
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "attribution": fixture.attribution,
            "dataset": fixture.dataset,
            "license": fixture.license,
            "source_csv": fixture.source_csv,
            "start_s": f64::from(fixture.start_ms) / 1000.0,
            "end_s": f64::from(fixture.end_ms) / 1000.0,
            "scored_rows": sample_count - 1,
            "sample_dt_s": dt,
            "initial_gear": initial_gear,
            "model_shift_count": model_shift_count,
            "final_position_error_m": final_position_error_m,
            "position_error_checkpoints": position_error_checkpoints,
            "errors": errors
        }))?
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut input = None;
    let mut output = None;
    let mut empirical_tires = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--input") => {
                input = Some(PathBuf::from(args.next().ok_or("--input requires a path")?))
            }
            Some("--trace-csv") => {
                output = Some(PathBuf::from(
                    args.next().ok_or("--trace-csv requires a path")?,
                ))
            }
            Some("--empirical-tires") => empirical_tires = true,
            Some("-h" | "--help") => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("unrecognized argument {arg:?}; see --help").into()),
        }
    }
    let fixture = if let Some(path) = input {
        let mut text = String::new();
        File::open(path)?.read_to_string(&mut text)?;
        serde_json::from_str(&text)?
    } else {
        serde_json::from_str(FIXTURE)?
    };
    run(fixture, output, empirical_tires)
}

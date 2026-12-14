//! Replay fixed-rate normalized controls from a standing start on dry level tarmac.
//! Observations describe the end of each sample and never feed back into the car.
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, WORLD_UNITS_PER_METER, car_catalog,
    dynamics::{advance, trace_flat_road},
    physics::create_car,
};
use serde::Deserialize;
use std::{
    env,
    error::Error,
    fs,
    io::{BufWriter, Write},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capture {
    car: String,
    source: String,
    hz: f64,
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    throttle: f64,
    brake: f64,
    steer: f64,
    speed_mps: f64,
    yaw_rad_s: Option<f64>,
    lateral_mps2: Option<f64>,
    rpm: Option<f64>,
    wheel_rad_s: Option<[f64; 4]>,
}

impl Capture {
    fn valid(&self) -> bool {
        !self.source.trim().is_empty()
            && (10.0..=1000.0).contains(&self.hz)
            && !self.samples.is_empty()
            && self.samples.iter().all(|s| {
                (0.0..=1.0).contains(&s.throttle)
                    && (0.0..=1.0).contains(&s.brake)
                    && (-1.0..=1.0).contains(&s.steer)
                    && s.speed_mps >= 0.
                    && s.rpm.is_none_or(|r| r >= 0.)
            })
    }
}

/// Two snapshots per catalog car using a common maneuver. No recorded observations.
fn probes() -> Result<(), Box<dyn Error>> {
    let mut rt = Runtimes::new(None)?;
    let mut initial = create_car(&rt.build_track(), CAR_DEFS[3], 0);
    initial.angle = 0.;
    let mut output = BufWriter::new(std::io::stdout().lock());
    for model in &car_catalog().cars {
        let gear = model.running_gear();
        let mut car = initial.clone();
        for (frames, throttle, brake, steer) in [(120, 1., 0., 0.), (30, 0., 1., 0.2)] {
            car.throttle = throttle;
            car.brake = brake;
            car.steer = steer;
            for _ in 1..frames {
                advance(&mut car, &gear, 1., false, 0., f64::INFINITY, 1. / 60.);
            }
            let steps = trace_flat_road(&mut car, &gear, 1. / 60.);
            let state = &car.dynamics;
            let snapshot = serde_json::json!({
                "car": model.id, "time_s": if brake > 0. {2.5} else {2.},
                "throttle": throttle, "brake": brake, "steer": steer,
                "rpm": state.rpm, "gear": state.gear, "speed_mps": car.speed / WORLD_UNITS_PER_METER,
                "yaw_rad_s": car.ang_vel, "ax_mps2": state.ax_mps2, "ay_mps2": state.ay_mps2,
                "wheel_state": state.wheels.map(|w| serde_json::json!({
                    "omega_rad_s": w.omega_rad_s, "longitudinal_n": w.longitudinal_n,
                    "lateral_n": w.lateral_n, "load_n": w.load_n, "slip_ratio": w.slip_ratio,
                    "slip_angle_rad": w.slip_angle_rad, "temp_c": w.temp_c,
                    "camber_rad": w.camber_rad, "steer_rad": w.steer_rad, "abs_active": w.abs_active,
                    "locked": w.locked, "susp_travel_m": w.susp_travel_m
                })),
                "last_substep": steps.last()
            });
            writeln!(output, "{snapshot}")?;
        }
    }
    output.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = env::args()
        .nth(1)
        .ok_or("Provide a local capture JSON file")?;
    if file == "--probes" {
        return probes();
    }
    let mut diagnostics = env::args()
        .nth(2)
        .map(fs::File::create)
        .transpose()?
        .map(BufWriter::new);
    let capture: Capture = serde_json::from_slice(&fs::read(file)?)?;
    if !capture.valid() {
        return Err("Invalid sample rate, source, or controls".into());
    }
    let model = car_catalog()
        .by_id(&capture.car)
        .ok_or("Missing car in active catalog")?;
    let gear = model.running_gear();
    let mut rt = Runtimes::new(None)?;
    let mut car = create_car(&rt.build_track(), CAR_DEFS[3], 0);
    car.angle = 0.;
    let mut stats = [ErrorStats::default(); 8];
    println!(
        "time_s,speed_mps,yaw_rad_s,lateral_mps2,speed_error,yaw_error,lateral_error,rpm,gear,rpm_error,fl_rad_s,fr_rad_s,rl_rad_s,rr_rad_s,fl_error,fr_error,rl_error,rr_error"
    );
    for (i, s) in capture.samples.iter().enumerate() {
        car.throttle = s.throttle;
        car.brake = s.brake;
        car.steer = s.steer;
        if let Some(out) = diagnostics.as_mut() {
            let steps = trace_flat_road(&mut car, &gear, 1. / capture.hz);
            serde_json::to_writer(&mut *out, &steps)?;
            writeln!(out)?;
        } else {
            advance(
                &mut car,
                &gear,
                1.,
                false,
                0.,
                f64::INFINITY,
                1. / capture.hz,
            );
        }
        let speed = car.speed / WORLD_UNITS_PER_METER;
        let yaw = car.ang_vel;
        let lateral = car.dynamics.ay_mps2;
        let rpm = car.dynamics.rpm;
        let wheels = car.dynamics.wheels.map(|w| w.omega_rad_s);
        let observed = [Some(s.speed_mps), s.yaw_rad_s, s.lateral_mps2, s.rpm];
        let actual = [speed, yaw, lateral, rpm];
        let mut err = Vec::new();
        for (k, (predicted, reference)) in actual
            .into_iter()
            .zip(observed)
            .chain(
                wheels
                    .into_iter()
                    .enumerate()
                    .map(|(i, w)| (w, s.wheel_rad_s.map(|a| a[i]))),
            )
            .enumerate()
        {
            if !predicted.is_finite() {
                return Err("Non-finite telemetry".into());
            }
            err.push(
                stats[k]
                    .record(predicted, reference)
                    .map(|x| x.to_string())
                    .unwrap_or_default(),
            );
        }
        println!(
            "{},{speed},{yaw},{lateral},{},{},{},{rpm},{},{},{},{},{},{},{}",
            (i + 1) as f64 / capture.hz,
            err[0],
            err[1],
            err[2],
            car.dynamics.gear,
            err[3],
            wheels[0],
            wheels[1],
            wheels[2],
            wheels[3],
            err[4..].join(",")
        );
    }
    if let Some(out) = diagnostics.as_mut() {
        out.flush()?;
    }
    eprintln!("{} from {}", capture.car, capture.source);
    for (label, stat) in [
        "speed_mps",
        "yaw_rad_s",
        "lateral_mps2",
        "rpm",
        "fl_rad_s",
        "fr_rad_s",
        "rl_rad_s",
        "rr_rad_s",
    ]
    .iter()
    .zip(stats)
    {
        if stat.n > 0 {
            eprintln!(
                "{label}: n={} rms={} peak={}",
                stat.n,
                (stat.squared / stat.n as f64).sqrt(),
                stat.peak
            );
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
struct ErrorStats {
    n: usize,
    squared: f64,
    peak: f64,
}

impl ErrorStats {
    fn record(&mut self, predicted: f64, observed: Option<f64>) -> Option<f64> {
        let error = predicted - observed?;
        self.n += 1;
        self.squared += error * error;
        self.peak = self.peak.max(error.abs());
        Some(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_channels_never_count_as_zeroes() {
        let mut stats = ErrorStats::default();
        assert_eq!(stats.record(12., None), None);
        assert_eq!(stats.record(2., Some(0.)), Some(2.));
        assert_eq!(stats.n, 1);
        assert_eq!(stats.squared, 4.);
    }

    #[test]
    fn rejects_empty_series_invalid_rates_and_out_of_range_controls() {
        let mut c = Capture {
            source: "fixture".into(),
            car: "demo".into(),
            hz: 60.,
            samples: vec![],
        };
        assert!(!c.valid());
        c.samples.push(Sample {
            throttle: 1.,
            brake: 0.,
            steer: -1.,
            speed_mps: 0.,
            yaw_rad_s: None,
            lateral_mps2: None,
            rpm: Some(800.),
            wheel_rad_s: Some([0.; 4]),
        });
        assert!(c.valid());
        c.hz = 0.;
        assert!(!c.valid());
        c.hz = 120.;
        c.samples[0].steer = 1.1;
        assert!(!c.valid());
    }
}

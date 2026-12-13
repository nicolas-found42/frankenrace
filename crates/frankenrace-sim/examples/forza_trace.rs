//! Replay fixed-rate normalized controls from a standing start on dry level tarmac.
//! Observations describe the end of each sample and never feed back into the car.
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, WORLD_UNITS_PER_METER, car_catalog, dynamics::advance, physics::create_car,
};
use serde::Deserialize;
use std::{env, error::Error, fs};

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
    yaw_rad_s: f64,
    lateral_mps2: f64,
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
            })
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = env::args()
        .nth(1)
        .ok_or("Provide a local capture JSON file")?;
    let capture: Capture = serde_json::from_slice(&fs::read(file)?)?;
    if !capture.valid() {
        return Err("Invalid sample rate, source, or controls".into());
    }
    let model = car_catalog()
        .by_id(&capture.car)
        .filter(|m| m.game == "forza-4")
        .ok_or("Missing FM4 car")?;
    let gear = model.running_gear();
    let mut rt = Runtimes::new(None)?;
    let mut car = create_car(&rt.build_track(), CAR_DEFS[3], 0);
    car.angle = 0.;
    let mut sum = [0_f64; 3];
    let mut max = [0_f64; 3];
    println!("time_s,speed_mps,yaw_rad_s,lateral_mps2,speed_error,yaw_error,lateral_error");
    for (i, s) in capture.samples.iter().enumerate() {
        car.throttle = s.throttle;
        car.brake = s.brake;
        car.steer = s.steer;
        advance(
            &mut car,
            &gear,
            1.,
            false,
            0.,
            f64::INFINITY,
            1. / capture.hz,
        );
        let speed = car.speed / WORLD_UNITS_PER_METER;
        let yaw = car.ang_vel;
        let lateral = car.dynamics.ay_mps2;
        let err = [
            speed - s.speed_mps,
            yaw - s.yaw_rad_s,
            lateral - s.lateral_mps2,
        ];
        for k in 0..3 {
            if !err[k].is_finite() {
                return Err("Non-finite telemetry".into());
            }
            sum[k] += err[k] * err[k];
            max[k] = max[k].max(err[k].abs());
        }
        println!(
            "{},{speed},{yaw},{lateral},{},{},{}",
            (i + 1) as f64 / capture.hz,
            err[0],
            err[1],
            err[2]
        );
    }
    let n = capture.samples.len();
    let rms = sum.map(|e| (e / n as f64).sqrt());
    eprintln!(
        "{} from {} ({n} samples), speed, yaw, lateral RMS {rms:?}, peak absolute {max:?}",
        capture.car, capture.source
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
            yaw_rad_s: 0.,
            lateral_mps2: 0.,
        });
        assert!(c.valid());
        c.hz = 0.;
        assert!(!c.valid());
        c.hz = 120.;
        c.samples[0].steer = 1.1;
        assert!(!c.valid());
    }
}

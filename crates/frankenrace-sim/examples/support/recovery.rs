use frankenrace_sim::{
    CarState, WORLD_UNITS_PER_METER,
    dynamics::{DynamicsState, advance_recovery},
    vehicle::RunningGear,
};
use std::io;

const WARMUP_MPS: f64 = 70.0 / 3.6;
const LOWER_MPS: f64 = 80.0 / 3.6;
const UPPER_MPS: f64 = 120.0 / 3.6;
const MAX_RUN_S: f64 = 90.0;

pub(super) fn supports(gear: &RunningGear, start_gear: usize) -> bool {
    gear.cvt.is_none()
        && gear.hybrid.is_none()
        && !gear.electric_drive
        && !gear.is_motorcycle
        && (1..=gear.gear_count.min(gear.gears.len())).contains(&start_gear)
}

pub(super) fn measure(
    initial: &CarState,
    gear: &RunningGear,
    start_gear: usize,
    dt: f64,
    mut sample: impl FnMut(f64, &CarState) -> io::Result<()>,
) -> io::Result<Option<f64>> {
    if !dt.is_finite() || dt <= 0.0 || !supports(gear, start_gear) {
        return Ok(None);
    }

    let mut car = initial.clone();
    car.angle = 0.0;
    car.ang_vel = 0.0;
    car.vx = WARMUP_MPS * WORLD_UNITS_PER_METER;
    car.vy = 0.0;
    car.speed = car.vx;
    car.v_fwd = car.vx;
    car.v_lat = 0.0;
    car.steer = 0.0;
    car.wheel_angle = 0.0;
    car.brake = 0.0;
    car.handbrake = false;
    car.throttle = 1.0;
    car.dynamics = DynamicsState::default();
    car.dynamics.gear = start_gear;

    let mut lower_time = None;
    let start = car.clone();
    for tick in 0..(MAX_RUN_S / dt).ceil() as u32 {
        let before = car.vx / WORLD_UNITS_PER_METER;
        if !advance_recovery(&mut car, gear, dt) {
            return Ok(None);
        }
        if tick == 0 {
            sample(0.0, &start)?;
        }
        let after = car.vx / WORLD_UNITS_PER_METER;
        let time = f64::from(tick) * dt;
        sample(time + dt, &car)?;
        let crossing = |threshold| {
            (before < threshold && after >= threshold)
                .then(|| time + dt * (threshold - before) / (after - before))
        };
        if lower_time.is_none() {
            lower_time = crossing(LOWER_MPS);
        }
        if let (Some(lower), Some(upper)) = (lower_time, crossing(UPPER_MPS)) {
            return Ok(Some(upper - lower));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use frankenrace_runtimes::Runtimes;
    use frankenrace_sim::{CAR_DEFS, car_catalog, physics::create_car, vehicle::CvtRange};

    fn fixture() -> (CarState, RunningGear) {
        let track = Runtimes::new(None).unwrap().build_track();
        let car = create_car(&track, CAR_DEFS[3], 0);
        let mut gear = car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0006")
            .unwrap()
            .running_gear();
        // The reference calculation below assumes exactly one step at 240 Hz.
        gear.forza = None;
        (car, gear)
    }

    #[test]
    fn measures_from_below_the_gate_in_the_requested_gear() {
        let (initial, gear) = fixture();
        let mut samples = 0;
        let mut previous_time = -1.0;
        let elapsed = measure(&initial, &gear, 6, 1.0 / 120.0, |time, car| {
            if samples == 0 {
                assert!(car.vx / WORLD_UNITS_PER_METER < LOWER_MPS);
                assert_eq!(time, 0.0);
            } else {
                assert_eq!(car.dynamics.rpm, car.dynamics.wheel_implied_input_rpm.unwrap());
            }
            assert!(time > previous_time);
            assert_eq!(car.throttle, 1.0);
            assert_eq!(car.dynamics.gear, 6);
            samples += 1;
            previous_time = time;
            Ok(())
        })
        .unwrap()
        .unwrap();
        let mut car = initial;
        car.angle = 0.0;
        car.vx = (70.0 / 3.6) * WORLD_UNITS_PER_METER;
        car.vy = 0.0;
        car.speed = car.vx;
        car.throttle = 1.0;
        car.dynamics.gear = 6;
        let reference_dt = 1.0 / 240.0;
        let mut crossings = [None, None];
        for frame in 0..(90 * 240) {
            let old = car.vx;
            assert!(advance_recovery(&mut car, &gear, reference_dt));
            assert_eq!(car.dynamics.gear, 6);
            let shaft_rpm = old / WORLD_UNITS_PER_METER * gear.gears[5] * gear.final_drive
                * 60.0 / (std::f64::consts::TAU * gear.tire_radius_m);
            assert!((car.dynamics.rpm - shaft_rpm).abs() < 1e-8);
            for (target_kmh, crossing) in [80.0, 120.0].into_iter().zip(&mut crossings) {
                let target = target_kmh / 3.6 * WORLD_UNITS_PER_METER;
                if crossing.is_none() && old < target && car.vx >= target {
                    *crossing = Some(
                        reference_dt * (f64::from(frame) + (target - old) / (car.vx - old)),
                    );
                }
            }
            if crossings[1].is_some() {
                break;
            }
        }
        let [Some(lower), Some(upper)] = crossings else {
            panic!("reference driver did not reach both gates");
        };
        assert!((elapsed - (upper - lower)).abs() < 1e-5);
        assert!(previous_time > elapsed && samples > 1);
    }

    #[test]
    fn absent_fixed_gears_and_other_drive_types_do_not_trace() {
        let (initial, gear) = fixture();
        let never = |_, _: &CarState| panic!("unavailable fixed gear emitted trace");
        assert_eq!(
            measure(&initial, &gear, 7, 1.0 / 120.0, never).unwrap(),
            None
        );
        let cvt = RunningGear {
            cvt: Some(CvtRange {
                min_ratio: 0.5,
                max_ratio: 2.0,
            }),
            ..gear
        };
        let electric = RunningGear {
            electric_drive: true,
            ..gear
        };
        let bike = RunningGear {
            is_motorcycle: true,
            ..gear
        };
        for spec in [cvt, electric, bike] {
            assert_eq!(
                measure(&initial, &spec, 1, 1.0 / 120.0, never).unwrap(),
                None
            );
        }
    }

    #[test]
    fn a_below_idle_roll_cannot_start_the_named_gear_protocol() {
        let (mut car, gear) = fixture();
        car.angle = 0.0;
        car.throttle = 1.0;
        car.dynamics.gear = 6;
        for speed_kmh in [0.0, 20.0] {
            car.vx = speed_kmh / 3.6 * WORLD_UNITS_PER_METER;
            let initial = [car.x, car.y, car.vx];
            assert!(!advance_recovery(&mut car, &gear, 1.0 / 120.0));
            assert_eq!([car.x, car.y, car.vx], initial);
            assert_eq!(car.dynamics.gear, 6);
            assert_eq!(car.dynamics.wheel_implied_input_rpm, None);
        }
    }

    #[test]
    fn invalid_step_does_not_start_recovery() {
        let (initial, gear) = fixture();
        for dt in [0.0, -0.01, f64::NAN, f64::INFINITY] {
            assert!(
                measure(&initial, &gear, 4, dt, |_, _| {
                    panic!("invalid step started a recovery trace")
                })
                .unwrap()
                .is_none()
            );
        }
    }
}

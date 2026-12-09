//! Check active catalog profiles against independent low-speed tire-center paths.
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, CarState, WORLD_UNITS_PER_METER, car_catalog,
    dynamics::{STEER_LIMIT_RAD, advance},
    physics::{create_car, norm_angle},
    vehicle::RunningGear,
};
use std::{error::Error, f64::consts::TAU};

struct Circle {
    outer_radius: f64,
    rear_radius: f64,
    max_speed_error: f64,
    max_steer_error: f64,
}

fn measuring_points(car: &CarState, spec: &RunningGear, turn: f64) -> [[f64; 2]; 2] {
    let (sin, cos) = car.angle.sin_cos();
    let x = car.x / WORLD_UNITS_PER_METER;
    let y = car.y / WORLD_UNITS_PER_METER;
    let rear = -spec.front_weight * spec.wheelbase_m;
    let front_centers = spec
        .front_wheel_centers_m([x, y], car.angle)
        .expect("turning test requires a known front track");
    [
        [x + rear * cos, y + rear * sin],
        front_centers[usize::from(turn > 0.0)],
    ]
}

fn circle(initial: &CarState, spec: &RunningGear, turn: f64, hz: u32) -> Circle {
    let dt = 1.0 / f64::from(hz);
    let mut car = initial.clone();
    (car.x, car.y, car.angle) = (0.0, 0.0, 0.0);
    car.steer = turn;
    car.vx = WORLD_UNITS_PER_METER;
    car.speed = car.vx;
    car.v_fwd = car.vx;
    let mut integral = 0.0;
    let mut sweep = 0.0;
    let mut lengths = [0.0; 2];
    let mut max_speed_error: f64 = 0.0;
    let mut max_steer_error: f64 = 0.0;
    for tick in 0..(70 * hz) {
        let previous = measuring_points(&car, spec, turn);
        let heading = car.angle;
        let speed_error = 1.0 - car.speed / WORLD_UNITS_PER_METER;
        integral = (integral + 0.4 * speed_error * dt).clamp(-0.2, 0.6);
        let effort = integral + 0.55 * speed_error;
        car.throttle = effort.clamp(0.0, 1.0);
        car.brake = (-effort).clamp(0.0, 1.0);
        advance(&mut car, spec, 1.0, false, 0.0, f64::INFINITY, dt);
        if tick < 12 * hz {
            continue;
        }
        max_speed_error = max_speed_error.max(speed_error.abs());
        max_steer_error =
            max_steer_error.max((car.wheel_angle - turn * spec.steering_lock_rad).abs());
        let step = turn * norm_angle(car.angle - heading);
        assert!(
            step > 0.0,
            "heading must advance in the requested direction"
        );
        let fraction = ((TAU - sweep) / step).min(1.0);
        for (length, (a, b)) in lengths
            .iter_mut()
            .zip(previous.into_iter().zip(measuring_points(&car, spec, turn)))
        {
            *length += (b[0] - a[0]).hypot(b[1] - a[1]) * fraction;
        }
        sweep += step;
        if sweep >= TAU {
            return Circle {
                rear_radius: lengths[0] / TAU,
                outer_radius: lengths[1] / TAU,
                max_speed_error,
                max_steer_error,
            };
        }
    }
    panic!("maximum-lock probe did not complete a circle");
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut runtimes = Runtimes::new(None)?;
    let initial = create_car(&runtimes.build_track(), CAR_DEFS[3], 0);
    let mut arguments = std::env::args().skip(1).peekable();
    if arguments.peek().is_none() {
        return Err("supply catalog IDs, optionally followed by a front track in meters".into());
    }
    println!(
        "catalog_id,hz,direction,mode,virtual_lock_rad,ideal_outer_m,actual_outer_m,ideal_rear_m,actual_rear_m,max_speed_error_mps,max_steer_error_rad,front_track_m,front_track_basis"
    );
    while let Some(id) = arguments.next() {
        let active = car_catalog()
            .by_id(&id)
            .ok_or("unknown catalog ID")?
            .running_gear();
        let (track, basis) =
            if let Some(track) = arguments.peek().and_then(|s| s.parse::<f64>().ok()) {
                arguments.next();
                if !(track.is_finite() && track > 0.0) {
                    return Err("front track must be finite and positive".into());
                }
                (track, "supplied")
            } else {
                (
                    active
                        .front_track_m
                        .ok_or_else(|| format!("{id}: supply a front track in meters"))?,
                    "catalog",
                )
            };
        for (mode, lock) in [
            ("active", active.steering_lock_rad),
            ("baseline", STEER_LIMIT_RAD),
        ] {
            let spec = RunningGear {
                steering_lock_rad: lock,
                front_track_m: Some(track),
                ..active
            };
            let rear = spec.wheelbase_m / lock.tan();
            let outer = spec.wheelbase_m.hypot(rear + track / 2.0);
            for hz in [120, 240] {
                for (direction, turn) in [("left", 1.0), ("right", -1.0)] {
                    let result = circle(&initial, &spec, turn, hz);
                    assert!(result.max_speed_error < 0.01 && result.max_steer_error < 1e-9);
                    println!(
                        "{id},{hz},{direction},{mode},{lock:.10},{outer:.8},{:.8},{rear:.8},{:.8},{:.10},{:.12},{track:.6},{basis}",
                        result.outer_radius,
                        result.rear_radius,
                        result.max_speed_error,
                        result.max_steer_error
                    );
                }
            }
        }
    }
    Ok(())
}

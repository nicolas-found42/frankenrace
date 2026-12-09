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

fn measuring_points(car: &CarState, spec: &RunningGear, track: f64, turn: f64) -> [[f64; 2]; 2] {
    let (sin, cos) = car.angle.sin_cos();
    let x = car.x / WORLD_UNITS_PER_METER;
    let y = car.y / WORLD_UNITS_PER_METER;
    let rear = -spec.front_weight * spec.wheelbase_m;
    let front = rear + spec.wheelbase_m;
    let outside = -turn * track / 2.0;
    [
        [x + rear * cos, y + rear * sin],
        [
            x + front * cos - outside * sin,
            y + front * sin + outside * cos,
        ],
    ]
}

fn circle(initial: &CarState, spec: &RunningGear, track: f64, turn: f64, hz: u32) -> Circle {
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
        let previous = measuring_points(&car, spec, track, turn);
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
        for (length, (a, b)) in lengths.iter_mut().zip(
            previous
                .into_iter()
                .zip(measuring_points(&car, spec, track, turn)),
        ) {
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
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (vehicles, extra) = arguments.as_chunks::<2>();
    if vehicles.is_empty() || !extra.is_empty() {
        return Err("supply an ID and front track in meters for each car".into());
    }
    println!(
        "catalog_id,hz,direction,mode,virtual_lock_rad,ideal_outer_m,actual_outer_m,ideal_rear_m,actual_rear_m,max_speed_error_mps,max_steer_error_rad"
    );
    for pair in arguments.as_chunks::<2>().0 {
        let id = &pair[0];
        let track: f64 = pair[1].parse()?;
        let active = car_catalog()
            .by_id(id)
            .ok_or("unknown catalog ID")?
            .running_gear();
        for (mode, lock) in [
            ("active", active.steering_lock_rad),
            ("baseline", STEER_LIMIT_RAD),
        ] {
            let spec = RunningGear {
                steering_lock_rad: lock,
                ..active
            };
            let rear = spec.wheelbase_m / lock.tan();
            let outer = spec.wheelbase_m.hypot(rear + track / 2.0);
            for hz in [120, 240] {
                for (direction, turn) in [("left", 1.0), ("right", -1.0)] {
                    let result = circle(&initial, &spec, track, turn, hz);
                    assert!(result.max_speed_error < 0.01 && result.max_steer_error < 1e-9);
                    println!(
                        "{id},{hz},{direction},{mode},{lock:.10},{outer:.8},{:.8},{rear:.8},{:.8},{:.10},{:.12}",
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

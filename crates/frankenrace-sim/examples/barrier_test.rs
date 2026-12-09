//! Free planar replay of the measured TTI 490024-2-1 approach against a straight wall.
use frankenrace_runtimes::ffi::{TRACK_N, TrackData};
use frankenrace_sim::{
    CAR_DEFS, Rng, WORLD_UNITS_PER_METER as SCALE, car_catalog,
    physics::{Barriers, CarBasis, Effects, create_car, resolve_barrier_collision},
};
use serde_json::json;

const METRES_PER_INCH: f64 = 0.0254;
const METRES_PER_SECOND_PER_MPH: f64 = 0.44704;
const TEST_LENGTH_M: f64 = 223.75 * METRES_PER_INCH;
const TEST_WIDTH_M: f64 = 78.25 * METRES_PER_INCH;
const TEST_MASS_KG: f64 = 5053.0 * 0.45359237;
const IMPACT_SPEED_MPH: f64 = 64.4;
const IMPACT_ANGLE_DEG: f64 = 25.5;
const WALL_Y_M: f64 = 15.0;
const SEGMENT_M: f64 = 3.0;
const RUN_SECONDS: u32 = 2;

fn straight_section_track() -> TrackData {
    // Use the middle of the first edge of a closed rectangular centreline.
    // The C track query needs a closed polyline, but the test never nears a turn.
    let edge_samples = TRACK_N / 4;
    let edge_m = edge_samples as f64 * SEGMENT_M;
    let mut track = TrackData {
        seg_len: SEGMENT_M * SCALE,
        total_len: TRACK_N as f64 * SEGMENT_M * SCALE,
        max_x: edge_m * SCALE,
        max_y: edge_m * SCALE,
        ..Default::default()
    };
    for i in 0..TRACK_N {
        let d = (i % edge_samples) as f64 * SEGMENT_M;
        let (x, y, tx, ty) = match i / edge_samples {
            0 => (d, 0.0, 1.0, 0.0),
            1 => (edge_m, d, 0.0, 1.0),
            2 => (edge_m - d, edge_m, -1.0, 0.0),
            _ => (0.0, edge_m - d, 0.0, -1.0),
        };
        track.pts_x[i] = x * SCALE;
        track.pts_y[i] = y * SCALE;
        track.tan_x[i] = tx;
        track.tan_y[i] = ty;
        track.norm_x[i] = -ty;
        track.norm_y[i] = tx;
    }
    track
}

fn run(hz: u32) -> serde_json::Value {
    let track = straight_section_track();
    let barriers = Barriers::from_symmetric(vec![WALL_Y_M * SCALE; TRACK_N], false);
    let mut car = create_car(&track, CAR_DEFS[0], 0);
    // Only geometry and operating mass are used by the barrier solver. The
    // template supplies inert fields needed to construct a RunningGear.
    let mut gear = car_catalog().cars[0].running_gear();
    gear.is_motorcycle = false;
    gear.length_m = TEST_LENGTH_M;
    gear.width_m = TEST_WIDTH_M;
    gear.mass_kg = TEST_MASS_KG;
    // The test report supplies body dimensions but no axle-to-bumper split.
    gear.front_overhang_fraction = None;
    gear.front_overhang_source = None;

    let angle = IMPACT_ANGLE_DEG.to_radians();
    let (sin, cos) = angle.sin_cos();
    let support_y = 0.5 * (TEST_LENGTH_M * sin + TEST_WIDTH_M * cos);
    car.x = track.max_x * 0.5;
    car.y = (WALL_Y_M - support_y - 1.0) * SCALE;
    car.angle = angle;
    car.seg_idx = (TRACK_N / 8) as i32;
    car.speed = IMPACT_SPEED_MPH * METRES_PER_SECOND_PER_MPH * SCALE;
    car.vx = car.speed * cos;
    car.vy = car.speed * sin;

    let dt = 1.0 / f64::from(hz);
    let mut effects = Effects::default();
    let mut rng = Rng::new(1);
    let mut first_contact = None;
    let mut last_contact = None;
    let mut impulse_steps = 0;
    let mut max_yaw_rad_s: f64 = 0.0;
    let mut exit_velocity = None;
    for step in 1..=RUN_SECONDS * hz {
        car.x += car.vx * dt;
        car.y += car.vy * dt;
        car.angle += car.ang_vel * dt;
        let (nfy, nfx) = car.angle.sin_cos();
        let basis = CarBasis {
            nfx,
            nfy,
            nrx: -nfy,
            nry: nfx,
            abs_lat: 0.0,
        };
        let location = (car.x, car.y);
        let velocity = (car.vx, car.vy, car.ang_vel);
        let (track_sample, _) = resolve_barrier_collision(
            &mut car,
            &track,
            &barriers,
            &gear,
            &basis,
            &mut effects,
            &mut rng,
        );
        assert!(track_sample.seg_idx > 0 && track_sample.seg_idx < (TRACK_N / 4 - 1) as i32);
        assert!(
            track_sample.lat > 0.0,
            "test left the half-plane of the impact wall"
        );
        // Collision strength is a thresholded effects value, so detect the
        // solver's actual positional projection and velocity update separately.
        if (car.x, car.y) != location {
            first_contact.get_or_insert(step);
            last_contact = Some(step);
            exit_velocity = Some((car.vx, car.vy));
        }
        if (car.vx, car.vy, car.ang_vel) != velocity {
            impulse_steps += 1;
        }
        max_yaw_rad_s = max_yaw_rad_s.max(car.ang_vel.abs());
    }
    let first = first_contact.expect("vehicle did not reach the straight wall");
    let last = last_contact.expect("vehicle did not contact the straight wall");
    let (vx, vy) = exit_velocity.expect("no post-contact velocity");
    assert!(
        last < RUN_SECONDS * hz && vy <= 0.0,
        "run did not end after an inward exit"
    );
    json!({
        "hz": hz,
        "dt_s": dt,
        "first_contact_s_from_start": f64::from(first) * dt,
        "last_contact_s_after_first": f64::from(last - first) * dt,
        "exit_speed_mph": vx.hypot(vy) / SCALE / METRES_PER_SECOND_PER_MPH,
        "exit_angle_deg": (-vy).atan2(vx).to_degrees(),
        "impulse_steps": impulse_steps,
        "peak_yaw_rate_rad_s": max_yaw_rad_s,
    })
}

fn main() -> Result<(), serde_json::Error> {
    let summary = json!({
        "test_id": "TTI 490024-2-1",
        "length_m": TEST_LENGTH_M,
        "width_m": TEST_WIDTH_M,
        "mass_kg": TEST_MASS_KG,
        "impact_speed_mph": IMPACT_SPEED_MPH,
        "impact_angle_deg": IMPACT_ANGLE_DEG,
        "measured_exit": {"speed_mph": 48.6, "angle_deg": 8.1, "contact_duration_s": 0.473},
        "observed": [run(60), run(120), run(240)],
    });
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

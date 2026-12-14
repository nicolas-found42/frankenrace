//! Compare flat-road runs against the local disc's stored simulation summaries.
//! cargo run --release -p frankenrace-sim --example forza_compare > runs.csv
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, CarState, WORLD_UNITS_PER_METER as SCALE, car_catalog, dynamics::advance,
    physics::create_car, vehicle::RunningGear, world_collider::find_assets3d_dir,
};
use std::{error::Error, thread};
const MPH: f64 = 0.44704;
const DT: f64 = 1. / 120.;
const NAMES: [&str; 9] = [
    "t60",
    "t100",
    "quarter_s",
    "trap_mps",
    "stop60_m",
    "stop100_m",
    "top_mps",
    "g60",
    "g120",
];

fn step(c: &mut CarState, g: &RunningGear) -> f64 {
    advance(c, g, 1., false, 0., f64::INFINITY, DT);
    assert!(c.speed.is_finite());
    c.speed / SCALE
}

fn rolling(initial: &CarState, g: &RunningGear, v: f64) -> CarState {
    let mut c = initial.clone();
    c.vx = v * SCALE;
    c.v_fwd = c.vx;
    c.speed = c.vx;
    c.dynamics.gear = g.gear_count;
    for (w, r) in c
        .dynamics
        .wheels
        .iter_mut()
        .zip(g.effective_tires().wheel_radii())
    {
        w.omega_rad_s = v / r;
    }
    c
}

fn stop(initial: &CarState, g: &RunningGear, v: f64) -> Option<f64> {
    let mut c = rolling(initial, g, v);
    c.brake = 1.;
    for _ in 0..1800 {
        if step(&mut c, g) < 0.1 {
            return Some(c.x / SCALE);
        }
    }
    None
}

// Slow steering ramp. Reject spins and speeds outside a narrow test window.
// This measures peak sustained lateral force, not instantaneous turn-in.
fn lateral(initial: &CarState, g: &RunningGear, v: f64) -> Option<f64> {
    let mut c = rolling(initial, g, v);
    let mut best = 0_f64;
    // Slide a full half-second window one tick at a time. Disjoint blocks
    // discarded the last valid part of the ramp just before breakaway.
    let mut window = [0.; 60];
    let mut sum = 0.;
    for i in 0..960 {
        c.steer = 0.22 * (i as f64 / 960.) / g.steering_lock_rad;
        c.throttle = ((v - c.speed / SCALE) * 1.5 + 0.15).clamp(0., 1.);
        let speed = step(&mut c, g);
        if (speed - v).abs() > v * 0.035 || c.v_lat.abs() > 0.2 * c.speed {
            break;
        }
        let slot = i % window.len();
        sum -= window[slot];
        window[slot] = c.dynamics.ay_mps2.abs() / 9.80665;
        sum += window[slot];
        if i + 1 >= window.len() {
            best = best.max(sum / window.len() as f64);
        }
    }
    (best > 0.).then_some(best)
}

fn measure(initial: &CarState, g: &RunningGear, quick: bool) -> [Option<f64>; 9] {
    let mut out = [None; 9];
    let mut c = initial.clone();
    if let Some(rpm) = g.forza.and_then(|f| f.staged_rpm()) {
        c.dynamics.rpm = rpm;
    }
    c.throttle = 1.;
    let mut last = 0.;
    let mut peak = 0_f64;
    let mut previous = 0.;
    for i in 0..if quick { 3000 } else { 21600 } {
        let x = c.x / SCALE;
        let v = step(&mut c, g);
        peak = peak.max(v);
        for (idx, target) in [60. * MPH, 100. * MPH].into_iter().enumerate() {
            if last < target && v >= target && out[idx].is_none() {
                out[idx] = Some((i as f64 + (target - last) / (v - last)) * DT);
            }
        }
        if x < 402.336 && c.x / SCALE >= 402.336 {
            let f = (402.336 - x) / (c.x / SCALE - x);
            out[2] = Some((i as f64 + f) * DT);
            out[3] = Some(last + f * (v - last));
        }
        last = v;
        if i % 1200 == 1199 {
            if i >= 3599 && peak - previous < 0.05 {
                break;
            }
            previous = peak;
        }
    }
    if !quick {
        out[6] = Some(peak);
    }
    for (i, mph) in [60., 100.].into_iter().enumerate() {
        out[4 + i] = stop(initial, g, mph * MPH);
    }
    for (i, mph) in [60., 120.].into_iter().enumerate() {
        out[7 + i] = lateral(initial, g, mph * MPH);
    }
    out
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let quick = args.iter().any(|s| s == "--quick");
    let root = find_assets3d_dir().ok_or("Missing assets3d")?;
    let pack: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("forza-4.json"))?)?;
    let cars: Vec<_> = car_catalog()
        .cars
        .iter()
        .filter(|c| {
            c.game == "forza-4"
                && !c.id.ends_with("_slod")
                && (args.iter().all(|a| a.starts_with("--")) || args.contains(&c.id))
        })
        .collect();
    if cars.is_empty() {
        return Err("No matching FM4 cars".into());
    }
    let mut rt = Runtimes::new(None)?;
    let mut initial = create_car(&rt.build_track(), CAR_DEFS[3], 0);
    initial.x = 0.;
    initial.y = 0.;
    initial.angle = 0.;
    let workers = thread::available_parallelism()?.get().min(12);
    let rows = thread::scope(|s| {
        let tasks: Vec<_> = cars
            .chunks(cars.len().div_ceil(workers))
            .map(|chunk| {
                let initial = &initial;
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|c| measure(initial, &c.running_gear(), quick))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        tasks
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    println!("car,metric,reference,measured");
    let mut errors: [Vec<f64>; 9] = Default::default();
    let mut counts = [0; 9];
    for (car, row) in cars.iter().zip(rows) {
        let key = pack["identities"][&car.id].to_string();
        for (i, val) in row.into_iter().enumerate() {
            let reference = pack["profiles"][&key]["targets"][i]
                .as_f64()
                .ok_or("missing target")?;
            if reference <= 0. || quick && i == 6 {
                continue;
            }
            counts[i] += 1;
            if let Some(v) = val {
                errors[i].push((v / reference - 1.).abs() * 100.);
            }
            println!(
                "{},{},{},{}",
                car.id,
                NAMES[i],
                reference,
                val.map(|v| v.to_string()).unwrap_or_default()
            );
        }
    }
    for (i, mut err) in errors.into_iter().enumerate() {
        err.sort_by(f64::total_cmp);
        if !err.is_empty() {
            let n = err.len();
            eprintln!(
                "{} {}/{} median abs {:.2}% p90 {:.2}%",
                NAMES[i],
                n,
                counts[i],
                (err[n / 2] + err[(n - 1) / 2]) / 2.,
                err[(9 * n).div_ceil(10) - 1]
            );
        }
    }
    Ok(())
}

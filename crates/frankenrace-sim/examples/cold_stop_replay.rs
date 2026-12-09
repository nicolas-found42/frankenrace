//! Replay loaded FMVSS 135 cold stops with a fully applied service pedal.
use frankenrace_runtimes::Runtimes;
use frankenrace_sim::{
    CAR_DEFS, CarState, WORLD_UNITS_PER_METER, car_catalog,
    dynamics::{DynamicsState, advance},
    physics::create_car,
    vehicle::RunningGear,
};
use serde::{Deserialize, Serialize};
use std::error::Error;

const RECEIPT: &str = include_str!("../../../evidence/vehicle-sources/fmvss-135-cold-stops.json");
const STOP_SPEED_MPS: f64 = 0.1;

#[derive(Deserialize)]
struct TestCase {
    catalog_id: String,
    match_scope: String,
    comparison_role: String,
    test_record: String,
    source: String,
    sha256: String,
    cold_test_pdf_page: u32,
    gear_state: String,
    cold_test_actual_mass_kg: f64,
    cold_test_axle_mass_kg: AxleMass,
    nominal_cold_start_kmh: f64,
    runs: Vec<RecordedStop>,
}

#[derive(Deserialize)]
struct AxleMass {
    front: f64,
    rear: f64,
}

#[derive(Deserialize)]
struct RecordedStop {
    index: u32,
    measured_initial_kmh: f64,
    actual_distance_m: f64,
    sae_j299_corrected_distance_m: f64,
    maximum_pedal_force_n: Option<f64>,
}

#[derive(Serialize)]
struct SimulatedStop {
    distance_m: f64,
    stop_time_s: f64,
    max_abs_drive_request_n: f64,
}

#[derive(Serialize)]
struct RunResult {
    run: u32,
    measured_initial_kmh: f64,
    measured_actual_m: f64,
    published_corrected_m: f64,
    measured_peak_pedal_force_n: Option<f64>,
    actual_speed_simulation: SimulatedStop,
    stock_driveline_control: SimulatedStop,
    actual_distance_error_m: f64,
    nominal_vs_corrected_error_m: f64,
}

#[derive(Serialize)]
struct Replay<'a> {
    catalog_id: &'a str,
    compare_as: &'a str,
    comparison_role: &'a str,
    test_record: &'a str,
    source: &'a str,
    source_sha256: &'a str,
    cold_test_pdf_page: u32,
    hz: u32,
    stop_speed_mps: f64,
    catalog_mass_kg: f64,
    test_mass_kg: f64,
    front_fraction: f64,
    nominal_cold_start_kmh: f64,
    nominal_speed_simulation: SimulatedStop,
    runs: Vec<RunResult>,
}

fn start_state(initial: &CarState, speed_kmh: f64) -> CarState {
    let forward = speed_kmh / 3.6 * WORLD_UNITS_PER_METER;
    let mut car = initial.clone();
    (car.x, car.y, car.angle, car.ang_vel) = (0.0, 0.0, 0.0, 0.0);
    (car.vx, car.vy, car.v_fwd, car.v_lat, car.speed) = (forward, 0.0, forward, 0.0, forward);
    (car.steer, car.wheel_angle, car.throttle, car.brake) = (0.0, 0.0, 0.0, 1.0);
    car.handbrake = false;
    car.dynamics = DynamicsState::default();
    car
}

fn service_stop(
    initial: &CarState,
    spec: &RunningGear,
    speed_kmh: f64,
    hz: u32,
) -> Result<SimulatedStop, Box<dyn Error>> {
    let dt = 1.0 / f64::from(hz);
    let mut car = start_state(initial, speed_kmh);
    let mut peak_drive_force: f64 = 0.0;
    for tick in 0..(30 * hz) {
        let previous_speed = car.v_fwd / WORLD_UNITS_PER_METER;
        let previous_x = car.x / WORLD_UNITS_PER_METER;
        advance(&mut car, spec, 1.0, false, 0.0, f64::INFINITY, dt);
        if !car.dynamics.drive_request_n.is_finite() {
            return Err("nonfinite drive request".into());
        }
        peak_drive_force = peak_drive_force.max(car.dynamics.drive_request_n.abs());
        let speed = car.v_fwd / WORLD_UNITS_PER_METER;
        if speed <= STOP_SPEED_MPS {
            let fraction = (previous_speed - STOP_SPEED_MPS) / (previous_speed - speed);
            let distance = previous_x + (car.x / WORLD_UNITS_PER_METER - previous_x) * fraction;
            return Ok(SimulatedStop {
                distance_m: distance,
                stop_time_s: (f64::from(tick) + fraction) * dt,
                max_abs_drive_request_n: peak_drive_force,
            });
        }
    }
    Err(format!("the car did not finish braking from {speed_kmh} km/h within 30 seconds").into())
}

fn neutral_stop(
    initial: &CarState,
    loaded: &RunningGear,
    speed_kmh: f64,
    hz: u32,
) -> Result<SimulatedStop, Box<dyn Error>> {
    // The hybrid force path bypasses drive efficiency. Disable both paths
    // in a local copy while retaining its service brakes and road resistance.
    let mut spec = *loaded;
    spec.hybrid = None;
    spec.drive_efficiency = 0.0;
    let stop = service_stop(initial, &spec, speed_kmh, hz)?;
    if stop.max_abs_drive_request_n != 0.0 {
        return Err("neutral equivalent requested a driveline force".into());
    }
    Ok(stop)
}

fn replay<'a>(
    case: &'a TestCase,
    initial: &CarState,
    hz: u32,
) -> Result<Replay<'a>, Box<dyn Error>> {
    let mut spec = car_catalog()
        .by_id(&case.catalog_id)
        .ok_or_else(|| format!("unknown test asset {}", case.catalog_id))?
        .running_gear();
    if spec.is_motorcycle
        || case.gear_state != "neutral"
        || case.runs.len() != 6
        || case.cold_test_actual_mass_kg <= 0.0
        || case.cold_test_axle_mass_kg.front <= 0.0
        || case.cold_test_axle_mass_kg.rear <= 0.0
        || case.nominal_cold_start_kmh != 100.0
    {
        return Err(format!("invalid laden neutral case {}", case.test_record).into());
    }

    let catalog_mass_kg = spec.operating_mass_kg();
    spec.mass_kg = case.cold_test_actual_mass_kg;
    spec.front_weight = case.cold_test_axle_mass_kg.front
        / (case.cold_test_axle_mass_kg.front + case.cold_test_axle_mass_kg.rear);
    let nominal = neutral_stop(initial, &spec, case.nominal_cold_start_kmh, hz)?;
    let mut runs = Vec::with_capacity(case.runs.len());
    for (position, stop) in case.runs.iter().enumerate() {
        if stop.index as usize != position + 1
            || !(95.0..=105.0).contains(&stop.measured_initial_kmh)
            || !(stop.actual_distance_m > 0.0 && stop.sae_j299_corrected_distance_m > 0.0)
        {
            return Err(format!("invalid run {} in {}", stop.index, case.test_record).into());
        }
        let actual = neutral_stop(initial, &spec, stop.measured_initial_kmh, hz)?;
        let stock = service_stop(initial, &spec, stop.measured_initial_kmh, hz)?;
        runs.push(RunResult {
            run: stop.index,
            measured_initial_kmh: stop.measured_initial_kmh,
            measured_actual_m: stop.actual_distance_m,
            published_corrected_m: stop.sae_j299_corrected_distance_m,
            measured_peak_pedal_force_n: stop.maximum_pedal_force_n,
            actual_distance_error_m: actual.distance_m - stop.actual_distance_m,
            actual_speed_simulation: actual,
            stock_driveline_control: stock,
            nominal_vs_corrected_error_m: nominal.distance_m - stop.sae_j299_corrected_distance_m,
        });
    }

    Ok(Replay {
        catalog_id: &case.catalog_id,
        compare_as: &case.match_scope,
        comparison_role: &case.comparison_role,
        test_record: &case.test_record,
        source: &case.source,
        source_sha256: &case.sha256,
        cold_test_pdf_page: case.cold_test_pdf_page,
        hz,
        stop_speed_mps: STOP_SPEED_MPS,
        catalog_mass_kg,
        test_mass_kg: spec.operating_mass_kg(),
        front_fraction: spec.front_weight,
        nominal_cold_start_kmh: case.nominal_cold_start_kmh,
        nominal_speed_simulation: nominal,
        runs,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let cases: Vec<TestCase> = serde_json::from_str(RECEIPT)?;
    let mut runtimes = Runtimes::new(None)?;
    let initial = create_car(&runtimes.build_track(), CAR_DEFS[3], 0);
    let mut reports = Vec::new();
    for case in &cases {
        for hz in [120, 240] {
            reports.push(replay(case, &initial, hz)?);
        }
    }
    println!("{}", serde_json::to_string_pretty(&reports)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_replays_laden_neutral_stops_at_recorded_entry_speeds() -> Result<(), Box<dyn Error>>
    {
        let mut runtime = Runtimes::new(None)?;
        let initial = create_car(&runtime.build_track(), CAR_DEFS[3], 0);
        let cases: Vec<TestCase> = serde_json::from_str(RECEIPT)?;
        assert_eq!(cases.len(), 2);
        for (case, (record, mass, axle_sum, front)) in cases.iter().zip([
            ("C55100", 1789.0, 1790.0, 961.0),
            ("C45107", 1721.0, 1721.0, 889.0),
        ]) {
            let replay = replay(case, &initial, 120)?;
            assert_eq!(replay.test_record, record);
            assert_eq!(replay.test_mass_kg, mass);
            assert_eq!(replay.front_fraction, front / axle_sum);
            assert_eq!(replay.runs.len(), 6);
            let nominal = replay.nominal_speed_simulation.distance_m;
            for run in replay.runs {
                let stop = run.actual_speed_simulation;
                assert_eq!(stop.max_abs_drive_request_n, 0.0);
                assert!(stop.distance_m.is_finite() && stop.distance_m > 0.0);
                assert_eq!(
                    stop.distance_m > nominal,
                    run.measured_initial_kmh > replay.nominal_cold_start_kmh
                );
            }
        }
        Ok(())
    }
}

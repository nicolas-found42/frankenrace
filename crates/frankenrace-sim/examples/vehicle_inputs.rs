//! Write the effective inputs selected by the same garage lookup used in a race.
use frankenrace_sim::{car_catalog, vehicle::RunningGear};
use std::{collections::BTreeMap, io};

#[derive(serde::Serialize)]
struct VehicleInputs {
    #[serde(flatten)]
    gear: RunningGear,
    body_center_offset_m: f64,
}

fn main() -> Result<(), serde_json::Error> {
    let vehicles: BTreeMap<_, _> = car_catalog()
        .cars
        .iter()
        .map(|vehicle| {
            let gear = vehicle.running_gear();
            let body_center_offset_m = gear.body_center_offset_m();
            (
                &vehicle.id,
                VehicleInputs {
                    gear,
                    body_center_offset_m,
                },
            )
        })
        .collect();
    serde_json::to_writer(io::stdout().lock(), &vehicles)
}

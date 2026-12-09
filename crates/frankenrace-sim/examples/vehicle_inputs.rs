//! Write the effective inputs selected by the same garage lookup used in a race.
use frankenrace_sim::car_catalog;
use std::{collections::BTreeMap, io};

fn main() -> Result<(), serde_json::Error> {
    let vehicles: BTreeMap<_, _> = car_catalog()
        .cars
        .iter()
        .map(|vehicle| (&vehicle.id, vehicle.running_gear()))
        .collect();
    serde_json::to_writer(io::stdout().lock(), &vehicles)
}

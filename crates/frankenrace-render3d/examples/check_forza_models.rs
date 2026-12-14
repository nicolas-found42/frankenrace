//! Verify the complete local FM4 cache through the production decoder.
use frankenrace_render3d::{BakedCar3d, find_assets3d_dir};
use frankenrace_sim::{GameFilter, car_catalog};
use std::collections::HashSet;

fn main() -> Result<(), String> {
    let root = find_assets3d_dir().ok_or("Missing assets3d")?.join("cars");
    let catalog = car_catalog();
    let cars = catalog.filter_indices(GameFilter::Forza4, "");
    if cars.is_empty() {
        return Err("No imported FM4 cars".into());
    }
    let mut identities = HashSet::new();
    let mut worst = 0_f64;
    for index in &cars {
        let model = &catalog.cars[*index];
        let gear = model.running_gear();
        let key = model.id.trim_end_matches("_slod");
        let base = catalog
            .by_id(key)
            .ok_or_else(|| format!("Missing stock model {key}"))?
            .running_gear();
        if gear.forza.is_none() || !std::ptr::eq(gear.torque_curve, base.torque_curve) {
            return Err(format!("Wrong stock setup on {}", model.id));
        }
        identities.insert(key);
        let mesh = BakedCar3d::load_file(&root.join(format!("{}.fr3d", model.id)))?;
        if mesh.textures.is_empty()
            || mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
            || mesh.vertices.iter().any(|v| {
                v.pos
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .any(|x| !x.is_finite())
            })
        {
            return Err(format!("Invalid geometry on {}", model.id));
        }
        let node = |id| {
            mesh.nodes
                .iter()
                .find(|n| {
                    n.node_id == id
                        && n.index_count > 0
                        && n.first_index as usize + n.index_count as usize <= mesh.indices.len()
                })
                .ok_or_else(|| format!("{} missing node {id}", model.id))
        };
        node(0)?;
        for id in 1..=4 {
            let [x, y, z] = node(id)?.pivot;
            if (x > 0.) != (id <= 2)
                || y <= 0.
                || (z < 0.) != (id % 2 == 1)
                || node(id + 4)?.pivot != [x, y, z]
            {
                return Err(format!("{} misaligned hub {id}", model.id));
            }
        }
        let span = f64::from(node(1)?.pivot[0] - node(3)?.pivot[0]);
        let delta = (span - gear.wheelbase_m).abs();
        if delta > 0.01 {
            return Err(format!("{} wheelbase delta {delta:.4} m", model.id));
        }
        worst = worst.max(delta);
    }
    println!(
        "{} models, {} stock profiles, largest wheelbase delta {worst:.4} m",
        cars.len(),
        identities.len()
    );
    Ok(())
}

//! Headless 120 Hz deterministic Lab session replay & before/after comparison tool.
//!
//! Usage:
//!   cargo run -p frankenrace-sim --example lab_replay -- <session_dir> [--diff] [--out <dir>]

use frankenrace_sim::{
    LAB_FIXED_DT, LabSessionMeta, RecordedInputTick, ScenarioMetrics, WORLD_UNITS_PER_METER,
    WeekendSim,
};
use std::error::Error;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

fn load_inputs(path: &Path) -> Result<Vec<RecordedInputTick>, Box<dyn Error>> {
    let f = File::open(path)?;
    let mut out = Vec::new();
    for line in BufReader::new(f).lines() {
        let s = line?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        out.push(serde_json::from_str(trimmed)?);
    }
    Ok(out)
}

type RecordedPose = (u64, [f64; 2], f64, f64);

fn load_recorded_poses(path: &Path) -> Result<Vec<RecordedPose>, Box<dyn Error>> {
    let f = File::open(path)?;
    let mut out = Vec::new();
    for line in BufReader::new(f).lines() {
        let s = line?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(trimmed)?;
        let tick = v["sim_tick"].as_u64().unwrap_or(0);
        let x = v["pose"]["x_m"].as_f64().unwrap_or(0.0);
        let y = v["pose"]["y_m"].as_f64().unwrap_or(0.0);
        let h = v["pose"]["heading_rad"].as_f64().unwrap_or(0.0);
        let spd = v["pose"]["v_fwd_mps"].as_f64().unwrap_or(0.0);
        out.push((tick, [x, y], h, spd));
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: lab_replay <session_dir> [--diff] [--out <dir>]");
        std::process::exit(2);
    }
    let session_dir = PathBuf::from(&args[0]);
    let diff_mode = args.iter().any(|a| a == "--diff");

    let meta_raw = std::fs::read_to_string(session_dir.join("session.json"))?;
    let meta: LabSessionMeta = serde_json::from_str(&meta_raw)?;
    let inputs = load_inputs(&session_dir.join("inputs.jsonl"))?;

    let mut sim = WeekendSim::new(true)?;
    sim.set_car_model(0, &meta.car_id);
    sim.set_slot_setup(0, meta.garage_setup);
    sim.set_slot_assists(0, meta.assists);
    sim.set_track(&meta.route_id);
    sim.enter_lab_mode();
    if let Some(sid) = &meta.scenario_id {
        sim.start_lab_scenario(sid);
    } else if let Some(spid) = &meta.spot_id {
        sim.start_lab_spot(spid);
    }

    let mut replayed_poses = Vec::with_capacity(inputs.len());
    for rec in &inputs {
        sim.step_fixed_replay(LAB_FIXED_DT, rec, 1012.0, 820.0);
        let p = sim.player();
        replayed_poses.push((
            rec.tick,
            [p.x / WORLD_UNITS_PER_METER, p.y / WORLD_UNITS_PER_METER],
            p.angle,
            p.v_fwd / WORLD_UNITS_PER_METER,
        ));
    }

    let recorded = load_recorded_poses(&session_dir.join("telemetry.jsonl"))?;
    let mut max_pos_err_m = 0.0f64;
    let mut max_hdg_err_rad = 0.0f64;
    let mut max_spd_err_mps = 0.0f64;
    for (rep, rec) in replayed_poses.iter().zip(recorded.iter()) {
        let pe = (rep.1[0] - rec.1[0]).hypot(rep.1[1] - rec.1[1]);
        let he = (rep.2 - rec.2).abs();
        let se = (rep.3 - rec.3).abs();
        max_pos_err_m = max_pos_err_m.max(pe);
        max_hdg_err_rad = max_hdg_err_rad.max(he);
        max_spd_err_mps = max_spd_err_mps.max(se);
    }

    let metrics_path = session_dir.join("metrics.json");
    if metrics_path.is_file() {
        let prev: ScenarioMetrics = serde_json::from_str(&std::fs::read_to_string(&metrics_path)?)?;
        let now = &sim.scenario_runner.metrics;
        println!(
            "KPI delta: peak_kmh {:.2} -> {:.2} | peak_lat_g {:.3} -> {:.3} | stop_m {:?} -> {:?}",
            prev.peak_speed_kmh,
            now.peak_speed_kmh,
            prev.peak_lat_g,
            now.peak_lat_g,
            prev.stop_dist_100_0_m,
            now.stop_dist_100_0_m
        );
    }

    println!(
        "Replay checked {} ticks: max_pos_err={:.3e} m, max_hdg_err={:.3e} rad, max_spd_err={:.3e} m/s",
        inputs.len(),
        max_pos_err_m,
        max_hdg_err_rad,
        max_spd_err_mps
    );

    if diff_mode && (max_pos_err_m > 1e-6 || max_hdg_err_rad > 1e-6) {
        eprintln!("DETERMINISM MISMATCH exceeded 1e-6 tolerance!");
        std::process::exit(1);
    }
    Ok(())
}

//! Black-box Physics Lab recorder: 120 Hz + per-substep JSONL, 20 Hz CSV, deterministic
//! inputs, timing, event detection, 50 GB tiered pruning, and automatic report generation.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::lab::{LAB_FIXED_DT, LabRuntimeState};
use crate::lab_scenarios::ScenarioMetrics;
use crate::lab_trace::{
    AiInternalsSnapshot, ContactDetail, DetectorTickInput, EventDetectorState,
    GroundQuerySnapshot, InputChainTrace, IntegritySnapshot, LAB_SCHEMA_VERSION,
    RenderTimingRecord, ScenarioSnapshot, SubstepTrace, SurroundingsSnapshot,
    TrackRelTrace, WheelPatchSnapshot, WorldSnapshot,
};
use crate::vehicle::{DriverAssists, GarageSetup};
use crate::{InputState, WORLD_UNITS_PER_METER, WeekendSim};

pub const RECORDINGS_CAP_BYTES: u64 = 50 * 1024 * 1024 * 1024; // 50 GB

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedInputTick {
    pub tick: u64,
    pub t_s: f64,
    pub reverse: bool,
    pub left: bool,
    pub right: bool,
    pub throttle: bool,
    pub brake: bool,
    pub handbrake: bool,
    pub gamepad: Option<[f64; 3]>, // [steer, throttle, brake]
    #[serde(default)]
    pub script_active: bool,
    #[serde(default)]
    pub crosswind_world_mps: [f64; 2],
    #[serde(default)]
    pub water_depth_mm: f64,
    pub scenario_id: Option<String>,
    pub spot_id: Option<String>,
    pub reset_triggered: bool,
}

impl RecordedInputTick {
    pub fn to_input_state(&self) -> InputState {
        InputState {
            reverse: self.reverse,
            left: self.left,
            right: self.right,
            throttle: self.throttle,
            brake: self.brake,
            handbrake: self.handbrake,
            gamepad: self.gamepad.map(|[s, t, b]| {
                crate::GamepadInput::from_wheel_axes(s, t, b)
            }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabSessionMeta {
    pub schema_version: String,
    pub mode: String,
    pub git_sha: String,
    pub git_dirty: bool,
    pub build_profile: String,
    pub fixed_dt_s: f64,
    pub rng_seed: u32,
    pub route_id: String,
    pub car_id: String,
    pub car_name: String,
    pub scenario_id: Option<String>,
    pub spot_id: Option<String>,
    pub assists: DriverAssists,
    pub garage_setup: GarageSetup,
    pub running_gear: serde_json::Value,
    pub limits: serde_json::Value,
    pub os: String,
    pub arch: String,
}

pub struct LabRecorder {
    pub session_dir: PathBuf,
    pub frames_dir: PathBuf,
    pub recordings_root: PathBuf,
    telemetry_jsonl: BufWriter<File>,
    telemetry_csv: BufWriter<File>,
    inputs_jsonl: BufWriter<File>,
    timing_jsonl: BufWriter<File>,
    events_jsonl: BufWriter<File>,
    pub detector: EventDetectorState,
    pub event_count: usize,
    pub tick_count: u64,
    pub marker_count: usize,
    prev_energy_j: Option<f64>,
    prev_surface_id: Option<u32>,
    pub pending_report_status: Arc<Mutex<Option<String>>>,
}

impl LabRecorder {
    pub fn notify_reset(&mut self, pos_m: [f64; 2], vel_mps: [f64; 2], heading_rad: f64) {
        self.prev_energy_j = None;
        self.prev_surface_id = None;
        self.detector.notify_reset(pos_m, vel_mps, heading_rad);
    }
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(28).collect()
}

fn utc_timestamp_folder() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    let h = sod / 3600;
    let m = (sod % 3600) / 60;
    let s = sod % 60;
    // Howard Hinnant civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{d:02}_{h:02}-{m:02}-{s:02}")
}

fn git_info() -> (String, bool) {
    let sha = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into());
    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| !o.stdout.is_empty());
    (sha, dirty)
}

pub fn recordings_root_dir() -> PathBuf {
    let cwd_rec = PathBuf::from("recordings");
    if Path::new("Cargo.lock").is_file() {
        return cwd_rec;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../recordings")
}

impl LabRecorder {
    pub fn start(sim: &WeekendSim, lab: &LabRuntimeState, custom_root: Option<&Path>) -> io::Result<Self> {
        let root = custom_root
            .map(PathBuf::from)
            .unwrap_or_else(recordings_root_dir);
        fs::create_dir_all(&root)?;

        let model = sim.car_model_for("YOU");
        let map_slug = sanitize_slug(&sim.active_route_id);
        let car_slug = sanitize_slug(&model.id);
        let ts = utc_timestamp_folder();
        let mut session_dir = root.join(format!("{ts}_{map_slug}_{car_slug}"));
        let mut suffix = 1u32;
        while session_dir.exists() {
            session_dir = root.join(format!("{ts}_{map_slug}_{car_slug}_{suffix}"));
            suffix += 1;
        }
        let frames_dir = session_dir.join("frames");
        fs::create_dir_all(&frames_dir)?;

        let _ = enforce_storage_cap(&root, Some(&session_dir), RECORDINGS_CAP_BYTES);

        let (git_sha, git_dirty) = git_info();
        let mut gear = sim.effective_running_gear("YOU");
        if gear.suspension.is_none() {
            gear.suspension = Some(gear.effective_suspension());
        }
        let setup = sim.slot_setup(0);
        let meta = LabSessionMeta {
            schema_version: LAB_SCHEMA_VERSION.to_string(),
            mode: "Lab".to_string(),
            git_sha,
            git_dirty,
            build_profile: if cfg!(debug_assertions) {
                "debug".to_string()
            } else {
                "release".to_string()
            },
            fixed_dt_s: LAB_FIXED_DT,
            rng_seed: 181,
            route_id: sim.active_route_id.clone(),
            car_id: model.id.clone(),
            car_name: model.name.clone(),
            scenario_id: lab.active_scenario_id.clone(),
            spot_id: lab.active_spot_id.clone(),
            assists: setup.assists,
            garage_setup: setup,
            running_gear: serde_json::to_value(gear).unwrap_or_default(),
            limits: json!({
                "steer_limit_rad": gear.steering_lock_rad,
                "max_substep_s": 1.0 / 240.0,
                "roll_bump_stop_rad": 0.18,
                "pitch_bump_stop_rad": 0.14,
                "heave_bump_stop_m": 0.08,
                "peak_slip_ratio": 0.11,
            }),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        };
        serde_json::to_writer_pretty(
            File::create(session_dir.join("session.json"))?,
            &meta,
        )?;
        write_channels_schema(&session_dir.join("channels.json"))?;

        let mut csv = BufWriter::new(File::create(session_dir.join("telemetry.csv"))?);
        writeln!(
            csv,
            "tick,t_s,x_m,y_m,elev_m,heading_rad,speed_kmh,v_fwd_mps,v_lat_mps,yaw_rate_rad_s,ax_mps2,ay_mps2,steer_rad,throttle,brake,handbrake,gear,rpm,front_slip_rad,rear_slip_rad,load_fl_n,load_fr_n,load_rl_n,load_rr_n,util_fl,util_fr,util_rl,util_rr,susp_fl_m,susp_fr_m,susp_rl_m,susp_rr_m,temp_fl_c,temp_fr_c,temp_rl_c,temp_rr_c,tcs_active,asm_active,surface_id,residual_norm_n,ke_j,pe_j,roll_rad,pitch_rad,heave_m"
        )?;

        Ok(Self {
            session_dir: session_dir.clone(),
            frames_dir,
            recordings_root: root,
            telemetry_jsonl: BufWriter::new(File::create(session_dir.join("telemetry.jsonl"))?),
            telemetry_csv: csv,
            inputs_jsonl: BufWriter::new(File::create(session_dir.join("inputs.jsonl"))?),
            timing_jsonl: BufWriter::new(File::create(session_dir.join("timing.jsonl"))?),
            events_jsonl: BufWriter::new(File::create(session_dir.join("events.jsonl"))?),
            detector: EventDetectorState::default(),
            event_count: 0,
            tick_count: 0,
            marker_count: 0,
            prev_energy_j: None,
            prev_surface_id: None,
            pending_report_status: Arc::new(Mutex::new(None)),
        })
    }

    pub fn log_input(&mut self, rec: &RecordedInputTick) -> io::Result<()> {
        serde_json::to_writer(&mut self.inputs_jsonl, rec)?;
        self.inputs_jsonl.write_all(b"\n")
    }

    pub fn log_timing(&mut self, rec: &RenderTimingRecord) -> io::Result<()> {
        serde_json::to_writer(&mut self.timing_jsonl, rec)?;
        self.timing_jsonl.write_all(b"\n")
    }

    pub fn emit_external_event(
        &mut self,
        kind: &str,
        tick: u64,
        t_s: f64,
        severity: f64,
        detail: serde_json::Value,
    ) -> io::Result<()> {
        let mut events = Vec::new();
        self.detector
            .push_manual_event(&mut events, kind, tick, t_s, severity, detail);
        if kind == "user_marker" {
            self.marker_count += 1;
        }
        for ev in events {
            self.event_count += 1;
            serde_json::to_writer(&mut self.events_jsonl, &ev)?;
            self.events_jsonl.write_all(b"\n")?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_tick(
        &mut self,
        sim: &WeekendSim,
        lab: &LabRuntimeState,
        substeps: &[SubstepTrace],
        input_chain: &InputChainTrace,
        contacts: &[ContactDetail],
        free_roam_drag_dv: [f64; 2],
        ground_diag: &GroundQuerySnapshot,
        surroundings: &SurroundingsSnapshot,
        wheel_patches: &[WheelPatchSnapshot; 4],
        ai_diag: Option<&AiInternalsSnapshot>,
        suppress_teleport: bool,
    ) -> io::Result<()> {
        let car = sim.player();
        let gear = sim.effective_running_gear(car.name);
        let mass = gear.operating_mass_kg();
        let inertia = gear.yaw_inertia_kg_m2();
        let d = car.dynamics;
        let vx_mps = car.vx / WORLD_UNITS_PER_METER;
        let vy_mps = car.vy / WORLD_UNITS_PER_METER;
        let speed_mps = vx_mps.hypot(vy_mps);
        let pos_m = [car.x / WORLD_UNITS_PER_METER, car.y / WORLD_UNITS_PER_METER];

        let last_sub = substeps.last().copied().unwrap_or_default();
        let mut ledger = last_sub.ledger;
        let mut contact_fx = 0.0;
        let mut contact_fy = 0.0;
        let (sa, ca) = car.angle.sin_cos();
        for c in contacts {
            let [nx, ny] = c.normal_world;
            let [tx, ty] = [-ny, nx];
            let fx_w = (c.normal_impulse_ns * nx + c.tangent_impulse_ns * tx) / LAB_FIXED_DT;
            let fy_w = (c.normal_impulse_ns * ny + c.tangent_impulse_ns * ty) / LAB_FIXED_DT;
            contact_fx += fx_w * ca + fy_w * sa;
            contact_fy += -fx_w * sa + fy_w * ca;
        }
        ledger.contact_bx_n = contact_fx;
        ledger.contact_by_n = contact_fy;
        ledger.free_roam_drag_bx_n = mass * (free_roam_drag_dv[0] * ca + free_roam_drag_dv[1] * sa) / LAB_FIXED_DT;
        ledger.free_roam_drag_by_n = mass * (-free_roam_drag_dv[0] * sa + free_roam_drag_dv[1] * ca) / LAB_FIXED_DT;

        let ke_j = 0.5 * mass * speed_mps * speed_mps + 0.5 * inertia * car.ang_vel * car.ang_vel;
        let pe_j = mass * 9.81 * car.elev_m;
        let total_energy_j = ke_j + pe_j;
        let de = self
            .prev_energy_j
            .map_or(0.0, |prev| total_energy_j - prev);
        self.prev_energy_j = Some(total_energy_j);

        let nan_flag = !car.x.is_finite()
            || !car.y.is_finite()
            || !car.vx.is_finite()
            || !car.vy.is_finite()
            || !car.ang_vel.is_finite()
            || !d.ax_mps2.is_finite()
            || !d.ay_mps2.is_finite();

        let wheel_loads = if gear.is_motorcycle {
            [
                d.front_axle.load_n,
                d.front_axle.load_n,
                d.rear_axle.load_n,
                d.rear_axle.load_n,
            ]
        } else {
            std::array::from_fn(|i| d.wheels[i].load_n)
        };
        let wheel_slips = std::array::from_fn(|i| d.wheels[i].slip_ratio);
        let wheel_utils = std::array::from_fn(|i| last_sub.wheels[i].utilisation);
        let bump_stop_hit = last_sub.susp.roll_bump_stop
            || last_sub.susp.pitch_bump_stop
            || last_sub.susp.heave_bump_stop;

        let (events, pose_jump_m) = self.detector.update(&DetectorTickInput {
            tick: lab.sim_tick,
            t_s: sim.race_time,
            dt_s: LAB_FIXED_DT,
            is_motorcycle: gear.is_motorcycle,
            pos_m,
            vel_world_mps: [vx_mps, vy_mps],
            heading_rad: car.angle,
            yaw_rate_rad_s: car.ang_vel,
            steer_rad: car.wheel_angle,
            wheelbase_m: gear.wheelbase_m,
            v_fwd_mps: car.v_fwd / WORLD_UNITS_PER_METER,
            v_lat_mps: car.v_lat / WORLD_UNITS_PER_METER,
            ax_mps2: d.ax_mps2,
            ay_mps2: d.ay_mps2,
            throttle: car.throttle,
            static_corner_load_n: mass * 9.81 * 0.25,
            wheel_loads_n: wheel_loads,
            wheel_slip_ratios: wheel_slips,
            wheel_utils,
            bump_stop_hit,
            on_grass: car.on_grass,
            surface_id: car.surface_id,
            surface_name: car.surface_name,
            contacts,
            nan_flag,
            total_energy_j,
            de_unexplained_j: de,
            polyglot_errors: &lab.polyglot_errors,
            suppress_teleport,
        });

        for ev in &events {
            self.event_count += 1;
            serde_json::to_writer(&mut self.events_jsonl, ev)?;
            self.events_jsonl.write_all(b"\n")?;
        }

        let left_bar_m = (sim.barriers.limit(car.s, 1.0) - car.lat) / WORLD_UNITS_PER_METER;
        let right_bar_m = (sim.barriers.limit(car.s, -1.0) + car.lat) / WORLD_UNITS_PER_METER;
        let tk_ang = {
            let i = (car.seg_idx.max(0) as usize) % crate::TRACK_N;
            let nxt = (i + 1) % crate::TRACK_N;
            (sim.track.pts_y[nxt] - sim.track.pts_y[i])
                .atan2(sim.track.pts_x[nxt] - sim.track.pts_x[i])
        };
        let track_rel = TrackRelTrace {
            station_s: car.s,
            lat_u: car.lat,
            left_barrier_m: left_bar_m,
            right_barrier_m: right_bar_m,
            heading_err_rad: crate::physics::norm_angle(car.angle - tk_ang),
            road_grade: car.road_pitch_rad.tan(),
            road_roll_rad: car.road_roll_rad,
        };

        let mut ground_snap = *ground_diag;
        ground_snap.surface_changed = self
            .prev_surface_id
            .is_some_and(|prev| prev != car.surface_id);
        self.prev_surface_id = Some(car.surface_id);

        let integrity = IntegritySnapshot {
            nan_flag,
            ke_j,
            pe_j,
            total_energy_j,
            de_unexplained_j: de,
            pose_jump_m,
            clamps_hit_mask: last_sub.clamps_hit_mask
                | if input_chain.steer_rate_limited {
                    crate::lab_trace::CLAMP_STEER_RATE
                } else {
                    0
                },
            polyglot_error_count: lab.polyglot_errors.len() as u32,
        };

        let world_snap = WorldSnapshot {
            weather_mode: sim.weather_mode.label().to_string(),
            max_water: sim.max_water,
            local_water: sim.water[crate::sector_of(car.s)],
            wind_world_mps: lab.crosswind_world_mps,
            time_of_day_hours: 12.0,
        };

        let scenario_snap = ScenarioSnapshot {
            scenario_id: lab
                .active_scenario_id
                .clone()
                .unwrap_or_else(|| "free_roam".to_string()),
            phase: sim.scenario_runner.phase.clone(),
            target_speed_mps: sim.scenario_runner.target_speed_mps,
            target_steer_rad: sim.scenario_runner.target_steer,
            path_error_m: None,
            script_active: sim.scenario_runner.active.is_some() && !sim.scenario_runner.human_took_over,
            human_took_over: sim.scenario_runner.human_took_over,
        };

        let row = json!({
            "sim_tick": lab.sim_tick,
            "time_s": sim.race_time,
            "route": sim.active_route_id,
            "driver": car.name,
            "vehicle_id": sim.car_model_for(car.name).id,
            "controls": {
                "steer": car.steer,
                "throttle": car.throttle,
                "brake": car.brake,
                "handbrake": car.handbrake,
                "reverse": d.reverse_selected,
            },
            "input_chain": input_chain,
            "pose": {
                "x_m": pos_m[0],
                "y_m": pos_m[1],
                "elev_m": car.elev_m,
                "heading_rad": car.angle,
                "yaw_rate_rad_s": car.ang_vel,
                "vx_world_mps": vx_mps,
                "vy_world_mps": vy_mps,
                "v_fwd_mps": car.v_fwd / WORLD_UNITS_PER_METER,
                "v_lat_mps": car.v_lat / WORLD_UNITS_PER_METER,
            },
            "chassis": {
                "gear": d.gear,
                "rpm": d.rpm,
                "steer_rad": car.wheel_angle,
                "rear_steer_rad": d.rear_wheel_angle_rad,
                "ax_mps2": d.ax_mps2,
                "ay_mps2": d.ay_mps2,
                "front_slip_angle_rad": d.front_slip_rad,
                "rear_slip_angle_rad": d.rear_slip_rad,
                "attitude": d.attitude,
                "tcs_active": d.tcs_active,
                "asm_active": d.asm_active,
                "wheels": d.wheels,
            },
            "tire_meta": last_sub.wheels,
            "force_ledger": ledger,
            "driveline": last_sub.driveline,
            "suspension": last_sub.susp,
            "contacts": contacts,
            "integrity": integrity,
            "track_rel": track_rel,
            "surroundings": surroundings,
            "ground_query": ground_snap,
            "wheel_patches": wheel_patches,
            "world": world_snap,
            "perf": lab.last_perf,
            "scenario": scenario_snap,
            "visual_vs_physics": lab.last_vis_phys,
            "ai_internals": ai_diag,
            "substeps": substeps,
        });
        serde_json::to_writer(&mut self.telemetry_jsonl, &row)?;
        self.telemetry_jsonl.write_all(b"\n")?;

        // 20 Hz flattened CSV (every 6th tick at 120 Hz)
        if lab.sim_tick.is_multiple_of(6) {
            writeln!(
                self.telemetry_csv,
                "{},{:.5},{:.4},{:.4},{:.4},{:.5},{:.3},{:.4},{:.4},{:.5},{:.4},{:.4},{:.5},{:.4},{:.4},{},{},{:.1},{:.5},{:.5},{:.2},{:.2},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{:.5},{:.5},{:.5},{:.5},{:.2},{:.2},{:.2},{:.2},{},{},{},{:.2},{:.2},{:.2},{:.5},{:.5},{:.5}",
                lab.sim_tick,
                sim.race_time,
                pos_m[0],
                pos_m[1],
                car.elev_m,
                car.angle,
                speed_mps * 3.6,
                car.v_fwd / WORLD_UNITS_PER_METER,
                car.v_lat / WORLD_UNITS_PER_METER,
                car.ang_vel,
                d.ax_mps2,
                d.ay_mps2,
                car.wheel_angle,
                car.throttle,
                car.brake,
                u8::from(car.handbrake),
                d.gear,
                d.rpm,
                d.front_slip_rad,
                d.rear_slip_rad,
                d.wheels[0].load_n,
                d.wheels[1].load_n,
                d.wheels[2].load_n,
                d.wheels[3].load_n,
                last_sub.wheels[0].utilisation,
                last_sub.wheels[1].utilisation,
                last_sub.wheels[2].utilisation,
                last_sub.wheels[3].utilisation,
                d.wheels[0].susp_travel_m,
                d.wheels[1].susp_travel_m,
                d.wheels[2].susp_travel_m,
                d.wheels[3].susp_travel_m,
                d.wheels[0].temp_c,
                d.wheels[1].temp_c,
                d.wheels[2].temp_c,
                d.wheels[3].temp_c,
                u8::from(d.tcs_active),
                u8::from(d.asm_active),
                car.surface_id,
                ledger.residual_norm_n,
                ke_j,
                pe_j,
                d.attitude.roll_rad,
                d.attitude.pitch_rad,
                d.attitude.heave_m,
            )?;
        }

        self.tick_count += 1;
        Ok(())
    }

    pub fn finish(
        mut self,
        metrics: Option<&ScenarioMetrics>,
        spawn_report: bool,
    ) -> io::Result<PathBuf> {
        self.telemetry_jsonl.flush()?;
        self.telemetry_csv.flush()?;
        self.inputs_jsonl.flush()?;
        self.timing_jsonl.flush()?;
        self.events_jsonl.flush()?;

        if let Some(m) = metrics {
            let mf = File::create(self.session_dir.join("metrics.json"))?;
            serde_json::to_writer_pretty(mf, m)?;
        }

        let _ = enforce_storage_cap(
            &self.recordings_root,
            Some(&self.session_dir),
            RECORDINGS_CAP_BYTES,
        );

        if spawn_report {
            let dir = self.session_dir.clone();
            let status_slot = Arc::clone(&self.pending_report_status);
            let script = if Path::new("scripts/lab_report.py").is_file() {
                PathBuf::from("scripts/lab_report.py")
            } else {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/lab_report.py")
            };
            std::thread::Builder::new()
                .name("frankenrace-lab-report".into())
                .spawn(move || {
                    let res = Command::new("uv")
                        .arg("run")
                        .arg(&script)
                        .arg(&dir)
                        .output();
                    let msg = match res {
                        Ok(out) if out.status.success() => None,
                        Ok(out) => Some(format!(
                            "lab_report.py failed ({}): {}",
                            out.status,
                            String::from_utf8_lossy(&out.stderr).trim()
                        )),
                        Err(e) => Some(format!("Failed to launch uv run lab_report.py: {e}")),
                    };
                    if let Some(err) = msg {
                        eprintln!("[lab_report] {err}");
                        if let Ok(mut g) = status_slot.lock() {
                            *g = Some(err);
                        }
                    }
                })
                .ok();
        }
        Ok(self.session_dir)
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut sum = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            sum = sum.saturating_add(dir_size_bytes(&entry.path()));
        }
    }
    sum
}

/// Enforces `max_bytes` across `recordings_root` by deleting oldest artifacts first:
/// Tier 1: `session.mp4`, Tier 2: `frames/`, Tier 3: `telemetry.jsonl`, Tier 4: entire session dir.
/// Never deletes `active_dir`. Logs every deletion to `<recordings_root>/_pruned.log`.
pub fn enforce_storage_cap(
    recordings_root: &Path,
    active_dir: Option<&Path>,
    max_bytes: u64,
) -> io::Result<u64> {
    let mut total = dir_size_bytes(recordings_root);
    if total <= max_bytes {
        return Ok(total);
    }

    let mut sessions: Vec<PathBuf> = fs::read_dir(recordings_root)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir() && active_dir.is_none_or(|act| act != p.as_path())
        })
        .collect();
    sessions.sort(); // chronological YYYY-MM-DD_HH-MM-SS prefix

    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(recordings_root.join("_pruned.log"))?;

    // Tier 1: session.mp4
    for s in &sessions {
        if total <= max_bytes {
            return Ok(total);
        }
        let mp4 = s.join("session.mp4");
        if mp4.is_file() {
            let sz = dir_size_bytes(&mp4);
            if fs::remove_file(&mp4).is_ok() {
                total = total.saturating_sub(sz);
                let _ = writeln!(log, "tier1_mp4\t{sz}\t{}", mp4.display());
            }
        }
    }

    // Tier 2: frames/ JPGs
    for s in &sessions {
        if total <= max_bytes {
            return Ok(total);
        }
        let frames = s.join("frames");
        if frames.is_dir() {
            let sz = dir_size_bytes(&frames);
            if fs::remove_dir_all(&frames).is_ok() {
                total = total.saturating_sub(sz);
                let _ = writeln!(log, "tier2_frames\t{sz}\t{}", frames.display());
            }
        }
    }

    // Tier 3: raw telemetry.jsonl
    for s in &sessions {
        if total <= max_bytes {
            return Ok(total);
        }
        let tj = s.join("telemetry.jsonl");
        if tj.is_file() {
            let sz = dir_size_bytes(&tj);
            if fs::remove_file(&tj).is_ok() {
                total = total.saturating_sub(sz);
                let _ = writeln!(log, "tier3_telemetry_jsonl\t{sz}\t{}", tj.display());
            }
        }
    }

    // Tier 4: entire session directory
    for s in &sessions {
        if total <= max_bytes {
            return Ok(total);
        }
        let sz = dir_size_bytes(s);
        if fs::remove_dir_all(s).is_ok() {
            total = total.saturating_sub(sz);
            let _ = writeln!(log, "tier4_session_dir\t{sz}\t{}", s.display());
        }
    }

    Ok(total)
}

fn write_channels_schema(path: &Path) -> io::Result<()> {
    let schema = json!({
        "schema_version": LAB_SCHEMA_VERSION,
        "rate_hz": 120,
        "csv_rate_hz": 20,
        "groups": [
            {"id": "meta", "file": "session.json", "description": "Car specs, garage setup, git SHA, fixed dt, limits"},
            {"id": "timing", "file": "timing.jsonl", "description": "Render frame <-> sim ticks, alpha, camera pose"},
            {"id": "input_chain", "description": "Raw -> filtered -> script/AI -> actuator steer_rad + clamps"},
            {"id": "tire", "description": "4-wheel loads, forces, mu_eff, utilisation, ABS, susp_travel_m"},
            {"id": "force_ledger", "description": "Body-frame sum of forces vs m*a and residual_norm_n"},
            {"id": "driveline", "description": "Engine force pre/post assists, shifts, clutch, fuel, turbo, LSD"},
            {"id": "contacts", "description": "Every substep wall/world/pair contact with point, normal, penetration, impulse"},
            {"id": "integrity", "description": "NaN flag, KE/PE/dE, pose jump, clamp bitmask, polyglot errors"},
            {"id": "substeps", "description": "Per-240/480Hz substep traces"},
            {"id": "suspension", "description": "Roll/pitch/heave k, c, moments, load transfer, bump stops"},
            {"id": "tire_factors", "description": "Load sensitivity, thermal, camber, sigma, camber thrust, slip power"},
            {"id": "track_rel", "description": "Station s, lat, barrier clearances, heading error, grade"},
            {"id": "surroundings", "description": "8-direction car-frame wall ray probes + nearest car gap/closing"},
            {"id": "ground_query", "description": "Collider cell, tri index, candidates, rejections, second-best height"},
            {"id": "wheel_patches", "description": "World XY, patch velocities, surface material, water depth per wheel"},
            {"id": "world", "description": "Weather mode, local water, crosswind vector, time of day"},
            {"id": "perf", "description": "Tick/polyglot/render/lag timings in ms"},
            {"id": "scenario", "description": "Active scenario id, phase, targets, takeover flags"},
            {"id": "visual_vs_physics", "description": "Visual MATLAB roll/heave vs physics 6-DOF attitude delta"},
            {"id": "ai_internals", "description": "Target speed, look-ahead, gap, quantized AI commands"}
        ]
    });
    serde_json::to_writer_pretty(File::create(path)?, &schema)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_cap_prunes_oldest_tiers_in_order_and_preserves_active_session() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("frankenrace-cap-test-{nonce}"));
        fs::create_dir_all(&root).unwrap();

        let mk = |name: &str, mp4_kb: usize, jpg_kb: usize, jsonl_kb: usize| {
            let d = root.join(name);
            fs::create_dir_all(d.join("frames")).unwrap();
            fs::write(d.join("session.mp4"), vec![1u8; mp4_kb * 1024]).unwrap();
            fs::write(d.join("frames/f0000001.jpg"), vec![2u8; jpg_kb * 1024]).unwrap();
            fs::write(d.join("telemetry.jsonl"), vec![3u8; jsonl_kb * 1024]).unwrap();
            fs::write(d.join("summary.md"), b"# summary\n").unwrap();
            d
        };

        let s1 = mk("2026-01-01_00-00-00_a_b", 4, 4, 4);
        let s2 = mk("2026-01-02_00-00-00_a_b", 4, 4, 4);
        let active = mk("2026-01-03_00-00-00_a_b", 4, 4, 4);

        // Cap at 25 KB: should remove s1.mp4 (4KB), s2.mp4 (4KB), s1/frames (4KB) -> ~24KB remaining
        let remaining = enforce_storage_cap(&root, Some(&active), 25 * 1024).unwrap();
        assert!(remaining <= 25 * 1024);
        assert!(!s1.join("session.mp4").exists());
        assert!(!s2.join("session.mp4").exists());
        assert!(active.join("session.mp4").exists());
        assert!(s1.join("summary.md").exists());
        let log = fs::read_to_string(root.join("_pruned.log")).unwrap();
        assert!(log.contains("tier1_mp4"));

        // Tighter cap (14 KB): forces tier 3 / tier 4 on s1/s2 while preserving active
        let remaining2 = enforce_storage_cap(&root, Some(&active), 14 * 1024).unwrap();
        assert!(remaining2 <= 14 * 1024);
        assert!(active.join("session.mp4").exists());

        let _ = fs::remove_dir_all(&root);
    }
}

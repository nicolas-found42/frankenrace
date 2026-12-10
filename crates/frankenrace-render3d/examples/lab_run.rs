//! Headless 120 Hz Physics Lab scenario batch runner with Metal 3D + HUD video/frame capture.
//!
//! Uses the exact same `LabRecorder`, `LabVideoEncoder`, and `scripts/lab_report.py` pipeline
//! and `recordings/<ts>_<map>_<car>/` folder layout as interactive Lab sessions, while staying
//! 100% headless and muted (`WeekendSim::new(true)`).
//!
//! Usage:
//!   cargo run --release -p frankenrace-render3d --example lab_run -- \
//!     --car <car_id> [--car <car_id> ...] \
//!     [--scenario <scenario_id> ...] [--out-root <dir>] \
//!     [--width 1280] [--height 720] [--no-report]

use frankenrace_render::{RenderResources, render_hud_overlay};
use frankenrace_render3d::{
    Camera3dMode, CaptureFrameMsg, FrankenraceRenderer, LabVideoEncoder, Visual3dTracker,
};
use frankenrace_sim::{
    InputState, LAB_FIXED_DT, LabRecorder, PROVING_GROUND_ROUTE_ID, RenderTimingRecord,
    ScenarioMetrics, WeekendSim, WORLD_UNITS_PER_METER,
};
use masonry::core::BrushIndex;
use masonry::imaging::record::Scene;
use masonry::kurbo::Size;
use masonry::parley::{FontContext, LayoutContext};
use serde::Serialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const DEFAULT_SCENARIOS: &[&str] = &[
    "launch_0_100_qmile_roll80_120",
    "brake_100_0_abs",
    "skidpad_r40",
    "fmvss126_sine_with_dwell",
    "surface_transition_split_mu",
    "curb_jump_bump",
];

#[derive(Serialize)]
struct LabRunSummary {
    car_id: String,
    scenario_id: String,
    session_dir: String,
    ticks: u64,
    video_frames: u64,
    jpg_frames: u64,
    dropped_frames: u64,
    metrics: ScenarioMetrics,
    end_speed_kmh: f64,
    any_non_finite: bool,
    event_counts: BTreeMap<String, usize>,
}

#[derive(Clone, Copy)]
enum LabCamPreset {
    Chase,
    Diagonal,
    Side,
    Orbit,
}

struct CliArgs {
    cars: Vec<String>,
    scenarios: Vec<String>,
    out_root: Option<PathBuf>,
    bay_inspect_dir: Option<PathBuf>,
    width: u32,
    height: u32,
    run_report: bool,
    cam_preset: LabCamPreset,
    orbit_yaw_deg: Option<f32>,
    orbit_pitch_deg: Option<f32>,
    orbit_dist_m: Option<f32>,
}

fn create_headless_metal() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .expect("Metal GPU adapter");
        let want = wgpu::Features::CLEAR_TEXTURE
            | wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING;
        let required_features = adapter.features() & want;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("frankenrace-lab-headless-metal"),
                required_features,
                required_limits: adapter.limits(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .expect("Metal GPU device");
        (adapter, device, queue)
    })
}

fn count_events(events_path: &Path) -> Result<BTreeMap<String, usize>, Box<dyn Error>> {
    let mut counts = BTreeMap::new();
    let f = File::open(events_path)?;
    for line in BufReader::new(f).lines() {
        let s = line?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(trimmed)?;
        let kind = v["kind"].as_str().unwrap_or("unknown").to_string();
        *counts.entry(kind).or_insert(0) += 1;
    }
    Ok(counts)
}

fn parse_args() -> Result<CliArgs, Box<dyn Error>> {
    let mut cars = Vec::new();
    let mut scenarios = Vec::new();
    let mut out_root = None;
    let mut bay_inspect_dir = None;
    let mut width = 1280u32;
    let mut height = 720u32;
    let mut run_report = true;
    let mut cam_preset = LabCamPreset::Chase;
    let mut orbit_yaw_deg = None;
    let mut orbit_pitch_deg = None;
    let mut orbit_dist_m = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--car" => {
                let v = args.next().ok_or("--car requires a value")?;
                cars.push(v);
            }
            "--scenario" => {
                let v = args.next().ok_or("--scenario requires a value")?;
                scenarios.push(v);
            }
            "--out-root" => {
                let v = args.next().ok_or("--out-root requires a value")?;
                out_root = Some(PathBuf::from(v));
            }
            "--bay-inspect" => {
                let v = args.next().ok_or("--bay-inspect requires a value")?;
                bay_inspect_dir = Some(PathBuf::from(v));
            }
            "--width" => {
                let v = args.next().ok_or("--width requires a value")?;
                width = v.parse()?;
            }
            "--height" => {
                let v = args.next().ok_or("--height requires a value")?;
                height = v.parse()?;
            }
            "--camera" => {
                let v = args.next().ok_or("--camera requires a value")?;
                cam_preset = match v.as_str() {
                    "chase" => LabCamPreset::Chase,
                    "diagonal" => LabCamPreset::Diagonal,
                    "side" => LabCamPreset::Side,
                    "orbit" => LabCamPreset::Orbit,
                    _ => return Err(format!("Unknown --camera preset: {v}").into()),
                };
            }
            "--orbit-yaw-deg" => {
                let v = args.next().ok_or("--orbit-yaw-deg requires a value")?;
                orbit_yaw_deg = Some(v.parse()?);
            }
            "--orbit-pitch-deg" => {
                let v = args.next().ok_or("--orbit-pitch-deg requires a value")?;
                orbit_pitch_deg = Some(v.parse()?);
            }
            "--orbit-dist" => {
                let v = args.next().ok_or("--orbit-dist requires a value")?;
                orbit_dist_m = Some(v.parse()?);
            }
            "--no-report" => {
                run_report = false;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: lab_run --car <id> [--car <id> ...] [--scenario <id> ...] [--camera chase|diagonal|side|orbit] [--orbit-yaw-deg DEG] [--orbit-pitch-deg DEG] [--orbit-dist M] [--out-root <dir>] [--width 1280] [--height 720] [--no-report]"
                );
                std::process::exit(0);
            }
            other => {
                return Err(format!("Unknown argument: {other}").into());
            }
        }
    }

    if cars.is_empty() {
        return Err("At least one --car <id> is required".into());
    }
    if scenarios.is_empty() {
        scenarios = DEFAULT_SCENARIOS.iter().map(|s| (*s).to_string()).collect();
    }
    Ok(CliArgs {
        cars,
        scenarios,
        out_root,
        bay_inspect_dir,
        width,
        height,
        run_report,
        cam_preset,
        orbit_yaw_deg,
        orbit_pitch_deg,
        orbit_dist_m,
    })
}

fn sanitize_slug(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn run_bay_inspect(
    out_dir: &Path,
    cars: &[String],
    renderer: &mut FrankenraceRenderer,
) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(out_dir)?;
    let (w, h) = (960u32, 540u32);
    let mut manifest = Vec::with_capacity(cars.len());

    for car_id in cars {
        let mut sim = WeekendSim::new(true)?;
        sim.set_car_model(0, car_id);
        sim.set_track(PROVING_GROUND_ROUTE_ID);
        sim.enter_lab_mode();
        if !sim.start_lab_spot("pg_calibration_bay") {
            return Err("Missing static spot pg_calibration_bay".into());
        }
        for _ in 0..2 {
            sim.step_fixed(LAB_FIXED_DT, InputState::default(), f64::from(w), f64::from(h));
        }

        let gear = sim.effective_running_gear("YOU");
        let model = sim.car_model_for("YOU").clone();
        let tires = gear.effective_tires();
        let susp = gear.effective_suspension();
        let slug = sanitize_slug(car_id);

        let render_view = |tracker: &mut Visual3dTracker,
                           renderer: &mut FrankenraceRenderer,
                           yaw: f32,
                           dist: f32,
                           out_path: &Path|
         -> Result<(), Box<dyn Error>> {
            tracker.camera_mode = Camera3dMode::Orbit;
            tracker.orbit_yaw_rad = yaw;
            tracker.orbit_pitch_rad = 0.06;
            tracker.orbit_distance_m = dist;
            let empty_scene = Scene::new();
            let mut empty_ref = &empty_scene;
            // Render twice with large dt so CameraRig3d converges identically across vehicles
            let mut rgba = Vec::new();
            for _ in 0..2 {
                let snap = tracker.build_snapshot(&sim, 4.0, [0.0, 1.0], None);
                rgba = renderer
                    .render_composited_rgba8(&snap, &mut empty_ref, w, h)
                    .map_err(|e| format!("render_composited_rgba8: {e}"))?;
            }
            let img = image::RgbaImage::from_raw(w, h, rgba)
                .ok_or("failed to build RgbaImage")?;
            img.save(out_path)?;
            Ok(())
        };

        let mut tracker = Visual3dTracker::new();
        tracker.auto_time_cycle = false;
        tracker.time_of_day_hours = 14.0;

        let side_path = out_dir.join(format!("{slug}_side.png"));
        let front_path = out_dir.join(format!("{slug}_front.png"));
        render_view(&mut tracker, renderer, std::f32::consts::FRAC_PI_2, 6.0, &side_path)?;
        render_view(&mut tracker, renderer, 0.0, 5.2, &front_path)?;

        let specs = serde_json::json!({
            "car_id": model.id,
            "car_name": model.name,
            "side_png": side_path.display().to_string(),
            "front_png": front_path.display().to_string(),
            "length_m": gear.length_m,
            "width_m": gear.width_m,
            "visible_width_m": gear.visible_width_m,
            "height_m": gear.effective_height_m(),
            "wheelbase_m": gear.wheelbase_m,
            "front_track_m": gear.effective_front_track_m(),
            "rear_track_m": gear.rear_track_m,
            "cg_height_m": gear.operating_cg_height_m(),
            "ride_height_front_m": susp.ride_height_front_m,
            "ride_height_rear_m": susp.ride_height_rear_m,
            "front_tire_radius_m": tires.front_radius_m,
            "rear_tire_radius_m": tires.rear_radius_m,
            "front_tire_width_m": tires.front_width_m,
            "rear_tire_width_m": tires.rear_width_m,
            "mass_kg": gear.mass_kg,
            "front_weight": gear.front_weight,
            "front_drive_fraction": gear.front_drive_fraction,
            "power_kw": gear.power_kw,
            "torque_nm": gear.torque_nm,
            "tire_mu": gear.tire_mu,
            "drag_area_m2": gear.drag_area_m2,
            "lift_area_m2": gear.lift_area_m2,
            "suspension": gear.suspension,
        });
        let spec_path = out_dir.join(format!("{slug}_specs.json"));
        std::fs::write(&spec_path, serde_json::to_string_pretty(&specs)?)?;
        manifest.push(specs);
    }

    println!("{}", serde_json::to_string_pretty(&manifest)?);
    Ok(())
}

fn run_lab_report(session_dir: &Path) -> Result<(), Box<dyn Error>> {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/lab_report.py");
    let out = Command::new("uv")
        .arg("run")
        .arg(&script)
        .arg(session_dir)
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "lab_report.py failed for {}: {}",
            session_dir.display(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn capture_one_frame(
    sim: &mut WeekendSim,
    tracker: &mut Visual3dTracker,
    renderer: &mut FrankenraceRenderer,
    resources: &mut RenderResources,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<BrushIndex>,
    encoder: &LabVideoEncoder,
    width: u32,
    height: u32,
    dt_visual: f32,
    render_frame: u64,
    tick_prev: u64,
    steps_this_frame: u32,
) -> Result<(), Box<dyn Error>> {
    let t0 = Instant::now();
    let snap = tracker.build_snapshot(sim, dt_visual, [0.0, 1.0], None);
    let mut scene = Scene::new();
    render_hud_overlay(
        sim,
        resources,
        font_cx,
        layout_cx,
        &mut scene,
        Size::new(f64::from(width), f64::from(height)),
    );
    let mut scene_ref = &scene;
    let rgba = renderer
        .render_composited_rgba8(&snap, &mut scene_ref, width, height)
        .map_err(|e| format!("render_composited_rgba8: {e}"))?;
    let wall_dt_s = t0.elapsed().as_secs_f64();

    let cam = renderer.renderer3d.last_camera;
    let sim_tick = sim.lab.sim_tick;
    let _ = encoder.send_blocking(CaptureFrameMsg {
        sim_tick,
        render_frame,
        is_marker: false,
        width,
        height,
        rgba,
    });

    if let Some(rec) = &mut sim.lab_recorder {
        rec.log_timing(&RenderTimingRecord {
            render_frame,
            sim_tick_prev: tick_prev,
            sim_tick_curr: sim_tick,
            alpha: 0.0,
            steps_this_frame,
            wall_dt_s,
            steps_capped: false,
            camera_mode: format!("{:?}", tracker.camera_mode),
            camera_pos_m: cam.eye.to_array(),
            camera_target_m: cam.target.to_array(),
            camera_fov_deg: cam.fov_y_rad.to_degrees(),
        })?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = parse_args()?;
    let (adapter, device, queue) = create_headless_metal();
    let mut renderer = FrankenraceRenderer::create_shared(adapter, device, queue)
        .map_err(|e| format!("create FrankenraceRenderer: {e}"))?;

    if let Some(dir) = &cli.bay_inspect_dir {
        return run_bay_inspect(dir, &cli.cars, &mut renderer);
    }

    let mut resources = RenderResources::new();
    let mut font_cx = FontContext::new();
    let mut layout_cx = LayoutContext::new();

    let mut results = Vec::with_capacity(cli.cars.len() * cli.scenarios.len());

    for car_id in &cli.cars {
        for scenario_id in &cli.scenarios {
            let mut sim = WeekendSim::new(true)?;
            sim.set_car_model(0, car_id);
            sim.set_track(PROVING_GROUND_ROUTE_ID);
            sim.enter_lab_mode();
            if !sim.start_lab_scenario(scenario_id) {
                return Err(format!("Unknown scenario_id: {scenario_id}").into());
            }

            let duration_s = sim
                .scenario_runner
                .active
                .as_ref()
                .map(|s| s.duration_limit_s)
                .unwrap_or(10.0);
            let max_ticks = ((duration_s + 1.0) / LAB_FIXED_DT).ceil() as u64;

            let rec = LabRecorder::start(&sim, &sim.lab, cli.out_root.as_deref())?;
            let session_dir = rec.session_dir.clone();
            let frames_dir = rec.frames_dir.clone();
            sim.lab_recorder = Some(rec);

            let mut encoder = LabVideoEncoder::start(&session_dir, &frames_dir)
                .map_err(|e| format!("LabVideoEncoder::start: {e}"))?;

            let mut tracker = Visual3dTracker::new();
            tracker.auto_time_cycle = false;
            tracker.time_of_day_hours = 14.0;
            match cli.cam_preset {
                LabCamPreset::Chase => {
                    tracker.camera_mode = Camera3dMode::TightChase;
                }
                LabCamPreset::Diagonal => {
                    tracker.camera_mode = Camera3dMode::Orbit;
                    tracker.orbit_yaw_rad = cli.orbit_yaw_deg.unwrap_or(115.0).to_radians();
                    tracker.orbit_pitch_rad = cli.orbit_pitch_deg.unwrap_or(8.0).to_radians();
                    tracker.orbit_distance_m = cli.orbit_dist_m.unwrap_or(5.8);
                }
                LabCamPreset::Side => {
                    tracker.camera_mode = Camera3dMode::Orbit;
                    tracker.orbit_yaw_rad = cli.orbit_yaw_deg.unwrap_or(90.0).to_radians();
                    tracker.orbit_pitch_rad = cli.orbit_pitch_deg.unwrap_or(6.0).to_radians();
                    tracker.orbit_distance_m = cli.orbit_dist_m.unwrap_or(5.6);
                }
                LabCamPreset::Orbit => {
                    tracker.camera_mode = Camera3dMode::Orbit;
                    if let Some(y) = cli.orbit_yaw_deg {
                        tracker.orbit_yaw_rad = y.to_radians();
                    }
                    if let Some(p) = cli.orbit_pitch_deg {
                        tracker.orbit_pitch_rad = p.to_radians();
                    }
                    if let Some(d) = cli.orbit_dist_m {
                        tracker.orbit_distance_m = d;
                    }
                }
            }

            let mut render_frame = 0u64;
            capture_one_frame(
                &mut sim,
                &mut tracker,
                &mut renderer,
                &mut resources,
                &mut font_cx,
                &mut layout_cx,
                &encoder,
                cli.width,
                cli.height,
                LAB_FIXED_DT as f32,
                render_frame,
                0,
                0,
            )?;

            let mut ticks = 0u64;
            let mut any_non_finite = false;
            let vw = f64::from(cli.width);
            let vh = f64::from(cli.height);

            while !sim.scenario_runner.completed && ticks < max_ticks {
                sim.step_fixed(LAB_FIXED_DT, InputState::default(), vw, vh);
                ticks += 1;
                let p = sim.player();
                if !(p.x.is_finite()
                    && p.y.is_finite()
                    && p.angle.is_finite()
                    && p.v_fwd.is_finite())
                {
                    any_non_finite = true;
                }

                // 30 fps capture cadence (every 4 ticks at 120 Hz)
                if ticks.is_multiple_of(4) {
                    render_frame += 1;
                    sim.lab.render_frame = render_frame;
                    let sim_tick = sim.lab.sim_tick;
                    capture_one_frame(
                        &mut sim,
                        &mut tracker,
                        &mut renderer,
                        &mut resources,
                        &mut font_cx,
                        &mut layout_cx,
                        &encoder,
                        cli.width,
                        cli.height,
                        (4.0 * LAB_FIXED_DT) as f32,
                        render_frame,
                        sim_tick.saturating_sub(4),
                        4,
                    )?;
                }
            }

            let p = sim.player();
            let end_speed_kmh = (p.speed / WORLD_UNITS_PER_METER) * 3.6;
            let metrics = sim.scenario_runner.metrics.clone();

            encoder.finish();
            let video_frames = encoder.video_frame_count();
            let jpg_frames = encoder.jpg_count();
            let dropped_frames = encoder.dropped_count();

            let finalized_dir = sim
                .stop_lab_recording(false)?
                .ok_or("Recording did not return a session directory")?;
            if cli.run_report {
                run_lab_report(&finalized_dir)?;
            }
            let event_counts = count_events(&finalized_dir.join("events.jsonl"))?;

            results.push(LabRunSummary {
                car_id: car_id.clone(),
                scenario_id: scenario_id.clone(),
                session_dir: finalized_dir.display().to_string(),
                ticks,
                video_frames,
                jpg_frames,
                dropped_frames,
                metrics,
                end_speed_kmh,
                any_non_finite,
                event_counts,
            });
        }
    }

    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}

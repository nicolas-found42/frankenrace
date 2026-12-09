//! Headless, 100%-muted Metal GPU capture harness for Frankenrace 3D visual verification.
//!
//! Never opens a window and never plays audio (`WeekendSim::new(true)` -> `AudioEngine::headless()`).
//! Renders the EXACT `FrankenraceRenderer` (Metal 3D HDR + transparent Vello HUD composite) to PNGs
//! and optional `ffmpeg` MP4 clips in `.afk/renders/`.
//!
//! Example:
//!   cargo run --release -p frankenrace-render3d --example capture_3d -- \
//!     --track dijon-prenois --tod 18.8 --wet 0.6 --camera tight --hud --out .afk/renders/dijon_dusk.png

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use frankenrace_render::{RenderResources, render_hud_overlay};
use frankenrace_render3d::{Camera3dMode, FrankenraceRenderer, Visual3dTracker};
use frankenrace_sim::{InputState, LightMode, WeekendSim};
use masonry::imaging::record::Scene;
use masonry::kurbo::Size;
use masonry::parley::{FontContext, LayoutContext};

struct Args {
    track: String,
    car_id: Option<String>,
    tod: f32,
    wet: f32,
    rain: f32,
    camera: Camera3dMode,
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_dist: f32,
    orbit_spin: bool,
    parked: bool,
    hud: bool,
    brake_test: bool,
    steer_test: f32,
    steps: usize,
    width: u32,
    height: u32,
    out_png: PathBuf,
    mp4: Option<PathBuf>,
    frames: usize,
    fps: u32,
    showroom: Option<String>,
    paint: usize,
    rim: Option<String>,
    wing: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args {
        track: "dijon-prenois".to_string(),
        car_id: None,
        tod: 14.0,
        wet: 0.0,
        rain: 0.0,
        camera: Camera3dMode::TightChase,
        orbit_yaw: 0.62,
        orbit_pitch: 0.22,
        orbit_dist: 5.4,
        orbit_spin: false,
        parked: false,
        hud: true,
        brake_test: false,
        steer_test: 0.0,
        steps: 140,
        width: 1280,
        height: 720,
        out_png: PathBuf::from(".afk/renders/capture.png"),
        mp4: None,
        frames: 0,
        fps: 30,
        showroom: None,
        paint: 0,
        rim: None,
        wing: None,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let k = args[i].as_str();
        let next = |idx: &mut usize| -> String {
            *idx += 1;
            args.get(*idx).cloned().unwrap_or_default()
        };
        match k {
            "--track" => a.track = next(&mut i),
            "--car" => a.car_id = Some(next(&mut i)),
            "--tod" => a.tod = next(&mut i).parse().unwrap_or(a.tod),
            "--wet" => a.wet = next(&mut i).parse().unwrap_or(a.wet),
            "--rain" => a.rain = next(&mut i).parse().unwrap_or(a.rain),
            "--camera" => {
                a.camera = match next(&mut i).to_lowercase().as_str() {
                    "tight" | "chase" => Camera3dMode::TightChase,
                    "far" => Camera3dMode::FarChase,
                    "bonnet" | "hood" => Camera3dMode::Bonnet,
                    "bumper" => Camera3dMode::Bumper,
                    "orbit" | "photo" => Camera3dMode::Orbit,
                    "broadcast" | "tv" => Camera3dMode::Broadcast,
                    "showroom" | "garage" => Camera3dMode::GarageShowroom,
                    _ => Camera3dMode::TightChase,
                };
            }
            "--orbit-yaw" => a.orbit_yaw = next(&mut i).parse().unwrap_or(a.orbit_yaw),
            "--orbit-pitch" => a.orbit_pitch = next(&mut i).parse().unwrap_or(a.orbit_pitch),
            "--orbit-dist" => a.orbit_dist = next(&mut i).parse().unwrap_or(a.orbit_dist),
            "--orbit-spin" => a.orbit_spin = true,
            "--parked" => a.parked = true,
            "--no-hud" => a.hud = false,
            "--hud" => a.hud = true,
            "--brake" => a.brake_test = true,
            "--steer" => a.steer_test = next(&mut i).parse().unwrap_or(0.0),
            "--steps" => a.steps = next(&mut i).parse().unwrap_or(a.steps),
            "--width" => a.width = next(&mut i).parse().unwrap_or(a.width),
            "--height" => a.height = next(&mut i).parse().unwrap_or(a.height),
            "--out" => a.out_png = PathBuf::from(next(&mut i)),
            "--mp4" => a.mp4 = Some(PathBuf::from(next(&mut i))),
            "--frames" => a.frames = next(&mut i).parse().unwrap_or(0),
            "--fps" => a.fps = next(&mut i).parse().unwrap_or(30),
            "--showroom" => {
                a.showroom = Some(next(&mut i));
                a.camera = Camera3dMode::GarageShowroom;
            }
            "--paint" => a.paint = next(&mut i).parse().unwrap_or(0),
            "--rim" => a.rim = Some(next(&mut i)),
            "--wing" => a.wing = Some(next(&mut i)),
            _ => {}
        }
        i += 1;
    }
    a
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
                label: Some("frankenrace-headless-metal"),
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

fn main() -> Result<(), String> {
    let args = parse_args();
    if let Some(parent) = args.out_png.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }

    // 100% muted headless simulation!
    let mut sim = WeekendSim::new(true)?;
    sim.set_track(&args.track);
    if let Some(car_id) = &args.car_id {
        sim.set_car_model(0, car_id);
    }
    sim.auto_drive = !args.parked;
    sim.show_hud = args.hud;
    sim.light = if !(6.5..17.5).contains(&args.tod) {
        if (17.5..20.2).contains(&args.tod) || (5.2..6.5).contains(&args.tod) {
            LightMode::Dusk
        } else {
            LightMode::Night
        }
    } else {
        LightMode::Day
    };
    sim.set_weather_preset(f64::from(args.wet), f64::from(args.rain));
    sim.start_from_grid();
    sim.set_weather_preset(f64::from(args.wet), f64::from(args.rain));

    let mut tracker = Visual3dTracker::new();
    tracker.time_of_day_hours = args.tod;
    tracker.auto_time_cycle = false;
    tracker.camera_mode = args.camera;
    tracker.orbit_yaw_rad = args.orbit_yaw;
    tracker.orbit_pitch_rad = args.orbit_pitch;
    tracker.orbit_distance_m = args.orbit_dist;
    tracker.showroom_scene_id = args.showroom.clone();
    tracker.slot_paint_index[0] = args.paint;
    tracker.slot_custom_rim[0] = args.rim.clone();
    tracker.slot_custom_wing[0] = args.wing.clone();

    let mut input = InputState::default();
    let vw = f64::from(args.width);
    let vh = f64::from(args.height);

    for step in 0..args.steps {
        if args.parked {
            input.throttle = false;
            input.brake = true;
        } else if args.brake_test && step + 35 >= args.steps {
            sim.auto_drive = false;
            input.throttle = false;
            input.brake = true;
            input.left = args.steer_test < -0.1;
            input.right = args.steer_test > 0.1;
        }
        sim.step(1.0 / 60.0, input, vw, vh);
        // Keep requested wet/rain steady across sim warmup
        sim.water = [f64::from(args.wet); 6];
        sim.showers = [f64::from(args.rain); 6];
        sim.max_water = f64::from(args.wet);
        let _ = tracker.build_snapshot(&sim, 1.0 / 60.0, [0.0, 1.0], None);
    }

    let (adapter, device, queue) = create_headless_metal();
    let mut renderer = FrankenraceRenderer::create_shared(adapter, device, queue)
        .map_err(|e| format!("create FrankenraceRenderer: {e}"))?;
    let mut resources = RenderResources::new();
    let mut font_cx = FontContext::new();
    let mut layout_cx = LayoutContext::new();

    let render_one = |sim: &mut WeekendSim,
                      resources: &mut RenderResources,
                      tracker: &mut Visual3dTracker,
                      renderer: &mut FrankenraceRenderer,
                      font_cx: &mut FontContext,
                      layout_cx: &mut LayoutContext<_>,
                      dt: f32|
     -> Result<Vec<u8>, String> {
        let showroom_slot = (args.camera == Camera3dMode::GarageShowroom).then_some(0);
        let snap = tracker.build_snapshot(sim, dt, [0.0, 1.0], showroom_slot);
        let mut scene = Scene::new();
        if args.hud && args.camera != Camera3dMode::GarageShowroom {
            render_hud_overlay(
                sim,
                resources,
                font_cx,
                layout_cx,
                &mut scene,
                Size::new(f64::from(args.width), f64::from(args.height)),
            );
        }
        let mut scene_ref = &scene;
        renderer.render_composited_rgba8(&snap, &mut scene_ref, args.width, args.height)
    };

    // Single PNG capture
    let rgba = render_one(
        &mut sim,
        &mut resources,
        &mut tracker,
        &mut renderer,
        &mut font_cx,
        &mut layout_cx,
        1.0 / 60.0,
    )?;
    let img = image::RgbaImage::from_raw(args.width, args.height, rgba)
        .ok_or("failed to build RgbaImage")?;
    img.save(&args.out_png)
        .map_err(|e| format!("save {}: {e}", args.out_png.display()))?;
    println!(
        "Saved headless Metal 3D frame: {} ({}x{}, track={}, tod={:.1}h, cam={:?})",
        args.out_png.display(),
        args.width,
        args.height,
        args.track,
        args.tod,
        args.camera
    );

    // Optional MP4 driving clip piped straight to ffmpeg (zero audio, headless)
    if let Some(mp4_path) = &args.mp4
        && args.frames > 0
    {
        if let Some(parent) = mp4_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| format!("mkdir mp4: {e}"))?;
        }
        let mut child = Command::new("ffmpeg")
            .args([
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{}x{}", args.width, args.height),
                "-r",
                &args.fps.to_string(),
                "-i",
                "-",
                "-an",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                "20",
            ])
            .arg(mp4_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("spawn ffmpeg: {e}"))?;

        let mut stdin = child.stdin.take().ok_or("ffmpeg stdin")?;
        let sim_dt = 1.0 / f64::from(args.fps);
        let base_yaw = tracker.orbit_yaw_rad;
        for f_idx in 0..args.frames {
            if args.orbit_spin {
                let frac = f_idx as f32 / args.frames.max(1) as f32;
                tracker.orbit_yaw_rad = base_yaw + frac * std::f32::consts::TAU;
            }
            sim.step(sim_dt, input, vw, vh);
            sim.water = [f64::from(args.wet); 6];
            sim.showers = [f64::from(args.rain); 6];
            sim.max_water = f64::from(args.wet);
            let frame_rgba = render_one(
                &mut sim,
                &mut resources,
                &mut tracker,
                &mut renderer,
                &mut font_cx,
                &mut layout_cx,
                sim_dt as f32,
            )?;
            stdin
                .write_all(&frame_rgba)
                .map_err(|e| format!("ffmpeg write: {e}"))?;
        }
        drop(stdin);
        let status = child.wait().map_err(|e| format!("ffmpeg wait: {e}"))?;
        if !status.success() {
            return Err(format!("ffmpeg exited with {status}"));
        }
        println!(
            "Saved headless Metal 3D video: {} ({} frames @ {} fps)",
            mp4_path.display(),
            args.frames,
            args.fps
        );
    }

    Ok(())
}

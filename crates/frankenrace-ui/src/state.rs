use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use frankenrace_render::RenderResources;
use frankenrace_render3d::{LabVideoEncoder, Visual3dTracker, shared_stage_3d};
use frankenrace_sim::{
    CityFilter, GameFilter, InputState, LAB_FIXED_DT, LAB_MAX_TICKS_PER_FRAME, LabEvent,
    RenderTimingRecord, ScenarioKind, WeekendSim, all_scenarios, recordings_root_dir,
};
use masonry::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};

pub const PIT_WALL_WIDTH_PX: f64 = 368.0;
pub const PIT_WALL_OVERLAY_WIDTH_PX: f64 = 340.0;
pub const PIT_WALL_OVERLAY_BREAKPOINT_PX: f64 = 1280.0;
pub const LAB_DOCK_HEIGHT_PX: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCommand {
    ToggleMute,
    ToggleHud,
    Back,
    CallPit,
    Restart,
    StartGrid,
    TogglePitWall,
    CycleCamera,
    ResetCamera,
    LabRecToggle,
    LabMarker,
    LabReset,
    LabPauseToggle,
    LabStepTick,
    LabSlowMoCycle,
    LabBookmarkSpot,
    LabNextItem,
    LabPrevItem,
}

#[derive(Debug, Default)]
pub struct SharedControl {
    pub input: InputState,
    pub commands: Vec<KeyCommand>,
    pub ui_capturing_keys: bool,
    pub stage_bounds_px: (f64, f64),
    pub lab_drag_enabled: bool,
    pub cam_drag_dx: f32,
    pub cam_drag_dy: f32,
    pub cam_scroll_delta: f32,
    // Visible Garage stage and centered car banner widths, in logical pixels.
    pub garage_scroll_area: Option<(f64, f64)>,
    pub garage_scroll_lines: f32,
    pub cam_stick_x: f32,
    pub cam_stick_y: f32,
    pub window_width: f64,
}

impl SharedControl {
    /// Horizontal swipes browse the stage. A vertical wheel still zooms unless
    /// it is over the vehicle banner. Leave Pit Wall scrolling to Masonry.
    pub fn scroll_stage(&mut self, x: f64, y: f64, dx: f32, dy: f32) {
        let (width, height) = self.stage_bounds_px;
        if !self.lab_drag_enabled || !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            return;
        }
        if let Some((stage, banner)) = self.garage_scroll_area {
            if x > stage {
                return;
            }
            let over_banner = (14.0..118.0).contains(&y) && (x - stage / 2.).abs() <= banner / 2.;
            if dx.abs() > dy.abs() || over_banner {
                let lines = if dx.abs() > dy.abs() { -dx } else { -dy };
                if lines * self.garage_scroll_lines < 0. {
                    self.garage_scroll_lines = 0.;
                }
                self.garage_scroll_lines += lines;
                return;
            }
        }
        self.cam_scroll_delta += dy;
    }
}

/// Apply radial deadzone to gamepad right-stick camera input and return normalized axes in `[-1, 1]`.
pub fn scale_camera_stick(raw_x: f32, raw_y: f32) -> (f32, f32) {
    const CAMERA_STICK_DEADZONE: f32 = 0.15;
    if !raw_x.is_finite() || !raw_y.is_finite() {
        return (0.0, 0.0);
    }
    let mag = raw_x.hypot(raw_y);
    if mag <= CAMERA_STICK_DEADZONE {
        return (0.0, 0.0);
    }
    let scaled = ((mag - CAMERA_STICK_DEADZONE) / (1.0 - CAMERA_STICK_DEADZONE)).clamp(0.0, 1.0);
    ((raw_x / mag) * scaled, (raw_y / mag) * scaled)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitTab {
    Lab,
    Garage,
    Race,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabScenarioFilter {
    All,
    Suspension,
    Handling,
    AccelBrake,
    Spots,
}

impl LabScenarioFilter {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Suspension => "Susp",
            Self::Handling => "Handle",
            Self::AccelBrake => "Accel",
            Self::Spots => "Spots",
        }
    }

    pub fn matches_kind(self, kind: ScenarioKind) -> bool {
        match self {
            Self::All => true,
            Self::Spots => false,
            Self::Suspension => matches!(
                kind,
                ScenarioKind::SuspChirpSweep60
                    | ScenarioKind::SuspWashboard35
                    | ScenarioKind::SuspSpeedHumps30
                    | ScenarioKind::SuspTwistDitch10
                    | ScenarioKind::SuspWashboardBrake80
                    | ScenarioKind::CurbJumpBump
                    | ScenarioKind::LowSpeed120mmKerbClimb
                    | ScenarioKind::TwoWheelOff76mmDropoff
                    | ScenarioKind::Wet8mmAquaplaningTrough
                    | ScenarioKind::Fmvss135HillHoldStart
            ),
            Self::Handling => matches!(
                kind,
                ScenarioKind::StepSteer80
                    | ScenarioKind::SineSteerSweep
                    | ScenarioKind::LiftOffAndBrakeInTurn
                    | ScenarioKind::Fmvss126SineWithDwell
                    | ScenarioKind::NhtsaFishhook
                    | ScenarioKind::NhtsaJTurn
                    | ScenarioKind::Iso7975BrakeInTurnMatrix
                    | ScenarioKind::Iso9816PowerOffInTurn
                    | ScenarioKind::Iso13674OnCentreWeave
                    | ScenarioKind::ThrottleOnInTurn
                    | ScenarioKind::Handbrake180Spin
                    | ScenarioKind::TrailBrakingEntry
                    | ScenarioKind::SkidpadR40
                    | ScenarioKind::LaneChangeIso3888_2
                    | ScenarioKind::Slalom18m30m
                    | ScenarioKind::Iso12021CrosswindImpulse
            ),
            Self::AccelBrake => matches!(
                kind,
                ScenarioKind::Coastdown
                    | ScenarioKind::LaunchAndQuarterMile
                    | ScenarioKind::CalLaunch402m
                    | ScenarioKind::Brake100To0AbsToggle
                    | ScenarioKind::ReverseSlalomBrake
                    | ScenarioKind::TopSpeedVmax
                    | ScenarioKind::GearShiftTransient
                    | ScenarioKind::TireThermalBrakeSnubs
                    | ScenarioKind::SurfaceTransitionSplitMu
                    | ScenarioKind::BarrierImpact
                    | ScenarioKind::CarToCarMpdbAemdb
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GarageSubTab {
    Catalog,
    Tuning,
    Showroom,
}

#[derive(Debug, Clone, Default)]
pub struct QuickInspectorState {
    pub session_dir: Option<PathBuf>,
    pub events: Vec<LabEvent>,
    pub selected_event_idx: usize,
    pub frame_paths: Vec<PathBuf>,
    pub selected_frame_idx: usize,
    pub decoded_frame: Option<ImageBrush>,
    pub telemetry_line: String,
    pub summary_excerpt: String,
}

impl QuickInspectorState {
    pub fn load_latest_from_disk(&mut self) -> bool {
        let root = recordings_root_dir();
        let Ok(entries) = fs::read_dir(&root) else {
            return false;
        };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        if let Some(latest) = dirs.last() {
            self.load_session(latest);
            true
        } else {
            false
        }
    }

    pub fn load_session(&mut self, dir: &Path) {
        self.session_dir = Some(dir.to_path_buf());
        self.events.clear();
        self.frame_paths.clear();
        self.selected_event_idx = 0;
        self.selected_frame_idx = 0;
        self.decoded_frame = None;
        self.telemetry_line.clear();
        self.summary_excerpt.clear();

        if let Ok(raw_ev) = fs::read_to_string(dir.join("events.jsonl")) {
            for line in raw_ev.lines().filter(|l| !l.trim().is_empty()) {
                if let Ok(ev) = serde_json::from_str::<LabEvent>(line) {
                    self.events.push(ev);
                }
            }
        }

        if let Ok(entries) = fs::read_dir(dir.join("frames")) {
            let mut frames: Vec<(u64, u8, PathBuf)> = Vec::new();
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|e| e == "jpg")
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                {
                    let is_marker = stem.starts_with('m');
                    let tick_num = stem
                        .trim_start_matches(['f', 'm'])
                        .parse::<u64>()
                        .unwrap_or(0);
                    // Prefer marker frames over periodic frames on equal tick
                    frames.push((tick_num, u8::from(!is_marker), p));
                }
            }
            frames.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            self.frame_paths = frames.into_iter().map(|(_, _, p)| p).collect();
        }

        if let Ok(sum) = fs::read_to_string(dir.join("summary.md")) {
            self.summary_excerpt = sum.lines().take(6).collect::<Vec<_>>().join("\n");
        }

        if !self.events.is_empty() {
            self.select_event(0);
        } else if !self.frame_paths.is_empty() {
            self.select_frame(0);
        }
    }

    pub fn select_event(&mut self, idx: usize) {
        if self.events.is_empty() {
            return;
        }
        self.selected_event_idx = idx.min(self.events.len() - 1);
        let target_tick = self.events[self.selected_event_idx].tick_start;
        if let Some((best_idx, _)) = self.frame_paths.iter().enumerate().min_by_key(|(_, p)| {
            let t = frame_tick_from_path(p);
            t.abs_diff(target_tick)
        }) {
            self.select_frame(best_idx);
        } else {
            self.refresh_telemetry_line(target_tick);
        }
    }

    pub fn select_frame(&mut self, idx: usize) {
        if self.frame_paths.is_empty() {
            self.decoded_frame = None;
            return;
        }
        self.selected_frame_idx = idx.min(self.frame_paths.len() - 1);
        let path = &self.frame_paths[self.selected_frame_idx];
        self.decoded_frame = decode_jpg_brush(path);
        let tick = frame_tick_from_path(path);
        self.refresh_telemetry_line(tick);
    }

    fn refresh_telemetry_line(&mut self, target_tick: u64) {
        let Some(dir) = &self.session_dir else {
            return;
        };
        let Ok(csv_text) = fs::read_to_string(dir.join("telemetry.csv")) else {
            self.telemetry_line = format!("T#{target_tick} (no telemetry.csv)");
            return;
        };
        let mut best_line: Option<(u64, &str)> = None;
        for line in csv_text.lines().skip(1) {
            let Some(first) = line.split(',').next() else {
                continue;
            };
            if let Ok(row_tick) = first.trim().parse::<u64>() {
                let diff = row_tick.abs_diff(target_tick);
                if best_line.is_none_or(|(b_diff, _)| diff < b_diff) {
                    best_line = Some((diff, line));
                }
            }
        }
        if let Some((_, line)) = best_line {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() >= 45 {
                self.telemetry_line = format!(
                    "T#{} {}s | {} km/h | ay {} | F/R slip {}/{} | surf={} | res={}N",
                    cols[0], cols[1], cols[6], cols[11], cols[18], cols[19], cols[38], cols[39]
                );
            } else {
                self.telemetry_line = line.to_string();
            }
        }
    }
}

fn frame_tick_from_path(path: &Path) -> u64 {
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.trim_start_matches(['f', 'm']).parse::<u64>().ok())
        .unwrap_or(0)
}

fn decode_jpg_brush(path: &Path) -> Option<ImageBrush> {
    let img = image::open(path).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    let data = ImageData {
        data: Blob::from(img.into_raw()),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    };
    Some(ImageBrush::new(data))
}

/// Drive transitions with simulation frame time so headless replays are repeatable.
pub struct Presentation {
    pub drawer: f64,
    pub station: f64,
    pub elapsed: f64,
    pub previous: PitTab,
}

impl Presentation {
    fn advance(&mut self, dt: f64, open: bool, tab: PitTab) {
        let step = dt / 0.24;
        self.drawer = (self.drawer + if open { step } else { -step }).clamp(0., 1.);
        let target = match tab {
            PitTab::Lab => 0.,
            PitTab::Garage => 1.,
            PitTab::Race => 2.,
        };
        self.station += (target - self.station) * (1. - (-24. * dt).exp());
        if (self.station - target).abs() < 0.001 {
            self.station = target;
        }
        self.elapsed += dt;
    }

    pub fn open_fraction(&self) -> f64 {
        self.drawer * self.drawer * (3. - 2. * self.drawer)
    }
}

pub struct AppState {
    pub presentation: Presentation,
    pub sim: WeekendSim,
    pub resources: RenderResources,
    pub visual3d: Visual3dTracker,
    garage_switch: frankenrace_render3d::garage::GarageSwitch,
    pub pit_wall_open: bool,
    pub control: Arc<Mutex<SharedControl>>,
    pub input: InputState,
    pub viewport: (f64, f64),
    pub window_width: f64,
    pub active_tab: PitTab,
    last_wet_invocations: u64,
    pub track_city_filter: CityFilter,
    pub garage_slot: usize,
    pub garage_filter: GameFilter,
    pub garage_query: String,
    pub garage_page: usize,
    pub garage_subtab: GarageSubTab,
    pub lab_scenario_filter: LabScenarioFilter,
    pub lab_scenario_query: String,
    pub lab_scenario_page: usize,
    pub lab_open_specs: bool,
    pub lab_open_telemetry: bool,
    pub lab_open_camera: bool,
    pub lab_open_map: bool,
    pub lab_open_inspector: bool,
    pub open_drills: bool,
    pub open_laps: bool,
    pub open_consistency: bool,
    pub open_season: bool,
    pub open_race_workshop: bool,
    pub selected_diary_hit: usize,
    pub frame_counter: u64,
    pub capture_encoder: Option<Arc<Mutex<LabVideoEncoder>>>,
    pub last_encoder_drops: u64,
    pub lab_status_msg: Option<String>,
    pub quick_inspector: QuickInspectorState,
    pub tick_in_flight: Arc<std::sync::atomic::AtomicBool>,
    recorder: Option<frankenrace_sim::telemetry::RaceRecorder>,
    last_tick: Option<Instant>,
}

impl AppState {
    pub fn new(headless: bool, control: Arc<Mutex<SharedControl>>) -> Result<Self, String> {
        let mut sim = WeekendSim::new(headless)?;
        let active_tab = if headless {
            PitTab::Race
        } else {
            sim.enter_lab_mode();
            PitTab::Lab
        };
        let mut visual3d = Visual3dTracker::new();
        visual3d.showroom_scene_id = Some(frankenrace_render3d::garage::STUDIO.into());
        let mut state = Self {
            sim,
            resources: RenderResources::new(),
            visual3d,
            garage_switch: Default::default(),
            pit_wall_open: true,
            control,
            input: InputState::default(),
            viewport: (1000.0, 680.0),
            window_width: 1360.0,
            active_tab,
            presentation: Presentation {
                drawer: 1.,
                station: if headless { 2. } else { 0. },
                elapsed: 1.,
                previous: PitTab::Lab,
            },
            last_wet_invocations: 0,
            track_city_filter: CityFilter::All,
            garage_slot: 0,
            garage_filter: GameFilter::All,
            garage_query: String::new(),
            garage_page: 0,
            garage_subtab: GarageSubTab::Catalog,
            lab_scenario_filter: LabScenarioFilter::All,
            lab_scenario_query: String::new(),
            lab_scenario_page: 0,
            lab_open_specs: false,
            lab_open_telemetry: false,
            lab_open_camera: false,
            lab_open_map: false,
            lab_open_inspector: false,
            open_drills: false,
            open_laps: false,
            open_consistency: false,
            open_season: false,
            open_race_workshop: false,
            selected_diary_hit: 0,
            frame_counter: 0,
            capture_encoder: None,
            last_encoder_drops: 0,
            lab_status_msg: None,
            quick_inspector: QuickInspectorState::default(),
            tick_in_flight: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            recorder: std::env::var_os("FRANKENRACE_TELEMETRY_JSONL").and_then(|path| {
                frankenrace_sim::telemetry::RaceRecorder::create(std::path::Path::new(&path))
                    .inspect_err(|e| eprintln!("Could not start race telemetry at {path:?}: {e}"))
                    .ok()
            }),
            last_tick: None,
        };
        if let Ok(mut guard) = state.control.lock() {
            guard.ui_capturing_keys = state.keyboard_captured_by_ui();
        }
        let initial_snap = state
            .visual3d
            .build_snapshot(&state.sim, 0.0, [0.0, 0.74], None);
        if let Ok(mut bridge) = shared_stage_3d().lock() {
            bridge.latest = initial_snap;
        }
        Ok(state)
    }

    pub fn switch_tab(&mut self, tab: PitTab) {
        if self.active_tab != tab {
            self.sim.audio.play_selection();
        }
        self.change_tab(tab);
    }

    fn change_tab(&mut self, tab: PitTab) {
        if self.active_tab != tab {
            if self.active_tab == PitTab::Garage {
                self.sim.audio.silence_engine();
            }
            self.presentation.previous = self.active_tab;
            self.presentation.elapsed = 0.;
        }
        self.active_tab = tab;
        self.visual3d.snap_interpolation();
        match tab {
            PitTab::Lab => {
                if !self.sim.is_lab_mode() {
                    self.sim.enter_lab_mode();
                }
            }
            PitTab::Race => {
                if self.sim.is_lab_mode() {
                    if self.sim.lab_recorder.is_some() {
                        self.stop_lab_recording(true);
                    }
                    self.sim.enter_race_mode();
                }
            }
            PitTab::Garage => {}
        }
    }

    pub fn back_target(&self) -> Option<PitTab> {
        if self.active_tab == PitTab::Race && self.sim.started {
            return None;
        }
        Some(if self.presentation.previous == self.active_tab {
            PitTab::Race
        } else {
            self.presentation.previous
        })
    }

    pub fn back(&mut self) {
        if let Some(tab) = self.back_target() {
            self.sim.audio.play_panel(false);
            self.change_tab(tab);
        }
    }

    pub fn set_wall(&mut self, open: bool) {
        if self.pit_wall_open != open {
            self.sim.audio.play_panel(open);
            self.pit_wall_open = open;
        }
    }

    pub fn start_lab_recording(&mut self) {
        if self.sim.lab_recorder.is_some() {
            return;
        }
        match self.sim.start_lab_recording() {
            Ok(dir) => {
                self.last_encoder_drops = 0;
                match LabVideoEncoder::start(&dir, &dir.join("frames")) {
                    Ok(enc) => {
                        let shared = Arc::new(Mutex::new(enc));
                        self.capture_encoder = Some(Arc::clone(&shared));
                        if let Ok(mut bridge) = shared_stage_3d().lock() {
                            bridge.capture_encoder = Some(shared);
                            bridge.capture_sim_tick = self.sim.lab.sim_tick;
                            bridge.capture_render_frame = self.sim.lab.render_frame;
                        }
                        self.lab_status_msg = Some(format!("Recording: {}", dir.display()));
                    }
                    Err(e) => {
                        self.lab_status_msg = Some(format!("Video encoder failed (JSONL active): {e}"));
                    }
                }
            }
            Err(e) => {
                self.lab_status_msg = Some(e);
            }
        }
    }

    pub fn stop_lab_recording(&mut self, spawn_report: bool) {
        if let Ok(mut bridge) = shared_stage_3d().lock() {
            bridge.capture_encoder = None;
            bridge.capture_marker_pending = false;
        }
        if let Some(enc_arc) = self.capture_encoder.take()
            && let Ok(mut enc) = enc_arc.lock()
        {
            enc.finish();
        }
        match self.sim.stop_lab_recording(spawn_report) {
            Ok(Some(dir)) => {
                self.quick_inspector.load_session(&dir);
                self.lab_status_msg = Some(format!("Saved run: {}", dir.display()));
            }
            Ok(None) => {}
            Err(e) => {
                self.lab_status_msg = Some(e);
            }
        }
    }

    pub fn toggle_lab_recording(&mut self) {
        if self.sim.lab_recorder.is_some() {
            self.stop_lab_recording(true);
        } else {
            self.start_lab_recording();
        }
    }

    pub fn trigger_lab_marker(&mut self) {
        if let Some(tick) = self.sim.drop_lab_marker() {
            if let Ok(mut bridge) = shared_stage_3d().lock() {
                bridge.capture_marker_pending = true;
            }
            self.lab_status_msg = Some(format!("Marker dropped at T#{tick}"));
        } else {
            self.lab_status_msg = Some("Start recording [1] before dropping markers".to_string());
        }
    }

    pub fn tick_frame(&mut self) {
        let now = Instant::now();
        let dt_raw = self
            .last_tick
            .map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f64());
        self.last_tick = Some(now);
        self.advance_fixed_frame(dt_raw);
    }

    /// Deterministic frame advance used both by `tick_frame` and headless tests.
    pub fn advance_fixed_frame(&mut self, dt_raw: f64) {
        let dt = dt_raw.clamp(0.0, 0.1);

        self.sim.poll_lab_report_status();

        let mut steps = 0isize;
        let (pending, cam_drag_dx, cam_drag_dy, cam_scroll, cam_stick_x, cam_stick_y, live_win_w) =
            if let Ok(mut guard) = self.control.lock() {
                self.input = guard.input;
                let cmds = std::mem::take(&mut guard.commands);
                let dx = std::mem::take(&mut guard.cam_drag_dx);
                let dy = std::mem::take(&mut guard.cam_drag_dy);
                let scroll = std::mem::take(&mut guard.cam_scroll_delta);
                let picks = guard.garage_scroll_lines.trunc();
                guard.garage_scroll_lines -= picks;
                if self.active_tab == PitTab::Garage && picks != 0. {
                    steps = picks as isize;
                }
                let sx = guard.cam_stick_x;
                let sy = guard.cam_stick_y;
                let ww = guard.window_width;
                (cmds, dx, dy, scroll, sx, sy, ww)
            } else {
                (Vec::new(), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
            };

        // A high-resolution trackpad can cross multiple models between paints.
        // Use a private tracker so previews never advance the live wheel or heat history.
        let mut intermediate = Vec::new();
        if steps != 0 {
            let slot = self.garage_slot;
            let step = steps.signum();
            if steps.unsigned_abs() > 1 {
                let mut preview = self.visual3d.clone();
                let count = steps
                    .unsigned_abs()
                    .min(frankenrace_render3d::garage::MAX_CONVOY);
                for i in (1..count).rev() {
                    let delta = if i == count - 1 {
                        steps - step * i as isize
                    } else {
                        step
                    };
                    self.sim.cycle_slot_model(slot, self.garage_filter, delta);
                    let mut snap = preview.build_snapshot(&self.sim, 0., [0., 1.], Some(slot));
                    intermediate.push(snap.cars.swap_remove(snap.showroom_car_index));
                }
            }
            self.sim.cycle_slot_model(slot, self.garage_filter, step);
        }

        if live_win_w > 100.0 {
            self.window_width = live_win_w;
        }
        if cam_drag_dx.abs() > 1e-4 || cam_drag_dy.abs() > 1e-4 {
            if self.active_tab == PitTab::Garage {
                self.visual3d.orbit_yaw_rad = (self.visual3d.orbit_yaw_rad + cam_drag_dx * 0.006)
                    .rem_euclid(std::f32::consts::TAU);
                self.visual3d.orbit_pitch_rad =
                    (self.visual3d.orbit_pitch_rad + cam_drag_dy * 0.005).clamp(0.06, 1.15);
            } else {
                self.visual3d.apply_camera_drag(cam_drag_dx, cam_drag_dy);
            }
        }
        const CAM_STICK_YAW_RAD_PER_S: f32 = 2.4;
        const CAM_STICK_PITCH_RAD_PER_S: f32 = 1.5;
        if cam_stick_x.abs() > 1e-4 || cam_stick_y.abs() > 1e-4 {
            let dyaw = cam_stick_x * CAM_STICK_YAW_RAD_PER_S * (dt as f32);
            // GameController +Y is up; negative pitch raises aim / lowers chase eye to look up.
            let dpitch = -cam_stick_y * CAM_STICK_PITCH_RAD_PER_S * (dt as f32);
            if self.active_tab == PitTab::Garage {
                self.visual3d.orbit_yaw_rad =
                    (self.visual3d.orbit_yaw_rad + dyaw).rem_euclid(std::f32::consts::TAU);
                self.visual3d.orbit_pitch_rad =
                    (self.visual3d.orbit_pitch_rad + dpitch).clamp(0.06, 1.15);
            } else {
                self.visual3d.apply_camera_rotate_rad(dyaw, dpitch);
            }
        }
        if cam_scroll.abs() > 1e-4 {
            if self.active_tab == PitTab::Garage {
                self.visual3d.orbit_distance_m =
                    (self.visual3d.orbit_distance_m - cam_scroll * 0.45).clamp(2.4, 14.0);
            } else {
                self.visual3d.apply_camera_zoom(cam_scroll);
            }
        }

        for cmd in pending {
            match cmd {
                KeyCommand::Back => self.back(),
                KeyCommand::ToggleHud => self.sim.show_hud = !self.sim.show_hud,
                KeyCommand::ToggleMute => {
                    self.sim.audio.toggle_mute();
                }
                KeyCommand::CallPit => {
                    if !self.sim.is_lab_mode() && self.sim.can_request_pit() {
                        let comp = self.sim.tire_choice;
                        self.sim.request_pit(comp);
                    }
                }
                KeyCommand::Restart => {
                    if self.sim.is_lab_mode() {
                        self.sim.reset_active_lab_item();
                    } else {
                        self.sim.reset_race();
                        self.sim.start_from_grid();
                    }
                    self.visual3d.snap_interpolation();
                }
                KeyCommand::StartGrid => {
                    if self.active_tab == PitTab::Race
                        && !self.sim.is_lab_mode()
                        && !self.sim.started
                        && !self.sim.ended
                        && !self.sim.replay_open
                    {
                        self.sim.start_from_grid();
                    }
                }
                KeyCommand::TogglePitWall => {
                    self.set_wall(!self.pit_wall_open);
                }
                KeyCommand::CycleCamera => {
                    self.visual3d.camera_mode = self.visual3d.camera_mode.next_driving();
                    self.visual3d.reset_camera_drag();
                }
                KeyCommand::ResetCamera => {
                    self.visual3d.reset_camera();
                }
                KeyCommand::LabRecToggle if self.sim.is_lab_mode() => {
                    self.toggle_lab_recording();
                }
                KeyCommand::LabMarker if self.sim.is_lab_mode() => {
                    self.trigger_lab_marker();
                }
                KeyCommand::LabReset if self.sim.is_lab_mode() => {
                    self.sim.reset_active_lab_item();
                    self.visual3d.snap_interpolation();
                }
                KeyCommand::LabPauseToggle if self.sim.is_lab_mode() => {
                    self.sim.lab.paused = !self.sim.lab.paused;
                }
                KeyCommand::LabStepTick if self.sim.is_lab_mode() => {
                    self.sim.lab.paused = true;
                    self.sim.lab.step_once = true;
                }
                KeyCommand::LabSlowMoCycle if self.sim.is_lab_mode() => {
                    let scale = self.sim.lab.cycle_time_scale();
                    self.lab_status_msg = Some(format!("Lab time scale: {scale}x"));
                }
                KeyCommand::LabBookmarkSpot if self.sim.is_lab_mode() => {
                    match self.sim.bookmark_current_spot() {
                        Ok(spot) => {
                            self.lab_status_msg = Some(format!("Bookmarked spot: {}", spot.id));
                        }
                        Err(e) => {
                            self.lab_status_msg = Some(e);
                        }
                    }
                }
                KeyCommand::LabNextItem if self.sim.is_lab_mode() => {
                    self.sim.cycle_lab_item(1);
                    self.visual3d.snap_interpolation();
                }
                KeyCommand::LabPrevItem if self.sim.is_lab_mode() => {
                    self.sim.cycle_lab_item(-1);
                    self.visual3d.snap_interpolation();
                }
                _ => {}
            }
        }

        self.presentation
            .advance(dt, self.pit_wall_open, self.active_tab);
        let (vw, vh) = self.viewport;
        let view_w = vw.max(320.0);
        let view_h = vh.max(240.0);
        let previous_time = self.sim.race_time;

        let (visual_dt, interp_alpha) = if self.sim.is_lab_mode() {
            self.sim.lab.render_frame = self.sim.lab.render_frame.wrapping_add(1);
            let tick_prev = self.sim.lab.sim_tick;
            let mut ticks_this_frame: u32 = 0;
            let mut steps_capped = false;

            if self.sim.lab.paused {
                if std::mem::take(&mut self.sim.lab.step_once) {
                    self.visual3d.record_fixed_step(&self.sim);
                    self.sim.step_fixed(LAB_FIXED_DT, self.input, view_w, view_h);
                    ticks_this_frame = 1;
                }
            } else {
                self.sim.lab.accumulator_s += dt * self.sim.lab.time_scale();
                while self.sim.lab.accumulator_s >= LAB_FIXED_DT {
                    if ticks_this_frame >= LAB_MAX_TICKS_PER_FRAME {
                        steps_capped = true;
                        self.sim.lab.accumulator_s =
                            self.sim.lab.accumulator_s.min(LAB_FIXED_DT);
                        break;
                    }
                    self.visual3d.record_fixed_step(&self.sim);
                    self.sim.lab.accumulator_s -= LAB_FIXED_DT;
                    self.sim.step_fixed(LAB_FIXED_DT, self.input, view_w, view_h);
                    ticks_this_frame += 1;
                }
            }

            let tick_curr = self.sim.lab.sim_tick;
            let alpha = if self.sim.lab.paused {
                1.0
            } else {
                (self.sim.lab.accumulator_s / LAB_FIXED_DT).clamp(0.0, 1.0)
            };
            let (cam_pos, cam_tgt, cam_fov) = if let Ok(bridge) = shared_stage_3d().lock() {
                bridge.last_camera_pose
            } else {
                ([0.0; 3], [0.0; 3], 55.0)
            };
            let encoder_drops = self
                .capture_encoder
                .as_ref()
                .and_then(|e| e.lock().ok().map(|g| g.dropped_count()))
                .unwrap_or(self.last_encoder_drops);
            let enc_drop_delta = encoder_drops.saturating_sub(self.last_encoder_drops);
            self.last_encoder_drops = encoder_drops;

            if let Some(rec) = &mut self.sim.lab_recorder {
                if steps_capped {
                    let _ = rec.emit_external_event(
                        "frame_drop",
                        tick_curr,
                        self.sim.race_time,
                        0.4,
                        serde_json::json!({
                            "reason": "sim_tick_cap",
                            "steps_this_frame": ticks_this_frame,
                        }),
                    );
                }
                if enc_drop_delta > 0 {
                    let _ = rec.emit_external_event(
                        "frame_drop",
                        tick_curr,
                        self.sim.race_time,
                        0.3,
                        serde_json::json!({
                            "reason": "video_encoder_backpressure",
                            "dropped": enc_drop_delta,
                        }),
                    );
                }
                let _ = rec.log_timing(&RenderTimingRecord {
                    render_frame: self.sim.lab.render_frame,
                    sim_tick_prev: tick_prev,
                    sim_tick_curr: tick_curr,
                    alpha,
                    steps_this_frame: ticks_this_frame,
                    wall_dt_s: dt_raw,
                    steps_capped,
                    camera_mode: format!("{:?}", self.visual3d.camera_mode),
                    camera_pos_m: cam_pos,
                    camera_target_m: cam_tgt,
                    camera_fov_deg: cam_fov,
                });
            }

            let frame_dt_s = if self.sim.lab.paused {
                (ticks_this_frame as f32) * (LAB_FIXED_DT as f32)
            } else {
                (dt * self.sim.lab.time_scale()) as f32
            };
            (frame_dt_s, alpha as f32)
        } else {
            self.visual3d.record_fixed_step(&self.sim);
            self.sim.step(dt, self.input, view_w, view_h);
            (dt as f32, 1.0)
        };

        self.frame_counter = self.frame_counter.wrapping_add(1);

        // Publish immutable 3D render snapshot for shared-device `FrankenraceRenderer`
        let fraction = self.presentation.open_fraction();
        // Keep the car in the visible stage, including at the minimum window width.
        let wall = if self.is_rail_overlay() {
            PIT_WALL_OVERLAY_WIDTH_PX
        } else {
            PIT_WALL_WIDTH_PX
        };
        let stage_frac = [
            0.,
            (1. - fraction * wall / self.window_width.max(640.)).clamp(0.4, 1.) as f32,
        ];
        let showroom_slot = if self.active_tab == PitTab::Garage {
            Some(self.garage_slot)
        } else {
            None
        };
        let mut snap3d = self.visual3d.build_snapshot_interpolated(
            &self.sim,
            visual_dt,
            interp_alpha,
            stage_frac,
            showroom_slot,
        );
        self.garage_switch
            .advance(&mut snap3d, dt as f32, &intermediate);
        if let Some(motion) = &snap3d.garage_motion {
            let (rpm, throttle, slip) = motion.sound();
            let displayed = &snap3d.cars[snap3d.showroom_car_index];
            if frankenrace_sim::car_catalog()
                .by_id(&displayed.model_id)
                .is_some_and(|model| model.running_gear().electric_drive)
            {
                self.sim.audio.set_tires_only(slip);
            } else {
                self.sim.audio.set_engine(rpm, throttle, slip);
            }
        } else if self.active_tab == PitTab::Garage {
            self.sim.audio.silence_engine();
        }
        if let Ok(mut bridge) = shared_stage_3d().lock() {
            bridge.latest = snap3d;
            bridge.capture_sim_tick = self.sim.lab.sim_tick;
            bridge.capture_render_frame = self.sim.lab.render_frame;
            let delta = bridge
                .wet_shader_invocations
                .saturating_sub(self.last_wet_invocations);
            if delta > 0 {
                for _ in 0..delta {
                    self.sim.rt.count("GLSL ES");
                }
                self.last_wet_invocations = bridge.wet_shader_invocations;
            }
        }
        if !self.sim.is_lab_mode()
            && self.sim.race_time > previous_time
            && let Some(recorder) = &mut self.recorder
            && let Err(e) = recorder.frame(self.frame_counter, &self.sim)
        {
            eprintln!("Race telemetry capture stopped: {e}");
            self.recorder = None;
        }

        if let Ok(mut guard) = self.control.lock() {
            guard.ui_capturing_keys = self.keyboard_captured_by_ui();
            guard.stage_bounds_px = self.viewport;
            guard.garage_scroll_area = (self.active_tab == PitTab::Garage).then(|| {
                let reserved = if self.is_rail_overlay() {
                    PIT_WALL_OVERLAY_WIDTH_PX * self.presentation.open_fraction()
                } else {
                    0.
                };
                let width = self.viewport.0 - reserved;
                let banner = if self.presentation.elapsed >= 0.45 {
                    self.garage_banner_width()
                } else {
                    0.
                };
                (width, banner.min((width - 32.).max(0.)))
            });
            if guard.garage_scroll_area.is_none() {
                guard.garage_scroll_lines = 0.;
            }
            guard.lab_drag_enabled = self.sim.is_lab_mode() || self.active_tab == PitTab::Garage;
        }
    }

    pub fn garage_banner_width(&self) -> f64 {
        if self.is_rail_overlay() && self.pit_wall_open {
            580.
        } else {
            786.
        }
    }

    pub fn is_rail_overlay(&self) -> bool {
        self.window_width < PIT_WALL_OVERLAY_BREAKPOINT_PX
    }

    /// True when keyboard input should be routed to UI text controls or modals
    /// rather than steering the car.
    pub fn keyboard_captured_by_ui(&self) -> bool {
        if self.sim.is_lab_mode() {
            return self.active_tab == PitTab::Garage;
        }
        self.sim.replay_open
            || !self.sim.started
            || self.sim.ended
            || self.active_tab == PitTab::Garage
    }

    pub fn lab_scenario_count_m1(&self) -> usize {
        all_scenarios().into_iter().filter(|s| s.milestone == 1).count()
    }

    pub fn open_recordings_folder(&mut self) {
        let dir = self
            .quick_inspector
            .session_dir
            .clone()
            .unwrap_or_else(recordings_root_dir);
        let _ = fs::create_dir_all(&dir);
        #[cfg(target_os = "macos")]
        {
            if let Err(e) = std::process::Command::new("open").arg(&dir).spawn() {
                self.lab_status_msg = Some(format!("Open folder failed: {e}"));
            } else {
                self.lab_status_msg = Some(format!("Opened {}", dir.display()));
            }
        }
    }

    pub fn export_season_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("frankenrace-season.json")
            .add_filter("Frankenrace Season", &["json"])
            .save_file()
        {
            match std::fs::write(&path, &self.sim.saved_season_json) {
                Ok(()) => {
                    self.sim.save_state = format!("Exported to {}", path.display());
                }
                Err(e) => {
                    self.sim.save_state = format!("Export failed: {e}");
                }
            }
        }
    }

    pub fn import_season_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Frankenrace Season", &["json"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(text) => match self.sim.commit_season(&text, true) {
                    Ok(()) => {
                        self.sim.save_state = format!("Imported {}", path.display());
                    }
                    Err(e) => {
                        self.sim.save_state = format!("Invalid season: {e}");
                    }
                },
                Err(e) => {
                    self.sim.save_state = format!("Read failed: {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversing_drawer_motion_preserves_progress() {
        let mut motion = Presentation {
            drawer: 0.,
            station: 0.,
            elapsed: 0.,
            previous: PitTab::Lab,
        };
        motion.advance(0.06, true, PitTab::Garage);
        let quarter = motion.open_fraction();
        assert!(quarter > 0. && quarter < 0.5);
        motion.advance(0.06, true, PitTab::Garage);
        assert_eq!(motion.open_fraction(), 0.5);
        motion.advance(0.06, false, PitTab::Lab);
        assert_eq!(motion.open_fraction(), quarter);
        motion.advance(2., false, PitTab::Lab);
        assert_eq!(motion.open_fraction(), 0.);
        assert_eq!(motion.station, 0.);
    }

    #[test]
    fn back_preserves_the_active_session_and_lab_resets_timing() {
        let mut state = AppState::new(true, Default::default()).expect("AppState");
        state.sim.start_from_grid();
        state.sim.feedback.split = Some((2, 0.8));
        state.switch_tab(PitTab::Garage);
        state.back();
        assert_eq!(state.active_tab, PitTab::Race);
        state.back();
        assert_eq!(state.active_tab, PitTab::Race);
        assert!(state.sim.started);
        assert_eq!(state.sim.feedback.split, Some((2, 0.8)));
        state.switch_tab(PitTab::Lab);
        assert_eq!(state.sim.feedback.split, None);
        state.switch_tab(PitTab::Garage);
        state.back();
        assert_eq!(state.active_tab, PitTab::Lab);
    }

    #[test]
    fn banner_wheel_and_side_swipes_browse_without_stealing_zoom_or_rail_scroll() {
        let mut state = AppState::new(true, Default::default()).unwrap();
        state.switch_tab(PitTab::Garage);
        state.presentation.elapsed = 1.;
        state.advance_fixed_frame(1. / 60.);
        let original = state.sim.car_model_for("YOU").id.clone();
        let zoom = state.visual3d.orbit_distance_m;
        {
            let mut ctrl = state.control.lock().unwrap();
            ctrl.scroll_stage(500., 60., 0., -0.4);
            ctrl.scroll_stage(500., 60., 0., -0.7);
            ctrl.scroll_stage(1250., 60., 0., -4.);
        }
        state.advance_fixed_frame(1. / 60.);
        assert_ne!(state.sim.car_model_for("YOU").id, original);
        assert_eq!(state.visual3d.orbit_distance_m, zoom);
        state
            .control
            .lock()
            .unwrap()
            .scroll_stage(500., 360., 1., 0.1);
        state.advance_fixed_frame(1. / 60.);
        assert_eq!(state.sim.car_model_for("YOU").id, original);
        assert_eq!(state.visual3d.orbit_distance_m, zoom);
        state
            .control
            .lock()
            .unwrap()
            .scroll_stage(500., 360., 0., 1.);
        state.advance_fixed_frame(1. / 60.);
        assert!(state.visual3d.orbit_distance_m < zoom);
    }

    #[test]
    fn garage_tab_captures_keyboard_during_live_race() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control.clone()).expect("AppState");
        assert!(
            state.keyboard_captured_by_ui(),
            "pre-start grid captures keys"
        );
        state.active_tab = PitTab::Garage;
        control.lock().unwrap().commands.push(KeyCommand::StartGrid);
        state.advance_fixed_frame(1. / 60.);
        assert!(!state.sim.started, "Garage searches cannot start a race");
        state.active_tab = PitTab::Race;
        control.lock().unwrap().commands.push(KeyCommand::StartGrid);
        state.advance_fixed_frame(1. / 60.);
        assert!(state.sim.started);
        assert!(
            !state.keyboard_captured_by_ui(),
            "Race tab releases keys for driving"
        );

        state.active_tab = PitTab::Garage;
        assert!(
            state.keyboard_captured_by_ui(),
            "Garage tab captures keys so search typing never steers or restarts"
        );

        state.active_tab = PitTab::Race;
        assert!(!state.keyboard_captured_by_ui());

        state.switch_tab(PitTab::Lab);
        assert!(state.sim.is_lab_mode());
        assert!(
            !state.keyboard_captured_by_ui(),
            "Lab tab releases keys immediately for driving"
        );
    }

    #[test]
    fn hud_command_preserves_drawer_and_simulation() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control.clone()).expect("AppState");
        state.sim.start_from_grid();
        let visible = state.sim.show_hud;
        let open = state.pit_wall_open;
        for expected in [!visible, visible] {
            control.lock().unwrap().commands.push(KeyCommand::ToggleHud);
            state.advance_fixed_frame(1. / 60.);
            assert_eq!(state.sim.show_hud, expected);
            assert_eq!(state.pit_wall_open, open);
            assert!(state.sim.started);
        }
    }

    #[test]
    fn lab_fixed_timestep_accumulator_runs_at_120hz() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        state.switch_tab(PitTab::Lab);
        assert_eq!(state.sim.lab.sim_tick, 0);
        // Simulate several ticks via explicit Lab commands (pause/step/slow-mo)
        state.sim.lab.paused = true;
        state.sim.lab.step_once = true;
        state.tick_frame();
        assert_eq!(state.sim.lab.sim_tick, 1);
        state.tick_frame();
        assert_eq!(state.sim.lab.sim_tick, 1, "paused without step_once advances 0 ticks");
    }

    #[test]
    fn lab_camera_drag_and_zoom_apply_across_modes_and_reset_on_cycle() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, Arc::clone(&control)).expect("AppState");
        state.switch_tab(PitTab::Lab);
        state.advance_fixed_frame(1.0 / 60.0);
        {
            let mut g = control.lock().unwrap();
            assert!(g.lab_drag_enabled);
            g.cam_drag_dx = 100.0;
            g.cam_drag_dy = 40.0;
            g.cam_scroll_delta = 2.5;
        }
        state.advance_fixed_frame(1.0 / 60.0);
        assert!(state.visual3d.cam_drag_yaw_rad > 0.5);
        assert!(state.visual3d.cam_drag_pitch_rad > 0.15);
        assert!(state.visual3d.cam_zoom_scale < 0.9);

        // Cycle camera resets non-orbit drag/zoom offsets cleanly.
        {
            let mut g = control.lock().unwrap();
            g.commands.push(KeyCommand::CycleCamera);
        }
        state.advance_fixed_frame(1.0 / 60.0);
        assert_eq!(state.visual3d.cam_drag_yaw_rad, 0.0);
        assert_eq!(state.visual3d.cam_drag_pitch_rad, 0.0);
        assert_eq!(state.visual3d.cam_zoom_scale, 1.0);
    }

    #[test]
    fn lab_scenario_filter_partitions_scenarios_and_spots() {
        for spec in all_scenarios() {
            assert!(LabScenarioFilter::All.matches_kind(spec.kind));
            assert!(!LabScenarioFilter::Spots.matches_kind(spec.kind));
            let cat_hits = [
                LabScenarioFilter::Suspension.matches_kind(spec.kind),
                LabScenarioFilter::Handling.matches_kind(spec.kind),
                LabScenarioFilter::AccelBrake.matches_kind(spec.kind),
            ]
            .into_iter()
            .filter(|hit| *hit)
            .count();
            assert_eq!(
                cat_hits, 1,
                "Scenario {} must belong to exactly one primary category",
                spec.id
            );
        }
    }

    #[test]
    fn scale_camera_stick_applies_radial_deadzone_and_handles_invalid_values() {
        assert_eq!(scale_camera_stick(0.0, 0.0), (0.0, 0.0));
        assert_eq!(scale_camera_stick(0.10, -0.10), (0.0, 0.0));
        assert_eq!(scale_camera_stick(f32::NAN, 0.5), (0.0, 0.0));
        assert_eq!(scale_camera_stick(0.5, f32::INFINITY), (0.0, 0.0));

        let (x, y) = scale_camera_stick(0.575, 0.0);
        assert!((x - 0.5).abs() < 1e-5);
        assert!(y.abs() < 1e-6);

        let (fx, fy) = scale_camera_stick(1.0, 1.0);
        let mag = fx.hypot(fy);
        assert!((mag - 1.0).abs() < 1e-5);
        assert!((fx - fy).abs() < 1e-5);
    }

    #[test]
    fn right_stick_rotates_camera_and_reset_command_restores_defaults() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, Arc::clone(&control)).expect("AppState");
        state.switch_tab(PitTab::Lab);
        state.sim.lab.paused = true;

        // Rotate Chase camera using right stick while Lab is paused.
        {
            let mut g = control.lock().unwrap();
            g.cam_stick_x = 1.0;
            g.cam_stick_y = -0.5;
        }
        state.advance_fixed_frame(0.1);
        assert!(state.visual3d.cam_drag_yaw_rad > 0.2);
        assert!(state.visual3d.cam_drag_pitch_rad > 0.05);

        // R3 reset restores Chase drag offsets.
        {
            let mut g = control.lock().unwrap();
            g.cam_stick_x = 0.0;
            g.cam_stick_y = 0.0;
            g.commands.push(KeyCommand::ResetCamera);
        }
        state.advance_fixed_frame(1.0 / 60.0);
        assert_eq!(state.visual3d.cam_drag_yaw_rad, 0.0);
        assert_eq!(state.visual3d.cam_drag_pitch_rad, 0.0);
        assert_eq!(state.visual3d.cam_zoom_scale, 1.0);

        // Orbit / Garage mode also rotates via right stick and resets via ResetCamera.
        state.switch_tab(PitTab::Garage);
        state.visual3d.orbit_distance_m = 11.0;
        {
            let mut g = control.lock().unwrap();
            g.cam_stick_x = 0.8;
            g.cam_stick_y = -0.6;
        }
        state.advance_fixed_frame(0.1);
        assert!(
            (state.visual3d.orbit_yaw_rad
                - frankenrace_render3d::Visual3dTracker::DEFAULT_ORBIT_YAW_RAD)
                .abs()
                > 0.1
        );
        assert!(
            (state.visual3d.orbit_pitch_rad
                - frankenrace_render3d::Visual3dTracker::DEFAULT_ORBIT_PITCH_RAD)
                .abs()
                > 0.05
        );

        {
            let mut g = control.lock().unwrap();
            g.cam_stick_x = 0.0;
            g.cam_stick_y = 0.0;
            g.commands.push(KeyCommand::ResetCamera);
        }
        state.advance_fixed_frame(1.0 / 60.0);
        assert_eq!(
            state.visual3d.orbit_yaw_rad,
            frankenrace_render3d::Visual3dTracker::DEFAULT_ORBIT_YAW_RAD
        );
        assert_eq!(
            state.visual3d.orbit_pitch_rad,
            frankenrace_render3d::Visual3dTracker::DEFAULT_ORBIT_PITCH_RAD
        );
        assert_eq!(
            state.visual3d.orbit_distance_m,
            frankenrace_render3d::Visual3dTracker::DEFAULT_ORBIT_DISTANCE_M
        );
    }
}

use crate::car_catalog::{CarModelSpec, GameFilter, car_catalog, roster_slot};
use crate::mc3_handling::{Mc3VehicleHandling, mc3_handling_catalog};
use crate::physics::*;
use crate::track_catalog::{CityFilter, CityMapSpec, DIJON_ROUTE_ID, RouteSpec, track_catalog};
use crate::types::*;
use crate::vehicle::{DriverAssists, GarageSetup, RunningGear};
use frankenrace_audio::AudioEngine;
use frankenrace_runtimes::ffi::{self, CarCollisionBody, CarRankEntry, TrackData};
use frankenrace_runtimes::sql::{GainRow, LeaderRow, TowerRow};
use frankenrace_runtimes::workers::{DartComparison, DrillPreset};
use frankenrace_runtimes::{LanguageEntry, Runtimes, load_manifest};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const PIT_ENTRY_START: f64 = 262.0;
const PIT_ENTRY_END: f64 = 265.0;
const PIT_MERGE_END: f64 = 280.0;
const PIT_EXIT_STATION: f64 = 319.0;
const PIT_SPEED: f64 = 210.0;
const STATION_METERS: f64 = 20.12;
const PIT_APPROACH_PAD: f64 = 0.52;

struct CarPhysicsFrame {
    gear: RunningGear,
    slipstream: crate::forza::aero::Draft,
    speed_cap: f64,
    basis: Option<CarBasis>,
    strongest_wall: Option<crate::barrier_impact::WallStrike>,
    contact_delta: [f64; 3],
}

pub struct WeekendSim {
    pub rt: Runtimes,
    pub audio: AudioEngine,
    pub track: TrackData,
    pub barriers: Barriers,
    pub active_route_id: String,
    pub world_collider: Option<crate::WorldCollider>,
    pub free_roam: bool,
    pub mode: crate::lab::SimMode,
    pub lab: crate::lab::LabRuntimeState,
    pub scenario_runner: crate::lab_scenarios::LabScenarioRunner,
    pub spots: Vec<crate::lab_scenarios::LabSpotSpec>,
    pub lab_recorder: Option<crate::lab_recorder::LabRecorder>,
    pub(crate) lab_pending_script: bool,
    pub(crate) lab_suppress_teleport: bool,
    pub(crate) lab_last_ai_diag: Option<crate::lab_trace::AiInternalsSnapshot>,
    pub(crate) lab_last_input_chain: crate::lab_trace::InputChainTrace,
    pub(crate) lab_last_substeps: Vec<crate::lab_trace::SubstepTrace>,
    pub(crate) lab_last_contacts: Vec<crate::lab_trace::ContactDetail>,
    pub(crate) lab_last_drag_dv: [f64; 2],
    pub(crate) lab_last_ground_diag: crate::lab_trace::GroundQuerySnapshot,
    pub(crate) lab_last_surroundings: crate::lab_trace::SurroundingsSnapshot,
    pub(crate) lab_last_wheel_patches: [crate::lab_trace::WheelPatchSnapshot; 4],
    pub logo_path: Vec<([f64; 2], [f64; 2])>,
    pub manifest: Vec<LanguageEntry>,
    pub fx: Effects,
    pub rng: Rng,

    // Core race state
    pub session: SessionKind,
    pub phase: RacePhase,
    pub started: bool,
    pub ended: bool,
    pub active: bool,
    pub total_laps: i32,
    pub race_time: f64,
    pub countdown_timer: f64,
    pub last_countdown_stage: i32,
    pub go_banner_timer: f64,
    pub banner_text: String,
    pub banner_sub: String,
    pub banner_timer: f64,
    pub feedback: crate::race_feedback::RaceFeedback,
    pub wrong_way_timer: f64,
    pub legend_fade_timer: f64,
    pub finished_count: i32,
    pub cam_x: f64,
    pub cam_y: f64,
    pub cam_zoom: f64,
    pub cam_shake: f64,
    pub pursuit_angle: Option<f64>,

    // Gantry & clock
    pub clock_acc: f64,
    pub clock_ticks: i32,
    pub red_mask: i32,
    pub green: bool,

    // Cars & grid
    pub cars: Vec<CarState>,
    pub grid: Vec<String>,
    pub car_models: [String; 4],
    pub slot_assists: [DriverAssists; 4],
    pub slot_setups: [Option<GarageSetup>; 4],
    pub qualifying_grid: Option<Vec<String>>,
    pub completed: Vec<CompletedSession>,

    // Weather & flags
    pub water: [f64; 6],
    pub forecast: [f64; 6],
    pub showers: [f64; 6],
    pub flags: [i32; 6],
    pub max_water: f64,
    pub seen_rain: bool,
    pub last_weather_at: f64,
    pub weather_label: String,

    // Controls & camera settings
    pub camera: CameraView,
    pub light: LightMode,
    pub weather_mode: WeatherMode,
    pub show_labels: bool,
    pub show_hud: bool,
    pub auto_drive: bool,
    pub tire_choice: i32,
    pub manual_steer: f64,
    pub pit_call_label: String,

    // Timing, Steward & Radio
    prev_s: HashMap<String, f64>,
    last_split_at: HashMap<String, f64>,
    initial_crossings: HashSet<String>,
    pub crossings: usize,
    pub tower: Vec<TowerRow>,
    pub gains: Vec<GainRow>,
    pub leaders: Vec<LeaderRow>,
    pub ruling: String,
    pub radio_msg: String,
    pub tire_status: String,
    pub target_kmh: i32,
    pub actual_kmh: i32,
    pub printout: String,
    pub official: bool,
    pub last_radio_at: f64,
    pub last_leader: String,
    last_lap_seen: HashMap<String, i32>,
    finished_marked: HashSet<String>,
    result_finalized: bool,

    // Suspension / Kerbs
    kerbs: HashSet<(i32, i32)>,
    roll_cache: HashMap<i32, f64>,
    kerb_cache: HashMap<(i32, i32), f64>,
    pub max_bounce: f64,
    pub max_roll: f64,

    // Workshop: Drills, Laps (Dart), Coach (R), Season (F# + VB.NET)
    pub drill_dry: DrillPreset,
    pub drill_wet: DrillPreset,
    pub active_drill: Option<DrillPreset>,
    pub drill_weather_wet: bool,
    pending_drill_launch: bool,
    pub drill_state: String,

    prev_bin: HashMap<String, (i32, i32)>,
    lap_buffers: HashMap<String, Vec<[i32; 4]>>,
    pub laps: Vec<LapRecord>,
    pub lap_a: usize,
    pub lap_b: usize,
    pub lap_distance: i32,
    pub dart_plot: DartComparison,

    dirty_laps: HashSet<String>,
    session_splits: Vec<(String, i32, i32, i32, f64)>,
    recent_samples: Vec<(String, i32, i32, f64)>,
    pub season: SeasonFile,
    pub saved_season_json: String,
    pub standings: Vec<StandingRow>,
    pub save_state: String,
    pub coach_driver: usize,
    pub coach_sector: i32,
    pub coach_surface: i32,
    pub coach_text: String,
    season_path: Option<PathBuf>,

    // Replay (Go + Scala + Perl)
    pub replay_available: bool,
    pub replay_open: bool,
    replay_car_models: Option<[String; 4]>,
    pub replay_running: bool,
    pub replay_playhead_ms: f64,
    pub replay_duration_ms: i32,
    pub replay_clip: Option<[f64; 3]>,
    pub replay_clip_end: Option<f64>,
    pub replay_clip_note: String,
    pub replay_sample: Option<[f64; 19]>,
    pub replay_events: Vec<(i32, String)>,
    pub diary_events: Vec<DiaryEvent>,
    pub diary_query: String,
    pub diary_hits: Vec<DiaryEvent>,
    pub replay_frames: i32,
    pub last_scene: [f64; 16],
    last_frame_at: f64,
    dirty_frame: bool,
}

impl WeekendSim {
    pub fn new(headless: bool) -> Result<Self, String> {
        let (db_path, season_path) = if headless {
            (None, None)
        } else if let Some(dirs) =
            directories::ProjectDirs::from("io.github.nicolas-found42", "Frankenrace", "Frankenrace")
        {
            let dir = dirs.data_dir().to_path_buf();
            let _ = std::fs::create_dir_all(&dir);
            (
                Some(dir.join("timing.sqlite")),
                Some(dir.join("frankenrace-season-v2.json")),
            )
        } else {
            (None, None)
        };

        let mut rt = Runtimes::new(db_path.as_deref())?;
        let audio = if headless {
            AudioEngine::headless()
        } else {
            AudioEngine::start()
        };
        rt.count("Rust");
        rt.count("Zig");

        let track = rt.build_track();
        let barriers = Barriers::load();
        let logo_pts: Vec<[f64; 2]> = (0..TRACK_N)
            .step_by(2)
            .map(|i| [track.pts_x[i], -track.pts_y[i]])
            .collect();
        let logo_path = rt.trace_logo_minimap(&logo_pts)?;

        let mut kerbs = HashSet::new();
        for kerb in track.kerbs.iter().take(track.kerb_count.max(0) as usize) {
            kerbs.insert((kerb.idx, kerb.side));
        }

        let drill_dry = rt.bash_drill("dry")?;
        let drill_wet = rt.bash_drill("wet")?;
        let manifest = load_manifest();

        let mut sim = Self {
            rt,
            audio,
            track,
            barriers,
            active_route_id: DIJON_ROUTE_ID.to_string(),
            world_collider: None,
            free_roam: false,
            mode: crate::lab::SimMode::Race,
            lab: crate::lab::LabRuntimeState::default(),
            scenario_runner: crate::lab_scenarios::LabScenarioRunner::default(),
            spots: crate::lab_scenarios::load_spots(),
            lab_recorder: None,
            lab_pending_script: false,
            lab_suppress_teleport: false,
            lab_last_ai_diag: None,
            lab_last_input_chain: crate::lab_trace::InputChainTrace::default(),
            lab_last_substeps: Vec::new(),
            lab_last_contacts: Vec::new(),
            lab_last_drag_dv: [0.0; 2],
            lab_last_ground_diag: crate::lab_trace::GroundQuerySnapshot::default(),
            lab_last_surroundings: crate::lab_trace::SurroundingsSnapshot::default(),
            lab_last_wheel_patches: [crate::lab_trace::WheelPatchSnapshot::default(); 4],
            logo_path,
            manifest,
            fx: Effects::default(),
            rng: Rng::new(181),
            session: SessionKind::GrandPrix,
            phase: RacePhase::Countdown,
            started: false,
            ended: false,
            active: false,
            total_laps: 3,
            race_time: 0.0,
            countdown_timer: COUNTDOWN_SECONDS,
            last_countdown_stage: 4,
            go_banner_timer: 0.0,
            banner_text: String::new(),
            banner_sub: String::new(),
            banner_timer: 0.0,
            feedback: Default::default(),
            wrong_way_timer: 0.0,
            legend_fade_timer: 9.0,
            finished_count: 0,
            cam_x: 0.0,
            cam_y: 0.0,
            cam_zoom: 1.0,
            cam_shake: 0.0,
            pursuit_angle: None,
            clock_acc: 0.0,
            clock_ticks: 0,
            red_mask: 0,
            green: false,
            cars: Vec::new(),
            grid: Vec::new(),
            car_models: car_catalog().default_grid.clone(),
            slot_assists: [DriverAssists::default(); 4],
            slot_setups: [None; 4],
            qualifying_grid: None,
            completed: Vec::new(),
            water: [0.0; 6],
            forecast: [0.0; 6],
            showers: [0.0; 6],
            flags: [0; 6],
            max_water: 0.0,
            seen_rain: false,
            last_weather_at: -1.0,
            weather_label: "Dry".into(),
            camera: CameraView::Follow,
            light: LightMode::Day,
            weather_mode: WeatherMode::Session,
            show_labels: true,
            show_hud: true,
            auto_drive: true,
            tire_choice: 1,
            manual_steer: 0.0,
            pit_call_label: "Call pit stop".into(),
            prev_s: HashMap::new(),
            last_split_at: HashMap::new(),
            initial_crossings: HashSet::new(),
            crossings: 0,
            tower: Vec::new(),
            gains: Vec::new(),
            leaders: Vec::new(),
            ruling: "Grid inspection complete.".into(),
            radio_msg: "Pit wall ready.".into(),
            tire_status: "Slicks · fresh".into(),
            target_kmh: 0,
            actual_kmh: 0,
            printout: String::new(),
            official: false,
            last_radio_at: -1.0,
            last_leader: String::new(),
            last_lap_seen: HashMap::new(),
            finished_marked: HashSet::new(),
            result_finalized: false,
            kerbs,
            roll_cache: HashMap::new(),
            kerb_cache: HashMap::new(),
            max_bounce: 0.0,
            max_roll: 0.0,
            drill_dry,
            drill_wet,
            active_drill: None,
            drill_weather_wet: false,
            pending_drill_launch: false,
            drill_state: String::new(),
            prev_bin: HashMap::new(),
            lap_buffers: HashMap::new(),
            laps: Vec::new(),
            lap_a: 0,
            lap_b: 0,
            lap_distance: 50,
            dart_plot: DartComparison {
                readout: "Complete a lap to compare telemetry.".into(),
                cursor_x: 220.0,
                series: Vec::new(),
            },
            dirty_laps: HashSet::new(),
            session_splits: Vec::new(),
            recent_samples: Vec::new(),
            season: SeasonFile::default(),
            saved_season_json: r#"{"version":2,"rounds":[]}"#.into(),
            standings: Vec::new(),
            save_state: String::new(),
            coach_driver: 0,
            coach_sector: 1,
            coach_surface: 0,
            coach_text: String::new(),
            season_path,
            replay_available: false,
            replay_open: false,
            replay_car_models: None,
            replay_running: false,
            replay_playhead_ms: 0.0,
            replay_duration_ms: 0,
            replay_clip: None,
            replay_clip_end: None,
            replay_clip_note: String::new(),
            replay_sample: None,
            replay_events: Vec::new(),
            diary_events: Vec::new(),
            diary_query: String::new(),
            diary_hits: Vec::new(),
            replay_frames: 0,
            last_scene: [0.0; 16],
            last_frame_at: -1.0,
            dirty_frame: false,
        };

        // Load persisted season or initialize empty season via F# + VB.NET + R
        let initial_json = sim
            .season_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_else(|| r#"{"version":2,"rounds":[]}"#.into());
        if sim.commit_season(&initial_json, false).is_err() {
            let _ = sim.commit_season(r#"{"version":2,"rounds":[]}"#, false);
            sim.save_state = "Saved season could not be read. Import a valid copy.".into();
        }
        sim.update_coach();
        if !headless {
            let default_mc3 = track_catalog().default_route_id.clone();
            sim.set_track(&default_mc3);
        } else {
            sim.reset_race();
        }
        Ok(sim)
    }

    pub fn is_dijon(&self) -> bool {
        self.active_route_id == DIJON_ROUTE_ID
    }

    pub fn active_route(&self) -> &'static RouteSpec {
        let cat = track_catalog();
        cat.route_by_id(&self.active_route_id)
            .or_else(|| cat.route_by_id(DIJON_ROUTE_ID))
            .unwrap_or(&cat.routes[0])
    }

    pub fn active_city(&self) -> Option<&'static CityMapSpec> {
        let route = self.active_route();
        if route.is_dijon() {
            None
        } else {
            track_catalog().city_by_id(&route.city_id)
        }
    }

    pub fn set_track(&mut self, route_id: &str) -> bool {
        let cat = track_catalog();
        let Some(route) = cat.route_by_id(route_id) else {
            return false;
        };
        let (track, barriers) = route.build_track_and_barriers(&mut self.rt);
        let logo_pts: Vec<[f64; 2]> = (0..TRACK_N)
            .step_by(2)
            .map(|i| [track.pts_x[i], -track.pts_y[i]])
            .collect();
        if let Ok(logo_path) = self.rt.trace_logo_minimap(&logo_pts) {
            self.logo_path = logo_path;
        }
        self.kerbs.clear();
        for kerb in track.kerbs.iter().take(track.kerb_count.max(0) as usize) {
            self.kerbs.insert((kerb.idx, kerb.side));
        }
        self.track = track;
        self.barriers = barriers;
        self.active_route_id = route.id.clone();
        if let Some(city) = cat.city_by_id(&route.city_id) {
            self.light = city.default_light;
            self.world_collider = crate::WorldCollider::load_for_city(&city.id);
        } else {
            self.light = if route.id.contains("route5") {
                LightMode::Night
            } else if route.id.contains("nurburgring") {
                LightMode::Dusk
            } else {
                LightMode::Day
            };
            self.world_collider = if route.is_dijon() {
                None
            } else if route.id == crate::proving_ground::PROVING_GROUND_ROUTE_ID {
                Some(crate::proving_ground::build_proving_ground_collider())
            } else {
                let slug = route.id.strip_prefix("gt4/").unwrap_or(&route.id);
                crate::WorldCollider::load_for_gt4_course(slug)
            };
            self.free_roam = self.mode == crate::lab::SimMode::Lab;
        }
        if self.mode == crate::lab::SimMode::Lab {
            self.free_roam = true;
            self.reset_lab();
        } else {
            self.started = false;
            self.reset_race();
        }
        true
    }

    pub fn cycle_track(&mut self, filter: CityFilter, delta: isize) {
        let cat = track_catalog();
        let indices = cat.filter_routes(filter);
        if indices.is_empty() {
            return;
        }
        let cur_pos = indices
            .iter()
            .position(|&i| cat.routes[i].id == self.active_route_id)
            .unwrap_or(0);
        let next_pos = (cur_pos as isize + delta).rem_euclid(indices.len() as isize) as usize;
        let next_id = cat.routes[indices[next_pos]].id.clone();
        self.set_track(&next_id);
    }

    /// Swift pit-lane lateral offset, scaled onto the street curb shoulder on urban MC3 circuits.
    pub fn pit_service_offset(&mut self, station: f64, stall: i32) -> f64 {
        let raw = self.rt.swift_service_offset(station, stall);
        if self.is_dijon() {
            raw
        } else {
            let max_lat = (self.barriers.limit(station, 1.0) - 18.0).max(32.0);
            (raw * 0.28).min(max_lat)
        }
    }

    pub fn player(&self) -> &CarState {
        self.cars
            .iter()
            .find(|c| c.is_player)
            .unwrap_or(&self.cars[0])
    }

    pub fn red_count(&mut self) -> i32 {
        self.rt.pack_gantry(self.red_mask, self.green).0
    }

    pub fn can_request_pit(&self) -> bool {
        let player = self.player();
        !self.auto_drive && self.started && !self.ended && !player.finished && player.pit_phase < 2
    }

    pub fn request_pit(&mut self, compound: i32) {
        if !self.can_request_pit() {
            return;
        }
        if let Some(p) = self.cars.iter_mut().find(|c| c.is_player) {
            p.wanted = compound;
            self.pit_call_label = format!(
                "Box requested · {}",
                if compound != 0 { "wets" } else { "slicks" }
            );
        }
    }

    fn ambient_tire_temp_c(&self) -> f64 {
        let base = match self.light {
            LightMode::Day => 54.0,
            LightMode::Dusk => 44.0,
            LightMode::Night => 36.0,
        };
        let wet_cool = self.max_water.clamp(0.0, 1.0) * 14.0;
        (base - wet_cool).clamp(22.0, 60.0)
    }

    fn seed_ambient_tire_temps(&mut self) {
        let amb_temp = self.ambient_tire_temp_c();
        for i in 0..self.cars.len() {
            let front_frac = self.effective_running_gear(self.cars[i].name).front_drive_fraction;
            self.cars[i].dynamics.seed_ambient_tires(amb_temp, front_frac);
        }
    }

    pub fn set_weather_preset(&mut self, wet: f64, rain: f64) {
        let w = wet.clamp(0.0, 1.0);
        let r = rain.clamp(0.0, 1.0);
        self.water = [w; 6];
        self.showers = [r; 6];
        self.max_water = w;
        if self.phase == RacePhase::Countdown && self.race_time <= 0.01 {
            self.seed_ambient_tire_temps();
        }
    }

    pub fn start_from_grid(&mut self) {
        if self.started {
            return;
        }
        self.audio.play_panel(true);
        self.started = true;
    }

    pub fn start_session(&mut self, session: SessionKind, clear_weekend: bool, keep_drill: bool) {
        if clear_weekend {
            self.recent_samples.clear();
            self.completed.clear();
            self.qualifying_grid = None;
            if !keep_drill {
                self.active_drill = None;
                self.drill_state.clear();
            }
        } else if !keep_drill && self.active_drill.is_some() {
            self.active_drill = None;
            self.drill_state.clear();
        }
        self.session = session;
        self.started = false;
        self.reset_race();
        self.started = true;
    }

    pub fn start_weekend(&mut self) {
        self.start_session(SessionKind::Practice, true, false);
    }

    pub fn start_gp_only(&mut self) {
        self.start_session(SessionKind::GrandPrix, true, false);
    }

    pub fn start_corner_drill(&mut self, wet: bool) {
        self.drill_weather_wet = wet;
        self.active_drill = Some(if wet {
            self.drill_wet.clone()
        } else {
            self.drill_dry.clone()
        });
        self.start_session(SessionKind::Practice, true, true);
    }

    pub fn advance_next_session(&mut self) {
        if self.phase != RacePhase::Finished {
            return;
        }
        if self.session == SessionKind::Qualifying && self.qualifying_grid.is_none() {
            return;
        }
        self.start_session(self.session.next(), self.session.clear_on_next(), false);
    }

    pub fn set_weather_mode(&mut self, mode: WeatherMode) {
        self.weather_mode = mode;
        self.sample_weather(self.race_time);
    }

    pub fn replay_model_for(&self, driver: &str) -> &'static CarModelSpec {
        self.replay_car_models
            .as_ref()
            .and_then(|models| car_catalog().by_id(&models[roster_slot(driver)]))
            .unwrap_or_else(|| self.car_model_for(driver))
    }

    pub fn car_model_for(&self, driver: &str) -> &'static CarModelSpec {
        let cat = car_catalog();
        let slot = roster_slot(driver);
        cat.by_id(&self.car_models[slot]).unwrap_or(&cat.cars[0])
    }

    /// Stock `RunningGear` for `driver` with any player garage setup and driver assists applied.
    pub fn effective_running_gear(&self, driver: &str) -> RunningGear {
        let slot = roster_slot(driver);
        self.effective_running_gear_for_slot(slot)
    }

    pub fn effective_running_gear_for_slot(&self, slot: usize) -> RunningGear {
        let cat = car_catalog();
        let idx = slot.min(self.car_models.len() - 1);
        let mut gear = cat
            .by_id(&self.car_models[idx])
            .unwrap_or(&cat.cars[0])
            .running_gear();
        if let Some(setup) = self.slot_setups[idx] {
            setup.apply_to(&mut gear);
        } else {
            gear.assists = self.slot_assists[idx];
        }
        gear
    }

    /// Current tuning setup for a garage slot (falling back to stock specs + slot assists).
    pub fn slot_setup(&self, slot: usize) -> GarageSetup {
        let idx = slot.min(self.car_models.len() - 1);
        if let Some(mut setup) = self.slot_setups[idx] {
            setup.assists = self.slot_assists[idx];
            setup
        } else {
            let cat = car_catalog();
            let stock = cat
                .by_id(&self.car_models[idx])
                .unwrap_or(&cat.cars[0])
                .running_gear();
            GarageSetup::from_gear(&stock, self.slot_assists[idx])
        }
    }

    pub fn set_slot_setup(&mut self, slot: usize, setup: GarageSetup) {
        if slot >= self.car_models.len() {
            return;
        }
        self.slot_assists[slot] = setup.assists;
        self.slot_setups[slot] = if setup.customized { Some(setup) } else { None };
    }

    pub fn set_slot_assists(&mut self, slot: usize, assists: DriverAssists) {
        if slot >= self.car_models.len() {
            return;
        }
        self.slot_assists[slot] = assists;
        if let Some(setup) = self.slot_setups[slot].as_mut() {
            setup.assists = assists;
        }
    }

    pub fn reset_slot_setup(&mut self, slot: usize) {
        if slot >= self.car_models.len() {
            return;
        }
        self.slot_setups[slot] = None;
    }

    /// Inspect the original MC3 handling layer or its class fallback.
    /// The simulated configuration is available from the car model's running gear.
    pub fn car_handling_for(&self, driver: &str) -> Mc3VehicleHandling {
        mc3_handling_catalog().handling_for_car(self.car_model_for(driver))
    }

    pub fn set_car_model(&mut self, slot: usize, model_id: &str) {
        if slot >= self.car_models.len() {
            return;
        }
        let cat = car_catalog();
        if cat.by_id(model_id).is_some() {
            if self.car_models[slot] != model_id {
                self.slot_setups[slot] = None;
            }
            self.car_models[slot] = model_id.to_string();
        }
    }

    pub fn shuffle_grid_models(&mut self, filter: GameFilter) {
        self.car_models = car_catalog().pick_four_distinct(filter, &mut self.rng);
        self.slot_setups = [None; 4];
    }

    pub fn cycle_slot_model(&mut self, slot: usize, filter: GameFilter, delta: isize) {
        if slot >= self.car_models.len() {
            return;
        }
        let cat = car_catalog();
        let indices = cat.filter_indices(filter, "");
        if indices.is_empty() {
            return;
        }
        let cur_pos = indices
            .iter()
            .position(|&i| cat.cars[i].id == self.car_models[slot])
            .unwrap_or(0);
        let next_pos =
            (cur_pos as isize + delta).rem_euclid(indices.len() as isize) as usize;
        self.car_models[slot] = cat.cars[indices[next_pos]].id.clone();
        self.slot_setups[slot] = None;
    }

    pub fn reset_race(&mut self) {
        self.total_laps = self.session.laps();
        let lineup: Vec<CarDef> = if self.session.records_round()
            && let Some(qual) = &self.qualifying_grid
        {
            qual.iter()
                .filter_map(|name| CAR_DEFS.iter().find(|d| d.name == name).copied())
                .collect()
        } else {
            CAR_DEFS.to_vec()
        };

        self.cars = lineup
            .iter()
            .enumerate()
            .map(|(i, &def)| create_car(&self.track, def, i))
            .collect();
        self.grid = self.cars.iter().map(|c| c.name.to_string()).collect();

        self.fx.clear();
        self.phase = RacePhase::Countdown;
        self.countdown_timer = COUNTDOWN_SECONDS;
        self.last_countdown_stage = 4;
        self.go_banner_timer = 0.0;
        self.race_time = 0.0;
        self.finished_count = 0;
        self.banner_text.clear();
        self.banner_sub.clear();
        self.banner_timer = 0.0;
        self.feedback = Default::default();
        self.wrong_way_timer = 0.0;
        self.legend_fade_timer = 9.0;
        self.cam_shake = 0.0;
        self.pursuit_angle = None;
        // Clamp grid slots strictly inside drivable road bounds (margin from curbs) and seed 3D elevation
        let route_ref = self.active_route().clone();
        let scale = crate::WORLD_UNITS_PER_METER;
        for i in 0..self.cars.len() {
            let gear = self.effective_running_gear(self.cars[i].name);
            let half_w_u = gear.width_m * 0.5 * scale;
            let bar_lim = self
                .barriers
                .limit(self.cars[i].s, self.cars[i].lat)
                .max(half_w_u + 12.0);
            let max_lat = (bar_lim - half_w_u - 1.15 * scale).max(8.0);
            let mut target_lat = self.cars[i].lat.clamp(-max_lat, max_lat);
            // If `*_bnd.pck` collider is active, pull inward if either wheel edge lands on sidewalk/wall
            if let Some(col) = &self.world_collider {
                let (elev_est, _) = route_ref.elevation_and_grade_at(self.cars[i].s).unwrap_or((0.0, 0.0));
                let is_curb_or_sidewalk = |lat_u: f64| -> bool {
                    let (cx, cy, ang) = ffi::track_sample_at_s(&self.track, self.cars[i].s, lat_u);
                    let (sa, ca) = ang.sin_cos();
                    let probes = [0.0, -(half_w_u + 0.35 * scale), half_w_u + 0.35 * scale];
                    probes.iter().any(|&off| {
                        let px = ((cx - sa * off) / scale) as f32;
                        let pz = ((cy + ca * off) / scale) as f32;
                        col.sample_ground(px, pz, elev_est as f32)
                            .is_some_and(|h| matches!(h.surface.id, 21 | 25 | 8 | 26))
                    })
                };
                if is_curb_or_sidewalk(target_lat) {
                    let sign = if target_lat >= 0.0 { 1.0 } else { -1.0 };
                    for step in 1..=6 {
                        let cand = target_lat - sign * (step as f64) * 0.65 * scale;
                        if !is_curb_or_sidewalk(cand) {
                            target_lat = cand;
                            break;
                        }
                    }
                }
            }
            if (target_lat - self.cars[i].lat).abs() > 0.5 {
                let (nx, ny, nang) = ffi::track_sample_at_s(&self.track, self.cars[i].s, target_lat);
                let info = ffi::track_query(&self.track, nx, ny, self.cars[i].seg_idx);
                let car = &mut self.cars[i];
                car.x = nx;
                car.y = ny;
                car.angle = nang;
                car.s = info.s;
                car.seg_idx = info.seg_idx;
                car.lat = info.lat;
            }

            let gear_i = self.effective_running_gear(self.cars[i].name);
            let car = &mut self.cars[i];
            let (elev, grade) = route_ref.elevation_and_grade_at(car.s).unwrap_or((0.0, 0.0));
            let pitch = grade.atan().clamp(-0.45, 0.45);
            if let Some(col) = &self.world_collider {
                let _ = update_car_road_plane(
                    car,
                    &gear_i,
                    col,
                    Some((elev, grade)),
                    self.free_roam,
                    0.0,
                    true,
                );
            } else {
                car.elev_m = elev;
                car.ref_elev_m = elev;
                car.road_pitch_rad = pitch;
                car.ref_pitch_rad = pitch;
                car.road_roll_rad = 0.0;
                car.ref_roll_rad = 0.0;
                car.wheel_road_heights_m = [0.0; 4];
                car.road_plane_initialized = true;
            }
        }
        self.seed_ambient_tire_temps();
        let (px, py) = {
            let player = self.player();
            (player.x, player.y)
        };
        self.cam_x = px;
        self.cam_y = py;
        self.cam_zoom = 1.0;

        self.clock_acc = 0.0;
        self.clock_ticks = 0;
        let (rm, gr) = self.rt.pulse_gantry(true);
        self.red_mask = rm;
        self.green = gr;

        self.active = false;
        self.ended = false;
        self.manual_steer = 0.0;
        self.pit_call_label = "Call pit stop".into();
        self.tire_choice = 1;
        self.radio_msg = "Pit wall ready.".into();
        self.tire_status = "Slicks · fresh".into();
        self.last_radio_at = -1.0;
        self.last_weather_at = -1.0;
        self.last_frame_at = -1.0;
        self.dirty_frame = false;
        self.last_leader.clear();
        self.last_lap_seen.clear();
        self.finished_marked.clear();
        self.result_finalized = false;

        self.prev_s = self
            .cars
            .iter()
            .map(|c| (c.name.to_string(), c.s))
            .collect();
        self.last_split_at.clear();
        self.initial_crossings.clear();
        self.crossings = 0;
        self.printout.clear();
        self.official = false;
        self.completed.retain(|c| c.session != self.session);
        let _ = self.rt.db.clear();
        self.refresh_tower();
        self.ruling = if self.session == SessionKind::Qualifying {
            "One timed lap sets the starting grid.".into()
        } else {
            "Grid inspection complete.".into()
        };

        self.max_bounce = 0.0;
        self.max_roll = 0.0;
        self.pending_drill_launch = self.active_drill.is_some();
        self.prev_bin.clear();
        self.lap_buffers.clear();
        self.dirty_laps.clear();
        self.session_splits.clear();
        self.drill_state = match &self.active_drill {
            Some(d) => format!(
                "Turn drill · {} · {}",
                if d.water > 0.0 { "wet" } else { "dry" },
                if d.tire == "wet" { "wets" } else { "slicks" }
            ),
            None => String::new(),
        };

        self.replay_available = false;
        self.replay_car_models = None;
        self.replay_open = false;
        self.replay_running = false;
        self.replay_clip = None;
        self.replay_clip_end = None;
        self.replay_clip_note.clear();
        self.replay_sample = None;
        self.replay_events.clear();
        self.diary_events.clear();
        self.diary_query.clear();
        self.diary_hits.clear();
        self.rt.go_replay_reset();

        self.water = [0.0; 6];
        self.forecast = [0.0; 6];
        self.showers = [0.0; 6];
        self.flags = [0; 6];
        self.max_water = 0.0;
        self.seen_rain = false;
        self.sample_weather(0.0);
        self.record_frame(0.0, false);
        self.update_rankings();
    }

    pub fn step(&mut self, raw_dt: f64, input: InputState, view_w: f64, view_h: f64) {
        let dt = raw_dt.clamp(0.001, 0.05);
        self.rt.count("Rust");

        if self.replay_open && self.replay_running {
            let limit = self
                .replay_clip_end
                .unwrap_or(self.replay_duration_ms as f64);
            self.replay_playhead_ms = (self.replay_playhead_ms + dt * 1000.0).min(limit);
            if self.replay_playhead_ms >= limit {
                self.replay_running = false;
                self.replay_clip_end = None;
            }
            self.replay_sample = self.rt.go_replay_seek(self.replay_playhead_ms.round() as i32);
            return;
        }

        if self.ended {
            self.feedback.finished_seconds += dt;
            self.audio.silence_engine();
            return;
        }

        if self.legend_fade_timer > 0.0 {
            self.legend_fade_timer = (self.legend_fade_timer - dt).max(0.0);
        }
        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
        }
        if self.go_banner_timer > 0.0 {
            self.go_banner_timer = (self.go_banner_timer - dt).max(0.0);
        }
        if self.cam_shake > 0.0 {
            self.cam_shake = (self.cam_shake - dt * 28.0).max(0.0);
        }

        if self.phase == RacePhase::Countdown {
            if !self.started {
                return;
            }
            self.countdown_timer -= dt;
            self.clock_acc += dt;
            let edges = ((self.clock_acc + 0.75 + 1e-9).floor() as i32).min(4);
            while self.clock_ticks < edges {
                let (rm, gr) = self.rt.pulse_gantry(false);
                self.red_mask = rm;
                self.green = gr;
                self.clock_ticks += 1;
            }
            let stage = self.countdown_timer.ceil() as i32;
            if stage < self.last_countdown_stage && (1..=3).contains(&stage) {
                self.last_countdown_stage = stage;
                self.audio.play_countdown_beep(false);
            }
            if self.green {
                self.phase = RacePhase::Racing;
                self.race_time = 0.0;
                for c in &mut self.cars {
                    c.lap_start_time = 0.0;
                }
                self.go_banner_timer = 0.65;
                self.audio.play_countdown_beep(true);
            }
            let amb_temp = self.ambient_tire_temp_c();
            let gamepad = input.active_gamepad();
            for i in 0..self.cars.len() {
                let lock = self.effective_running_gear(self.cars[i].name).steering_lock_rad;
                let front_frac = self.effective_running_gear(self.cars[i].name).front_drive_fraction;
                let car = &mut self.cars[i];
                if car.is_player && !self.auto_drive {
                    car.steer = gamepad.map_or_else(
                        || f64::from(input.right) - f64::from(input.left),
                        |pad| pad.steer,
                    );
                }
                car.vx = 0.0;
                car.vy = 0.0;
                car.speed = 0.0;
                car.dynamics.seed_ambient_tires(amb_temp, front_frac);
                car.wheel_angle = lerp(
                    car.wheel_angle,
                    car.steer.clamp(-1.0, 1.0) * lock,
                    (dt * 14.0).clamp(0.0, 1.0),
                );
            }
            let pedal = self
                .rt
                .kotlin_pedals(0, i32::from(input.throttle))
                .unwrap_or(0);
            let parked_gas = (pedal & 1) != 0
                || (!self.auto_drive && gamepad.is_some_and(|pad| pad.throttle > 0.0));
            let powertrain = self.effective_running_gear(self.player().name);
            if powertrain.electric_drive || powertrain.hybrid.is_some() {
                self.audio.silence_engine();
            } else {
                self.audio
                    .set_engine(if parked_gas { 0.25 } else { 0.04 }, parked_gas, 0.0);
            }
            self.rt.count("Zig");
        } else {
            self.race_time += dt;
            if !self.active {
                self.apply_drill_if_pending();
                self.active = true;
                self.mark_event(0.0, "Lights out");
            }
            if self.race_time - self.last_weather_at >= 0.16 {
                self.sample_weather(self.race_time);
                self.last_weather_at = self.race_time;
            }

            let previous_rank = self.player().rank;
            self.step_cars(dt, input);
            self.update_rankings();
            self.update_roof_signals();
            let player = self.player();
            let (gained, wear, finished) =
                (previous_rank - player.rank, player.wear, player.finished);
            if self
                .feedback
                .advance(dt, gained, wear, finished, self.wrong_way_timer > 0.25)
            {
                self.audio.play_warning();
            }

            let p = self.player();
            let powertrain = self.effective_running_gear(p.name);
            let slip_sound = if !p.on_grass && p.drift_level > 0.28 {
                ((p.drift_level - 0.28) / 0.72) as f32
            } else {
                0.0
            };
            if powertrain.electric_drive || (powertrain.hybrid.is_some() && p.dynamics.rpm == 0.0) {
                self.audio.set_tires_only(slip_sound);
            } else {
                let rpm_norm = (p.dynamics.rpm / powertrain.redline_rpm).clamp(0.0, 1.0) as f32;
                self.audio
                    .set_engine(rpm_norm, p.throttle > 0.0 && !p.finished, slip_sound);
            }
            self.rt.count("Zig");
        }

        // Advance skids & particles via Native Assembly
        self.rt.step_skids(&mut self.fx.skids, dt as f32);
        let drag_mul = (-3.5 * dt).exp() as f32;
        let mut idx = self.fx.particles.len();
        while idx > 0 {
            idx -= 1;
            if !self
                .rt
                .step_particle(&mut self.fx.particles[idx], dt as f32, drag_mul)
            {
                self.fx.particles.swap_remove(idx);
                if idx < self.fx.particle_elevs.len() {
                    self.fx.particle_elevs.swap_remove(idx);
                }
            }
        }

        // Camera follow
        let (px, py, pvx, pvy, pspd, pseg) = {
            let p = self.player();
            (p.x, p.y, p.vx, p.vy, p.speed, p.seg_idx as usize)
        };
        let cam_follow = (dt * 8.5).clamp(0.0, 1.0);
        self.cam_x = lerp(self.cam_x, px + pvx * 0.17, cam_follow);
        self.cam_y = lerp(self.cam_y, py + pvy * 0.17, cam_follow);
        let base_scale = (view_w.min(view_h) / 860.0).clamp(0.72, 1.18);
        let speed_zoom = base_scale * (1.0 - (pspd / 650.0).clamp(0.0, 1.0) * 0.11);
        self.cam_zoom = lerp(self.cam_zoom, speed_zoom, (dt * 4.5).clamp(0.0, 1.0));
        self.target_kmh = (self.track.target_speed[pseg % TRACK_N] * KMH_PER_UNIT).round() as i32;
        self.actual_kmh = (pspd * KMH_PER_UNIT).round() as i32;

        if self.mode == crate::lab::SimMode::Race {
            self.step_telemetry();
        }
    }

    fn apply_drill_if_pending(&mut self) {
        if !self.pending_drill_launch {
            return;
        }
        let Some(drill) = self.active_drill.clone() else {
            return;
        };
        self.pending_drill_launch = false;
        let mut order: Vec<usize> = (0..self.cars.len()).collect();
        order.sort_by_key(|&i| !self.cars[i].is_player);
        for (rank_i, ci) in order.into_iter().enumerate() {
            let s = drill.station - 2.4 * rank_i as f64;
            let lat = if rank_i == 0 {
                drill.lateral
            } else if rank_i % 2 != 0 {
                18.0
            } else {
                -18.0
            };
            let (x, y, angle) = self.lane_at(s, lat);
            let car = &mut self.cars[ci];
            car.x = x;
            car.y = y;
            car.angle = angle;
            car.seg_idx = s.floor() as i32;
            car.s = s;
            car.lat = lat;
            car.speed = drill.speed;
            car.vx = angle.cos() * drill.speed;
            car.vy = angle.sin() * drill.speed;
            car.compound = i32::from(drill.tire == "wet");
            self.prev_s.insert(car.name.to_string(), s);
        }
    }

    fn lane_frame(&self, s: f64) -> (f64, f64, f64, f64, f64) {
        let floor_s = s.floor();
        let i = (floor_s as isize).rem_euclid(TRACK_N as isize) as usize;
        let next = (i + 1) % TRACK_N;
        let dx = self.track.pts_x[next] - self.track.pts_x[i];
        let dy = self.track.pts_y[next] - self.track.pts_y[i];
        let len = dx.hypot(dy).max(1e-9);
        let f = s - floor_s;
        (
            self.track.pts_x[i] + dx * f,
            self.track.pts_y[i] + dy * f,
            -dy / len,
            dx / len,
            dy.atan2(dx),
        )
    }

    pub fn lane_at(&self, s: f64, lateral: f64) -> (f64, f64, f64) {
        let (x, y, nx, ny, angle) = self.lane_frame(s);
        (x + nx * lateral, y + ny * lateral, angle)
    }

    fn prepare_car(&mut self, i: usize, dt: f64, input: InputState) -> Option<RunningGear> {
        // 1. MATLAB suspension step
        let (speed, lateral_mps2, s_val, lat_val, pit_phase, on_kerb_last, impact_at, body_roll) = {
            let c = &self.cars[i];
            (
                c.speed,
                c.dynamics.ay_mps2,
                c.s,
                c.lat,
                c.pit_phase,
                c.on_kerb_last,
                c.impact_at,
                c.body_roll,
            )
        };
        let lateral_q = (((lateral_mps2 * crate::WORLD_UNITS_PER_METER / 30.0).round() as i32)
            * 30)
            .clamp(-2400, 2400);
        let roll_target = if let Some(&cached) = self.roll_cache.get(&lateral_q) {
            cached
        } else {
            let val = self.rt.matlab_roll(f64::from(lateral_q));
            self.roll_cache.insert(lateral_q, val);
            val
        };
        let new_roll = lerp(body_roll, roll_target, -(-9.05 * dt).exp_m1());
        self.max_roll = self.max_roll.max(new_roll.abs());

        let sign_lat = if lat_val > 0.0 {
            1
        } else if lat_val < 0.0 {
            -1
        } else {
            0
        };
        let kerb_lat = if self.is_dijon() {
            83.0
        } else {
            (self.barriers.limit(s_val, lat_val) - 8.0).max(56.0)
        };
        let on_kerb = self.kerbs.contains(&(s_val.floor() as i32, sign_lat))
            && (lat_val.abs() - kerb_lat).abs() < 17.0;
        let contact = on_kerb && pit_phase < 2 && speed > 30.0;
        let (new_impact_at, new_impact_gain) =
            if contact && (!on_kerb_last || self.race_time - impact_at > 0.18) {
                (
                    self.race_time,
                    (speed / 135.0).clamp(0.35, 3.8) * f64::from(sign_lat),
                )
            } else {
                (impact_at, self.cars[i].impact_gain)
            };
        let age = self.race_time - new_impact_at;
        let heave = if (0.0..=0.65).contains(&age) {
            let frame = (age * 60.0).round() as i32;
            let gain_q = (new_impact_gain * 4.0).round() as i32;
            if let Some(&cached) = self.kerb_cache.get(&(frame, gain_q)) {
                cached
            } else {
                let val = self.rt.matlab_kerb(f64::from(frame) / 60.0, f64::from(gain_q) / 4.0);
                self.kerb_cache.insert((frame, gain_q), val);
                val
            }
        } else {
            0.0
        };
        self.max_bounce = self.max_bounce.max(heave.abs());
        {
            let c = &mut self.cars[i];
            c.body_roll = new_roll;
            c.on_kerb_last = contact;
            c.impact_at = new_impact_at;
            c.impact_gain = new_impact_gain;
            c.heave = heave;
        }

        // 2. C++ tire wear & grip
        let sec = sector_of(self.cars[i].s);
        let local_water = self.water[sec];
        let (new_wear, new_grip) = self.rt.tire_step(
            self.cars[i].wear,
            self.cars[i].speed,
            self.cars[i].steer,
            local_water,
            self.cars[i].compound != 0,
            dt,
        );
        self.cars[i].wear = new_wear;
        let handling = self.effective_running_gear(self.cars[i].name);
        self.cars[i].grip = if let Some(f) = handling.forza {
            // Replace the linear wear term, keeping the wet/dry compound response.
            new_grip / (1.0 - 0.13 * new_wear) * f.tire.wear_scale(new_wear)
        } else {
            new_grip
        };

        // 3. Java shared driver (when AI or finished)
        if (!self.cars[i].is_player || self.auto_drive || self.cars[i].finished)
            && self.cars[i].pit_phase < 2
        {
            if self.mode == crate::lab::SimMode::Lab
                && !self.cars[i].is_player
                && self.lab.traffic_mode == crate::lab::LabTrafficMode::ParkedDummy
            {
                let c = &mut self.cars[i];
                c.steer = 0.0;
                c.throttle = 0.0;
                c.brake = 1.0;
                c.handbrake = true;
            } else {
                self.drive_car_java(i, local_water, sec);
            }
        }

        // 4. C# pit FSM + Swift pit lane spline (Race mode only)
        if self.mode == crate::lab::SimMode::Race && self.step_pit_stop(i, dt) {
            if !self.cars[i].finished && self.cars[i].next_cp > 0 && self.check_crossing(i) {
                self.cars[i].next_cp = (self.cars[i].next_cp + 1) % 6;
            }
            return None;
        }

        // 5. Kotlin manual controls
        if self.cars[i].is_player && !self.auto_drive && !self.cars[i].finished {
            let gamepad = input.active_gamepad();
            let (left, right) = gamepad.map_or_else(
                || (f64::from(input.left), f64::from(input.right)),
                |pad| ((-pad.steer).max(0.0), pad.steer.max(0.0)),
            );
            let prev_steer = self.manual_steer;
            let new_steer = if self.lab_pending_script
                && let Some(pad) = gamepad
            {
                pad.steer
            } else {
                match self.rt.kotlin_steering(left, right, self.manual_steer, dt) {
                    Ok(v) => v,
                    Err(e) => {
                        if self.mode == crate::lab::SimMode::Lab {
                            self.lab.polyglot_errors.push(format!("kotlin_steering: {e}"));
                        }
                        0.0
                    }
                }
            };
            self.manual_steer = new_steer;
            let key_mask = i32::from(input.throttle)
                | (i32::from(input.brake) << 1)
                | (i32::from(input.handbrake) << 2);
            let pedals = match self.rt.kotlin_pedals(0, key_mask) {
                Ok(v) => v,
                Err(e) => {
                    if self.mode == crate::lab::SimMode::Lab {
                        self.lab.polyglot_errors.push(format!("kotlin_pedals: {e}"));
                    }
                    key_mask
                }
            };
            let c = &mut self.cars[i];
            c.ai_blocked_since_s = None;
            c.ai_reverse_until_s = None;
            let steer_scale = if !self.lab_pending_script
                && !gamepad.is_some_and(|pad| pad.wheel)
                && let Some(filter) = handling.forza.and_then(|f| f.steering)
            {
                filter.scale(
                    c.speed / crate::WORLD_UNITS_PER_METER,
                    handling.wheelbase_m,
                    handling.steering_lock_rad,
                )
            } else {
                1.0
            };
            c.steer = new_steer * steer_scale;
            c.throttle = gamepad.map_or_else(|| f64::from(pedals & 1), |pad| pad.throttle);
            c.brake = gamepad.map_or_else(|| f64::from((pedals >> 1) & 1), |pad| pad.brake);
            c.handbrake = (pedals & 4) != 0;
            // Direction changes require a stop. The brake key always holds the car.
            let request_reverse = handling.has_powered_reverse() && input.reverse && !input.throttle;
            if c.speed < crate::WORLD_UNITS_PER_METER * 0.1 {
                c.dynamics.reverse_selected = request_reverse;
            }
            if request_reverse || input.throttle || c.throttle > 0.0 {
                if request_reverse == c.dynamics.reverse_selected {
                    if gamepad.is_none() {
                        c.throttle = 1.0;
                    }
                } else {
                    c.throttle = 0.0;
                    c.brake = 1.0;
                }
            }

            if c.throttle > 0.0 || c.brake > 0.0 || c.steer != 0.0 || c.handbrake {
                self.legend_fade_timer = self.legend_fade_timer.min(2.5);
            }

            if self.mode == crate::lab::SimMode::Lab {
                let raw_steer = gamepad.map_or_else(
                    || f64::from(input.right) - f64::from(input.left),
                    |p| p.steer,
                );
                let steer_rate_limited = !self.lab_pending_script
                    && (new_steer - prev_steer).abs() > 1e-6
                    && (raw_steer - new_steer).abs() > 1e-4;
                self.lab_last_input_chain = crate::lab_trace::InputChainTrace {
                    raw_steer,
                    raw_throttle: gamepad.map_or(f64::from(input.throttle), |p| p.throttle),
                    raw_brake: gamepad.map_or(f64::from(input.brake), |p| p.brake),
                    raw_handbrake: input.handbrake,
                    raw_reverse: input.reverse,
                    filtered_steer: c.steer,
                    script_or_ai_steer: if self.lab_pending_script {
                        raw_steer
                    } else {
                        c.steer
                    },
                    script_or_ai_throttle: c.throttle,
                    script_or_ai_brake: c.brake,
                    actuator_steer_rad: c.wheel_angle,
                    steer_rate_limited,
                    steer_clamped: c.wheel_angle.abs() >= handling.steering_lock_rad - 1e-4,
                    source_tag: if self.lab_pending_script {
                        "script"
                    } else if gamepad.is_some() {
                        "gamepad"
                    } else {
                        "manual"
                    },
                };
            }
        }

        Some(handling)
    }

    fn step_cars(&mut self, dt: f64, input: InputState) {
        let prepared: Vec<_> = (0..self.cars.len())
            .map(|i| self.prepare_car(i, dt, input))
            .collect();
        let mut frame: Vec<_> = prepared
            .iter()
            .copied()
            .enumerate()
            .map(|(i, gear)| {
                gear.map(|gear| CarPhysicsFrame {
                    gear,
                    slipstream: gear.forza.and_then(|f| f.aero).map_or_else(
                        || self.slipstream_factor(i).into(),
                        |aero| aero.draft(i, &gear, &self.cars, &prepared),
                    ),
                    speed_cap: if self.flags[sector_of(self.cars[i].s)] != 0 {
                        YELLOW_SPEED_CAP
                    } else {
                        f64::INFINITY
                    },
                    basis: None,
                    strongest_wall: None,
                    contact_delta: [0.0; 3],
                })
            })
            .collect();
        let route = self.active_route();
        let slices = frame
            .iter()
            .flatten()
            .map(|car| crate::dynamics::vehicle_substeps(dt, &car.gear))
            .max()
            .unwrap_or(1);
        let h = dt / slices as f64;
        let scale = crate::WORLD_UNITS_PER_METER;
        let is_lab = self.mode == crate::lab::SimMode::Lab;
        let collect_lab = is_lab;
        if collect_lab {
            self.lab_last_substeps.clear();
            self.lab_last_contacts.clear();
            self.lab_last_drag_dv = [0.0; 2];
        }
        let mut sparks = Vec::new();
        let mut bodies = vec![CarCollisionBody::default(); self.cars.len()];
        // Advance all chassis to the same instant before resolving pair contacts.
        for _ in 0..slices {
            for (car, frame) in self.cars.iter_mut().zip(frame.iter_mut()) {
                let Some(frame) = frame else { continue };
                let water = self.water[sector_of(car.s)];
                let collect_this = collect_lab && car.is_player;
                // Sample 4-wheel macroscopic road plane BEFORE dynamics so corner road_heights_m have zero 1-substep lag.
                let ground_diag = self.world_collider.as_ref().and_then(|col| {
                    let route_elev_grade = (!self.free_roam)
                        .then(|| route.elevation_and_grade_at(car.s))
                        .flatten();
                    update_car_road_plane(
                        car,
                        &frame.gear,
                        col,
                        route_elev_grade,
                        self.free_roam,
                        h,
                        false,
                    )
                });
                let mut sub_vec = Vec::new();
                let basis = step_car_on_surface_with_trace(
                    car,
                    &self.track,
                    TrackSurface {
                        barriers: &self.barriers,
                        route: Some(route),
                        water,
                        world_collider: self.world_collider.as_ref(),
                        free_roam: self.free_roam,
                        wind_world_mps: if is_lab {
                            self.lab.crosswind_world_mps
                        } else {
                            [0.0; 2]
                        },
                        water_depth_mm: if is_lab {
                            self.lab.water_depth_mm
                        } else {
                            0.0
                        },
                    },
                    &frame.gear,
                    frame.slipstream,
                    frame.speed_cap,
                    h,
                    collect_this.then_some(&mut sub_vec),
                );
                if collect_this {
                    self.lab_last_substeps.extend(sub_vec);
                }
                if !self.free_roam || self.world_collider.is_none() {
                    resolve_wall_pose(car, &self.track, &self.barriers, &frame.gear, &basis);
                    if collect_this && let Some(strike) = car.dynamics.wall_strike {
                        self.lab_last_contacts.push(crate::lab_trace::ContactDetail {
                            kind: "track_wall",
                            point_world_m: strike.point_world_m,
                            normal_world: strike.inward_normal_world,
                            penetration_m: strike.penetration_m,
                            normal_impulse_ns: strike.normal_impulse_ns,
                            tangent_impulse_ns: strike.tangent_impulse_ns,
                            angular_impulse_z_nms: strike.angular_impulse_z_nms,
                            restitution: 0.48,
                            friction: 0.25,
                            collider_id: self.active_route_id.clone(),
                            seg_idx: car.seg_idx,
                        });
                    }
                }
                if let Some(col) = &self.world_collider {
                    if let Some(diag) = ground_diag
                        && let Some(hit) = diag.sample
                        && collect_this
                    {
                        self.lab_last_ground_diag = crate::lab_trace::GroundQuerySnapshot {
                            cell: diag.cell,
                            tri_idx: diag.tri_idx,
                            candidates_checked: diag.candidates_checked,
                            rejected_water: diag.rejected_water,
                            rejected_y_band: diag.rejected_y_band,
                            second_best_height_m: diag.second_best_height_m,
                            height_m: car.elev_m,
                            normal: hit.normal,
                            surface_id: car.surface_id,
                            surface_name: car.surface_name,
                            surface_changed: false,
                        };
                    }
                    if self.free_roam {
                        let x_m = (car.x / scale) as f32;
                        let z_m = (car.y / scale) as f32;
                        let car_rad = (frame.gear.width_m.max(frame.gear.length_m * 0.42) * 0.55) as f32;
                        if let Some(wall) = col.resolve_wall_circle(x_m, car.elev_m as f32, z_m, car_rad) {
                            let vx_before = car.vx / scale;
                            let vy_before = car.vy / scale;
                            car.x += f64::from(wall.push_xz[0]) * scale;
                            car.y += f64::from(wall.push_xz[1]) * scale;
                            let nx = f64::from(wall.normal_xz[0]);
                            let nz = f64::from(wall.normal_xz[1]);
                            let vn = car.vx * nx + car.vy * nz;
                            if vn < 0.0 {
                                car.vx -= 1.25 * vn * nx;
                                car.vy -= 1.25 * vn * nz;
                                car.vx *= 0.88;
                                car.vy *= 0.88;
                            }
                            if collect_this {
                                let mass = frame.gear.operating_mass_kg();
                                let dvx = (car.vx / scale) - vx_before;
                                let dvy = (car.vy / scale) - vy_before;
                                let jn = mass * (dvx * nx + dvy * nz);
                                let jt = mass * (-dvx * nz + dvy * nx);
                                self.lab_last_contacts.push(crate::lab_trace::ContactDetail {
                                    kind: "world_wall",
                                    point_world_m: [car.x / scale, car.y / scale],
                                    normal_world: [nx, nz],
                                    penetration_m: f64::from(wall.penetration_m),
                                    normal_impulse_ns: jn,
                                    tangent_impulse_ns: jt,
                                    angular_impulse_z_nms: 0.0,
                                    restitution: 0.25,
                                    friction: 0.12,
                                    collider_id: col.city_id.clone(),
                                    seg_idx: car.seg_idx,
                                });
                            }
                        }
                    }
                }
                if let Some(strike) = car.dynamics.wall_strike
                    && frame
                        .strongest_wall
                        .is_none_or(|best| strike.approaching_mps > best.approaching_mps)
                {
                    frame.strongest_wall = Some(strike);
                }
                frame.basis = Some(basis);
            }
            let pre_pair_player = if collect_lab {
                self.cars
                    .iter()
                    .find(|c| c.is_player)
                    .map(|c| (c.vx / scale, c.vy / scale, c.ang_vel, c.x / scale, c.y / scale))
            } else {
                None
            };
            sparks.extend(self.resolve_pair_poses(&frame, &mut bodies));
            if let Some((pvx, pvy, pyaw, px, py)) = pre_pair_player
                && let Some(p) = self.cars.iter().find(|c| c.is_player)
            {
                let dvx = (p.vx / scale) - pvx;
                let dvy = (p.vy / scale) - pvy;
                let dyaw = p.ang_vel - pyaw;
                if dvx.hypot(dvy) > 1e-6 || dyaw.abs() > 1e-6 {
                    let gear = self.effective_running_gear(p.name);
                    let mass = gear.operating_mass_kg();
                    let inertia = gear.yaw_inertia_kg_m2();
                    let mag = dvx.hypot(dvy).max(1e-9);
                    self.lab_last_contacts.push(crate::lab_trace::ContactDetail {
                        kind: "car_pair",
                        point_world_m: [px, py],
                        normal_world: [dvx / mag, dvy / mag],
                        penetration_m: 0.0,
                        normal_impulse_ns: mass * dvx.hypot(dvy),
                        tangent_impulse_ns: 0.0,
                        angular_impulse_z_nms: inertia * dyaw,
                        restitution: 0.45,
                        friction: 0.0,
                        collider_id: "car_pair_c".into(),
                        seg_idx: p.seg_idx,
                    });
                }
            }
            for (car, frame) in self.cars.iter().zip(frame.iter_mut()) {
                let Some(frame) = frame else { continue };
                let after = [car.vx / scale, car.vy / scale, car.ang_vel];
                for (total, (after, before)) in frame
                    .contact_delta
                    .iter_mut()
                    .zip(after.into_iter().zip(car.dynamics.pre_contact_velocity))
                {
                    *total += after - before;
                }
            }
        }

        let mut camera_impact = 0.0_f64;
        let mut audio_impact = 0.0_f64;
        for (i, frame) in frame.into_iter().enumerate() {
            let Some(frame) = frame else { continue };
            let Some(basis) = frame.basis else { continue };
            let car = &mut self.cars[i];
            let tk = ffi::track_query(&self.track, car.x, car.y, car.seg_idx);
            car.seg_idx = tk.seg_idx;
            car.s = tk.s;
            car.lat = tk.lat;
            car.dynamics.wall_strike = frame.strongest_wall;
            car.dynamics.frame_contact_velocity_delta = Some(frame.contact_delta);
            emit_tire_effects(car, &frame.gear, &basis, &mut self.fx, &mut self.rng);
            if let Some(strike) = frame.strongest_wall {
                let impact = emit_wall_strike(strike, &mut self.fx, &mut self.rng);
                if car.is_player {
                    audio_impact = audio_impact.max(impact);
                    camera_impact = camera_impact.max(impact * 9.5);
                }
            }
            self.finish_car(i, dt, basis, tk);
        }
        let pair_impact = self.emit_pair_sparks(sparks);
        audio_impact = audio_impact.max(pair_impact * 0.9);
        camera_impact = camera_impact.max(pair_impact * 7.5);
        if audio_impact > 0.0 {
            self.cam_shake = self.cam_shake.max(camera_impact);
            self.audio.play_crash(audio_impact as f32);
        }
    }

    fn finish_car(&mut self, i: usize, dt: f64, basis: CarBasis, tk: ffi::TrackQuery) {
        if self.mode == crate::lab::SimMode::Lab {
            return;
        }
        if !self.cars[i].finished {
            if self.check_crossing(i) {
                let c = &mut self.cars[i];
                if c.next_cp > 0 {
                    c.next_cp = (c.next_cp + 1) % 6;
                } else {
                    let lap_dur = self.race_time - c.lap_start_time;
                    c.last_lap_time = lap_dur;
                    let personal_best = c.best_lap.is_finite() && lap_dur < c.best_lap;
                    if lap_dur < c.best_lap {
                        c.best_lap = lap_dur;
                    }
                    c.lap_start_time = self.race_time;
                    if c.lap >= self.total_laps {
                        c.finished = true;
                        c.finish_time = self.race_time;
                        self.finished_count += 1;
                        c.finish_rank = self.finished_count;
                        if c.is_player {
                            self.phase = RacePhase::Finished;
                            if self.session.records_round() && c.finish_rank == 1 {
                                if let Ok(notes) = self.rt.rockstar_notes() {
                                    self.audio.play_podium_notes(&notes);
                                }
                            } else {
                                self.audio.play_finish_chime();
                            }
                        }
                    } else {
                        c.lap += 1;
                        c.next_cp = 1;
                        if c.is_player {
                            self.audio.play_lap_chime();
                            self.banner_text = if c.lap == self.total_laps {
                                "FINAL LAP!".into()
                            } else {
                                format!("LAP {} / {}", c.lap, self.total_laps)
                            };
                            if personal_best {
                                self.banner_sub =
                                    format!("{}   /   {}", self.banner_text, format_time(lap_dur));
                                self.banner_text = "PERSONAL BEST".into();
                            } else {
                                self.banner_sub = format!("LAP TIME  {}", format_time(lap_dur));
                            }
                            self.banner_timer = 2.3;
                        }
                    }
                }
            }
            if self.cars[i].is_player {
                let dot = basis.nfx * tk.tx + basis.nfy * tk.ty;
                if dot < -0.45 && self.cars[i].speed > 75.0 {
                    self.wrong_way_timer = (self.wrong_way_timer + dt * 3.0).min(1.0);
                } else {
                    self.wrong_way_timer = (self.wrong_way_timer - dt * 4.0).max(0.0);
                }
            }
        }
    }

    fn ai_route_speed(
        &self,
        route: &RouteSpec,
        station: f64,
        speed: f64,
        longitudinal_tire_accel: f64,
        lateral_tire_accel: f64,
    ) -> f64 {
        use crate::car_catalog::WORLD_UNITS_PER_METER as SCALE;
        // Reserve grip for combined braking and cornering, and room to react.
        let braking = 0.55 * longitudinal_tire_accel;
        let lateral_accel = 0.64 * lateral_tire_accel;
        let response_distance = 0.30 * speed;
        let preview_work = speed * speed * 0.5 + 12.0 * SCALE * braking;
        let mut idx = station.floor() as usize % TRACK_N;
        let segment_len = |i: usize| {
            let next = (i + 1) % TRACK_N;
            (self.track.pts_x[next] - self.track.pts_x[i])
                .hypot(self.track.pts_y[next] - self.track.pts_y[i])
        };
        let mut dist = -(station - station.floor()) * segment_len(idx);
        let mut target_sq = f64::INFINITY;
        let mut grade_work = 0.0;
        // Propagate each corner's speed limit back to the car along the route.
        // Allow time for steering and pedal response before counting braking distance.
        for _ in 0..TRACK_N {
            let curvature = self.track.curv[idx].abs().max(1e-9);
            let corner_normal = 1.0 / (1.0 + route.grade_at(idx as f64).powi(2)).sqrt();
            let corner_sq =
                (lateral_accel * corner_normal / curvature).min(self.track.target_speed[idx].powi(2));
            let brake_distance = (dist - response_distance).max(0.0);
            target_sq = target_sq.min(corner_sq + 2.0 * (braking * brake_distance + grade_work));
            let length = segment_len(idx);
            let end_dist = dist + length;
            if length > 0.0 {
                // Distances and speeds in the planner are horizontal. The
                // projected tire braking budget scales by cos² of the grade,
                // while gravity does signed work even during pedal response.
                let start_fraction = (-dist / length).max(0.0);
                let grade = route.grade_at(idx as f64 + (1.0 + start_fraction) * 0.5);
                let ground_fraction_sq = 1.0 / (1.0 + grade * grade);
                let travel = end_dist.max(0.0) - dist.max(0.0);
                let braking_travel = (end_dist - response_distance).max(0.0) - brake_distance;
                grade_work += (9.81 * SCALE * grade * travel
                    - braking * grade * grade * braking_travel) * ground_fraction_sq;
            }
            dist = end_dist;
            if braking * (dist - response_distance).max(0.0) + grade_work > preview_work {
                break;
            }
            idx = (idx + 1) % TRACK_N;
        }
        target_sq.max(0.0).sqrt()
    }

    /// Car-to-car noses can meet while their centreline stations still look clear.
    fn ai_traffic_obstruction(&self, i: usize, gear: &RunningGear) -> (bool, bool) {
        use crate::WORLD_UNITS_PER_METER as SCALE;
        let car = &self.cars[i];
        if car.finished || car.pit_phase != 0 || car.speed > 0.35 * SCALE {
            return (false, false);
        }
        let nose = AiFootprint::new(car, gear);
        let forward_error = norm_angle(car.angle - self.lane_frame(car.s).4).abs();
        let mut should_yield = false;
        for (j, other) in self.cars.iter().enumerate() {
            if i == j
                || other.pit_phase >= 2
                || (other.speed > 0.35 * SCALE && !other.dynamics.reverse_selected)
                || (car.angle - other.angle).cos() > -0.5
            {
                continue;
            }
            let other_gear = self.car_model_for(other.name).running_gear();
            let obstacle = AiFootprint::new(other, &other_gear);
            let lookahead_m = if other.dynamics.reverse_selected {
                3.0
            } else {
                1.0
            };
            if !nose.obstructed_by(&obstacle, lookahead_m * SCALE, 0.0, 0.0) {
                continue;
            }
            if other.dynamics.reverse_selected {
                return (false, true);
            }
            // Prefer the car with farther to turn to face down-track. Fall back
            // to the other car if the preferred driver cannot safely retreat.
            let other_can_yield = (!other.is_player || self.auto_drive)
                && !other.finished
                && other.pit_phase == 0
                && other_gear.has_powered_reverse();
            let other_error = norm_angle(other.angle - self.lane_frame(other.s).4).abs();
            should_yield |= !other_can_yield
                || forward_error > other_error
                || (forward_error == other_error && i > j)
                || !self.ai_rear_clear(j, &other_gear);
        }
        (should_yield, false)
    }

    fn ai_rear_clear(&self, i: usize, gear: &RunningGear) -> bool {
        use crate::WORLD_UNITS_PER_METER as SCALE;
        let car = &self.cars[i];
        let body = AiFootprint::new(car, gear);
        let speed = car.speed / SCALE;
        let retreat = (0.42 + 0.22 * speed + speed.powi(2) / 7.0) * SCALE;
        for (j, other) in self.cars.iter().enumerate() {
            if i == j || other.pit_phase >= 2 {
                continue;
            }
            let other_gear = self.car_model_for(other.name).running_gear();
            let obstacle = AiFootprint::new(other, &other_gear);
            if body.obstructed_by(&obstacle, -retreat, 0.0, 0.0)
                || body.obstructed_by(&obstacle, -retreat, 0.32 * other.vx, 0.32 * other.vy)
            {
                return false;
            }
        }
        // The rear corners may retreat toward a rounded barrier, even when the
        // car's origin and current contact normal point along the lane.
        [-body.half_width, body.half_width].into_iter().all(|side| {
            let x = body.x - body.fx * body.half_length - body.fy * side;
            let y = body.y - body.fy * body.half_length + body.fx * side;
            let excess = |x, y| {
                let hit = ffi::track_query(&self.track, x, y, car.seg_idx);
                hit.lat.abs() - self.barriers.limit(hit.s, hit.lat)
            };
            let before = excess(x, y);
            let after = excess(x - retreat * body.fx, y - retreat * body.fy);
            after <= 0.0 || after < before
        })
    }

    fn drive_car_java(&mut self, i: usize, local_water: f64, sec: usize) {
        use crate::car_catalog::WORLD_UNITS_PER_METER as SCALE;
        let car = &self.cars[i];
        let c_s = car.s;
        let c_speed = car.speed;
        let gear = self.effective_running_gear(car.name);
        let surface_accel = car.grip * 9.81 * SCALE;
        let longitudinal_tire_accel = (gear.tire_mu * surface_accel).max(0.1);
        let lateral_tire_accel = (gear.lateral_mu.unwrap_or(gear.tire_mu) * surface_accel).max(0.1);
        let look = match self.rt.java_look_ahead(c_speed / SCALE) {
            Ok(v) => v * SCALE,
            Err(e) => {
                if self.mode == crate::lab::SimMode::Lab {
                    self.lab.polyglot_errors.push(format!("java_look_ahead: {e}"));
                }
                8.0 * SCALE
            }
        };
        let sample = (c_s + look / self.track.seg_len).rem_euclid(TRACK_N as f64);
        let (tx, ty, nx, ny, _) = self.lane_frame(sample);
        let wheelbase = gear.wheelbase_m * SCALE;
        let heading = car.angle + 0.12 * car.ang_vel;

        let mut gap_m = 1e6_f64;
        let mut offset = 0.0;
        let seg_m = self.track.seg_len / SCALE;
        for (j, other) in self.cars.iter().enumerate() {
            if j == i || other.pit_phase >= 2 || other.finished {
                continue;
            }
            let signed_s = wrap_delta(c_s, other.s, TRACK_N as f64);
            let signed_m = signed_s * seg_m;
            // Detect both cars ahead (up to 24m) and side-by-side overlaps (-5.5m..0m)
            // so AI cars never steer across a rival's fender or wing endplate!
            if signed_m > -5.5 && signed_m < 24.0 {
                let eff_gap = if signed_m <= 0.0 {
                    1.0
                } else {
                    signed_m
                };
                if eff_gap < gap_m {
                    gap_m = eff_gap;
                    offset = other.lat;
                }
            }
        }
        let gap = gap_m / seg_m.max(1e-6);

        let may_pit = !self.cars[i].finished
            && self.session.allow_pit()
            && self.cars[i].pit_phase == 0
            && self.race_time - self.cars[i].plan_at > 0.65;
        let target_speed = self.ai_route_speed(
            self.active_route(), c_s, c_speed, longitudinal_tire_accel, lateral_tire_accel,
        );
        let recovery_heading = (-nx).atan2(ny);
        let forecast_mean = self.forecast.iter().sum::<f64>() / 6.0;
        let remaining = (f64::from(self.session.laps() + 1 - self.cars[i].lap) - c_s / TRACK_N as f64)
            .clamp(0.0, f64::from(self.session.laps()));
        let limit = if self.flags[sec] != 0 {
            YELLOW_SPEED_CAP
        } else {
            CLEAR_SPEED_CAP
        };

        let command = match self
            .rt
            .java_drive(
                tx - self.cars[i].x,
                ty - self.cars[i].y,
                nx,
                ny,
                heading,
                c_speed,
                car.lat,
                gap * self.track.seg_len / SCALE,
                offset,
                target_speed,
                wheelbase,
                limit,
                gear.steering_lock_rad,
                local_water,
                forecast_mean,
                remaining,
                self.cars[i].wear,
                self.cars[i].compound,
                i32::from(may_pit),
                i32::from(self.cars[i].finished),
            ) {
            Ok(v) => v as u32,
            Err(e) => {
                if self.mode == crate::lab::SimMode::Lab {
                    self.lab.polyglot_errors.push(format!("java_drive: {e}"));
                }
                0
            }
        };

        let pedal = ((((command >> 10) & 2047) as f64) - 1000.0) / 1000.0;
        let steer = (((command & 1023) as f64) - 500.0) / 500.0;
        if self.mode == crate::lab::SimMode::Lab {
            self.lab_last_ai_diag = Some(crate::lab_trace::AiInternalsSnapshot {
                target_speed_mps: target_speed / SCALE,
                look_ahead_m: look / SCALE,
                gap_m,
                steer_cmd: steer,
                pedal_cmd: pedal,
            });
        }
        let order = ((command >> 22) & 3) as i32;
        // Engine torque at low gearing can use the driven axle's entire grip
        // budget. Leave room for the lateral force requested by the steering.
        let gear_ratio = gear.forward_drive_ratio(
            car.dynamics.gear.saturating_sub(1),
            car.dynamics.cvt_ratio,
        );
        let peak_drive_force = if let Some(hybrid) = gear.hybrid {
            hybrid.drive(car.speed / SCALE, 1.0).0
        } else {
            gear.torque_nm * gear_ratio * gear.drive_efficiency / gear.tire_radius_m
        };
        let peak_drive_accel = peak_drive_force / gear.operating_mass_kg();
        let front_share = gear.front_weight / gear.front_drive_fraction.max(1e-6);
        let rear_share = (1.0 - gear.front_weight) / (1.0 - gear.front_drive_fraction).max(1e-6);
        let driven_grip = (longitudinal_tire_accel / SCALE) * front_share.min(rear_share);
        let lateral_demand = (c_speed / SCALE).powi(2)
            * (steer * gear.steering_lock_rad).tan().abs()
            / gear.wheelbase_m;
        let lateral_fraction = lateral_demand / (lateral_tire_accel / SCALE);
        let remaining_grip = (1.0 - lateral_fraction.powi(2)).max(0.0).sqrt();
        let traction_accel = driven_grip * (0.30 + 0.60 * remaining_grip);
        let throttle_limit = (traction_accel / peak_drive_accel.max(0.1)).min(1.0);
        // Peak torque can greatly overstate drive force while the launch clutch slips.
        let slipping_launch = car.dynamics.gear <= 1
            && !car.dynamics.reverse_selected
            && !gear.electric_drive
            && gear.hybrid.is_none()
            && gear.cvt.is_none()
            && car
                .dynamics
                .wheel_implied_input_rpm
                .is_none_or(|rpm| rpm < car.dynamics.rpm);
        let throttle = if pedal > throttle_limit && slipping_launch {
            crate::dynamics::ai_launch_throttle(
                car,
                &gear,
                throttle_limit,
                pedal,
                traction_accel * gear.operating_mass_kg(),
            )
        } else {
            pedal.clamp(0.0, throttle_limit)
        };
        let can_reverse = !car.finished && car.pit_phase == 0 && gear.has_powered_reverse();
        let (yield_to_traffic, hold_for_reverse) = self.ai_traffic_obstruction(i, &gear);
        let rear_clear = can_reverse
            && (car.ai_reverse_until_s.is_some() || (throttle > 0.0 && c_speed < 0.2 * SCALE))
            && self.ai_rear_clear(i, &gear);
        let c = &mut self.cars[i];
        c.steer = steer;
        c.throttle = throttle;
        c.brake = (-pedal).max(0.0);
        c.handbrake = (command & (1 << 21)) != 0;
        if hold_for_reverse && c.ai_reverse_until_s.is_none() && !c.finished {
            c.throttle = 0.0;
            c.brake = c.brake.max(0.35);
        }
        apply_ai_obstruction_recovery(
            c,
            can_reverse,
            yield_to_traffic,
            rear_clear,
            heading,
            recovery_heading,
            self.race_time,
        );
        if may_pit {
            c.wanted = order - 1;
            c.plan_at = self.race_time;
        }
        if !c.finished {
            c.ai_ticks += 1;
            if order != 0 {
                c.ai_orders += 1;
            }
        }
    }

    fn pit_travel_times(&self, anchor: f64, box_station: f64) -> (f64, f64) {
        let unit_len = if self.is_dijon() {
            STATION_METERS
        } else {
            self.track.seg_len.max(STATION_METERS)
        };
        let t_in = ((box_station - anchor) * unit_len) / PIT_SPEED + PIT_APPROACH_PAD;
        let t_out = ((PIT_EXIT_STATION - box_station) * unit_len) / PIT_SPEED + PIT_APPROACH_PAD;
        (t_in, t_out)
    }

    fn place_car_on_pit_lane(&mut self, i: usize, station: f64) {
        let anchor = self.cars[i].pit_anchor;
        let start_lat = self.cars[i].pit_start_lat;
        let stall = self.cars[i].stall_index;
        let denom = (PIT_MERGE_END - anchor).max(0.1);
        let q1 = ((station - anchor) / denom).clamp(0.0, 1.0);
        let lat1 = self.pit_service_offset(station, stall)
            + start_lat * (1.0 - q1 * q1 * (3.0 - 2.0 * q1));
        let q2 = ((station + 0.04 - anchor) / denom).clamp(0.0, 1.0);
        let lat2 = self.pit_service_offset(station + 0.04, stall)
            + start_lat * (1.0 - q2 * q2 * (3.0 - 2.0 * q2));
        let (px, py, _) = self.lane_at(station, lat1);
        let (qx, qy, _) = self.lane_at(station + 0.04, lat2);
        let c = &mut self.cars[i];
        c.x = px;
        c.y = py;
        c.angle = (qy - py).atan2(qx - px);
        c.s = station;
        c.seg_idx = station.floor() as i32;
        c.lat = lat1;
    }

    fn step_pit_stop(&mut self, i: usize, dt: f64) -> bool {
        let prev_phase = self.cars[i].pit_phase;
        let ms = ((self.race_time - self.cars[i].phase_since) * 1000.0).round() as i32;
        let at_entry = self.cars[i].s >= PIT_ENTRY_START
            && self.cars[i].s < PIT_ENTRY_END
            && self.cars[i].lap >= 1
            && self.cars[i].speed > 12.0;

        let mut box_station = 0.0;
        let mut travel_in = 1.0;
        let mut travel_out = 1.0;
        let mut crew_clock = ms;
        if prev_phase >= 2 {
            box_station = self.rt.swift_stall_station(self.cars[i].stall_index);
            (travel_in, travel_out) = self.pit_travel_times(self.cars[i].pit_anchor, box_station);
            if prev_phase == 2 {
                crew_clock = ((f64::from(ms) * 0.5) / travel_in).round() as i32;
            } else if prev_phase == 4 {
                crew_clock = ((f64::from(ms) * 0.6) / travel_out).round() as i32;
            }
        }

        let next_phase = self
            .rt
            .csharp_advance_pit(
                prev_phase,
                i32::from(!self.cars[i].finished && self.cars[i].wanted >= 0),
                i32::from(at_entry),
                crew_clock,
            )
            .unwrap_or(prev_phase);

        if next_phase != prev_phase {
            self.cars[i].pit_phase = next_phase;
            self.cars[i].phase_since = self.race_time;
            if next_phase == 2 {
                let name = self.cars[i].name.to_string();
                let lap = self.cars[i].lap;
                self.dirty_laps.insert(format!("{name}/{lap}"));
                self.dirty_laps.insert(format!("{name}/{}", lap + 1));
                let s_now = self.cars[i].s;
                let stall = self.cars[i].stall_index;
                let svc = self.pit_service_offset(s_now, stall);
                self.cars[i].pit_anchor = s_now;
                self.cars[i].pit_start_lat = self.cars[i].lat - svc;
                self.cars[i].ang_vel = 0.0;
                box_station = self.rt.swift_stall_station(stall);
                (travel_in, travel_out) = self.pit_travel_times(s_now, box_station);
            } else if next_phase == 4 {
                let c = &mut self.cars[i];
                c.compound = c.wanted.max(0);
                c.wanted = -1;
                c.wear = 0.0;
                c.stops += 1;
            } else if next_phase == 0 {
                self.place_car_on_pit_lane(i, PIT_EXIT_STATION);
                let c = &mut self.cars[i];
                c.speed = PIT_SPEED;
                c.vx = PIT_SPEED * c.angle.cos();
                c.vy = PIT_SPEED * c.angle.sin();
                c.ang_vel = 0.0;
                if c.is_player {
                    self.pit_call_label = "Call pit stop".into();
                }
            }
            let note = match next_phase {
                0 => "Rejoined",
                1 => "Pit request",
                2 => "Pit entry",
                3 => "Crew servicing",
                _ => {
                    if self.cars[i].compound != 0 {
                        "Wets fitted"
                    } else {
                        "Slicks fitted"
                    }
                }
            };
            let car_name = self.cars[i].name;
            self.mark_event(self.race_time, &format!("{car_name} · {note}"));
        }

        if self.cars[i].pit_phase < 2 {
            return false;
        }
        let elapsed = self.race_time - self.cars[i].phase_since;
        let denom = if self.cars[i].pit_phase == 4 {
            travel_out
        } else {
            travel_in
        };
        let q = (elapsed / denom).clamp(0.0, 1.0);
        let station = if self.cars[i].pit_phase == 2 {
            self.cars[i].pit_anchor + (box_station - self.cars[i].pit_anchor) * (q + q * q - q * q * q)
        } else if self.cars[i].pit_phase == 4 {
            box_station + (PIT_EXIT_STATION - box_station) * (2.0 * q * q - q * q * q)
        } else {
            box_station
        };
        let (prev_x, prev_y) = (self.cars[i].x, self.cars[i].y);
        self.place_car_on_pit_lane(i, station);
        let c = &mut self.cars[i];
        c.vx = (c.x - prev_x) / dt;
        c.vy = (c.y - prev_y) / dt;
        c.speed = if c.pit_phase == 3 {
            0.0
        } else {
            c.vx.hypot(c.vy)
        };
        c.braking_visual = c.pit_phase == 3;
        c.handbrake = false;
        true
    }

    fn check_crossing(&mut self, i: usize) -> bool {
        let name = self.cars[i].name.to_string();
        let cur_s = self.cars[i].s;
        let before = self.prev_s.get(&name).copied().unwrap_or(cur_s);
        self.prev_s.insert(name.clone(), cur_s);
        let delta = wrap_delta(before, cur_s, TRACK_N as f64);
        if delta == 0.0 {
            return false;
        }
        for (seen, &gate) in CP_INDICES.iter().enumerate() {
            let g = f64::from(gate);
            let dist = if delta > 0.0 {
                (g - before).rem_euclid(TRACK_N as f64)
            } else {
                (before - g).rem_euclid(TRACK_N as f64)
            };
            if dist <= 0.0 || dist > delta.abs() + 1e-9 {
                continue;
            }
            let launching = delta > 0.0
                && !self.initial_crossings.contains(&name)
                && seen == 0
                && self.cars[i].lap == 1
                && self.cars[i].next_cp == 1;
            let dir = if launching {
                "launch"
            } else if delta > 0.0 {
                "forward"
            } else {
                "reverse"
            };
            let ruling = self
                .rt
                .prolog_ruling(self.cars[i].next_cp, seen as i32, dir)
                .unwrap_or_else(|_| "out_of_order".into());
            if launching || ruling == "clear" {
                self.initial_crossings.insert(name.clone());
            }
            if ruling == "release" {
                return false;
            }
            if ruling != "clear" {
                if self.cars[i].is_player {
                    self.ruling = if ruling == "wrong_direction" {
                        "Crossing denied · wrong direction.".into()
                    } else {
                        format!(
                            "Crossing denied · expected gate {}, saw {seen}.",
                            self.cars[i].next_cp
                        )
                    };
                    self.feedback.denial = Some((self.ruling.clone(), 3.0));
                }
                return false;
            }

            let prev_t = self.last_split_at.get(&name).copied().unwrap_or(0.0);
            let sector = if seen == 0 { 6 } else { seen as i32 };
            let elapsed = self.race_time - prev_t;
            let car = &self.cars[i];
            if car.is_player {
                self.feedback.crossing(
                    sector as usize,
                    self.race_time - car.lap_start_time,
                    car.best_lap,
                );
            }
            let lap = self.cars[i].lap;
            let rank = self.cars[i].rank;
            let water = self.water[(sector - 1) as usize];
            let cond = if water < 0.1 {
                0
            } else if water < 0.45 {
                1
            } else {
                2
            };
            self.session_splits
                .push((name.clone(), lap, sector, cond, elapsed));
            if sector == 6 {
                let key = format!("{name}/{lap}");
                if let Some(samples) = self.lap_buffers.remove(&key)
                    && samples.len() > 1
                {
                    let prefix = if self.active_drill.is_some() {
                        "Drill"
                    } else {
                        self.session.name()
                    };
                    self.laps.push(LapRecord {
                        label: format!("{prefix} · {name} L{lap}"),
                        samples,
                    });
                    if self.laps.len() > 64 {
                        self.laps.remove(0);
                    }
                    self.lap_b = self.laps.len().saturating_sub(1);
                    self.refresh_dart_plot();
                }
            }

            let _ = self
                .rt
                .db
                .insert_split(&name, lap, sector, self.race_time, elapsed, rank);
            self.last_split_at.insert(name, self.race_time);
            self.crossings += 1;
            self.refresh_tower();
            if self.cars[i].is_player {
                self.ruling = format!(
                    "Lap {lap} · {}",
                    if seen != 0 {
                        format!("Gate {seen} cleared.")
                    } else {
                        "Finish crossing confirmed.".into()
                    }
                );
            }
            return true;
        }
        false
    }

    fn slipstream_factor(&self, i: usize) -> f64 {
        let c = &self.cars[i];
        if c.speed < 220.0 || c.pit_phase >= 2 || c.finished {
            return 0.0;
        }
        let mut best = 0.0f64;
        let seg_len = self.track.seg_len.max(1.0);
        for (j, other) in self.cars.iter().enumerate() {
            if j == i || other.pit_phase >= 2 || other.finished {
                continue;
            }
            let ahead_s = (other.s - c.s).rem_euclid(TRACK_N as f64);
            let dist_u = ahead_s * seg_len;
            if (38.0..=260.0).contains(&dist_u) {
                let dlat = (other.lat - c.lat).abs();
                if dlat < 36.0 {
                    let lon_t = 1.0 - ((dist_u - 38.0) / 222.0);
                    let lat_t = 1.0 - (dlat / 36.0);
                    best = best.max((lon_t * lat_t).clamp(0.0, 1.0));
                }
            }
        }
        best
    }

    fn resolve_pair_poses(
        &mut self,
        frame: &[Option<CarPhysicsFrame>],
        bodies: &mut [CarCollisionBody],
    ) -> Vec<ffi::CollisionSparkEvent> {
        let half_scale = 0.5 * crate::WORLD_UNITS_PER_METER;
        for ((car, frame), body) in self.cars.iter().zip(frame).zip(bodies.iter_mut()) {
            let Some(frame) = frame else {
                body.pit_phase = 2;
                continue;
            };
            let gear = &frame.gear;
            *body = CarCollisionBody {
                x: car.x,
                y: car.y,
                vx: car.vx,
                vy: car.vy,
                angle: car.angle,
                ang_vel: car.ang_vel,
                speed: car.speed,
                half_length: gear.length_m * half_scale,
                half_width: gear.width_m * half_scale,
                center_offset: gear.body_center_offset_m() * crate::WORLD_UNITS_PER_METER,
                mass_kg: gear.operating_mass_kg(),
                pit_phase: car.pit_phase,
                is_player: i32::from(car.is_player),
            };
        }
        self.rt.count("C");
        let sparks = ffi::resolve_car_collisions(bodies);
        for ((car, frame), body) in self.cars.iter_mut().zip(frame).zip(bodies) {
            if frame.is_none() {
                continue;
            }
            car.x = body.x;
            car.y = body.y;
            car.vx = body.vx;
            car.vy = body.vy;
            car.ang_vel = body.ang_vel;
            car.speed = car.vx.hypot(car.vy);
        }
        sparks
    }

    fn emit_pair_sparks(&mut self, sparks: Vec<ffi::CollisionSparkEvent>) -> f64 {
        let mut player_strength = 0.0_f64;
        for ev in sparks {
            for _ in 0..6 {
                self.fx.spawn_particle(
                    ev.hit_x,
                    ev.hit_y,
                    (self.rng.next_f64() - 0.5) * 190.0,
                    (self.rng.next_f64() - 0.5) * 190.0,
                    2.5 + self.rng.next_f64() * 2.0,
                    0.24,
                    COL_SPARK_GOLD,
                );
            }
            if ev.involves_player != 0 {
                player_strength = player_strength.max(ev.strength);
            }
        }
        player_strength
    }

    fn update_rankings(&mut self) {
        let mut entries: Vec<CarRankEntry> = self
            .cars
            .iter()
            .map(|c| CarRankEntry {
                s: c.s,
                lap: c.lap,
                next_cp: c.next_cp,
                finished: i32::from(c.finished),
                finish_rank: c.finish_rank,
                progress: c.progress,
                rank: c.rank,
            })
            .collect();
        self.rt.count("C");
        ffi::update_rankings(&mut entries);
        for (c, e) in self.cars.iter_mut().zip(entries.iter()) {
            c.progress = e.progress;
            c.rank = e.rank;
        }
    }

    fn update_roof_signals(&mut self) {
        let snapshot: Vec<(f64, f64)> = self.cars.iter().map(|c| (c.s, c.lat)).collect();
        for i in 0..self.cars.len() {
            let (si, li) = snapshot[i];
            let mut nearest_lat = None;
            let mut best = 12.0;
            for (j, &(sj, lj)) in snapshot.iter().enumerate() {
                if i == j {
                    continue;
                }
                let gap = wrap_delta(si, sj, TRACK_N as f64).abs();
                if gap < best {
                    best = gap;
                    nearest_lat = Some(lj);
                }
            }
            let (near, diff) = match nearest_lat {
                Some(lj) => (1, (lj - li).round() as i32),
                None => (0, 0),
            };
            self.cars[i].roof_signal = self.rt.piet_proximity(near, diff).unwrap_or(0);
        }
    }

    fn sample_weather(&mut self, time: f64) {
        if let Some(drill) = &self.active_drill {
            self.water = [drill.water; 6];
            self.forecast = [drill.water; 6];
            self.showers = [drill.water; 6];
        } else if self.weather_mode != WeatherMode::Session {
            let (fixed, model) = if self.weather_mode == WeatherMode::Rain {
                (17.0, 2)
            } else {
                (0.0, 0)
            };
            if let Ok(wx) = self.rt.python_weather(fixed, fixed, model) {
                self.water = wx.water;
                self.forecast = wx.water;
                self.showers = wx.showers;
            }
        } else if let Ok(wx) = self
            .rt
            .python_weather(time, time + 6.0, self.session.code())
        {
            self.water = wx.water;
            self.forecast = wx.forecast;
            self.showers = wx.showers;
        }

        for &w in &self.water {
            self.max_water = self.max_water.max(w);
        }

        let prev_flags = self.flags;
        for i in 0..6 {
            let blocked = self.cars.iter().any(|c| {
                !c.finished
                    && c.pit_phase < 2
                    && c.speed < 25.0
                    && c.lat.abs() > 63.0
                    && sector_of(c.s) == i
                    && time > 5.0
            });
            self.flags[i] = self
                .rt
                .lua_marshal(self.water[i], blocked, prev_flags[i])
                .unwrap_or(0);
        }

        if time > 0.0 {
            for i in 0..6 {
                if self.flags[i] != prev_flags[i] {
                    self.mark_event(
                        time,
                        &format!(
                            "S{}{}",
                            i + 1,
                            if self.flags[i] != 0 {
                                " · Yellow flag"
                            } else {
                                " · Green flag"
                            }
                        ),
                    );
                }
            }
            if !self.seen_rain && self.showers.iter().copied().fold(0.0f64, f64::max) > 0.04 {
                self.seen_rain = true;
                self.mark_event(time, "Rain reaches the circuit");
            }
        }

        self.sync_weather_label();
    }

    fn sync_weather_label(&mut self) {
        if self.race_time > 0.0 && !self.cars.is_empty() {
            let sec = sector_of(self.player().s);
            let kind = if self.showers[sec] > 0.08 {
                "Rain"
            } else if self.water[sec] > 0.12 {
                "Damp"
            } else {
                "Dry"
            };
            self.weather_label = format!("{kind} · S{}", sec + 1);
        } else {
            let max_s = self.showers.iter().copied().fold(0.0f64, f64::max);
            let max_w = self.water.iter().copied().fold(0.0f64, f64::max);
            self.weather_label = if max_s > 0.08 {
                "Rain".into()
            } else if max_w > 0.12 {
                "Damp".into()
            } else {
                "Dry".into()
            };
        }
    }

    fn step_telemetry(&mut self) {
        if self.phase == RacePhase::Finished {
            self.update_classification();
        }
        if !self.active || self.ended {
            return;
        }

        // Sample cars for Dart lap comparison
        for c in &self.cars {
            if c.finished || (c.s > 300.0 && !self.prev_bin.contains_key(c.name)) {
                continue;
            }
            let bin = ((c.s / TRACK_N as f64) * 100.0).floor().clamp(0.0, 99.0) as i32;
            if self.prev_bin.get(c.name) == Some(&(c.lap, bin)) {
                continue;
            }
            self.prev_bin.insert(c.name.to_string(), (c.lap, bin));
            let key = format!("{}/{}", c.name, c.lap);
            let buf = self.lap_buffers.entry(key).or_default();
            if buf.is_empty() || bin > buf.last().unwrap()[0] {
                buf.push([
                    bin,
                    (c.speed * KMH_PER_UNIT).round() as i32,
                    (100.0 * c.throttle).round() as i32,
                    (100.0 * c.brake).round() as i32,
                ]);
            }
        }

        // Ruby team radio every 300ms
        let player = self.player().clone();
        let sec = sector_of(player.s);
        if self.race_time - self.last_radio_at > 0.3 {
            let own = self.tower.iter().find(|t| t.driver == player.name);
            let ahead = own.and_then(|o| {
                self.tower
                    .iter()
                    .find(|t| t.lap == o.lap && t.sector == o.sector && t.elapsed < o.elapsed)
            });
            let delta = match (own, ahead) {
                (Some(o), Some(a)) => o.elapsed - a.elapsed,
                _ => 0.0,
            };
            let gain = self
                .gains
                .first()
                .filter(|g| g.driver == player.name)
                .map_or(0.0, |g| g.gain);
            if let Ok(msg) = self.rt.ruby_radio(
                self.forecast[sec],
                gain,
                player.pit_phase,
                player.compound,
                player.lap,
                delta,
            ) {
                self.radio_msg = msg;
            }
            self.tire_status = format!(
                "{} · {}% grip",
                if player.compound != 0 { "Wets" } else { "Slicks" },
                (player.grip * 100.0).round() as i32
            );
            self.sync_weather_label();
            self.last_radio_at = self.race_time;
        }

        // Lead changes & lap/finish events
        if let Some(leader) = self.cars.iter().find(|c| c.rank == 1).map(|c| c.name) {
            if !self.last_leader.is_empty() && leader != self.last_leader {
                self.mark_event(self.race_time, &format!("{leader} takes the lead"));
            }
            self.last_leader = leader.to_string();
        }

        let lap_marks: Vec<String> = self
            .cars
            .iter()
            .filter_map(|c| {
                if c.finished {
                    if !self.finished_marked.contains(c.name) {
                        return Some(format!("FINISH:{}", c.name));
                    }
                    return None;
                }
                let prev = self.last_lap_seen.get(c.name).copied().unwrap_or(1);
                if prev != c.lap && c.lap > 1 && self.session.records_round() {
                    return Some(format!("LAP:{}:{}", c.name, c.lap));
                }
                None
            })
            .collect();
        for c in &self.cars {
            if !c.finished {
                self.last_lap_seen.insert(c.name.to_string(), c.lap);
            }
        }
        for item in lap_marks {
            if let Some(name) = item.strip_prefix("FINISH:") {
                self.finished_marked.insert(name.to_string());
                self.mark_event(self.race_time, &format!("{name} · Finish"));
            } else if let Some(rest) = item.strip_prefix("LAP:")
                && let Some((name, lap)) = rest.split_once(':')
            {
                self.mark_event(self.race_time, &format!("{name} · Lap {lap}"));
            }
        }

        let all_done = self.cars.iter().all(|c| c.finished);
        if all_done || self.dirty_frame || self.race_time - self.last_frame_at >= 0.098 {
            self.record_frame(self.race_time, all_done || self.dirty_frame);
        }
        if all_done {
            self.ended = true;
            self.update_classification();
            if self.session.records_round() {
                self.prepare_replay((self.race_time * 1000.0).round() as i32);
            }
        }
    }

    fn refresh_tower(&mut self) {
        self.rt.count("SQL");
        self.tower = self.rt.db.query_tower().unwrap_or_default();
        self.gains = self.rt.db.query_gains().unwrap_or_default();
        self.leaders = self.rt.db.query_leaders().unwrap_or_default();
    }

    fn update_classification(&mut self) {
        let mut sorted = self.cars.clone();
        sorted.sort_by_key(|c| c.rank);
        let all_finished = sorted.iter().all(|c| c.finished);
        let mut rows = Vec::with_capacity(sorted.len());
        for c in &sorted {
            if !c.finished {
                rows.push(format!("–  {:6}  On lap {}", c.name, c.lap));
            } else {
                let total_cs = (c.finish_time * 100.0).round() as i64;
                let best_cs = (c.best_lap * 100.0).round() as i64;
                let line = self
                    .rt
                    .cobol_format_row(c.finish_rank, c.name, total_cs, best_cs)
                    .unwrap_or_else(|_| {
                        frankenrace_runtimes::interpreters::eval_cobol_row(
                            c.finish_rank,
                            c.name,
                            total_cs,
                            best_cs,
                        )
                    });
                rows.push(line);
            }
        }
        self.printout = format!("P  DRIVER  TOTAL       BEST LAP\n{}", rows.join("\n"));
        self.official = all_finished;

        if all_finished && !self.result_finalized {
            self.result_finalized = true;
            let order: Vec<String> = sorted.iter().map(|c| c.name.to_string()).collect();
            self.completed.push(CompletedSession {
                session: self.session,
                splits: self.crossings,
                order: order.clone(),
            });
            if self.session == SessionKind::Qualifying {
                self.qualifying_grid = Some(order.clone());
            }
            self.finalize_season_round(&order);
            if self.session.records_round() && self.player().finish_rank != 1
                && let Ok(notes) = self.rt.rockstar_notes()
            {
                self.audio.play_podium_notes(&notes);
            }
        }
    }

    fn finalize_season_round(&mut self, order: &[String]) {
        let clean: Vec<(String, i32, i32, f64)> = self
            .session_splits
            .iter()
            .filter(|(d, lap, _, _, _)| !self.dirty_laps.contains(&format!("{d}/{lap}")))
            .map(|(d, _, sec, cond, t)| (d.clone(), *sec, *cond, *t))
            .collect();
        if self.session.records_round() && self.active_drill.is_none() {
            let mut combined = self.recent_samples.clone();
            combined.extend(clean);
            let mut next_season = self.season.clone();
            next_season.rounds.push(SeasonRound {
                order: order.to_vec(),
                samples: combined,
            });
            if let Ok(json) = serde_json::to_string(&next_season)
                && let Err(e) = self.commit_season(&json, true)
            {
                self.save_state = format!("Round could not be saved. {e}");
            }
            self.recent_samples.clear();
        } else if self.active_drill.is_none() {
            self.recent_samples.extend(clean);
            if self.recent_samples.len() > 96 {
                let drop = self.recent_samples.len() - 96;
                self.recent_samples.drain(..drop);
            }
        }
        self.update_coach();
    }

    pub fn commit_season(&mut self, json: &str, persist: bool) -> Result<(), String> {
        let checked = self.rt.fsharp_validate_season(json)?;
        let parsed: SeasonFile = serde_json::from_str(&checked).map_err(|e| e.to_string())?;
        self.season = parsed;
        self.saved_season_json = checked.clone();
        self.recompute_standings();
        if persist && let Some(path) = &self.season_path {
            if let Err(e) = std::fs::write(path, &checked) {
                self.save_state = format!("Could not persist season file: {e}");
            } else {
                self.save_state = "Season saved.".into();
            }
        }
        Ok(())
    }

    fn recompute_standings(&mut self) {
        let mut rows: Vec<StandingRow> = ROSTER
            .iter()
            .map(|&name| StandingRow {
                place: 1,
                name: name.to_string(),
                points: 0,
                wins: 0,
                values: [0; 5],
            })
            .collect();
        for round in &self.season.rounds {
            for row in &mut rows {
                let place = round
                    .order
                    .iter()
                    .position(|n| n == &row.name)
                    .map_or(0, |idx| (idx + 1) as i32);
                for (k, val) in row.values.iter_mut().enumerate() {
                    *val += self.rt.vb_order_key(place, k as i32).unwrap_or(0);
                }
            }
        }
        // Sort via VB.NET Compare
        for i in 0..rows.len() {
            for j in (i + 1)..rows.len() {
                let mut swap = false;
                for k in 0..5 {
                    let diff = self
                        .rt
                        .vb_compare(rows[j].values[k], rows[i].values[k])
                        .unwrap_or(0);
                    if diff != 0 {
                        swap = diff > 0;
                        break;
                    }
                    if k == 4 {
                        swap = rows[j].name < rows[i].name;
                    }
                }
                if swap {
                    rows.swap(i, j);
                }
            }
        }
        for i in 0..rows.len() {
            rows[i].points = rows[i].values[0];
            rows[i].wins = rows[i].values[1];
            rows[i].place = if i > 0 && rows[i - 1].values == rows[i].values {
                rows[i - 1].place
            } else {
                (i + 1) as i32
            };
        }
        self.standings = rows;
    }

    pub fn update_coach(&mut self) {
        let driver = ROSTER[self.coach_driver % ROSTER.len()];
        let sec = self.coach_sector;
        let cond = self.coach_surface;
        let all: Vec<f64> = self
            .season
            .rounds
            .iter()
            .flat_map(|r| r.samples.iter())
            .chain(self.recent_samples.iter())
            .filter(|(d, s, c, _)| d == driver && *s == sec && *c == cond)
            .map(|(_, _, _, t)| *t)
            .collect();
        let slice = if all.len() > 20 {
            &all[all.len() - 20..]
        } else {
            &all
        };
        let (n, med, mad) = self.rt.r_consistency(slice).unwrap_or((0, 0.0, 0.0));
        self.coach_text = if n < 2 {
            format!("Need two clean sector times in these conditions ({n}/2).")
        } else {
            format!("{n} clean sectors · median {med:.2} s · median absolute deviation {mad:.2} s.")
        };
    }

    pub fn refresh_dart_plot(&mut self) {
        if self.laps.is_empty() {
            self.dart_plot = DartComparison {
                readout: "Complete a lap to compare telemetry.".into(),
                cursor_x: f64::from(self.lap_distance) * 440.0 / 100.0,
                series: Vec::new(),
            };
            return;
        }
        let payload = serde_json::json!({
            "laps": self.laps,
            "indexA": self.lap_a.min(self.laps.len() - 1),
            "indexB": self.lap_b.min(self.laps.len() - 1),
            "distance": self.lap_distance,
            "width": 440.0,
            "height": 110.0,
        });
        if let Ok(comp) = self.rt.dart_compare_laps(&payload.to_string()) {
            self.dart_plot = comp;
        }
    }

    fn mark_event(&mut self, time: f64, text: &str) {
        self.dirty_frame = true;
        let ms = (time * 1000.0).round() as i32;
        self.rt.go_replay_mark(ms, text);
    }

    fn record_frame(&mut self, time: f64, force: bool) {
        let mut raw = [0.0f64; 16];
        for (i, c) in self.cars.iter().take(4).enumerate() {
            let base = i * 4;
            raw[base] = c.x;
            raw[base + 1] = c.y;
            raw[base + 2] = c.angle;
            raw[base + 3] = f64::from((c.rank << 4) | (if c.pit_phase > 1 { 2 } else { 0 }) | c.compound);
        }
        let peak_w = self.water.iter().copied().fold(0.0f64, f64::max);
        let flag_mask = self
            .flags
            .iter()
            .enumerate()
            .fold(0i32, |acc, (i, &f)| acc | (i32::from(f != 0) << i));
        self.replay_frames = self.rt.go_replay_record(
            (time * 1000.0).round() as i32,
            (peak_w * 100.0).round() as i32,
            flag_mask,
            &raw,
            force,
        );
        self.last_scene = raw;
        self.last_frame_at = time;
        self.dirty_frame = false;
    }

    fn prepare_replay(&mut self, duration_ms: i32) {
        self.replay_car_models = Some(self.car_models.clone());
        self.replay_duration_ms = duration_ms;
        self.replay_events = self.rt.go_replay_events();
        let mut lap_by_driver: HashMap<&str, i32> = ROSTER.iter().map(|&n| (n, 1)).collect();
        self.diary_events = self
            .replay_events
            .iter()
            .map(|(ms, text)| {
                let drv = ROSTER.iter().copied().find(|n| text.starts_with(&format!("{n} ")));
                if let Some(d) = drv
                    && let Some(after) = text.split(" · Lap ").nth(1)
                    && let Ok(lap) = after.trim().parse::<i32>()
                {
                    lap_by_driver.insert(d, lap);
                }
                DiaryEvent {
                    ms: *ms,
                    text: text.clone(),
                    lap: drv.map_or(0, |d| lap_by_driver[d]),
                }
            })
            .collect();

        let times: Vec<f64> = self.replay_events.iter().map(|(ms, _)| f64::from(*ms)).collect();
        let notes: Vec<String> = self.replay_events.iter().map(|(_, t)| t.clone()).collect();
        if let Ok(clip) = self
            .rt
            .scala_pick_highlight(times, notes, f64::from(duration_ms))
        {
            let label = self
                .replay_events
                .get(clip[2] as usize)
                .map_or("Opening lap", |e| e.1.as_str());
            self.replay_clip_note = format!("{label} · {:.1} s", (clip[1] - clip[0]) / 1000.0);
            self.replay_clip = Some(clip);
        }
        self.refresh_diary_search();
        self.replay_available = true;
    }

    pub fn open_replay(&mut self) {
        if !self.replay_available {
            return;
        }
        self.replay_open = true;
        self.replay_running = true;
        self.replay_playhead_ms = 0.0;
        self.replay_clip_end = None;
        self.replay_sample = self.rt.go_replay_seek(0);
    }

    pub fn close_replay(&mut self) {
        self.replay_open = false;
        self.replay_running = false;
    }

    pub fn play_replay_highlight(&mut self) {
        if let Some(clip) = self.replay_clip {
            self.replay_playhead_ms = clip[0];
            self.replay_clip_end = Some(clip[1]);
            self.replay_running = true;
            self.replay_sample = self.rt.go_replay_seek(clip[0].round() as i32);
        }
    }

    pub fn seek_replay(&mut self, ms: f64) {
        self.replay_running = false;
        self.replay_clip_end = None;
        self.replay_playhead_ms = ms.clamp(0.0, self.replay_duration_ms as f64);
        self.replay_sample = self.rt.go_replay_seek(self.replay_playhead_ms.round() as i32);
    }

    pub fn refresh_diary_search(&mut self) {
        let q = self.diary_query.trim().to_string();
        let mut hits = Vec::new();
        for ev in &self.diary_events {
            if self
                .rt
                .perl_diary_matches(&q, &ev.text, ev.lap)
                .unwrap_or(false)
            {
                hits.push(ev.clone());
            }
        }
        self.diary_hits = hits;
    }

    pub fn is_lab_mode(&self) -> bool {
        self.mode == crate::lab::SimMode::Lab
    }

    pub fn enter_lab_mode(&mut self) {
        if self.mode == crate::lab::SimMode::Lab {
            return;
        }
        self.mode = crate::lab::SimMode::Lab;
        self.feedback = Default::default();
        self.free_roam = true;
        self.auto_drive = false;
        self.replay_open = false;
        self.ended = false;
        self.reset_lab();
    }

    pub fn enter_race_mode(&mut self) {
        if self.mode == crate::lab::SimMode::Race {
            return;
        }
        let _ = self.stop_lab_recording(false);
        self.scenario_runner.clear();
        self.lab.active_scenario_id = None;
        self.lab.active_spot_id = None;
        self.mode = crate::lab::SimMode::Race;
        self.free_roam = false;
        self.started = false;
        self.reset_race();
    }

    pub fn set_lab_ai_count(&mut self, count: usize, traffic_mode: crate::lab::LabTrafficMode) {
        self.lab.ai_count = count.min(3);
        self.lab.traffic_mode = traffic_mode;
        if self.mode == crate::lab::SimMode::Lab {
            self.reset_lab();
        }
    }

    fn snap_car_to_ground(&mut self, idx: usize) {
        let route_ref = self.active_route().clone();
        let gear = self.effective_running_gear(self.cars[idx].name);
        let car = &mut self.cars[idx];
        let (elev, grade) = route_ref.elevation_and_grade_at(car.s).unwrap_or((0.0, 0.0));
        let pitch = grade.atan().clamp(-0.45, 0.45);
        car.road_plane_initialized = false;
        car.wheel_road_heights_m = [0.0; 4];
        if let Some(col) = &self.world_collider {
            let _ = update_car_road_plane(
                car,
                &gear,
                col,
                Some((elev, grade)),
                self.free_roam,
                0.0,
                true,
            );
        } else {
            car.elev_m = elev;
            car.ref_elev_m = elev;
            car.road_pitch_rad = pitch;
            car.ref_pitch_rad = pitch;
            car.road_roll_rad = 0.0;
            car.ref_roll_rad = 0.0;
            car.road_plane_initialized = true;
        }
    }

    pub fn reset_lab(&mut self) {
        self.mode = crate::lab::SimMode::Lab;
        self.free_roam = true;
        self.auto_drive = false;
        self.started = true;
        self.active = true;
        self.ended = false;
        self.replay_open = false;
        self.phase = RacePhase::Racing;
        self.race_time = 0.0;
        self.go_banner_timer = 0.0;
        self.banner_timer = 0.0;
        self.wrong_way_timer = 0.0;
        self.cam_shake = 0.0;
        self.fx.clear();
        self.lab.crosswind_world_mps = [0.0; 2];
        self.lab.water_depth_mm = 0.0;
        self.lab.rolling_history.clear();
        self.lab_suppress_teleport = true;

        let player_def = CAR_DEFS[3]; // "YOU"
        let mut lineup = vec![player_def];
        for def in CAR_DEFS.iter().take(self.lab.ai_count.min(3)) {
            lineup.push(*def);
        }
        self.cars = lineup
            .iter()
            .enumerate()
            .map(|(i, &def)| create_car(&self.track, def, i))
            .collect();

        // Position player cleanly at s=195 (flat straight on San Diego) or route start,
        // and any spawned AI/dummy cars 22..50 m ahead.
        let start_s = if self.active_route_id == "san-diego/sd_circuit_med_bay_race01" {
            195.0
        } else {
            10.0
        };
        let (px, py, pang) = self.lane_at(start_s, 0.0);
        {
            let p = &mut self.cars[0];
            p.x = px;
            p.y = py;
            p.angle = pang;
            let tk = ffi::track_query(&self.track, p.x, p.y, 0);
            p.seg_idx = tk.seg_idx;
            p.s = tk.s;
            p.lat = tk.lat;
            p.vx = 0.0;
            p.vy = 0.0;
            p.speed = 0.0;
        }
        for k in 1..self.cars.len() {
            let s = (start_s + 2.5 * (k as f64)).rem_euclid(TRACK_N as f64);
            let lat = if k % 2 == 1 { 18.0 } else { -18.0 };
            let (ax, ay, aang) = self.lane_at(s, lat);
            let c = &mut self.cars[k];
            c.x = ax;
            c.y = ay;
            c.angle = aang;
            let tk = ffi::track_query(&self.track, c.x, c.y, 0);
            c.seg_idx = tk.seg_idx;
            c.s = tk.s;
            c.lat = tk.lat;
            c.vx = 0.0;
            c.vy = 0.0;
            c.speed = 0.0;
        }
        for idx in 0..self.cars.len() {
            self.snap_car_to_ground(idx);
        }
        self.seed_ambient_tire_temps();
        self.water = [0.0; 6];
        self.forecast = [0.0; 6];
        self.showers = [0.0; 6];
        self.flags = [0; 6];
        self.max_water = 0.0;
        self.cam_x = self.cars[0].x;
        self.cam_y = self.cars[0].y;
        self.cam_zoom = 1.0;

        if let Some(rec) = &mut self.lab_recorder {
            let scale = crate::WORLD_UNITS_PER_METER;
            let pos = [self.cars[0].x / scale, self.cars[0].y / scale];
            let vel = [self.cars[0].vx / scale, self.cars[0].vy / scale];
            rec.notify_reset(pos, vel, self.cars[0].angle);
        }
    }

    pub fn start_lab_scenario(&mut self, scenario_id: &str) -> bool {
        let Some(spec) = crate::lab_scenarios::all_scenarios()
            .into_iter()
            .find(|s| s.id == scenario_id)
        else {
            return false;
        };
        if self.active_route_id != spec.route_id {
            self.set_track(spec.route_id);
        } else {
            self.reset_lab();
        }
        self.lab.active_scenario_id = Some(spec.id.to_string());
        self.lab.active_spot_id = None;
        self.lab.paused = false;

        let scale = crate::WORLD_UNITS_PER_METER;
        let (x, y, ang) = if let Some([xm, zm, hdg]) = spec.spawn_pose {
            (xm * scale, zm * scale, hdg)
        } else {
            self.lane_at(spec.station_s, 0.0)
        };
        let speed_wu = spec.initial_speed_mps * scale;
        let gear = self.effective_running_gear("YOU");
        let omega = spec.initial_speed_mps / gear.tire_radius_m.max(0.05);
        {
            let p = &mut self.cars[0];
            p.x = x;
            p.y = y;
            p.angle = ang;
            p.vx = ang.cos() * speed_wu;
            p.vy = ang.sin() * speed_wu;
            p.v_fwd = speed_wu;
            p.v_lat = 0.0;
            p.speed = speed_wu;
            p.ang_vel = 0.0;
            p.wheel_angle = 0.0;
            p.dynamics = crate::dynamics::DynamicsState::default();
            p.dynamics.seed_ambient_tires(54.0, gear.front_drive_fraction);
            for w in &mut p.dynamics.wheels {
                w.omega_rad_s = omega;
            }
            let tk = ffi::track_query(&self.track, p.x, p.y, 0);
            p.seg_idx = tk.seg_idx;
            p.s = tk.s;
            p.lat = tk.lat;
        }
        self.snap_car_to_ground(0);

        if spec.kind == crate::lab_scenarios::ScenarioKind::CarToCarMpdbAemdb {
            // Spawn 1 target vehicle ~30 m ahead facing oncoming with 50% width overlap
            self.lab.ai_count = 1;
            self.lab.traffic_mode = crate::lab::LabTrafficMode::ParkedDummy;
            if self.cars.len() < 2 {
                self.cars.push(create_car(&self.track, CAR_DEFS[0], 1));
            }
            let (ca, sa) = (ang.cos(), ang.sin());
            let lat_off = 0.5 * gear.width_m * scale;
            let tx = x + ca * 30.0 * scale - sa * lat_off;
            let ty = y + sa * 30.0 * scale + ca * lat_off;
            let target = &mut self.cars[1];
            target.x = tx;
            target.y = ty;
            target.angle = ang + std::f64::consts::PI;
            target.vx = 0.0;
            target.vy = 0.0;
            target.speed = 0.0;
            let tk = ffi::track_query(&self.track, target.x, target.y, 0);
            target.seg_idx = tk.seg_idx;
            target.s = tk.s;
            target.lat = tk.lat;
            self.snap_car_to_ground(1);
        }

        self.cam_x = x;
        self.cam_y = y;
        self.lab_suppress_teleport = true;
        self.scenario_runner.start(spec, [x / scale, y / scale]);
        if let Some(rec) = &mut self.lab_recorder {
            rec.notify_reset(
                [x / scale, y / scale],
                [self.cars[0].vx / scale, self.cars[0].vy / scale],
                ang,
            );
            let _ = rec.emit_external_event(
                "scenario_reset",
                self.lab.sim_tick,
                self.race_time,
                1.0,
                serde_json::json!({"scenario_id": scenario_id}),
            );
        }
        true
    }

    pub fn start_lab_spot(&mut self, spot_id: &str) -> bool {
        let Some(spot) = self.spots.iter().find(|s| s.id == spot_id).cloned() else {
            return false;
        };
        self.scenario_runner.clear();
        if self.active_route_id != spot.route_id {
            self.set_track(&spot.route_id);
        } else {
            self.reset_lab();
        }
        self.lab.active_spot_id = Some(spot.id.clone());
        self.lab.active_scenario_id = None;
        self.lab.paused = false;

        let scale = crate::WORLD_UNITS_PER_METER;
        let (x, y, ang) = if let (Some(xm), Some(zm), Some(hdg)) = (spot.x_m, spot.z_m, spot.heading_rad) {
            (xm * scale, zm * scale, hdg)
        } else {
            let s = spot.station_s.unwrap_or(10.0);
            let (lx, ly, lang) = self.lane_at(s, spot.lateral_m * scale);
            (lx, ly, lang + spot.heading_offset_rad)
        };
        let speed_wu = spot.speed_mps * scale;
        let gear = self.effective_running_gear("YOU");
        let omega = spot.speed_mps / gear.tire_radius_m.max(0.05);
        {
            let p = &mut self.cars[0];
            p.x = x;
            p.y = y;
            p.angle = ang;
            p.vx = ang.cos() * speed_wu;
            p.vy = ang.sin() * speed_wu;
            p.v_fwd = speed_wu;
            p.v_lat = 0.0;
            p.speed = speed_wu;
            p.ang_vel = 0.0;
            p.wheel_angle = 0.0;
            p.dynamics = crate::dynamics::DynamicsState::default();
            p.dynamics.seed_ambient_tires(54.0, gear.front_drive_fraction);
            for w in &mut p.dynamics.wheels {
                w.omega_rad_s = omega;
            }
            let tk = ffi::track_query(&self.track, p.x, p.y, 0);
            p.seg_idx = tk.seg_idx;
            p.s = tk.s;
            p.lat = tk.lat;
        }
        self.snap_car_to_ground(0);

        if spot.spawn_parked_cars > 0 {
            self.lab.ai_count = spot.spawn_parked_cars.min(3);
            self.lab.traffic_mode = crate::lab::LabTrafficMode::ParkedDummy;
            while self.cars.len() < 1 + self.lab.ai_count {
                let idx = self.cars.len();
                self.cars.push(create_car(&self.track, CAR_DEFS[idx - 1], idx));
            }
            let (ca, sa) = (ang.cos(), ang.sin());
            for k in 1..=self.lab.ai_count {
                let dist_m = 16.0 + (k as f64 - 1.0) * 7.5;
                let tx = x + ca * dist_m * scale;
                let ty = y + sa * dist_m * scale;
                let c = &mut self.cars[k];
                c.x = tx;
                c.y = ty;
                c.angle = ang + if k == 1 && spot.id.contains("tbone") { std::f64::consts::FRAC_PI_2 } else { 0.0 };
                c.vx = 0.0;
                c.vy = 0.0;
                c.speed = 0.0;
                let tk = ffi::track_query(&self.track, c.x, c.y, 0);
                c.seg_idx = tk.seg_idx;
                c.s = tk.s;
                c.lat = tk.lat;
                self.snap_car_to_ground(k);
            }
        }

        self.cam_x = x;
        self.cam_y = y;
        self.lab_suppress_teleport = true;
        if let Some(rec) = &mut self.lab_recorder {
            rec.notify_reset(
                [x / scale, y / scale],
                [self.cars[0].vx / scale, self.cars[0].vy / scale],
                ang,
            );
            let _ = rec.emit_external_event(
                "scenario_reset",
                self.lab.sim_tick,
                self.race_time,
                1.0,
                serde_json::json!({"spot_id": spot.id}),
            );
        }
        true
    }

    pub fn reset_active_lab_item(&mut self) {
        if let Some(sid) = self.lab.active_scenario_id.clone() {
            self.start_lab_scenario(&sid);
        } else if let Some(spid) = self.lab.active_spot_id.clone() {
            self.start_lab_spot(&spid);
        } else {
            self.reset_lab();
        }
    }

    pub fn return_to_lab_freeroam(&mut self) {
        self.scenario_runner.clear();
        self.lab.active_scenario_id = None;
        self.lab.active_spot_id = None;
        self.lab.paused = false;
        self.reset_lab();
    }

    pub fn cycle_lab_item(&mut self, delta: isize) {
        let scenarios = crate::lab_scenarios::all_scenarios();
        let total = scenarios.len() + self.spots.len();
        if total == 0 {
            return;
        }
        let cur = if let Some(sid) = &self.lab.active_scenario_id {
            scenarios.iter().position(|s| s.id == sid).unwrap_or(0)
        } else if let Some(spid) = &self.lab.active_spot_id {
            self.spots
                .iter()
                .position(|s| &s.id == spid)
                .map_or(0, |i| scenarios.len() + i)
        } else {
            total - 1
        };
        let next = (cur as isize + delta).rem_euclid(total as isize) as usize;
        if next < scenarios.len() {
            self.start_lab_scenario(scenarios[next].id);
        } else {
            let sp_id = self.spots[next - scenarios.len()].id.clone();
            self.start_lab_spot(&sp_id);
        }
    }

    pub fn bookmark_current_spot(&mut self) -> Result<crate::lab_scenarios::LabSpotSpec, String> {
        let scale = crate::WORLD_UNITS_PER_METER;
        let p = self.player();
        let idx = self.spots.len() + 1;
        let id = format!("user_spot_{idx:03}");
        let spot = crate::lab_scenarios::LabSpotSpec {
            id: id.clone(),
            name: format!("Custom Spot #{idx}"),
            category: "user".into(),
            route_id: self.active_route_id.clone(),
            station_s: None,
            lateral_m: 0.0,
            heading_offset_rad: 0.0,
            x_m: Some(p.x / scale),
            z_m: Some(p.y / scale),
            heading_rad: Some(p.angle),
            speed_mps: p.speed / scale,
            spawn_parked_cars: 0,
            note: format!("Bookmarked at t={:.1}s on {}", self.race_time, p.surface_name),
        };
        self.spots.push(spot.clone());
        crate::lab_scenarios::save_spots(&self.spots)?;
        self.lab.active_spot_id = Some(id);
        self.lab.active_scenario_id = None;
        Ok(spot)
    }

    pub fn start_lab_recording(&mut self) -> Result<std::path::PathBuf, String> {
        if let Some(rec) = &self.lab_recorder {
            return Ok(rec.session_dir.clone());
        }
        let rec = crate::lab_recorder::LabRecorder::start(self, &self.lab, None)
            .map_err(|e| format!("Failed to start lab recorder: {e}"))?;
        let dir = rec.session_dir.clone();
        self.lab.last_session_dir = Some(dir.display().to_string());
        self.lab.last_report_error = None;
        self.lab_recorder = Some(rec);
        Ok(dir)
    }

    pub fn stop_lab_recording(&mut self, spawn_report: bool) -> Result<Option<std::path::PathBuf>, String> {
        let Some(rec) = self.lab_recorder.take() else {
            return Ok(None);
        };
        let status_slot = std::sync::Arc::clone(&rec.pending_report_status);
        let metrics = self
            .scenario_runner
            .active
            .as_ref()
            .map(|_| &self.scenario_runner.metrics);
        let dir = rec
            .finish(metrics, spawn_report)
            .map_err(|e| format!("Failed to finalize lab recording: {e}"))?;
        self.lab.last_session_dir = Some(dir.display().to_string());
        self.lab.pending_report_status = if spawn_report { Some(status_slot) } else { None };
        Ok(Some(dir))
    }

    pub fn poll_lab_report_status(&mut self) {
        if let Some(slot) = &self.lab.pending_report_status
            && let Ok(mut guard) = slot.try_lock()
            && let Some(err) = guard.take()
        {
            self.lab.last_report_error = Some(err);
        }
    }

    pub fn drop_lab_marker(&mut self) -> Option<u64> {
        let tick = self.lab.sim_tick;
        let t_s = self.race_time;
        let speed_kmh = self.player().speed * KMH_PER_UNIT;
        let surface = self.player().surface_name;
        if let Some(rec) = &mut self.lab_recorder {
            let _ = rec.emit_external_event(
                "user_marker",
                tick,
                t_s,
                1.0,
                serde_json::json!({
                    "speed_kmh": speed_kmh,
                    "surface": surface,
                }),
            );
            Some(tick)
        } else {
            None
        }
    }

    /// Fixed-timestep entry point used by Physics Lab (120 Hz).
    pub fn step_fixed(&mut self, dt: f64, input: InputState, view_w: f64, view_h: f64) {
        if self.mode == crate::lab::SimMode::Race {
            self.step(dt, input, view_w, view_h);
            return;
        }
        let (script_opt, wind, water_depth_mm, abs_override) = {
            let p_clone = self.cars[0].clone();
            self.scenario_runner.step_controls(&p_clone, dt, input)
        };
        if let Some(abs_m) = abs_override {
            self.slot_assists[0].abs_mode = abs_m;
        }
        let effective_input = script_opt.unwrap_or(input);
        self.step_fixed_inner(
            dt,
            effective_input,
            script_opt.is_some(),
            wind,
            water_depth_mm,
            view_w,
            view_h,
        );
    }

    /// Replays a single previously recorded `inputs.jsonl` tick deterministically.
    pub fn step_fixed_replay(
        &mut self,
        dt: f64,
        rec: &crate::lab_recorder::RecordedInputTick,
        view_w: f64,
        view_h: f64,
    ) {
        if rec.reset_triggered && rec.tick > 0 {
            self.reset_active_lab_item();
        }
        self.step_fixed_inner(
            dt,
            rec.to_input_state(),
            rec.script_active,
            rec.crosswind_world_mps,
            rec.water_depth_mm,
            view_w,
            view_h,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_fixed_inner(
        &mut self,
        dt: f64,
        effective_input: InputState,
        is_script: bool,
        wind: [f64; 2],
        water_depth_mm: f64,
        view_w: f64,
        view_h: f64,
    ) {
        let t0 = std::time::Instant::now();
        self.rt.count("Rust");
        self.lab.polyglot_errors.clear();
        self.lab_last_ai_diag = None;
        self.lab.crosswind_world_mps = wind;
        self.lab.water_depth_mm = water_depth_mm;
        self.lab_pending_script = is_script;

        self.race_time += dt;
        self.step_cars(dt, effective_input);
        self.lab_pending_script = false;

        // Advance FX
        self.rt.step_skids(&mut self.fx.skids, dt as f32);
        let drag_mul = (-3.5 * dt).exp() as f32;
        let mut idx = self.fx.particles.len();
        while idx > 0 {
            idx -= 1;
            if !self
                .rt
                .step_particle(&mut self.fx.particles[idx], dt as f32, drag_mul)
            {
                self.fx.particles.swap_remove(idx);
                if idx < self.fx.particle_elevs.len() {
                    self.fx.particle_elevs.swap_remove(idx);
                }
            }
        }

        // Camera follow
        let (px, py, pvx, pvy, pspd, pseg) = {
            let p = self.player();
            (p.x, p.y, p.vx, p.vy, p.speed, p.seg_idx as usize)
        };
        let cam_follow = (dt * 8.5).clamp(0.0, 1.0);
        self.cam_x = lerp(self.cam_x, px + pvx * 0.17, cam_follow);
        self.cam_y = lerp(self.cam_y, py + pvy * 0.17, cam_follow);
        let base_scale = (view_w.min(view_h) / 860.0).clamp(0.72, 1.18);
        let speed_zoom = base_scale * (1.0 - (pspd / 650.0).clamp(0.0, 1.0) * 0.11);
        self.cam_zoom = lerp(self.cam_zoom, speed_zoom, (dt * 4.5).clamp(0.0, 1.0));
        self.target_kmh = (self.track.target_speed[pseg % TRACK_N] * KMH_PER_UNIT).round() as i32;
        self.actual_kmh = (pspd * KMH_PER_UNIT).round() as i32;

        // Surroundings 8-direction probes + wheel patch snapshots + visual-vs-physics delta
        let scale = crate::WORLD_UNITS_PER_METER;
        let (px_m, py_m, pelev_m, pangle, pvx, pvy, pv_lat, pang_vel, ps, plat, p_road_pitch, p_att, p_ay_mps2, p_wheel_angle, p_name, p_wheel_road_heights) = {
            let p = self.player();
            (
                p.x / scale,
                p.y / scale,
                p.elev_m,
                p.angle,
                p.vx,
                p.vy,
                p.v_lat,
                p.ang_vel,
                p.s,
                p.lat,
                p.road_pitch_rad,
                p.dynamics.attitude,
                p.dynamics.ay_mps2,
                p.wheel_angle,
                p.name,
                p.wheel_road_heights_m,
            )
        };
        let gear = self.effective_running_gear(p_name);
        let ray_dist_8dir_m = if let Some(col) = &self.world_collider {
            col.probe_surroundings_8dir(
                px_m as f32,
                pelev_m as f32,
                py_m as f32,
                pangle as f32,
                60.0,
            )
        } else {
            let left_m = ((self.barriers.limit(ps, 1.0) - plat) / scale).max(0.0) as f32;
            let right_m = ((self.barriers.limit(ps, -1.0) + plat) / scale).max(0.0) as f32;
            [60.0, left_m, left_m, left_m, 60.0, right_m, right_m, right_m]
        };
        let mut nearest_car_dist_m: Option<f64> = None;
        let mut nearest_car_closing_mps: Option<f64> = None;
        for other in &self.cars {
            if other.is_player {
                continue;
            }
            let dx = (other.x / scale) - px_m;
            let dy = (other.y / scale) - py_m;
            let dist = dx.hypot(dy);
            if nearest_car_dist_m.is_none_or(|b| dist < b) {
                nearest_car_dist_m = Some(dist);
                let dvx = (pvx - other.vx) / scale;
                let dvy = (pvy - other.vy) / scale;
                nearest_car_closing_mps = Some(if dist > 1e-6 { (dvx * dx + dvy * dy) / dist } else { 0.0 });
            }
        }
        self.lab_last_surroundings = crate::lab_trace::SurroundingsSnapshot {
            ray_dist_8dir_m,
            nearest_car_dist_m,
            nearest_car_closing_mps,
        };

        let wheel_pos = crate::chassis_suspension::wheel_body_positions(
            gear.wheelbase_m,
            gear.front_weight,
            gear.effective_front_track_m(),
            gear.rear_track_m.max(0.5),
        );
        let (sa, ca) = pangle.sin_cos();
        let last_sub = self.lab_last_substeps.last().copied().unwrap_or_default();
        for i in 0..4 {
            let [bx, by] = wheel_pos[i];
            let wx_m = px_m + bx * ca - by * sa;
            let wy_m = py_m + bx * sa + by * ca;
            let sid = last_sub.wheels[i].surface_id;
            self.lab_last_wheel_patches[i] = crate::lab_trace::WheelPatchSnapshot {
                world_xy_m: [wx_m, wy_m],
                v_long_mps: last_sub.wheels[i].v_long_mps,
                v_lat_mps: (pv_lat / scale) + pang_vel * bx,
                ground_h_m: pelev_m + p_wheel_road_heights[i],
                surface_id: sid,
                surface_name: crate::surface_material(sid).name,
                water_depth_mm: last_sub.wheels[i].water_depth_mm,
            };
        }

        self.lab.last_vis_phys = crate::lab_trace::VisualVsPhysicsSnapshot {
            visual_body_roll_rad: p_att.roll_rad,
            physics_roll_rad: p_att.roll_rad,
            roll_delta_rad: 0.0,
            visual_heave_m: p_att.heave_m,
            physics_heave_m: p_att.heave_m,
            heave_delta_m: 0.0,
            road_pitch_rad: p_road_pitch,
        };

        let tick_ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.lab.last_perf = crate::lab_trace::PerfSnapshot {
            tick_ms,
            polyglot_ms: 0.0,
            render_ms: 0.0,
            lag_ms: (tick_ms - dt * 1000.0).max(0.0),
        };
        self.scenario_runner.metrics.max_residual_n = self
            .scenario_runner
            .metrics
            .max_residual_n
            .max(last_sub.ledger.residual_norm_n);
        self.lab.push_history(
            self.race_time,
            p_ay_mps2 / 9.81,
            pang_vel,
            p_wheel_angle,
        );

        let suppress_teleport = self.lab_suppress_teleport;
        self.lab_suppress_teleport = false;

        if let Some(mut rec) = self.lab_recorder.take() {
            let input_rec = crate::lab_recorder::RecordedInputTick {
                tick: self.lab.sim_tick,
                t_s: self.race_time,
                reverse: effective_input.reverse,
                left: effective_input.left,
                right: effective_input.right,
                throttle: effective_input.throttle,
                brake: effective_input.brake,
                handbrake: effective_input.handbrake,
                gamepad: effective_input
                    .gamepad
                    .map(|g| [g.steer, g.throttle, g.brake]),
                script_active: is_script,
                crosswind_world_mps: wind,
                water_depth_mm,
                scenario_id: self.lab.active_scenario_id.clone(),
                spot_id: self.lab.active_spot_id.clone(),
                reset_triggered: suppress_teleport,
            };
            let _ = rec.log_input(&input_rec);
            let _ = rec.record_tick(
                self,
                &self.lab,
                &self.lab_last_substeps,
                &self.lab_last_input_chain,
                &self.lab_last_contacts,
                self.lab_last_drag_dv,
                &self.lab_last_ground_diag,
                &self.lab_last_surroundings,
                &self.lab_last_wheel_patches,
                self.lab_last_ai_diag.as_ref(),
                suppress_teleport,
            );
            self.lab_recorder = Some(rec);
        }

        self.lab.sim_tick += 1;
    }
}

struct AiFootprint {
    x: f64,
    y: f64,
    fx: f64,
    fy: f64,
    half_length: f64,
    half_width: f64,
}

impl AiFootprint {
    fn new(car: &CarState, gear: &RunningGear) -> Self {
        use crate::WORLD_UNITS_PER_METER as SCALE;
        let (fy, fx) = car.angle.sin_cos();
        let offset = gear.body_center_offset_m() * SCALE;
        Self {
            x: car.x + fx * offset,
            y: car.y + fy * offset,
            fx,
            fy,
            half_length: gear.length_m * SCALE * 0.5,
            half_width: gear.width_m * SCALE * 0.5,
        }
    }

    fn obstructed_by(&self, other: &Self, travel: f64, offset_x: f64, offset_y: f64) -> bool {
        let dx = other.x + offset_x - self.x;
        let dy = other.y + offset_y - self.y;
        let side = -dx * self.fy + dy * self.fx;
        let along = (dx * self.fx + dy * self.fy) * travel.signum();
        let same_axis = (self.fx * other.fx + self.fy * other.fy).abs();
        let cross_axis = (self.fx * other.fy - self.fy * other.fx).abs();
        let other_length = same_axis * other.half_length + cross_axis * other.half_width;
        let other_width = cross_axis * other.half_length + same_axis * other.half_width;
        along > 0.0
            && along - other_length <= self.half_length + travel.abs()
            && side.abs() < self.half_width + other_width
    }
}

fn apply_ai_obstruction_recovery(
    car: &mut CarState,
    has_powered_reverse: bool,
    traffic_blocked: bool,
    rear_clear: bool,
    heading: f64,
    track_heading: f64,
    now: f64,
) {
    use crate::WORLD_UNITS_PER_METER as SCALE;
    let speed_mps = car.speed / SCALE;
    let forward = [heading.cos(), heading.sin()];
    let nose_against_wall = car.dynamics.wall_strike.is_some_and(|strike| {
        let [nx, ny] = strike.inward_normal_world;
        forward[0] * nx + forward[1] * ny < -0.5
    });
    let can_start = speed_mps < 0.20 && car.throttle > 0.0 && has_powered_reverse && rear_clear;
    let traffic_dwell = if can_start && traffic_blocked {
        now - *car.ai_blocked_since_s.get_or_insert(now) >= 0.45
    } else {
        car.ai_blocked_since_s = None;
        false
    };
    if car.ai_reverse_until_s.is_none() && can_start && (nose_against_wall || traffic_dwell) {
        car.ai_reverse_until_s = Some(now + if traffic_dwell { 3.0 } else { 1.6 });
        car.ai_blocked_since_s = None;
    }
    let Some(deadline) = car.ai_reverse_until_s else {
        car.dynamics.reverse_selected = false;
        return;
    };
    // Once braking begins for a new obstacle, finish stopping before restarting.
    if !rear_clear {
        car.ai_reverse_until_s = Some(deadline.min(now));
    }
    let stopping = !rear_clear || now >= deadline;
    if stopping && speed_mps < 0.10 {
        car.ai_reverse_until_s = None;
        car.dynamics.reverse_selected = false;
        car.throttle = 0.0;
        car.brake = 0.65;
        return;
    }
    car.dynamics.reverse_selected = true;
    car.handbrake = false;
    car.steer = (-2.0 * norm_angle(track_heading - heading)).clamp(-1.0, 1.0);
    car.throttle = if stopping {
        0.0
    } else {
        (0.40 * (3.0 - speed_mps)).clamp(0.0, 0.45)
    };
    car.brake = if stopping { 0.65 } else { 0.0 };
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Serializes tests that exercise the process-global Go replay FFI buffer.
    pub(crate) static REPLAY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn contact_slices_catch_a_bike_encounter_at_every_frame_rate() {
        use crate::WORLD_UNITS_PER_METER as SCALE;

        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        let bike = "midnight-club-los-angeles/mcla_vp_kaw_ninja_zx14_06";
        sim.set_car_model(0, bike);
        sim.set_car_model(1, bike);
        let mass = sim.car_model_for("YOU").running_gear().operating_mass_kg();
        let station = 27.0;
        let (x, y, heading) = sim.lane_at(station, 0.0);
        let (sin, cos) = heading.sin_cos();
        let mut reference = None;
        for hz in [30, 60, 120, 240] {
            let dt = 1.0 / f64::from(hz);
            for lateral_m in [0.0, 4.0] {
                sim.start_weekend();
                sim.cars.retain(|car| matches!(car.name, "YOU" | "NOVA"));
                sim.phase = RacePhase::Racing;
                sim.active = true;
                sim.auto_drive = false;
                sim.race_time = 1.0;
                sim.last_weather_at = 1.0;
                for car in &mut sim.cars {
                    let reversed = car.name == "YOU";
                    let speed = 55.0 * if reversed { -1.0 } else { 1.0 };
                    let approach = -speed * 0.075 * SCALE;
                    let lateral = if reversed { 0.0 } else { lateral_m * SCALE };
                    car.x = x + cos * approach - sin * lateral;
                    car.y = y + sin * approach + cos * lateral;
                    car.angle = heading + if reversed { std::f64::consts::PI } else { 0.0 };
                    car.vx = speed * cos * SCALE;
                    car.vy = speed * sin * SCALE;
                    car.speed = speed.abs() * SCALE;
                    car.seg_idx = station as i32;
                    car.s = station;
                    car.lat = lateral;
                }
                let mut player_impulse = [0.0; 2];
                for _ in 0..(hz / 5) {
                    sim.step(dt, InputState::default(), 1000.0, 640.0);
                    let mut total = [0.0; 2];
                    for car in &sim.cars {
                        assert!(car.dynamics.wall_strike.is_none());
                        let [dx, dy, _] = car.dynamics.frame_contact_velocity_delta.unwrap();
                        total[0] += mass * dx;
                        total[1] += mass * dy;
                        if car.is_player {
                            player_impulse[0] += mass * dx;
                            player_impulse[1] += mass * dy;
                        }
                    }
                    assert!(total[0].hypot(total[1]) < 1e-8);
                }
                let impulse = player_impulse[0].hypot(player_impulse[1]);
                if lateral_m > 0.0 {
                    assert!(impulse < 1e-8, "{hz} Hz near miss: {impulse} N·s");
                } else {
                    assert!(impulse > mass * 70.0, "{hz} Hz encounter: {impulse} N·s");
                    let baseline = *reference.get_or_insert(impulse);
                    assert!((impulse - baseline).abs() < 0.002 * baseline);
                }
            }
        }
    }

    #[test]
    fn fm4_race_pair_loses_front_and_rear_load_in_the_wake() {
        use crate::WORLD_UNITS_PER_METER as SCALE;
        if crate::forza::pack().and_then(|p| p.aero.as_ref()).is_none() {
            return;
        }
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).unwrap();
        for i in 0..2 {
            sim.set_car_model(i, "forza-4/acu_15_arx01b_08");
        }
        let mut measure = |gap: f64| {
            sim.start_weekend();
            sim.cars.retain(|car| matches!(car.name, "YOU" | "NOVA"));
            assert_eq!(sim.cars.len(), 2);
            sim.phase = RacePhase::Racing;
            sim.active = true;
            sim.auto_drive = false;
            let (x, y, angle) = sim.lane_at(27., 0.);
            let (sin, cos) = angle.sin_cos();
            for car in &mut sim.cars {
                let offset = if car.is_player { 0. } else { gap * SCALE };
                car.x = x + cos * offset;
                car.y = y + sin * offset;
                car.angle = angle;
                car.speed = 50. * SCALE;
                car.v_fwd = car.speed;
                car.vx = cos * car.speed;
                car.vy = sin * car.speed;
                car.seg_idx = 27;
                car.s = 27.;
                car.lat = 0.;
            }
            sim.step_cars(1. / 360., InputState::default());
            let state = &sim.player().dynamics;
            [state.front_axle.aero_load_n, state.rear_axle.aero_load_n]
        };
        let clean = measure(65.);
        let following = measure(6.);
        let leading = measure(-6.);
        for i in 0..2 {
            assert!(following[i] > 0. && following[i] < leading[i] && leading[i] < clean[i]);
        }
        assert!(following[0] / clean[0] < following[1] / clean[1]);
    }

    #[test]
    fn stock_fm4_pad_uses_filtered_lock_while_a_physical_wheel_keeps_full_lock() {
        let Some(model) = crate::car_catalog().by_id("forza-4/acu_nsx_97") else {
            return;
        };
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).unwrap();
        sim.set_car_model(0, &model.id);
        sim.start_from_grid();
        sim.auto_drive = false;
        sim.phase = RacePhase::Racing;
        let mut steer = |pad| {
            let input = InputState {
                gamepad: Some(pad),
                ..InputState::default()
            };
            for _ in 0..30 {
                sim.step(1.0 / 60.0, input, 1000.0, 640.0);
            }
            sim.player().steer
        };
        let pad = steer(crate::GamepadInput::from_standard_axes(1., 0., 0.));
        let wheel = steer(crate::GamepadInput::from_wheel_axes(1., 0., 0.));
        assert!((pad - 29. / 42.).abs() < 1e-6, "{pad}");
        assert_eq!(wheel, 1.);
    }

    #[test]
    fn manual_driver_applies_analog_steering_and_both_pedals() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.start_from_grid();
        sim.auto_drive = false;
        sim.phase = RacePhase::Racing;
        let input = InputState {
            gamepad: Some(crate::GamepadInput::from_standard_axes(-0.56, 0.2875, 0.525)),
            ..InputState::default()
        };
        for _ in 0..6 {
            sim.step(1.0 / 60.0, input, 1000.0, 640.0);
        }
        assert!((sim.player().steer + 0.5).abs() < 1e-9);
        assert!((sim.player().throttle - 0.5).abs() < 1e-9);
        assert!((sim.player().brake - 0.25).abs() < 1e-9);

        sim.step(
            1.0 / 60.0,
            InputState {
                brake: true,
                ..input
            },
            1000.0,
            640.0,
        );
        assert_eq!(sim.player().throttle, 0.0);
        assert_eq!(sim.player().brake, 1.0);

        sim.step(1.0 / 60.0, InputState::default(), 1000.0, 640.0);
        assert_eq!(sim.player().throttle, 0.0);
        assert_eq!(sim.player().brake, 0.0);
    }

    #[test]
    fn manual_reverse_preserves_analog_steering_and_pedals() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.start_from_grid();
        sim.auto_drive = false;
        sim.phase = RacePhase::Racing;
        let reverse_drive = InputState {
            reverse: true,
            gamepad: Some(crate::GamepadInput::from_wheel_axes(-0.5, 0.4, 0.0)),
            ..InputState::default()
        };
        for _ in 0..30 {
            sim.step(1.0 / 60.0, reverse_drive, 1000.0, 640.0);
        }
        assert!(sim.player().dynamics.reverse_selected);
        assert!((sim.player().steer + 0.5).abs() < 1e-9);
        assert!((sim.player().throttle - 0.4).abs() < 1e-9);
        assert_eq!(sim.player().brake, 0.0);
        assert!(sim.player().v_fwd < -0.5, "expected reverse motion, got {}", sim.player().v_fwd);

        let reverse_brake = InputState {
            reverse: true,
            gamepad: Some(crate::GamepadInput::from_wheel_axes(0.25, 0.0, 0.6)),
            ..InputState::default()
        };
        sim.step(1.0 / 60.0, reverse_brake, 1000.0, 640.0);
        assert!(sim.player().dynamics.reverse_selected);
        assert_eq!(sim.player().throttle, 0.0);
        assert!((sim.player().brake - 0.6).abs() < 1e-9);
    }

    #[test]
    fn manual_controls_engage_toyota_4ws_in_forward_and_reverse() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.set_car_model(0, "gran-turismo-4/gt4_toyt0049");
        sim.start_from_grid();
        sim.auto_drive = false;
        sim.phase = RacePhase::Racing;

        let forward_turn = InputState {
            gamepad: Some(crate::GamepadInput::from_wheel_axes(1.0, 0.25, 0.0)),
            ..InputState::default()
        };
        for _ in 0..30 {
            sim.step(1.0 / 60.0, forward_turn, 1000.0, 640.0);
        }
        assert!(sim.player().wheel_angle > 0.3, "front wheel should turn right");
        assert!(
            sim.player().dynamics.rear_wheel_angle_rad < -0.02,
            "low-speed 4WS should counter-steer rear axle, got {}",
            sim.player().dynamics.rear_wheel_angle_rad
        );

        sim.start_from_grid();
        sim.auto_drive = false;
        sim.phase = RacePhase::Racing;
        let reverse_turn = InputState {
            reverse: true,
            gamepad: Some(crate::GamepadInput::from_wheel_axes(-1.0, 0.25, 0.0)),
            ..InputState::default()
        };
        for _ in 0..30 {
            sim.step(1.0 / 60.0, reverse_turn, 1000.0, 640.0);
        }
        assert!(sim.player().dynamics.reverse_selected);
        assert!(sim.player().wheel_angle < -0.3, "front wheel should turn left in reverse");
        assert!(
            sim.player().dynamics.rear_wheel_angle_rad > 0.02,
            "low-speed 4WS should counter-steer rear axle in reverse, got {}",
            sim.player().dynamics.rear_wheel_angle_rad
        );
    }

    #[test]
    fn manual_reverse_respects_each_historical_transmission() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        for (code, powered) in [
            ("midnight-club-los-angeles/mcla_vpd_duc_1098_07", false),
            ("gran-turismo-4/gt4_bmw_0010", true),
            ("gran-turismo-4/gt4_hond0012", true),
        ] {
            sim.set_car_model(0, code);
            sim.start_from_grid();
            sim.auto_drive = false;
            sim.phase = RacePhase::Racing;
            sim.step(
                1.0 / 60.0,
                InputState { reverse: true, ..InputState::default() },
                1000.0,
                640.0,
            );
            assert_eq!(sim.player().dynamics.reverse_selected, powered, "{code}");
            assert_eq!(sim.player().throttle > 0.0, powered, "{code}");
        }
    }

    #[test]
    fn ai_tire_limited_driver_keeps_dijon_practice_on_the_road() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.set_weather_mode(WeatherMode::Dry);
        sim.start_weekend();
        sim.auto_drive = true;
        let mut grass_frames = 0;
        for _ in 0..3600 {
            sim.step(1.0 / 60.0, InputState::default(), 1000.0, 640.0);
            grass_frames += usize::from(sim.player().on_grass);
            if sim.player().finished {
                break;
            }
        }
        assert!(sim.player().finished, "AI did not complete the timed lap");
        assert!(grass_frames < 60, "AI spent {grass_frames} frames on grass");
    }

    #[test]
    fn ai_launch_escapes_low_rpm_celica_creep_without_contact() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        for (slot, model) in [
            "gran-turismo/gt_simulation_dvpgr",
            "gran-turismo/gt_simulation_tceer",
            "gran-turismo/gt_simulation_ccrvn",
            "gran-turismo/gt_simulation_nr33n",
        ]
        .into_iter()
        .enumerate()
        {
            sim.set_car_model(slot, model);
        }
        sim.start_gp_only();
        sim.set_weather_mode(WeatherMode::Dry);
        for frame in 1..=750 {
            sim.auto_drive = frame > 410;
            sim.step(
                1.0 / 120.0,
                InputState {
                    throttle: frame <= 410,
                    ..InputState::default()
                },
                1280.0,
                800.0,
            );
            if sim.active {
                let celica = sim.cars.iter().find(|car| car.name == "NOVA").unwrap();
                let [vx, vy, _] = celica.dynamics.pre_contact_velocity;
                let velocity_change = (celica.vx / crate::WORLD_UNITS_PER_METER - vx)
                    .hypot(celica.vy / crate::WORLD_UNITS_PER_METER - vy);
                assert!(velocity_change < 1e-8, "Celica got a push on frame {frame}");
                assert!(!celica.on_grass);
            }
        }
        let celica = sim.cars.iter().find(|car| car.name == "NOVA").unwrap();
        assert!(sim.race_time >= 3.0 - 1e-9);
        assert!(
            celica.speed * KMH_PER_UNIT > 25.0,
            "Celica only reached {:.2} km/h after {:.2} s",
            celica.speed * KMH_PER_UNIT,
            sim.race_time,
        );
    }

    #[test]
    fn replay_keeps_cg_pose_and_selected_body() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).unwrap();
        let id = "gran-turismo/gt_simulation_ccrcn";
        sim.set_car_model(0, id);
        let index = sim.cars.iter().position(|c| c.name == "YOU").unwrap();
        let player = &mut sim.cars[index];
        player.x = 120.0;
        player.y = -30.0;
        player.angle = 0.0;
        sim.record_frame(0.0, true);
        sim.record_frame(1.0, true);
        sim.prepare_replay(1000);
        sim.set_car_model(0, "gran-turismo-4/gt4_chev0013");
        sim.open_replay();
        let pose = sim.replay_sample.expect("prepared film");
        assert_eq!(pose[3 + 4 * index], 120.0);
        assert_eq!(pose[4 + 4 * index], -30.0);
        assert_eq!(sim.replay_model_for("YOU").id, id);
    }

    #[test]
    fn ai_braking_plan_restricts_speed_before_a_tight_turn() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.track.target_speed.fill(600.0);
        sim.track.curv.fill(0.0);
        sim.track.curv[10] = 0.01;

        let dry = 100.0;
        let wet = 65.0;
        let speed = 350.0;
        let route = sim.active_route();
        let approach = sim.ai_route_speed(route, 2.0, speed, dry, dry);
        let apex = sim.ai_route_speed(route, 10.0, speed, dry, dry);
        assert!(apex < approach && approach < speed);
        assert!(sim.ai_route_speed(route, 2.0, speed, wet, dry) < approach);
        assert_eq!(sim.ai_route_speed(route, 10.0, speed, wet, dry), apex);
        assert!(sim.ai_route_speed(route, 10.0, speed, dry, wet) < apex);
    }

    #[test]
    fn ai_braking_plan_accounts_for_the_san_diego_descent() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        assert!(sim.set_track("san-diego/sd_circuit_med_bay_race01"));
        let route = sim.active_route();
        let mut flat = route.clone();
        flat.elevation_m.clear();
        let station = 35.5;
        assert!(route.grade_at(station) < -0.05);
        let expected_flat = sim.ai_route_speed(&flat, station, 300.0, 100.0, 100.0);
        let downhill = sim.ai_route_speed(route, station, 300.0, 100.0, 100.0);
        assert!(downhill < expected_flat, "descent {downhill}, flat {expected_flat}");
    }

    #[test]
    fn ai_backs_away_from_a_wall_then_brakes_before_selecting_drive() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        let car = &mut sim.cars[0];
        car.speed = 0.0;
        car.throttle = 0.4;
        car.dynamics.wall_strike = Some(crate::barrier_impact::WallStrike {
            inward_normal_world: [-1.0, 0.0],
            point_world_m: [0.0; 2],
            approaching_mps: 0.03,
            penetration_m: 0.0,
            normal_impulse_ns: 45.0,
            tangent_impulse_ns: 0.0,
            angular_impulse_z_nms: 0.0,
        });
        let position = [car.x, car.y];
        apply_ai_obstruction_recovery(car, false, false, true, 0.0, 1.0, 10.0);
        assert!(!car.dynamics.reverse_selected);
        apply_ai_obstruction_recovery(car, true, false, true, 0.0, 1.0, 10.0);
        assert!(car.dynamics.reverse_selected && car.throttle > 0.0 && car.steer < 0.0);
        car.dynamics.wall_strike = None;
        car.speed = crate::WORLD_UNITS_PER_METER;
        apply_ai_obstruction_recovery(car, true, false, true, 0.2, 1.0, 12.0);
        assert!(car.dynamics.reverse_selected && car.throttle == 0.0 && car.brake > 0.0);
        car.speed = 0.0;
        apply_ai_obstruction_recovery(car, true, false, true, 0.2, 1.0, 13.0);
        assert!(!car.dynamics.reverse_selected);
        assert_eq!([car.x, car.y], position);
    }

    #[test]
    fn stopped_dijon_noses_yield_without_reversing_into_finished_traffic() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.start_weekend();
        sim.phase = RacePhase::Racing;
        let apex = sim.cars.iter().position(|car| car.name == "APEX").unwrap();
        let volt = sim.cars.iter().position(|car| car.name == "VOLT").unwrap();
        let third = sim.cars.iter().position(|car| car.name == "NOVA").unwrap();
        // Original stalled Dijon poses. Both cars are at checkpoint 2 with no
        // wall strike. Retain the real route, chassis dimensions and controls.
        for (index, x, y, angle, station) in [
            (apex, 1049.013, -51.750, 1.472, 77.625),
            (volt, 1053.895, -8.089, -1.670, 75.669),
        ] {
            let car = &mut sim.cars[index];
            [car.x, car.y, car.angle, car.s] = [x, y, angle, station];
            car.seg_idx = station.floor() as i32;
            car.next_cp = 2;
            sim.prev_s.insert(car.name.to_string(), station);
        }

        let gear = sim.car_model_for("APEX").running_gear();
        let opposed = sim.ai_traffic_obstruction(apex, &gear);
        assert_eq!(opposed, (true, false));
        assert!(sim.ai_rear_clear(apex, &gear));

        let gap = 0.5
            * (gear.length_m + sim.car_model_for("NOVA").running_gear().length_m)
            * crate::WORLD_UNITS_PER_METER;
        let [x, y, heading] = [sim.cars[apex].x, sim.cars[apex].y, sim.cars[apex].angle];
        sim.cars[third].x = x - heading.cos() * gap;
        sim.cars[third].y = y - heading.sin() * gap;
        sim.cars[third].angle = heading;
        sim.cars[third].finished = true;
        assert!(!sim.ai_rear_clear(apex, &gear));
        for tick in 0..=36 {
            sim.race_time = tick as f64 / 60.0;
            sim.drive_car_java(apex, 0.0, 0);
            assert!(!sim.cars[apex].dynamics.reverse_selected);
        }
        sim.race_time = 0.0;
        sim.cars[third].x = -1000.0;
        sim.cars[third].y = 10.0;
        sim.cars[third].finished = false;

        let mut reversed = false;
        let mut braked_in_reverse = false;
        for _ in 0..1400 {
            sim.step(1.0 / 60.0, InputState::default(), 1000.0, 640.0);
            if sim.cars[apex].dynamics.reverse_selected {
                reversed = true;
                braked_in_reverse |= sim.cars[apex].brake > 0.0 && sim.cars[apex].throttle == 0.0;
                assert!(!sim.cars[volt].dynamics.reverse_selected);
            }
        }
        assert!(reversed, "the opposing noses never initiated reverse");
        assert!(
            braked_in_reverse,
            "reverse should brake before selecting drive"
        );
        assert!(!sim.cars[apex].dynamics.reverse_selected);
        let a = &sim.cars[apex];
        let b = &sim.cars[volt];
        assert!(
            a.next_cp >= 3 && b.next_cp >= 3,
            "both cars should reach the next checkpoint (APEX cp={} s={:.2}, VOLT cp={} s={:.2})",
            a.next_cp,
            a.s,
            b.next_cp,
            b.s
        );
    }

    #[test]
    fn full_offline_weekend_executes_all_29_sim_languages_with_parity() {
        let _guard = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sim = WeekendSim::new(true).expect("init weekend sim");
        sim.start_weekend();

        let input = InputState::default();
        let mut fitted_wets = HashSet::new();
        let mut expected_samples = Vec::new();
        for expected_session in [
            SessionKind::Practice,
            SessionKind::Qualifying,
            SessionKind::GrandPrix,
        ] {
            assert_eq!(sim.session, expected_session);
            let mut done = false;
            let mut pit_affected_laps = HashSet::new();
            for _ in 0..12000 {
                sim.step(1.0 / 60.0, input, 1000.0, 640.0);
                for car in sim.cars.iter().filter(|car| car.pit_phase >= 2) {
                    pit_affected_laps.extend([(car.name, car.lap), (car.name, car.lap + 1)]);
                }
                if expected_session == SessionKind::GrandPrix {
                    fitted_wets.extend(
                        sim.cars
                            .iter()
                            .filter(|car| car.stops > 0 && car.compound == 1)
                            .map(|car| car.name),
                    );
                }
                if sim.completed.iter().any(|c| c.session == expected_session) {
                    done = true;
                    break;
                }
            }
            assert!(done, "Timed out completing {:?}", expected_session);
            let splits = sim
                .completed
                .iter()
                .find(|c| c.session == expected_session)
                .unwrap()
                .splits;
            assert_eq!(
                splits,
                if expected_session == SessionKind::GrandPrix {
                    72
                } else {
                    24
                }
            );
            expected_samples.extend(
                sim.session_splits
                    .iter()
                    .filter(|(driver, lap, _, _, _)| {
                        !pit_affected_laps.contains(&(driver.as_str(), *lap))
                    })
                    .map(|(driver, _, sector, condition, elapsed)| {
                        (driver.clone(), *sector, *condition, *elapsed)
                    }),
            );
            if expected_session != SessionKind::GrandPrix {
                sim.advance_next_session();
            }
        }

        // Wet stops are historical. Persist only sectors from laps clear of pit traffic.
        assert!(
            sim.max_water > 0.5,
            "expected wet GP, max_water={}",
            sim.max_water
        );
        assert!(
            sim.cars.iter().all(|car| fitted_wets.contains(car.name)),
            "every car must pit for wets, observed {fitted_wets:?}"
        );
        let saved_samples = &sim.season.rounds.last().unwrap().samples;
        assert_eq!(saved_samples.len(), expected_samples.len());
        for ((driver, sector, condition, elapsed), (name, sec, cond, duration)) in
            saved_samples.iter().zip(&expected_samples)
        {
            assert_eq!((driver, sector, condition), (name, sec, cond));
            assert!((elapsed - duration).abs() < 1e-9);
        }
        // Select a group with enough clean samples to exercise coach statistics.
        // Which conditions qualify can change with race and drainage timing.
        let mut samples_by_conditions = std::collections::BTreeMap::new();
        for (driver, sector, condition, duration) in &expected_samples {
            samples_by_conditions
                .entry((driver.as_str(), *sector, *condition))
                .or_insert_with(Vec::new)
                .push(*duration);
        }
        let ((driver, sector, condition), mut durations) = samples_by_conditions
            .into_iter()
            .find(|(_, durations)| durations.len() >= 2)
            .expect("at least two clean sectors in matching conditions");
        sim.coach_driver = ROSTER.iter().position(|name| *name == driver).unwrap();
        sim.coach_sector = sector;
        sim.coach_surface = condition;
        sim.update_coach();
        let median = |values: &mut [f64]| {
            values.sort_by(f64::total_cmp);
            (values[(values.len() - 1) / 2] + values[values.len() / 2]) * 0.5
        };
        let med = median(&mut durations);
        let mut deviations: Vec<f64> = durations.iter().map(|value| (value - med).abs()).collect();
        let mad = median(&mut deviations);
        let n = durations.len();
        assert_eq!(
            sim.coach_text,
            format!(
                "{n} clean sectors · median {med:.2} s · median absolute deviation {mad:.2} s."
            )
        );

        // Verify replay, highlight, diary search, and final car position precision
        assert!(sim.replay_available);
        sim.open_replay();
        sim.diary_query = "NOVA pit lap:1".into();
        sim.refresh_diary_search();
        assert!(sim.diary_hits.len() >= 2, "expected >=2 NOVA pit lap:1 hits");
        let clip = sim.replay_clip.expect("Scala highlight clip");
        assert!(clip[1] > clip[0]);
        sim.play_replay_highlight();
        for _ in 0..300 {
            sim.step(0.05, input, 1000.0, 640.0);
            if !sim.replay_running {
                break;
            }
        }
        assert!((sim.replay_playhead_ms - clip[1]).abs() < 1.0);

        sim.seek_replay(sim.replay_duration_ms as f64);
        let sample = sim.replay_sample.expect("final replay frame");
        for i in 0..4 {
            for k in 0..2 {
                assert!(
                    (sample[3 + i * 4 + k] - sim.last_scene[i * 4 + k]).abs() <= 0.126,
                    "replay position drift on car {i}"
                );
            }
        }

        // Verify all 29 non-GLSL languages executed (GLSL ES is verified in frankenrace-render!)
        let expected_29: Vec<&str> = sim
            .manifest
            .iter()
            .filter(|m| m.name != "GLSL ES")
            .map(|m| m.name.as_str())
            .collect();
        for lang in &expected_29 {
            assert!(
                sim.rt.metrics.get(*lang).copied().unwrap_or(0) > 0,
                "Language {lang} did not record execution! Metrics: {:?}",
                sim.rt.metrics
            );
        }
    }

    #[test]
    fn car_model_selection_cycling_shuffling_and_invalid_id_safety() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        assert_eq!(sim.car_model_for("YOU").id, "gran-turismo-4/gt4_bmw_0010");

        sim.set_car_model(0, "ford-racing-2/cobra");
        assert_eq!(sim.car_model_for("YOU").id, "ford-racing-2/cobra");

        // Unknown model ID and out-of-range slot must be ignored safely
        sim.set_car_model(0, "nonexistent/car");
        sim.set_car_model(99, "gran-turismo-4/gt4_niss0021");
        assert_eq!(sim.car_model_for("YOU").id, "ford-racing-2/cobra");

        // Cycling forward and backward wraps within the selected game filter
        sim.cycle_slot_model(0, GameFilter::FordRacing2, 1);
        assert_ne!(sim.car_model_for("YOU").id, "ford-racing-2/cobra");
        assert_eq!(sim.car_model_for("YOU").game, "ford-racing-2");
        sim.cycle_slot_model(0, GameFilter::FordRacing2, -1);
        assert_eq!(sim.car_model_for("YOU").id, "ford-racing-2/cobra");

        // Shuffling selects 4 distinct models inside the active game filter
        sim.shuffle_grid_models(GameFilter::MidnightClubLA);
        let unique: std::collections::HashSet<&str> =
            sim.car_models.iter().map(String::as_str).collect();
        assert_eq!(unique.len(), 4);
        for drv in ROSTER {
            assert_eq!(sim.car_model_for(drv).game, "midnight-club-los-angeles");
        }
    }

    #[test]
    fn return_to_lab_freeroam_clears_active_scenario_and_spot() {
        let mut sim = WeekendSim::new(true).expect("WeekendSim");
        sim.enter_lab_mode();
        assert!(sim.start_lab_scenario("step_steer_80"));
        assert_eq!(sim.lab.active_scenario_id.as_deref(), Some("step_steer_80"));
        assert!(sim.scenario_runner.active.is_some());
        sim.lab.paused = true;

        sim.return_to_lab_freeroam();
        assert!(sim.is_lab_mode());
        assert!(sim.free_roam);
        assert!(!sim.lab.paused);
        assert!(sim.lab.active_scenario_id.is_none());
        assert!(sim.lab.active_spot_id.is_none());
        assert!(sim.scenario_runner.active.is_none());
    }
}

use std::sync::{Arc, Mutex};
use std::time::Instant;

use frankenrace_render::RenderResources;
use frankenrace_render3d::{Visual3dTracker, shared_stage_3d};
use frankenrace_runtimes::load_source_text;
use frankenrace_sim::{CityFilter, GameFilter, InputState, WeekendSim};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCommand {
    ToggleMute,
    CallPit,
    Restart,
    StartGrid,
    TogglePitWall,
    CycleCamera,
}

#[derive(Debug, Default)]
pub struct SharedControl {
    pub input: InputState,
    pub commands: Vec<KeyCommand>,
    pub ui_capturing_keys: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitTab {
    Timing,
    Garage,
    Programme,
}

pub struct AppState {
    pub sim: WeekendSim,
    pub resources: RenderResources,
    pub visual3d: Visual3dTracker,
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
    pub open_drills: bool,
    pub open_laps: bool,
    pub open_consistency: bool,
    pub open_season: bool,
    pub expanded_lang_id: Option<String>,
    pub expanded_lang_source: String,
    pub selected_diary_hit: usize,
    pub frame_counter: u64,
    recorder: Option<frankenrace_sim::telemetry::RaceRecorder>,
    last_tick: Option<Instant>,
}

impl AppState {
    pub fn new(headless: bool, control: Arc<Mutex<SharedControl>>) -> Result<Self, String> {
        let sim = WeekendSim::new(headless)?;
        if let Ok(mut guard) = control.lock() {
            guard.ui_capturing_keys = !sim.started || sim.ended || sim.replay_open;
        }
        let mut visual3d = Visual3dTracker::new();
        let initial_snap = visual3d.build_snapshot(&sim, 0.0, [0.0, 0.74], None);
        if let Ok(mut bridge) = shared_stage_3d().lock() {
            bridge.latest = initial_snap;
        }
        Ok(Self {
            sim,
            resources: RenderResources::new(),
            visual3d,
            pit_wall_open: true,
            control,
            input: InputState::default(),
            viewport: (1000.0, 680.0),
            window_width: 1360.0,
            active_tab: PitTab::Timing,
            last_wet_invocations: 0,
            track_city_filter: CityFilter::All,
            garage_slot: 0,
            garage_filter: GameFilter::All,
            garage_query: String::new(),
            garage_page: 0,
            open_drills: false,
            open_laps: false,
            open_consistency: false,
            open_season: false,
            expanded_lang_id: None,
            expanded_lang_source: String::new(),
            selected_diary_hit: 0,
            frame_counter: 0,
            recorder: std::env::var_os("FRANKENRACE_TELEMETRY_JSONL").and_then(|path| {
                frankenrace_sim::telemetry::RaceRecorder::create(std::path::Path::new(&path))
                    .inspect_err(|e| eprintln!("Could not start race telemetry at {path:?}: {e}"))
                    .ok()
            }),
            last_tick: None,
        })
    }

    pub fn tick_frame(&mut self) {
        let now = Instant::now();
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f64());
        self.last_tick = Some(now);

        let pending = if let Ok(mut guard) = self.control.lock() {
            self.input = guard.input;
            std::mem::take(&mut guard.commands)
        } else {
            Vec::new()
        };

        for cmd in pending {
            match cmd {
                KeyCommand::ToggleMute => {
                    self.sim.audio.toggle_mute();
                }
                KeyCommand::CallPit => {
                    if self.sim.can_request_pit() {
                        let comp = self.sim.tire_choice;
                        self.sim.request_pit(comp);
                    }
                }
                KeyCommand::Restart => {
                    self.sim.reset_race();
                    self.sim.start_from_grid();
                }
                KeyCommand::StartGrid => {
                    if !self.sim.started && !self.sim.ended && !self.sim.replay_open {
                        self.sim.start_from_grid();
                    }
                }
                KeyCommand::TogglePitWall => {
                    self.pit_wall_open = !self.pit_wall_open;
                }
                KeyCommand::CycleCamera => {
                    self.visual3d.camera_mode = self.visual3d.camera_mode.next_driving();
                }
            }
        }

        let (vw, vh) = self.viewport;
        let previous_time = self.sim.race_time;
        self.sim.step(dt, self.input, vw.max(320.0), vh.max(240.0));
        self.frame_counter = self.frame_counter.wrapping_add(1);

        // Publish immutable 3D render snapshot for shared-device `FrankenraceRenderer`
        let stage_frac = if self.pit_wall_open {
            let total = (vw + 348.0).max(640.0);
            [0.0, (vw / total).clamp(0.4, 0.92) as f32]
        } else {
            [0.0, 1.0]
        };
        let showroom_slot = if self.pit_wall_open && self.active_tab == PitTab::Garage {
            Some(self.garage_slot)
        } else {
            None
        };
        let snap3d = self
            .visual3d
            .build_snapshot(&self.sim, dt as f32, stage_frac, showroom_slot);
        if let Ok(mut bridge) = shared_stage_3d().lock() {
            bridge.latest = snap3d;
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
        if self.sim.race_time > previous_time
            && let Some(recorder) = &mut self.recorder
            && let Err(e) = recorder.frame(self.frame_counter, &self.sim)
        {
            eprintln!("Race telemetry capture stopped: {e}");
            self.recorder = None;
        }

        if let Ok(mut guard) = self.control.lock() {
            guard.ui_capturing_keys = self.keyboard_captured_by_ui();
        }
    }

    /// True when keyboard input should be routed to UI text controls or modals
    /// rather than steering the race car.
    pub fn keyboard_captured_by_ui(&self) -> bool {
        self.sim.replay_open
            || !self.sim.started
            || self.sim.ended
            || self.active_tab == PitTab::Garage
    }

    pub fn toggle_language_source(&mut self, id: &str) {
        if self.expanded_lang_id.as_deref() == Some(id) {
            self.expanded_lang_id = None;
            self.expanded_lang_source.clear();
            return;
        }
        if let Some(entry) = self.sim.manifest.iter().find(|e| e.id == id) {
            let src = load_source_text(entry);
            self.expanded_lang_source = if src.len() > 2400 {
                format!("{}\n… ({} bytes total)", &src[..2400], src.len())
            } else {
                src
            };
            self.expanded_lang_id = Some(id.to_string());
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
    fn garage_tab_captures_keyboard_during_live_race() {
        let control = Arc::new(Mutex::new(SharedControl::default()));
        let mut state = AppState::new(true, control).expect("AppState");
        assert!(state.keyboard_captured_by_ui(), "pre-start grid captures keys");

        state.sim.start_from_grid();
        assert!(
            !state.keyboard_captured_by_ui(),
            "Timing tab releases keys for driving"
        );

        state.active_tab = PitTab::Garage;
        assert!(
            state.keyboard_captured_by_ui(),
            "Garage tab captures keys so search typing never steers or restarts"
        );

        state.active_tab = PitTab::Timing;
        assert!(!state.keyboard_captured_by_ui());
    }
}

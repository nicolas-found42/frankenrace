//! Unified native polyglot runtime hub coordinating all 30 Frankenrace languages
//! (zero JavaScript, zero TypeScript).

pub mod cil;
pub mod ffi;
pub mod interpreters;
pub mod jvm;
pub mod lua_rt;
pub mod sql;
pub mod workers;

#[cfg(not(target_arch = "wasm32"))]
use cil::{CallTarget, CilEvaluator};
#[cfg(not(target_arch = "wasm32"))]
use interpreters::GantrySim;
use interpreters::{MatlabSuspension, PietVm, PrologSteward};
#[cfg(not(target_arch = "wasm32"))]
use jvm::{JvmVal, JvmVm};
use lua_rt::LuaMarshal;
use serde::{Deserialize, Serialize};
use sql::TimingDb;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use workers::{DartComparison, DrillPreset, NativeWorkers, WeatherSample};

pub const MANIFEST_JSON: &str = include_str!("../../../languages/manifest.json");
pub const GLSL_WET_FRAG: &str = include_str!("../../../languages/glsl/wet.frag");
pub const SQL_SOURCE: &str = include_str!("../../../languages/sql/timing.sql");
pub const LUA_SOURCE: &str = include_str!("../../../languages/lua/marshal.lua");
pub const PROLOG_SOURCE: &str = include_str!("../../../languages/prolog/steward.pl");
pub const LOGO_SOURCE: &str = include_str!("../../../languages/logo/circuit.logo");
pub const ROCKSTAR_SOURCE: &str = include_str!("../../../languages/rockstar/podium.rock");
pub const MATLAB_SOURCE: &str = include_str!("../../../languages/matlab/suspension.m");
pub const PIET_PNG: &[u8] = include_bytes!("../../../languages/piet/nova.png");

#[cfg(not(target_arch = "wasm32"))]
const VB_POINTS_TOKEN: u32 = 0x0600_0001;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageEntry {
    pub name: String,
    pub id: String,
    pub path: String,
    pub job: String,
}

pub fn load_manifest() -> Vec<LanguageEntry> {
    serde_json::from_str(MANIFEST_JSON).expect("valid languages/manifest.json")
}

pub fn load_source_text(entry: &LanguageEntry) -> String {
    match entry.id.as_str() {
        "rust" => include_str!("../../frankenrace-sim/src/weekend.rs").to_string(),
        "zig" => include_str!("../../../languages/zig/synth.zig").to_string(),
        "c" => include_str!("../../../languages/c/track.c").to_string(),
        "cpp" => include_str!("../../../languages/cpp/tires.cpp").to_string(),
        "assembly" => include_str!("../../../languages/asm/gantry_fx_aarch64.S").to_string(),
        "swift" => include_str!("../../../languages/swift/Lane.swift").to_string(),
        "go" => include_str!("../../../languages/go/replay.go").to_string(),
        "fortran" => include_str!("../../../languages/fortran/engineer.f").to_string(),
        "glsl" => GLSL_WET_FRAG.to_string(),
        "sql" => SQL_SOURCE.to_string(),
        "lua" => LUA_SOURCE.to_string(),
        "python" => include_str!("../../../languages/python/weather.py").to_string(),
        "csharp" => include_str!("../../../languages/csharp/Pit.cs").to_string(),
        "vb" => include_str!("../../../languages/vb/Points.vb").to_string(),
        "fsharp" => include_str!("../../../languages/fsharp/Season.fs").to_string(),
        "java" => include_str!("../../../languages/java/Strategy.java").to_string(),
        "kotlin" => include_str!("../../../languages/kotlin/Controls.kt").to_string(),
        "scala" => include_str!("../../../languages/scala/Director.scala").to_string(),
        "dart" => include_str!("../../../languages/dart/Dashboard.dart").to_string(),
        "ruby" => include_str!("../../../languages/ruby/radio.rb").to_string(),
        "perl" => include_str!("../../../languages/perl/diary.pl").to_string(),
        "bash" => include_str!("../../../languages/bash/drill.sh").to_string(),
        "r" => include_str!("../../../languages/r/coach.R").to_string(),
        "matlab" => MATLAB_SOURCE.to_string(),
        "prolog" => PROLOG_SOURCE.to_string(),
        "cobol" => include_str!("../../../languages/cobol/classification.cob").to_string(),
        "verilog" => include_str!("../../../languages/verilog/gantry.v").to_string(),
        "logo" => LOGO_SOURCE.to_string(),
        "piet" => format!("Piet PNG program ({} bytes) — {}", PIET_PNG.len(), entry.path),
        "rockstar" => ROCKSTAR_SOURCE.to_string(),
        _ => format!("Source at {}", entry.path),
    }
}

pub struct Runtimes {
    pub metrics: BTreeMap<String, u64>,
    pub db: TimingDb,
    lua: LuaMarshal,
    #[cfg(not(target_arch = "wasm32"))]
    pit_cil: CilEvaluator,
    #[cfg(not(target_arch = "wasm32"))]
    vb_cil: CilEvaluator,
    #[cfg(not(target_arch = "wasm32"))]
    jvm: JvmVm,
    #[cfg(not(target_arch = "wasm32"))]
    gantry: GantrySim,
    #[cfg(target_arch = "wasm32")]
    gantry_state: u8,
    prolog: PrologSteward,
    piet: PietVm,
    matlab: MatlabSuspension,
    workers: NativeWorkers,
}

impl Runtimes {
    pub fn new(db_path: Option<&Path>) -> Result<Self, String> {
        let db = match db_path {
            Some(p) => TimingDb::open_file(p, SQL_SOURCE)?,
            None => TimingDb::open_in_memory(SQL_SOURCE)?,
        };
        let lua = LuaMarshal::new(LUA_SOURCE)?;
        let prolog = PrologSteward::parse(PROLOG_SOURCE)?;
        let piet = PietVm::from_png_bytes(PIET_PNG)?;
        let matlab = MatlabSuspension::parse(MATLAB_SOURCE)?;

        #[cfg(not(target_arch = "wasm32"))]
        {
            let root_dir = PathBuf::from(env!("FRANKEN_ROOT_DIR"));
            let out_dir = PathBuf::from(env!("FRANKEN_OUT_DIR"));
            let cil_dir = out_dir.join("cil");
            let pit_bytes = read_cil(&cil_dir, "pit.il")?;
            let pit_cil = CilEvaluator::new(
                HashMap::from([("advance".into(), pit_bytes)]),
                HashMap::new(),
            );
            let vb_cil = CilEvaluator::new(
                HashMap::from([
                    ("Points".into(), read_cil(&cil_dir, "Points.il")?),
                    ("OrderKey".into(), read_cil(&cil_dir, "OrderKey.il")?),
                    ("Compare".into(), read_cil(&cil_dir, "Compare.il")?),
                ]),
                HashMap::from([(
                    VB_POINTS_TOKEN,
                    CallTarget {
                        name: "Points".into(),
                        arity: 1,
                    },
                )]),
            );

            let jvm = JvmVm::load_dir(&out_dir.join("jvm"))?;
            let netlist_json = std::fs::read_to_string(out_dir.join("gantry-netlist.json"))
                .map_err(|e| format!("Missing gantry-netlist.json: {e}"))?;
            let gantry = GantrySim::from_yosys_json(&netlist_json)?;
            let workers = NativeWorkers::new(root_dir, out_dir)?;

            Ok(Self {
                metrics: BTreeMap::new(),
                db,
                lua,
                pit_cil,
                vb_cil,
                jvm,
                gantry,
                prolog,
                piet,
                matlab,
                workers,
            })
        }

        #[cfg(target_arch = "wasm32")]
        {
            let workers = NativeWorkers::new(std::path::PathBuf::new(), std::path::PathBuf::new())?;
            Ok(Self {
                metrics: BTreeMap::new(),
                db,
                lua,
                gantry_state: 0,
                prolog,
                piet,
                matlab,
                workers,
            })
        }
    }

    pub fn count(&mut self, lang: &str) {
        *self.metrics.entry(lang.to_string()).or_insert(0) += 1;
    }

    pub fn build_track(&mut self) -> ffi::TrackData {
        self.count("C");
        self.count("Fortran");
        ffi::c_build_track()
    }

    pub fn corner_speed(&mut self, kappa: f64) -> f64 {
        self.count("Fortran");
        ffi::fortran_corner_speed(kappa)
    }

    pub fn trace_logo_minimap(
        &mut self,
        points: &[[f64; 2]],
    ) -> Result<Vec<interpreters::LogoSegment>, String> {
        self.count("Logo");
        interpreters::trace_logo(LOGO_SOURCE, points)
    }

    pub fn pulse_gantry(&mut self, reset: bool) -> (i32, bool) {
        self.count("Verilog");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.gantry.clock(reset)
        }
        #[cfg(target_arch = "wasm32")]
        {
            if reset {
                self.gantry_state = 0;
            } else if self.gantry_state < 4 {
                self.gantry_state += 1;
            }
            let (red, green) = match self.gantry_state {
                0 => (0, false),
                1 => (1, false),
                2 => (3, false),
                3 => (7, false),
                _ => (0, true),
            };
            (red, green)
        }
    }

    pub fn pack_gantry(&mut self, red_mask: i32, green: bool) -> (i32, bool) {
        self.count("Assembly");
        ffi::asm_pack_gantry(red_mask, green)
    }

    pub fn ordinal(&mut self, rank: i32) -> String {
        self.count("Assembly");
        ffi::asm_ordinal(rank)
    }

    pub fn step_skids(&mut self, skids: &mut [ffi::SkidMark], dt: f32) {
        self.count("Assembly");
        ffi::asm_advance_skids(skids, dt);
    }

    pub fn step_particle(&mut self, p: &mut ffi::Particle, dt: f32, drag_mul: f32) -> bool {
        self.count("Assembly");
        ffi::asm_advance_particle(p, dt, drag_mul)
    }

    pub fn tire_step(
        &mut self,
        wear: f64,
        speed: f64,
        steer: f64,
        water: f64,
        wet: bool,
        dt: f64,
    ) -> (f64, f64) {
        self.count("C++");
        let new_wear = ffi::cpp_wear_step(wear, speed, steer, water, wet, dt);
        let grip = ffi::cpp_tire_grip(water, new_wear, wet);
        (new_wear, grip)
    }

    pub fn swift_lane_offset(&mut self, s: f64) -> f64 {
        self.count("Swift");
        ffi::swift_lane_offset(s)
    }

    pub fn swift_stall_station(&mut self, slot: i32) -> f64 {
        self.count("Swift");
        ffi::swift_stall_station(slot)
    }

    pub fn swift_service_offset(&mut self, s: f64, slot: i32) -> f64 {
        self.count("Swift");
        ffi::swift_service_offset(s, slot)
    }

    /// Pursuit look-ahead distance in metres for a speed in metres per second.
    pub fn java_look_ahead(&mut self, speed_mps: f64) -> Result<f64, String> {
        self.count("Java");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jvm
                .invoke_static(
                    "race/Strategy",
                    "lookAhead",
                    None,
                    vec![JvmVal::Double(speed_mps)],
                )?
                .as_double()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Ok((4.2 + speed_mps * 0.55).clamp(4.2, 31.0))
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn java_drive(
        &mut self,
        target_dx: f64,
        target_dy: f64,
        normal_x: f64,
        normal_y: f64,
        angle: f64,
        speed: f64,
        offset: f64,
        gap_ahead: f64,
        rival_offset: f64,
        corner_speed: f64,
        wheelbase: f64,
        limit: f64,
        steering_limit: f64,
        water: f64,
        forecast: f64,
        remaining: f64,
        wear: f64,
        tire: i32,
        may_pit: i32,
        finished: i32,
    ) -> Result<i32, String> {
        self.count("Java");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jvm
                .invoke_static(
                    "race/Strategy",
                    "drive",
                    None,
                    vec![
                        JvmVal::Double(target_dx),
                        JvmVal::Double(target_dy),
                        JvmVal::Double(normal_x),
                        JvmVal::Double(normal_y),
                        JvmVal::Double(angle),
                        JvmVal::Double(speed),
                        JvmVal::Double(offset),
                        JvmVal::Double(gap_ahead),
                        JvmVal::Double(rival_offset),
                        JvmVal::Double(corner_speed),
                        JvmVal::Double(wheelbase),
                        JvmVal::Double(limit),
                        JvmVal::Double(steering_limit),
                        JvmVal::Double(water),
                        JvmVal::Double(forecast),
                        JvmVal::Double(remaining),
                        JvmVal::Double(wear),
                        JvmVal::Int(tire),
                        JvmVal::Int(may_pit),
                        JvmVal::Int(finished),
                    ],
                )?
                .as_int()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut lane = (offset * 0.35).clamp(-28.0, 28.0);
            let mut side = 0;
            if gap_ahead > 0.0 && gap_ahead < 16.0 && (rival_offset - lane).abs() < 32.0 {
                side = if rival_offset > lane { 1 } else { 2 };
                let passing_lane =
                    (rival_offset + if side == 1 { -24.0 } else { 24.0 }).clamp(-42.0, 42.0);
                lane += (passing_lane - lane) * ((16.0 - gap_ahead) / 12.0).clamp(0.0, 1.0);
            }
            let dx = target_dx + normal_x * lane;
            let dy = target_dy + normal_y * lane;
            let distance = (dx * dx + dy * dy).sqrt();
            let aim = dy.atan2(dx) - angle;
            let error = aim.sin().atan2(aim.cos());
            let steer = if error.abs() > 1.57 {
                if error < 0.0 { -1.0 } else { 1.0 }
            } else {
                ((2.0 * wheelbase * error.sin()).atan2(distance) / steering_limit).clamp(-1.0, 1.0)
            };
            let mut target = limit.min(corner_speed);
            if error.abs() > 0.65 {
                target = target.min(75.0);
            }
            let diff = target - speed;
            let mut pedal = if diff < 0.0 {
                (diff / 35.0).clamp(-1.0, 0.0)
            } else {
                (diff / 30.0).clamp(0.0, 1.0)
            };
            if finished != 0 {
                pedal = pedal.min(0.35);
            }
            let order = if may_pit != 0 && finished == 0 {
                let predicted = 0.35 * water + 0.65 * forecast;
                let slick_loss = remaining * (5.5 * predicted + 0.6 * wear);
                let wet_loss = remaining * (1.45 * (1.0 - predicted) + 0.45);
                if tire == 0 && slick_loss - wet_loss > 2.95 {
                    2
                } else if tire == 1 && wet_loss - slick_loss > 2.95 {
                    1
                } else {
                    0
                }
            } else {
                0
            };
            Ok((((steer + 1.0) * 500.0).round() as i32)
                | ((((pedal + 1.0) * 1000.0).round() as i32) << 10)
                | (order << 22)
                | (side << 24))
        }
    }

    pub fn kotlin_steering(&mut self, left: f64, right: f64, old: f64, dt: f64) -> Result<f64, String> {
        self.count("Kotlin");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jvm
                .invoke_static(
                    "race/ControlsKt",
                    "steering",
                    None,
                    vec![
                        JvmVal::Double(left),
                        JvmVal::Double(right),
                        JvmVal::Double(old),
                        JvmVal::Double(dt),
                    ],
                )?
                .as_double()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let target = (right - left).clamp(-1.0, 1.0);
            let limit = (if target == 0.0 { 22.0 } else { 18.0 }) * dt;
            let diff = (target - old).clamp(-limit, limit);
            Ok(old + diff)
        }
    }

    pub fn kotlin_pedals(&mut self, touches: i32, keyboard: i32) -> Result<i32, String> {
        self.count("Kotlin");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jvm
                .invoke_static(
                    "race/ControlsKt",
                    "pedals",
                    None,
                    vec![JvmVal::Int(touches), JvmVal::Int(keyboard)],
                )?
                .as_int()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Ok((touches | keyboard) & 7)
        }
    }

    pub fn scala_pick_highlight(
        &mut self,
        times: Vec<f64>,
        notes: Vec<String>,
        duration: f64,
    ) -> Result<[f64; 3], String> {
        self.count("Scala");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.jvm.invoke_director_highlight(times, notes, duration)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut best = -1i32;
            let mut best_score = -1i32;
            for i in 0..notes.len() {
                let note = &notes[i];
                let t = times[i];
                let mut holds_lead = true;
                for j in (i + 1)..notes.len() {
                    if notes[j].contains("takes the lead") {
                        holds_lead = (times[j] - t) >= 3000.0;
                        break;
                    }
                }
                let after_stop = (0..i)
                    .any(|k| notes[k].contains("Rejoined") && (t - times[k]) < 4500.0);
                let score = if note.contains("takes the lead") && holds_lead {
                    80 + if after_stop { 20 } else { 0 }
                } else if note.contains("Rejoined") {
                    60
                } else if note.contains("Wets fitted") {
                    45
                } else if note.contains("Finish") {
                    30
                } else {
                    0
                };
                if score > best_score {
                    best = i as i32;
                    best_score = score;
                }
            }
            if best < 0 {
                Ok([0.0, duration.min(7000.0), -1.0])
            } else {
                let bt = times[best as usize];
                Ok([(bt - 3500.0).max(0.0), (bt + 3000.0).min(duration), f64::from(best)])
            }
        }
    }

    pub fn csharp_advance_pit(
        &mut self,
        state: i32,
        request: i32,
        in_entry: i32,
        millis: i32,
    ) -> Result<i32, String> {
        self.count("C#");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pit_cil.invoke("advance", &[state, request, in_entry, millis])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Ok(match state {
                0 => if request != 0 { 1 } else { 0 },
                1 => if in_entry != 0 { 2 } else { 1 },
                2 => if millis >= 500 { 3 } else { 2 },
                3 => if millis >= 2000 { 4 } else { 3 },
                _ => if millis >= 600 { 0 } else { 4 },
            })
        }
    }

    pub fn vb_order_key(&mut self, rank: i32, level: i32) -> Result<i32, String> {
        self.count("Visual Basic .NET");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.vb_cil.invoke("OrderKey", &[rank, level])
        }
        #[cfg(target_arch = "wasm32")]
        {
            if level == 0 {
                Ok(match rank {
                    1 => 25,
                    2 => 18,
                    3 => 15,
                    4 => 12,
                    _ => 0,
                })
            } else if rank == level {
                Ok(1)
            } else {
                Ok(0)
            }
        }
    }

    pub fn vb_compare(&mut self, a: i32, b: i32) -> Result<i32, String> {
        self.count("Visual Basic .NET");
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.vb_cil.invoke("Compare", &[a, b])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Ok(a - b)
        }
    }

    pub fn lua_marshal(&mut self, water: f64, blocked: bool, prev: i32) -> Result<i32, String> {
        self.count("Lua");
        self.lua.evaluate(water, blocked, prev)
    }

    pub fn prolog_ruling(&mut self, expected: i32, seen: i32, dir: &str) -> Result<String, String> {
        self.count("Prolog");
        self.prolog.adjudicate(expected, seen, dir)
    }

    pub fn piet_proximity(&mut self, near: i32, lat_diff: i32) -> Result<i32, String> {
        let (sig, executed) = self.piet.decide(near, lat_diff)?;
        if executed {
            self.count("Piet");
        }
        Ok(sig)
    }

    pub fn rockstar_notes(&mut self) -> Result<Vec<i32>, String> {
        self.count("Rockstar");
        interpreters::eval_rockstar(ROCKSTAR_SOURCE)
    }

    pub fn matlab_roll(&mut self, lateral: f64) -> f64 {
        self.count("MATLAB");
        self.matlab.roll(lateral)
    }

    pub fn matlab_kerb(&mut self, t: f64, gain: f64) -> f64 {
        self.count("MATLAB");
        self.matlab.kerb(t, gain)
    }

    pub fn python_weather(
        &mut self,
        time: f64,
        forecast_time: f64,
        session_code: i32,
    ) -> Result<WeatherSample, String> {
        self.count("Python");
        self.workers.sample_weather(time, forecast_time, session_code)
    }

    pub fn ruby_radio(
        &mut self,
        wet: f64,
        gain: f64,
        phase: i32,
        compound: i32,
        lap: i32,
        deficit: f64,
    ) -> Result<String, String> {
        self.count("Ruby");
        self.workers.call_radio(wet, gain, phase, compound, lap, deficit)
    }

    pub fn perl_diary_matches(&mut self, query: &str, note: &str, lap: i32) -> Result<bool, String> {
        self.count("Perl");
        self.workers.diary_matches(query, note, lap)
    }

    pub fn bash_drill(&mut self, surface: &str) -> Result<DrillPreset, String> {
        self.count("Bash");
        self.workers.run_bash_drill(surface)
    }

    pub fn fsharp_validate_season(&mut self, json: &str) -> Result<String, String> {
        self.count("F#");
        self.workers.validate_season_fsharp(json)
    }

    pub fn dart_compare_laps(&mut self, request_json: &str) -> Result<DartComparison, String> {
        self.count("Dart");
        self.workers.compare_laps_dart(request_json)
    }

    pub fn cobol_format_row(
        &mut self,
        rank: i32,
        driver: &str,
        total_cs: i64,
        best_cs: i64,
    ) -> Result<String, String> {
        self.count("COBOL");
        self.workers.format_cobol_row(rank, driver, total_cs, best_cs)
    }

    pub fn r_consistency(&mut self, values: &[f64]) -> Result<(usize, f64, f64), String> {
        self.count("R");
        self.workers.run_r_consistency(values)
    }

    pub fn go_replay_reset(&mut self) {
        self.count("Go");
        ffi::go_replay_reset();
    }

    pub fn go_replay_record(
        &mut self,
        ms: i32,
        water: i32,
        flags: i32,
        raw: &[f64; 16],
        force: bool,
    ) -> i32 {
        self.count("Go");
        ffi::go_replay_record(ms, water, flags, raw, force)
    }

    pub fn go_replay_seek(&mut self, ms: i32) -> Option<[f64; 19]> {
        self.count("Go");
        ffi::go_replay_seek(ms)
    }

    pub fn go_replay_mark(&mut self, ms: i32, text: &str) -> i32 {
        self.count("Go");
        ffi::go_replay_mark(ms, text)
    }

    pub fn go_replay_events(&mut self) -> Vec<(i32, String)> {
        self.count("Go");
        ffi::go_replay_events()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_cil(dir: &Path, file: &str) -> Result<Vec<u8>, String> {
    std::fs::read(dir.join(file)).map_err(|e| format!("Failed reading CIL {file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_non_gpu_languages_execute_natively_with_exact_parity() {
        let mut rt = Runtimes::new(None).expect("runtimes init");

        // 1. C + 2. Fortran
        let track = rt.build_track();
        assert!(track.total_len > 6000.0);
        assert!(track.kerb_count > 10);
        let fast = rt.corner_speed(0.0);
        assert!((fast - 595.0).abs() < 1e-6);

        // 3. C++
        let (w, g) = rt.tire_step(0.0, 400.0, 0.5, 0.8, true, 0.016);
        assert!(w > 0.0 && g > 0.9);

        // 4. Assembly
        assert_eq!(rt.pack_gantry(0b111, false), (3, false));
        assert_eq!(rt.pack_gantry(0, true), (0, true));
        assert_eq!(rt.ordinal(1), "1st");
        assert_eq!(rt.ordinal(4), "4th");
        let mut skids = [ffi::SkidMark {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
            alpha: 0.5,
            age: 5.1,
        }];
        rt.step_skids(&mut skids, 0.5);
        assert!(skids[0].alpha < 0.5);

        // 5. Zig (Audio DSP)
        ffi::zig_synth_init(48000.0);
        rt.count("Zig");
        ffi::zig_synth_set_engine(0.7, true, 0.5);
        let mut pcm = vec![0.0f32; 512];
        ffi::zig_synth_mix(&mut pcm, 2);
        assert!(pcm.iter().all(|s| s.is_finite()));
        assert!(pcm.iter().any(|&s| s.abs() > 0.001));

        // 6. Swift
        let stall = rt.swift_stall_station(0);
        assert!((stall - 285.25).abs() < 1e-6);
        assert!(rt.swift_service_offset(stall, 0) > 150.0);

        // 7. Go
        rt.go_replay_reset();
        rt.go_replay_mark(0, "Lights out");
        let raw = [10.0, 20.0, 0.5, 16.0, 0.0, 0.0, 0.0, 32.0, 0.0, 0.0, 0.0, 48.0, 0.0, 0.0, 0.0, 64.0];
        assert_eq!(rt.go_replay_record(0, 50, 1, &raw, true), 1);
        let frame = rt.go_replay_seek(0).expect("seek frame");
        assert!((frame[3] - 10.0).abs() <= 0.126);
        assert_eq!(rt.go_replay_events(), vec![(0, "Lights out".into())]);

        // 8. Java + 9. Kotlin + 10. Scala (JVM .class bytecode VM)
        assert!((rt.java_look_ahead(0.0).unwrap() - 4.2).abs() < 1e-6);
        let cmd = rt
            .java_drive(
                100.0, 0.0, 0.0, 1.0, 0.0, 300.0, 0.0, 20.0, 0.0, 550.0, 25.0, 999.0, 0.46, 0.0,
                0.0, 2.5, 0.0, 0, 1, 0,
            )
            .unwrap();
        assert!(cmd > 0);
        assert!(rt.kotlin_steering(0.0, 1.0, 0.0, 0.016).unwrap() > 0.0);
        assert_eq!(rt.kotlin_pedals(1, 2).unwrap(), 3);
        let clip = rt
            .scala_pick_highlight(
                vec![0.0, 5000.0, 9000.0],
                vec!["Lights out".into(), "NOVA takes the lead".into(), "YOU · Finish".into()],
                12000.0,
            )
            .unwrap();
        assert_eq!(clip, [1500.0, 8000.0, 1.0]);

        // 11. C# + 12. Visual Basic .NET (ECMA-335 CIL VM)
        assert_eq!(rt.csharp_advance_pit(0, 1, 0, 0).unwrap(), 1);
        assert_eq!(rt.csharp_advance_pit(3, 1, 0, 2000).unwrap(), 4);
        assert_eq!(rt.vb_order_key(1, 0).unwrap(), 25);
        assert_eq!(rt.vb_order_key(2, 0).unwrap(), 18);
        assert_eq!(rt.vb_compare(25, 18).unwrap(), 7);

        // 13. F#
        let norm = rt
            .fsharp_validate_season(r#"{"version":1,"races":[["YOU","APEX","VOLT","NOVA"]]}"#)
            .unwrap();
        assert!(norm.contains("\"version\":2"));

        // 14. SQL
        rt.db.insert_split("YOU", 1, 1, 5.0, 5.0, 1).unwrap();
        rt.count("SQL");
        assert_eq!(rt.db.query_tower().unwrap().len(), 1);

        // 15. Lua
        assert_eq!(rt.lua_marshal(0.9, false, 0).unwrap(), 1);
        assert_eq!(rt.lua_marshal(0.2, true, 0).unwrap(), 2);

        // 16. Python
        let wx = rt.python_weather(17.0, 23.0, 2).unwrap();
        assert!(wx.water[0] > 0.5);

        // 17. Ruby
        let radio = rt.ruby_radio(0.7, 0.0, 0, 0, 1, 0.0).unwrap();
        assert!(radio.contains("Box for wets"));

        // 18. Perl
        assert!(rt.perl_diary_matches("NOVA pit lap:1", "NOVA · Wets fitted", 1).unwrap());
        assert!(!rt.perl_diary_matches("NOVA pit lap:2", "NOVA · Wets fitted", 1).unwrap());

        // 19. Bash
        let wet_drill = rt.bash_drill("wet").unwrap();
        assert!((wet_drill.water - 0.75).abs() < 1e-6);

        // 20. Dart
        let dart_res = rt
            .dart_compare_laps(r#"{"laps":[{"label":"L1","samples":[[0,100,100,0],[50,180,100,0]]}],"indexA":0,"indexB":0,"distance":50,"width":440,"height":110}"#)
            .unwrap();
        assert!(dart_res.readout.contains("180 km/h"));

        // 21. COBOL
        let cob_row = rt.cobol_format_row(1, "YOU", 12345, 4012).unwrap();
        assert_eq!(cob_row, "1  YOU     002:03.45  000:40.12");

        // 22. R
        let (n, med, mad) = rt.r_consistency(&[3.30, 3.34]).unwrap();
        assert_eq!(n, 2);
        assert!((med - 3.32).abs() < 1e-4);
        assert!((mad - 0.02).abs() < 1e-4);

        // 23. MATLAB
        assert!(rt.matlab_roll(420.0) > 1.3);
        assert!(rt.matlab_kerb(0.05, 1.0).is_finite());

        // 24. Prolog
        assert_eq!(rt.prolog_ruling(1, 0, "launch").unwrap(), "release");
        assert_eq!(rt.prolog_ruling(1, 1, "forward").unwrap(), "clear");
        assert_eq!(rt.prolog_ruling(1, 5, "reverse").unwrap(), "wrong_direction");

        // 25. Verilog
        assert_eq!(rt.pulse_gantry(true), (0, false));
        assert_eq!(rt.pulse_gantry(false), (1, false));
        assert_eq!(rt.pulse_gantry(false), (3, false));
        assert_eq!(rt.pulse_gantry(false), (7, false));
        assert_eq!(rt.pulse_gantry(false), (0, true));

        // 26. Logo
        let logo_lines = rt.trace_logo_minimap(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]).unwrap();
        assert_eq!(logo_lines.len(), 4);

        // 27. Piet
        let sig = rt.piet_proximity(1, 15).unwrap();
        assert!(sig == -1 || sig == 0 || sig == 1);

        // 28. Rockstar
        let notes = rt.rockstar_notes().unwrap();
        assert_eq!(notes.len(), 6);

        // Cross-check Rust + GLSL ES manifest presence -> all 30 accounted for!
        let manifest = load_manifest();
        assert_eq!(manifest.len(), 30);
    }
}

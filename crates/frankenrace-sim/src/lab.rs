//! Core Physics Lab state types and fixed-timestep constants.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::lab_trace::{PerfSnapshot, VisualVsPhysicsSnapshot};

pub const LAB_FIXED_DT: f64 = 1.0 / 120.0;
pub const LAB_TIME_SCALES: [f64; 4] = [1.0, 0.5, 0.25, 0.1];
pub const LAB_MAX_TICKS_PER_FRAME: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SimMode {
    Lab,
    #[default]
    Race,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LabTrafficMode {
    #[default]
    DrivingAi,
    ParkedDummy,
}

impl LabTrafficMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::DrivingAi => "Driving AI",
            Self::ParkedDummy => "Parked Dummy",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::DrivingAi => Self::ParkedDummy,
            Self::ParkedDummy => Self::DrivingAi,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LabRuntimeState {
    pub paused: bool,
    pub time_scale_idx: usize,
    pub step_once: bool,
    pub sim_tick: u64,
    pub render_frame: u64,
    pub accumulator_s: f64,
    pub ai_count: usize,
    pub traffic_mode: LabTrafficMode,
    pub active_scenario_id: Option<String>,
    pub active_spot_id: Option<String>,
    pub crosswind_world_mps: [f64; 2],
    pub water_depth_mm: f64,
    pub last_perf: PerfSnapshot,
    pub last_vis_phys: VisualVsPhysicsSnapshot,
    pub polyglot_errors: Vec<String>,
    pub rolling_history: Vec<[f64; 4]>, // [t_s, ay_g, yaw_rate_rad_s, steer_rad]
    pub last_report_error: Option<String>,
    pub last_session_dir: Option<String>,
    pub pending_report_status: Option<Arc<Mutex<Option<String>>>>,
}

impl Default for LabRuntimeState {
    fn default() -> Self {
        Self {
            paused: false,
            time_scale_idx: 0,
            step_once: false,
            sim_tick: 0,
            render_frame: 0,
            accumulator_s: 0.0,
            ai_count: 0,
            traffic_mode: LabTrafficMode::DrivingAi,
            active_scenario_id: None,
            active_spot_id: None,
            crosswind_world_mps: [0.0; 2],
            water_depth_mm: 0.0,
            last_perf: PerfSnapshot::default(),
            last_vis_phys: VisualVsPhysicsSnapshot::default(),
            polyglot_errors: Vec::new(),
            rolling_history: Vec::with_capacity(1200),
            last_report_error: None,
            last_session_dir: None,
            pending_report_status: None,
        }
    }
}

impl LabRuntimeState {
    pub fn time_scale(&self) -> f64 {
        LAB_TIME_SCALES
            .get(self.time_scale_idx)
            .copied()
            .unwrap_or(1.0)
    }

    pub fn cycle_time_scale(&mut self) -> f64 {
        self.time_scale_idx = (self.time_scale_idx + 1) % LAB_TIME_SCALES.len();
        self.time_scale()
    }

    pub fn push_history(&mut self, t_s: f64, ay_g: f64, yaw_rate: f64, steer_rad: f64) {
        self.rolling_history.push([t_s, ay_g, yaw_rate, steer_rad]);
        // Keep last 10s at 120 Hz (1200 samples)
        if self.rolling_history.len() > 1200 {
            let excess = self.rolling_history.len() - 1200;
            self.rolling_history.drain(..excess);
        }
    }
}

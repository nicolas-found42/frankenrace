//! Deep 20-group telemetry, per-substep physics trace, and automatic anomaly detection
//! for FrankenRace Physics Lab recordings.

use serde::{Deserialize, Serialize};

use crate::chassis_suspension::SuspensionStepDiag;
use crate::tire::TireCombinedDetail;

pub const LAB_SCHEMA_VERSION: &str = "1.0.0";
pub const DETECTOR_VERSION: &str = "0.1-uncalibrated";

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct WheelSubstepTrace {
    pub mu_x_base: f64,
    pub mu_y_base: f64,
    pub mu_service_base: f64,
    pub mu_x_eff: f64,
    pub mu_y_eff: f64,
    pub fx_max_n: f64,
    pub fy_max_n: f64,
    pub utilisation: f64,
    pub saturated: bool,
    pub drive_torque_nm: f64,
    pub brake_torque_req_nm: f64,
    pub brake_torque_eff_nm: f64,
    pub abs_brake_scale: f64,
    pub rev_limited: bool,
    pub burnout_clamped: bool,
    pub slip_power_w: f64,
    pub corner_drag_n: f64,
    pub susp_travel_m: f64,
    pub load_scale: f64,
    pub thermal_factor: f64,
    pub camber_scale: f64,
    pub tan_alpha_peak: f64,
    pub sigma: f64,
    pub fy_clamped: bool,
    pub camber_thrust_n: f64,
    pub v_long_mps: f64,
    pub surface_id: u32,
    pub water_depth_mm: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ForceLedger {
    pub tire_sum_bx_n: f64,
    pub tire_sum_by_n: f64,
    pub tire_yaw_moment_nm: f64,
    pub aero_drag_bx_n: f64,
    pub aero_drag_by_n: f64,
    pub rolling_res_bx_n: f64,
    pub front_aero_downforce_n: f64,
    pub rear_aero_downforce_n: f64,
    pub gravity_bx_n: f64,
    pub gravity_by_n: f64,
    pub wind_bx_n: f64,
    pub wind_by_n: f64,
    pub wind_yaw_nm: f64,
    pub contact_bx_n: f64,
    pub contact_by_n: f64,
    pub free_roam_drag_bx_n: f64,
    pub free_roam_drag_by_n: f64,
    pub mass_ax_n: f64,
    pub mass_ay_n: f64,
    pub residual_bx_n: f64,
    pub residual_by_n: f64,
    pub residual_norm_n: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct DrivelineTrace {
    pub engine_force_raw_n: f64,
    pub engine_force_after_assists_n: f64,
    pub tcs_torque_cut_nm: f64,
    pub asm_front_brake_nm: [f64; 2],
    pub asm_drive_trim: f64,
    pub flywheel_accel_scale: f64,
    pub shift_event: i8, // -1 downshift, 0 none, +1 upshift
    pub shift_reason: &'static str,
    pub clutch_factor: f64,
    pub fuel_cut_factor: f64,
    pub turbo_boost: f64,
    pub turbo_mult: f64,
    pub lsd_transfer_nm: [f64; 2],
    pub limiter_throttle: f64,
    pub limiter_brake: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct SubstepTrace {
    pub substep_idx: u32,
    pub dt_s: f64,
    pub u_mps: f64,
    pub v_mps: f64,
    pub yaw_rate_rad_s: f64,
    pub steer_rad: f64,
    pub rear_steer_rad: f64,
    pub susp: SuspensionStepDiag,
    pub driveline: DrivelineTrace,
    pub wheels: [WheelSubstepTrace; 4],
    pub ledger: ForceLedger,
    pub clamps_hit_mask: u32,
    pub crosswind_mps: [f64; 2],
}

pub const CLAMP_STEER_MAX: u32 = 1 << 0;
pub const CLAMP_STEER_RATE: u32 = 1 << 1;
pub const CLAMP_REV_LIMIT: u32 = 1 << 2;
pub const CLAMP_SPEED_LIMITER: u32 = 1 << 3;
pub const CLAMP_ROLL_BUMP: u32 = 1 << 4;
pub const CLAMP_PITCH_BUMP: u32 = 1 << 5;
pub const CLAMP_HEAVE_BUMP: u32 = 1 << 6;
pub const CLAMP_LOAD_ZERO: u32 = 1 << 7;
pub const CLAMP_TIRE_FY: u32 = 1 << 8;
pub const CLAMP_BURNOUT_OMEGA: u32 = 1 << 9;

impl WheelSubstepTrace {
    #[allow(clippy::too_many_arguments)]
    pub fn from_step(
        detail: TireCombinedDetail,
        load_n: f64,
        v_long_mps: f64,
        drive_torque_nm: f64,
        brake_torque_req_nm: f64,
        brake_torque_eff_nm: f64,
        abs_brake_scale: f64,
        rev_limited: bool,
        burnout_clamped: bool,
        slip_power_w: f64,
        corner_drag_n: f64,
        susp_travel_m: f64,
        mu_x_base: f64,
        mu_y_base: f64,
        mu_service_base: f64,
    ) -> Self {
        let fx_max_n = (detail.mu_x_eff * load_n).max(0.0);
        let fy_max_n = (detail.mu_y_eff * load_n).max(0.0);
        let util_x = if fx_max_n > 1e-6 { detail.fx_n / fx_max_n } else { 0.0 };
        let util_y = if fy_max_n > 1e-6 { detail.fy_n / fy_max_n } else { 0.0 };
        let utilisation = util_x.hypot(util_y);
        Self {
            mu_x_base,
            mu_y_base,
            mu_service_base,
            mu_x_eff: detail.mu_x_eff,
            mu_y_eff: detail.mu_y_eff,
            fx_max_n,
            fy_max_n,
            utilisation,
            saturated: utilisation > 0.98,
            drive_torque_nm,
            brake_torque_req_nm,
            brake_torque_eff_nm,
            abs_brake_scale,
            rev_limited,
            burnout_clamped,
            slip_power_w,
            corner_drag_n,
            susp_travel_m,
            load_scale: detail.load_scale,
            thermal_factor: detail.thermal,
            camber_scale: detail.camber_scale,
            tan_alpha_peak: detail.tan_alpha_peak,
            sigma: detail.sigma,
            fy_clamped: detail.fy_clamped,
            camber_thrust_n: detail.camber_thrust_n,
            v_long_mps,
            surface_id: 17,
            water_depth_mm: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ContactDetail {
    pub kind: &'static str, // "track_wall" | "world_wall" | "car_pair"
    pub point_world_m: [f64; 2],
    pub normal_world: [f64; 2],
    pub penetration_m: f64,
    pub normal_impulse_ns: f64,
    pub tangent_impulse_ns: f64,
    pub angular_impulse_z_nms: f64,
    pub restitution: f64,
    pub friction: f64,
    pub collider_id: String,
    pub seg_idx: i32,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct InputChainTrace {
    pub raw_steer: f64,
    pub raw_throttle: f64,
    pub raw_brake: f64,
    pub raw_handbrake: bool,
    pub raw_reverse: bool,
    pub filtered_steer: f64,
    pub script_or_ai_steer: f64,
    pub script_or_ai_throttle: f64,
    pub script_or_ai_brake: f64,
    pub actuator_steer_rad: f64,
    pub steer_rate_limited: bool,
    pub steer_clamped: bool,
    pub source_tag: &'static str, // "manual" | "gamepad" | "script" | "ai"
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct TrackRelTrace {
    pub station_s: f64,
    pub lat_u: f64,
    pub left_barrier_m: f64,
    pub right_barrier_m: f64,
    pub heading_err_rad: f64,
    pub road_grade: f64,
    pub road_roll_rad: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct GroundQuerySnapshot {
    pub cell: [i32; 2],
    pub tri_idx: Option<u32>,
    pub candidates_checked: u32,
    pub rejected_water: u32,
    pub rejected_y_band: u32,
    pub second_best_height_m: Option<f32>,
    pub height_m: f64,
    pub normal: [f32; 3],
    pub surface_id: u32,
    pub surface_name: &'static str,
    pub surface_changed: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct SurroundingsSnapshot {
    pub ray_dist_8dir_m: [f32; 8],
    pub nearest_car_dist_m: Option<f64>,
    pub nearest_car_closing_mps: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct WheelPatchSnapshot {
    pub world_xy_m: [f64; 2],
    pub v_long_mps: f64,
    pub v_lat_mps: f64,
    pub ground_h_m: f64,
    pub surface_id: u32,
    pub surface_name: &'static str,
    pub water_depth_mm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorldSnapshot {
    pub weather_mode: String,
    pub max_water: f64,
    pub local_water: f64,
    pub wind_world_mps: [f64; 2],
    pub time_of_day_hours: f32,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct PerfSnapshot {
    pub tick_ms: f64,
    pub polyglot_ms: f64,
    pub render_ms: f64,
    pub lag_ms: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScenarioSnapshot {
    pub scenario_id: String,
    pub phase: String,
    pub target_speed_mps: Option<f64>,
    pub target_steer_rad: Option<f64>,
    pub path_error_m: Option<f64>,
    pub script_active: bool,
    pub human_took_over: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct VisualVsPhysicsSnapshot {
    pub visual_body_roll_rad: f64,
    pub physics_roll_rad: f64,
    pub roll_delta_rad: f64,
    pub visual_heave_m: f64,
    pub physics_heave_m: f64,
    pub heave_delta_m: f64,
    pub road_pitch_rad: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct AiInternalsSnapshot {
    pub target_speed_mps: f64,
    pub look_ahead_m: f64,
    pub gap_m: f64,
    pub steer_cmd: f64,
    pub pedal_cmd: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct IntegritySnapshot {
    pub nan_flag: bool,
    pub ke_j: f64,
    pub pe_j: f64,
    pub total_energy_j: f64,
    pub de_unexplained_j: f64,
    pub pose_jump_m: f64,
    pub clamps_hit_mask: u32,
    pub polyglot_error_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderTimingRecord {
    pub render_frame: u64,
    pub sim_tick_prev: u64,
    pub sim_tick_curr: u64,
    pub alpha: f64,
    pub steps_this_frame: u32,
    pub wall_dt_s: f64,
    pub steps_capped: bool,
    pub camera_mode: String,
    pub camera_pos_m: [f32; 3],
    pub camera_target_m: [f32; 3],
    pub camera_fov_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabEvent {
    pub id: usize,
    pub kind: String,
    pub tick_start: u64,
    pub tick_end: u64,
    pub t_start_s: f64,
    pub t_end_s: f64,
    pub severity: f64,
    pub detector_version: String,
    pub detail: serde_json::Value,
}

/// Stateful anomaly detector evaluated at 120 Hz over `LabTick` telemetry.
#[derive(Debug, Clone)]
pub struct EventDetectorState {
    next_id: usize,
    prev_surface_id: Option<u32>,
    prev_on_grass: bool,
    prev_bump_stop: bool,
    prev_pos_m: Option<[f64; 2]>,
    prev_vel_mps: [f64; 2],
    prev_heading_rad: Option<f64>,
    prev_beta_rad: f64,
    spin_s: f64,
    understeer_s: f64,
    wheel_lift_s: [f64; 4],
    wheel_lift_active: [bool; 4],
    wheel_lift_clear_s: [f64; 4],
    snap_oversteer_active: bool,
    snap_oversteer_clear_s: f64,
    lockup_s: [f64; 4],
    wheelspin_s: [f64; 4],
    sat_s: f64,
    stuck_s: f64,
}

impl Default for EventDetectorState {
    fn default() -> Self {
        Self {
            next_id: 0,
            prev_surface_id: None,
            prev_on_grass: false,
            prev_bump_stop: false,
            prev_pos_m: None,
            prev_vel_mps: [0.0; 2],
            prev_heading_rad: None,
            prev_beta_rad: 0.0,
            spin_s: 0.0,
            understeer_s: 0.0,
            wheel_lift_s: [0.0; 4],
            wheel_lift_active: [false; 4],
            wheel_lift_clear_s: [0.0; 4],
            snap_oversteer_active: false,
            snap_oversteer_clear_s: 0.0,
            lockup_s: [0.0; 4],
            wheelspin_s: [0.0; 4],
            sat_s: 0.0,
            stuck_s: 0.0,
        }
    }
}

pub struct DetectorTickInput<'a> {
    pub tick: u64,
    pub t_s: f64,
    pub dt_s: f64,
    pub is_motorcycle: bool,
    pub pos_m: [f64; 2],
    pub vel_world_mps: [f64; 2],
    pub heading_rad: f64,
    pub yaw_rate_rad_s: f64,
    pub steer_rad: f64,
    pub wheelbase_m: f64,
    pub v_fwd_mps: f64,
    pub v_lat_mps: f64,
    pub ax_mps2: f64,
    pub ay_mps2: f64,
    pub throttle: f64,
    pub static_corner_load_n: f64,
    pub wheel_loads_n: [f64; 4],
    pub wheel_slip_ratios: [f64; 4],
    pub wheel_utils: [f64; 4],
    pub bump_stop_hit: bool,
    pub on_grass: bool,
    pub surface_id: u32,
    pub surface_name: &'static str,
    pub contacts: &'a [ContactDetail],
    pub nan_flag: bool,
    pub total_energy_j: f64,
    pub de_unexplained_j: f64,
    pub polyglot_errors: &'a [String],
    pub suppress_teleport: bool,
}

impl EventDetectorState {
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        out: &mut Vec<LabEvent>,
        kind: &str,
        tick_start: u64,
        tick_end: u64,
        t_start_s: f64,
        t_end_s: f64,
        severity: f64,
        detail: serde_json::Value,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        out.push(LabEvent {
            id,
            kind: kind.to_string(),
            tick_start,
            tick_end,
            t_start_s,
            t_end_s,
            severity,
            detector_version: DETECTOR_VERSION.to_string(),
            detail,
        });
    }

    pub fn push_manual_event(
        &mut self,
        out: &mut Vec<LabEvent>,
        kind: &str,
        tick: u64,
        t_s: f64,
        severity: f64,
        detail: serde_json::Value,
    ) {
        self.emit(out, kind, tick, tick, t_s, t_s, severity, detail);
    }

    pub fn notify_reset(&mut self, pos_m: [f64; 2], vel_mps: [f64; 2], heading_rad: f64) {
        self.prev_surface_id = None;
        self.prev_on_grass = false;
        self.prev_bump_stop = false;
        self.prev_pos_m = Some(pos_m);
        self.prev_heading_rad = Some(heading_rad);
        self.prev_vel_mps = vel_mps;
        self.prev_beta_rad = 0.0;
        self.spin_s = 0.0;
        self.understeer_s = 0.0;
        self.wheel_lift_s = [0.0; 4];
        self.wheel_lift_active = [false; 4];
        self.wheel_lift_clear_s = [0.0; 4];
        self.snap_oversteer_active = false;
        self.snap_oversteer_clear_s = 0.0;
        self.lockup_s = [0.0; 4];
        self.wheelspin_s = [0.0; 4];
        self.sat_s = 0.0;
        self.stuck_s = 0.0;
    }

    pub fn update(&mut self, inp: &DetectorTickInput<'_>) -> (Vec<LabEvent>, f64) {
        let mut out = Vec::new();
        let speed = inp.vel_world_mps[0].hypot(inp.vel_world_mps[1]);
        let beta = inp.v_lat_mps.atan2(inp.v_fwd_mps.abs().max(0.5));
        let d_beta_dt = (beta - self.prev_beta_rad) / inp.dt_s.max(1e-6);
        self.prev_beta_rad = beta;

        if inp.nan_flag {
            self.emit(
                &mut out,
                "numeric_fault",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                10.0,
                serde_json::json!({"reason": "NaN or Inf detected in physics state"}),
            );
        }

        // Spin: |beta| > 25 deg for > 0.2s at speed > 5 m/s
        if speed > 5.0 && beta.abs() > 25.0_f64.to_radians() {
            let was = self.spin_s;
            self.spin_s += inp.dt_s;
            if was < 0.2 && self.spin_s >= 0.2 {
                self.emit(
                    &mut out,
                    "spin",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    beta.abs().to_degrees(),
                    serde_json::json!({"beta_deg": beta.to_degrees(), "speed_mps": speed}),
                );
            }
        } else {
            self.spin_s = 0.0;
        }

        // Snap oversteer: d|beta|/dt > 60 deg/s while moving > 8 m/s (coalesced per episode)
        if speed > 8.0 && d_beta_dt.abs() > 60.0_f64.to_radians() {
            self.snap_oversteer_clear_s = 0.0;
            if !self.snap_oversteer_active {
                self.snap_oversteer_active = true;
                self.emit(
                    &mut out,
                    "snap_oversteer",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    d_beta_dt.abs().to_degrees(),
                    serde_json::json!({"dbeta_dt_deg_s": d_beta_dt.to_degrees(), "beta_deg": beta.to_degrees()}),
                );
            }
        } else if self.snap_oversteer_active {
            self.snap_oversteer_clear_s += inp.dt_s;
            if self.snap_oversteer_clear_s >= 0.25 {
                self.snap_oversteer_active = false;
            }
        }

        // Understeer push: (steer - L*r/V) > 4 deg for 0.5s at |ay| > 0.5g
        let us_angle = if speed > 5.0 {
            (inp.steer_rad - inp.wheelbase_m * inp.yaw_rate_rad_s / speed)
                * inp.steer_rad.signum()
        } else {
            0.0
        };
        if (inp.ay_mps2 / 9.81).abs() > 0.5 && us_angle > 4.0_f64.to_radians() {
            let was = self.understeer_s;
            self.understeer_s += inp.dt_s;
            if was < 0.5 && self.understeer_s >= 0.5 {
                self.emit(
                    &mut out,
                    "understeer_push",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    us_angle.to_degrees(),
                    serde_json::json!({"understeer_deg": us_angle.to_degrees(), "ay_g": inp.ay_mps2 / 9.81}),
                );
            }
        } else {
            self.understeer_s = 0.0;
        }

        // Per-wheel lift / lockup / wheelspin (cars use 4 corners; motorcycles check F/R axles only)
        let active_slots: &[usize] = if inp.is_motorcycle { &[0, 2] } else { &[0, 1, 2, 3] };
        let static_ref_load = if inp.is_motorcycle {
            2.0 * inp.static_corner_load_n
        } else {
            inp.static_corner_load_n
        };
        for &i in active_slots {
            if inp.wheel_loads_n[i] < 0.02 * static_ref_load {
                self.wheel_lift_clear_s[i] = 0.0;
                let was = self.wheel_lift_s[i];
                self.wheel_lift_s[i] += inp.dt_s;
                if !self.wheel_lift_active[i] && was < 0.05 && self.wheel_lift_s[i] >= 0.05 {
                    self.wheel_lift_active[i] = true;
                    self.emit(
                        &mut out,
                        "wheel_lift",
                        inp.tick,
                        inp.tick,
                        inp.t_s,
                        inp.t_s,
                        1.0,
                        serde_json::json!({"wheel": i, "load_n": inp.wheel_loads_n[i]}),
                    );
                }
            } else {
                self.wheel_lift_s[i] = 0.0;
                if self.wheel_lift_active[i] {
                    self.wheel_lift_clear_s[i] += inp.dt_s;
                    if self.wheel_lift_clear_s[i] >= 0.15 {
                        self.wheel_lift_active[i] = false;
                    }
                }
            }

            if speed > 3.0 && inp.wheel_slip_ratios[i] < -0.9 {
                let was = self.lockup_s[i];
                self.lockup_s[i] += inp.dt_s;
                if was < 0.10 && self.lockup_s[i] >= 0.10 {
                    self.emit(
                        &mut out,
                        "lockup",
                        inp.tick,
                        inp.tick,
                        inp.t_s,
                        inp.t_s,
                        inp.wheel_slip_ratios[i].abs(),
                        serde_json::json!({"wheel": i, "slip_ratio": inp.wheel_slip_ratios[i]}),
                    );
                }
            } else {
                self.lockup_s[i] = 0.0;
            }

            if inp.wheel_slip_ratios[i] > 0.25 {
                let was = self.wheelspin_s[i];
                self.wheelspin_s[i] += inp.dt_s;
                if was < 0.10 && self.wheelspin_s[i] >= 0.10 {
                    self.emit(
                        &mut out,
                        "wheelspin",
                        inp.tick,
                        inp.tick,
                        inp.t_s,
                        inp.t_s,
                        inp.wheel_slip_ratios[i],
                        serde_json::json!({"wheel": i, "slip_ratio": inp.wheel_slip_ratios[i]}),
                    );
                }
            } else {
                self.wheelspin_s[i] = 0.0;
            }
        }

        if inp.bump_stop_hit && !self.prev_bump_stop {
            self.emit(
                &mut out,
                "bottoming",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                1.0,
                serde_json::json!({"bump_stop": true}),
            );
        }
        self.prev_bump_stop = inp.bump_stop_hit;

        let sat_count = inp.wheel_utils.iter().filter(|&&u| u > 0.98).count();
        if sat_count >= 2 {
            let was = self.sat_s;
            self.sat_s += inp.dt_s;
            if was < 0.20 && self.sat_s >= 0.20 {
                self.emit(
                    &mut out,
                    "tire_saturation",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    sat_count as f64,
                    serde_json::json!({"saturated_wheels": sat_count, "utils": inp.wheel_utils}),
                );
            }
        } else {
            self.sat_s = 0.0;
        }

        for c in inp.contacts {
            let j_mag = c.normal_impulse_ns.hypot(c.tangent_impulse_ns);
            if j_mag > 0.0 || c.penetration_m > 0.0 {
                self.emit(
                    &mut out,
                    "wall_hit",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    j_mag,
                    serde_json::to_value(c).unwrap_or_default(),
                );
            }
        }

        if inp.on_grass && !self.prev_on_grass {
            self.emit(
                &mut out,
                "off_track",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                1.0,
                serde_json::json!({"surface_id": inp.surface_id, "surface_name": inp.surface_name}),
            );
        }
        self.prev_on_grass = inp.on_grass;

        if let Some(prev_sid) = self.prev_surface_id
            && prev_sid != inp.surface_id
        {
            self.emit(
                &mut out,
                "surface_change",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                1.0,
                serde_json::json!({"from": prev_sid, "to": inp.surface_id, "name": inp.surface_name}),
            );
        }
        self.prev_surface_id = Some(inp.surface_id);

        if inp.contacts.is_empty() && inp.ax_mps2.hypot(inp.ay_mps2) > 50.0 * 9.81 {
            self.emit(
                &mut out,
                "accel_spike",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                inp.ax_mps2.hypot(inp.ay_mps2) / 9.81,
                serde_json::json!({"ax_mps2": inp.ax_mps2, "ay_mps2": inp.ay_mps2}),
            );
        }

        if inp.de_unexplained_j > 2000.0
            && inp.total_energy_j > 1000.0
            && inp.de_unexplained_j > 0.05 * inp.total_energy_j
        {
            self.emit(
                &mut out,
                "energy_gain",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                inp.de_unexplained_j,
                serde_json::json!({"de_unexplained_j": inp.de_unexplained_j, "total_energy_j": inp.total_energy_j}),
            );
        }

        let mut pose_jump_m = 0.0;
        if let Some(prev_p) = self.prev_pos_m {
            let expected_x = prev_p[0] + self.prev_vel_mps[0] * inp.dt_s;
            let expected_y = prev_p[1] + self.prev_vel_mps[1] * inp.dt_s;
            pose_jump_m = (inp.pos_m[0] - expected_x).hypot(inp.pos_m[1] - expected_y);
            if !inp.suppress_teleport && inp.contacts.is_empty() && pose_jump_m > 0.5 {
                self.emit(
                    &mut out,
                    "teleport",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    pose_jump_m,
                    serde_json::json!({"pose_jump_m": pose_jump_m}),
                );
            }
        }
        self.prev_pos_m = Some(inp.pos_m);
        self.prev_vel_mps = inp.vel_world_mps;
        self.prev_heading_rad = Some(inp.heading_rad);

        if speed < 0.5 && inp.throttle > 0.5 {
            let was = self.stuck_s;
            self.stuck_s += inp.dt_s;
            if was < 3.0 && self.stuck_s >= 3.0 {
                self.emit(
                    &mut out,
                    "stuck",
                    inp.tick,
                    inp.tick,
                    inp.t_s,
                    inp.t_s,
                    self.stuck_s,
                    serde_json::json!({"speed_mps": speed, "throttle": inp.throttle}),
                );
            }
        } else {
            self.stuck_s = 0.0;
        }

        for err in inp.polyglot_errors {
            self.emit(
                &mut out,
                "polyglot_fallback",
                inp.tick,
                inp.tick,
                inp.t_s,
                inp.t_s,
                1.0,
                serde_json::json!({"error": err}),
            );
        }

        (out, pose_jump_m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input<'a>() -> DetectorTickInput<'a> {
        DetectorTickInput {
            tick: 0,
            t_s: 0.0,
            dt_s: 1.0 / 120.0,
            is_motorcycle: false,
            pos_m: [0.0, 0.0],
            vel_world_mps: [15.0, 0.0],
            heading_rad: 0.0,
            yaw_rate_rad_s: 0.0,
            steer_rad: 0.0,
            wheelbase_m: 2.6,
            v_fwd_mps: 15.0,
            v_lat_mps: 0.0,
            ax_mps2: 0.0,
            ay_mps2: 0.0,
            throttle: 0.2,
            static_corner_load_n: 3500.0,
            wheel_loads_n: [3500.0; 4],
            wheel_slip_ratios: [0.0; 4],
            wheel_utils: [0.1; 4],
            bump_stop_hit: false,
            on_grass: false,
            surface_id: 17,
            surface_name: "road",
            contacts: &[],
            nan_flag: false,
            total_energy_j: 1000.0,
            de_unexplained_j: 0.0,
            polyglot_errors: &[],
            suppress_teleport: true,
        }
    }

    #[test]
    fn wheel_lift_coalesces_chatter_and_skips_unused_motorcycle_slots() {
        let mut det = EventDetectorState::default();
        let mut lifts = 0usize;
        for t in 0..40 {
            let mut inp = base_input();
            inp.tick = t;
            inp.t_s = t as f64 / 120.0;
            // Rapid 2-tick bounce in load around threshold after initial lift
            inp.wheel_loads_n[2] = if t < 10 || (12..=22).contains(&t) { 10.0 } else { 500.0 };
            let (evs, _) = det.update(&inp);
            lifts += evs.iter().filter(|e| e.kind == "wheel_lift").count();
        }
        assert_eq!(lifts, 1, "short <150ms contact chatter must coalesce into 1 wheel_lift episode");

        let mut moto_det = EventDetectorState::default();
        let mut moto_lifts = 0usize;
        for t in 0..20 {
            let mut inp = base_input();
            inp.tick = t;
            inp.t_s = t as f64 / 120.0;
            inp.is_motorcycle = true;
            // Unused right-side slots [1, 3] are 0 while F/R axles [0, 2] carry weight
            inp.wheel_loads_n = [6000.0, 0.0, 6500.0, 0.0];
            let (evs, _) = moto_det.update(&inp);
            moto_lifts += evs.iter().filter(|e| e.kind == "wheel_lift").count();
        }
        assert_eq!(moto_lifts, 0, "motorcycle F/R axle loads must not emit 4-wheel spurious lifts");
    }
}

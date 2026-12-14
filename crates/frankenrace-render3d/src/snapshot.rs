//! Per-frame immutable 3D render snapshot bridging `WeekendSim` and `Renderer3d`.

use std::sync::{Arc, Mutex, OnceLock};

use frankenrace_sim::{
    CameraView, LightMode, SECTOR_COUNT, WORLD_UNITS_PER_METER, WeekendSim, sector_of,
};
use glam::{Mat4, Vec3};

/// 3D camera presets (extends Frankenrace's broadcast views with native 3D driving cameras).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Camera3dMode {
    #[default]
    TightChase,
    FarChase,
    Bonnet,
    Bumper,
    Orbit,
    Broadcast,
    GarageShowroom,
}

impl Camera3dMode {
    pub const DRIVING: [Self; 6] = [
        Self::TightChase,
        Self::FarChase,
        Self::Bonnet,
        Self::Bumper,
        Self::Orbit,
        Self::Broadcast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TightChase => "Chase (Close)",
            Self::FarChase => "Chase (Far)",
            Self::Bonnet => "Bonnet / Hood",
            Self::Bumper => "Bumper",
            Self::Orbit => "Orbit / Photo",
            Self::Broadcast => "TV Broadcast",
            Self::GarageShowroom => "Garage Showroom",
        }
    }

    pub fn next_driving(self) -> Self {
        let idx = Self::DRIVING.iter().position(|&m| m == self).unwrap_or(0);
        Self::DRIVING[(idx + 1) % Self::DRIVING.len()]
    }

    pub fn from_legacy_view(view: CameraView) -> Self {
        match view {
            CameraView::Follow => Self::TightChase,
            CameraView::Wide => Self::FarChase,
            CameraView::Stand => Self::Broadcast,
            CameraView::Entry => Self::Bonnet,
            CameraView::Exit => Self::Bumper,
            CameraView::Pursuit => Self::TightChase,
            CameraView::Service => Self::Orbit,
        }
    }
}

/// Maps 3D render wheel slots `[FL, FR, RL, RR]` (left = `-Z`, right = `+Z`)
/// to `frankenrace-sim` corner indices `[0: FR (+Z), 1: FL (-Z), 2: RR (+Z), 3: LR (-Z)]`.
pub const SIM_FOR_RENDER_WHEEL: [usize; 4] = [1, 0, 3, 2];

#[derive(Debug, Clone, Copy, Default)]
pub struct WheelSnapshot3d {
    /// Body-local offset in meters: `[forward_m, right_m]` (`-Z` = Left, `+Z` = Right).
    pub body_offset_m: [f32; 2],
    /// Road-plane-relative vertical wheel travel in meters (`+Y` bump compression, `-Y` droop).
    pub wheel_y_offset_m: f32,
    pub radius_m: f32,
    pub width_m: f32,
    pub steer_rad: f32,
    pub camber_rad: f32,
    pub spin_rad: f32,
    pub temp_c: f32,
    pub brake_heat: f32,
    pub locked: bool,
    pub abs_active: bool,
    pub on_grass: bool,
    pub on_curb: bool,
}

#[derive(Debug, Clone)]
pub struct CarSnapshot3d {
    pub name: &'static str,
    pub model_id: String,
    pub vehicle_class: String,
    pub is_player: bool,
    pub is_motorcycle: bool,
    pub accent_rgb: [f32; 3],
    /// World position in meters: `(x_m, elev_m, z_m)` (+Y up, +X east, +Z south).
    pub pos_m: Vec3,
    /// Heading angle in radians (`fwd = (cos a, 0, sin a)`).
    pub heading_rad: f32,
    /// Road longitudinal slope pitch in radians (+uphill).
    pub road_pitch_rad: f32,
    /// Road lateral cross-slope roll in radians.
    pub road_roll_rad: f32,
    /// Dynamic suspension attitude (from 6-DOF `BodyAttitude`).
    pub roll_rad: f32,
    pub pitch_rad: f32,
    pub heave_m: f32,
    pub bike_lean_rad: f32,
    pub speed_mps: f32,
    pub rpm_norm: f32,
    pub throttle: f32,
    pub brake: f32,
    pub braking_visual: bool,
    pub reverse: bool,
    pub turbo_boost: f32,
    pub active_wing_deploy: f32,
    pub backfire_intensity: f32,
    /// Physical vehicle envelope (meters).
    pub length_m: f32,
    pub width_m: f32,
    pub height_m: f32,
    pub wheelbase_m: f32,
    pub front_weight: f32,
    pub front_overhang_fraction: f32,
    pub front_track_m: f32,
    pub rear_track_m: f32,
    pub cg_height_m: f32,
    pub body_center_offset_m: f32,
    pub wheels: [WheelSnapshot3d; 4],
    /// Optional GT4 garage customization overrides.
    pub paint_index: usize,
    pub custom_rim_id: Option<String>,
    pub custom_wing_id: Option<String>,
    pub open_top: bool,
}

impl CarSnapshot3d {
    /// Forward unit vector in 3D right-handed (+Y up) world coordinates.
    pub fn forward_xz(&self) -> Vec3 {
        Vec3::new(self.heading_rad.cos(), 0.0, self.heading_rad.sin())
    }

    /// Right unit vector in 3D (+Y up) matching `frankenrace-sim` body `+wy`.
    pub fn right_xz(&self) -> Vec3 {
        Vec3::new(-self.heading_rad.sin(), 0.0, self.heading_rad.cos())
    }

    /// Chassis-to-world transform positioned at the ground contact center, aligned with
    /// heading and road slope, with dynamic body roll/pitch/heave applied around CG
    /// (or around ground contact `y = 0` for leaning motorcycles).
    pub fn body_matrix(&self) -> Mat4 {
        let fwd = self.forward_xz();
        let right = self.right_xz();
        let up = Vec3::Y;

        // Road slope + dynamic suspension orientation in chassis-local basis (X=fwd, Y=up, Z=right).
        // Positive pitch_rad in sim = braking dive (nose down -> +X tilts toward -Y -> rotation around Z by -pitch).
        // Positive road_pitch_rad = uphill (+X tilts toward +Y -> rotation around Z by +road_pitch).
        let net_pitch = self.road_pitch_rad - self.pitch_rad;
        // Positive roll_rad in sim = turning right (+Z), so body leans outside toward -Z (left).
        // Right-hand rotation around +X maps +Y -> +Z, so leaning +Y toward -Z is `-roll_rad`.
        // Motorcycles lean INTO the turn (+Z) on top of road camber, so `road_roll_rad + bike_lean_rad`.
        let net_roll = if self.is_motorcycle {
            self.road_roll_rad + self.bike_lean_rad
        } else {
            self.road_roll_rad - self.roll_rad
        };

        let base_rot = Mat4::from_cols(
            fwd.extend(0.0),
            up.extend(0.0),
            right.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        let pivot_y = if self.is_motorcycle {
            0.0
        } else {
            self.cg_height_m.clamp(0.25, 0.9)
        };
        let susp = Mat4::from_translation(Vec3::new(0.0, pivot_y - self.heave_m, 0.0))
            * Mat4::from_rotation_z(net_pitch)
            * Mat4::from_rotation_x(net_roll)
            * Mat4::from_translation(Vec3::new(0.0, -pivot_y, 0.0));

        Mat4::from_translation(self.pos_m) * base_rot * susp
    }

    /// Ground-aligned chassis base transform (no sprung roll/pitch) for wheels & contact shadow.
    pub fn ground_matrix(&self) -> Mat4 {
        let fwd = self.forward_xz();
        let right = self.right_xz();
        let base_rot = Mat4::from_cols(
            fwd.extend(0.0),
            Vec3::Y.extend(0.0),
            right.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        Mat4::from_translation(self.pos_m)
            * base_rot
            * Mat4::from_rotation_z(self.road_pitch_rad)
            * Mat4::from_rotation_x(self.road_roll_rad)
    }

    /// Unsprung wheel base transform: tracks the road plane (`ground_matrix()`) for 4-wheel cars
    /// so individual wheels articulate independently along `wheel_y_offset_m`, and includes
    /// `bike_lean_rad` around the ground contact patch for motorcycles.
    pub fn wheel_base_matrix(&self) -> Mat4 {
        let fwd = self.forward_xz();
        let right = self.right_xz();
        let base_rot = Mat4::from_cols(
            fwd.extend(0.0),
            Vec3::Y.extend(0.0),
            right.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        let roll = if self.is_motorcycle {
            self.road_roll_rad + self.bike_lean_rad
        } else {
            self.road_roll_rad
        };
        Mat4::from_translation(self.pos_m)
            * base_rot
            * Mat4::from_rotation_z(self.road_pitch_rad)
            * Mat4::from_rotation_x(roll)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Skid3d {
    pub p0: Vec3,
    pub p1: Vec3,
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Particle3d {
    pub pos: Vec3,
    pub vel: Vec3,
    pub size_m: f32,
    /// Remaining life fraction `1.0 -> 0.0` (age = `1.0 - life_frac`).
    pub alpha: f32,
    pub color_id: u32,
    pub seed: f32,
}

#[derive(Debug, Clone)]
pub struct RenderSnapshot3d {
    pub route_id: String,
    pub city_id: Option<String>,
    pub is_dijon: bool,
    pub snapshot_seq: u64,
    pub race_time_s: f64,
    pub dt_s: f32,
    /// Continuous time of day in hours `[0.0, 24.0)`.
    pub time_of_day_hours: f32,
    pub light_mode: LightMode,
    pub water: [f32; SECTOR_COUNT],
    pub showers: [f32; SECTOR_COUNT],
    pub max_water: f32,
    pub camera_mode: Camera3dMode,
    pub orbit_yaw_rad: f32,
    pub orbit_pitch_rad: f32,
    pub orbit_distance_m: f32,
    pub cam_drag_yaw_rad: f32,
    pub cam_drag_pitch_rad: f32,
    pub cam_zoom_scale: f32,
    /// Viewport logical fraction occupied by the 3D stage (left edge .. right edge).
    /// When the Pit Wall drawer is collapsed this is `[0.0, 1.0]`.
    pub stage_x_range: [f32; 2],
    pub cars: Vec<CarSnapshot3d>,
    pub player_index: usize,
    pub skids: Vec<Skid3d>,
    pub particles: Vec<Particle3d>,
    pub gantry_red_mask: i32,
    pub gantry_green: bool,
    /// Optional garage preview car model ID when in `Camera3dMode::GarageShowroom`.
    pub showroom_car_index: usize,
    pub garage_motion: Option<crate::garage::GarageMotion>,
    pub showroom_scene_id: Option<String>,
}

impl Default for RenderSnapshot3d {
    fn default() -> Self {
        Self {
            route_id: "dijon-prenois".to_string(),
            city_id: None,
            is_dijon: true,
            snapshot_seq: 0,
            race_time_s: 0.0,
            dt_s: 1.0 / 60.0,
            time_of_day_hours: 14.5,
            light_mode: LightMode::Day,
            water: [0.0; SECTOR_COUNT],
            showers: [0.0; SECTOR_COUNT],
            max_water: 0.0,
            camera_mode: Camera3dMode::TightChase,
            orbit_yaw_rad: 0.45,
            orbit_pitch_rad: 0.22,
            orbit_distance_m: 6.2,
            cam_drag_yaw_rad: 0.0,
            cam_drag_pitch_rad: 0.0,
            cam_zoom_scale: 1.0,
            stage_x_range: [0.0, 1.0],
            cars: Vec::new(),
            player_index: 0,
            skids: Vec::new(),
            particles: Vec::new(),
            gantry_red_mask: 0,
            gantry_green: true,
            showroom_car_index: 0,
            garage_motion: None,
            showroom_scene_id: None,
        }
    }
}

/// Previous fixed-step pose per car for sub-tick visual interpolation.
#[derive(Debug, Clone, Copy, Default)]
pub struct PrevCarRenderState {
    pub pos_m: Vec3,
    pub heading_rad: f32,
    pub road_pitch_rad: f32,
    pub road_roll_rad: f32,
    pub roll_rad: f32,
    pub pitch_rad: f32,
    pub heave_m: f32,
    pub bike_lean_rad: f32,
    pub speed_mps: f32,
    pub wheel_y_offset_m: [f32; 4],
    pub wheel_steer_rad: [f32; 4],
    pub wheel_camber_rad: [f32; 4],
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_angle_rad(a: f32, b: f32, t: f32) -> f32 {
    let diff =
        (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + diff * t
}

/// Persistent visual-only accumulators (wheel spin angles, brake rotor glow, continuous clock).
#[derive(Debug, Default, Clone)]
pub struct Visual3dTracker {
    pub wheel_spin_rad: [[f32; 4]; 4],
    pub brake_heat: [[f32; 4]; 4],
    pub prev_rpm: [f32; 4],
    pub backfire_timer: [f32; 4],
    pub time_of_day_hours: f32,
    pub auto_time_cycle: bool,
    pub time_cycle_speed_hrs_per_min: f32,
    pub camera_mode: Camera3dMode,
    pub orbit_yaw_rad: f32,
    pub orbit_pitch_rad: f32,
    pub orbit_distance_m: f32,
    pub cam_drag_yaw_rad: f32,
    pub cam_drag_pitch_rad: f32,
    pub cam_zoom_scale: f32,
    pub showroom_scene_id: Option<String>,
    pub slot_paint_index: [usize; 4],
    pub slot_custom_rim: [Option<String>; 4],
    pub slot_custom_wing: [Option<String>; 4],
    pub slot_open_top: [bool; 4],
    pub prev_cars: Vec<PrevCarRenderState>,
    pub prev_sim_tick: u64,
    pub has_prev_state: bool,
    pub snapshot_seq: u64,
    initialized: bool,
}

impl Visual3dTracker {
    pub const DEFAULT_ORBIT_YAW_RAD: f32 = 0.875;
    pub const DEFAULT_ORBIT_PITCH_RAD: f32 = 0.15;
    pub const DEFAULT_ORBIT_DISTANCE_M: f32 = 5.8;

    pub fn new() -> Self {
        Self {
            time_of_day_hours: 22.5,
            auto_time_cycle: true,
            time_cycle_speed_hrs_per_min: 1.5,
            camera_mode: Camera3dMode::TightChase,
            orbit_yaw_rad: Self::DEFAULT_ORBIT_YAW_RAD,
            orbit_pitch_rad: Self::DEFAULT_ORBIT_PITCH_RAD,
            orbit_distance_m: Self::DEFAULT_ORBIT_DISTANCE_M,
            cam_drag_yaw_rad: 0.0,
            cam_drag_pitch_rad: 0.0,
            cam_zoom_scale: 1.0,
            initialized: false,
            ..Default::default()
        }
    }

    pub fn sync_light_preset(&mut self, light: LightMode) {
        self.time_of_day_hours = match light {
            LightMode::Day => 13.5,
            LightMode::Dusk => 18.8,
            LightMode::Night => 23.0,
        };
    }

    /// Rotate the active camera around the car by angular deltas (in radians).
    pub fn apply_camera_rotate_rad(&mut self, dyaw_rad: f32, dpitch_rad: f32) {
        if matches!(
            self.camera_mode,
            Camera3dMode::Orbit | Camera3dMode::GarageShowroom
        ) {
            self.orbit_yaw_rad =
                (self.orbit_yaw_rad + dyaw_rad).rem_euclid(std::f32::consts::TAU);
            self.orbit_pitch_rad = (self.orbit_pitch_rad + dpitch_rad).clamp(0.06, 1.15);
        } else {
            self.cam_drag_yaw_rad += dyaw_rad;
            self.cam_drag_pitch_rad = (self.cam_drag_pitch_rad + dpitch_rad).clamp(-0.35, 0.95);
        }
    }

    /// Rotate the active Lab camera around the car from pointer drag deltas (in logical pixels).
    pub fn apply_camera_drag(&mut self, dx_px: f32, dy_px: f32) {
        self.apply_camera_rotate_rad(dx_px * 0.006, dy_px * 0.005);
    }

    /// Zoom the active Lab camera closer/farther from scroll wheel delta (positive zooms in).
    pub fn apply_camera_zoom(&mut self, scroll_delta: f32) {
        if matches!(
            self.camera_mode,
            Camera3dMode::Orbit | Camera3dMode::GarageShowroom
        ) {
            self.orbit_distance_m = (self.orbit_distance_m - scroll_delta * 0.45).clamp(2.4, 22.0);
        } else {
            self.cam_zoom_scale = (self.cam_zoom_scale - scroll_delta * 0.08).clamp(0.45, 2.8);
        }
    }

    /// Clear accumulated per-mode camera drag offsets when cycling views.
    pub fn reset_camera_drag(&mut self) {
        self.cam_drag_yaw_rad = 0.0;
        self.cam_drag_pitch_rad = 0.0;
        self.cam_zoom_scale = 1.0;
    }

    /// Reset both per-mode drag/zoom offsets and orbit camera framing to defaults.
    pub fn reset_camera(&mut self) {
        self.reset_camera_drag();
        self.orbit_yaw_rad = Self::DEFAULT_ORBIT_YAW_RAD;
        self.orbit_pitch_rad = Self::DEFAULT_ORBIT_PITCH_RAD;
        self.orbit_distance_m = Self::DEFAULT_ORBIT_DISTANCE_M;
    }

    /// Invalidate sub-tick interpolation history on teleports, resets, scenario switches, or tab changes.
    pub fn snap_interpolation(&mut self) {
        self.has_prev_state = false;
        self.prev_cars.clear();
        self.prev_sim_tick = 0;
    }

    fn compute_wheel_y_offset(
        sim: &WeekendSim,
        car: &frankenrace_sim::CarState,
        ride_height_m: f32,
        sim_i: usize,
    ) -> f32 {
        let jounce_max = (ride_height_m * 0.55).clamp(0.035, 0.085);
        let droop_max = (ride_height_m * 0.48).clamp(0.035, 0.065);
        let road_h = if sim.world_collider.is_some() {
            car.wheel_road_heights_m[sim_i] as f32
        } else {
            0.0
        };
        let airborne_droop = if car.dynamics.wheels[sim_i].load_n <= 1.0 {
            ((-car.dynamics.attitude.heave_m as f32).max(0.0) * 0.5).min(droop_max)
        } else {
            0.0
        };
        (road_h - airborne_droop).clamp(-droop_max, jounce_max)
    }

    /// Capture the current fixed physics state right before `sim.step_fixed(...)` for smooth
    /// sub-tick visual interpolation across fixed 120 Hz steps and 60 Hz display refresh.
    pub fn record_fixed_step(&mut self, sim: &WeekendSim) {
        let route = sim.active_route();
        self.prev_sim_tick = sim.lab.sim_tick;
        self.prev_cars.clear();
        self.prev_cars.reserve(sim.cars.len());
        for car in &sim.cars {
            let gear = sim.effective_running_gear(car.name);
            let (elev_m, road_pitch_rad, road_roll_rad) = if sim.world_collider.is_some() {
                (
                    car.elev_m as f32,
                    car.road_pitch_rad as f32,
                    car.road_roll_rad as f32,
                )
            } else {
                let (e, g) = route.elevation_and_grade_at(car.s).unwrap_or((0.0, 0.0));
                (e as f32, g.atan() as f32, 0.0)
            };
            let pos_m = Vec3::new(
                (car.x / WORLD_UNITS_PER_METER) as f32,
                elev_m,
                (car.y / WORLD_UNITS_PER_METER) as f32,
            );
            let ride_height_m = gear
                .suspension
                .as_ref()
                .map_or(0.13, |s| 0.5 * (s.ride_height_front_m + s.ride_height_rear_m))
                as f32;
            let mut wheel_y_offset_m = [0.0f32; 4];
            let mut wheel_steer_rad = [0.0f32; 4];
            let mut wheel_camber_rad = [0.0f32; 4];
            for w_i in 0..4 {
                let sim_i = SIM_FOR_RENDER_WHEEL[w_i];
                wheel_y_offset_m[w_i] = Self::compute_wheel_y_offset(sim, car, ride_height_m, sim_i);
                wheel_steer_rad[w_i] = car.dynamics.wheels[sim_i].steer_rad as f32;
                wheel_camber_rad[w_i] = car.dynamics.wheels[sim_i].camber_rad as f32;
            }
            self.prev_cars.push(PrevCarRenderState {
                pos_m,
                heading_rad: car.angle as f32,
                road_pitch_rad,
                road_roll_rad,
                roll_rad: car.dynamics.attitude.roll_rad as f32,
                pitch_rad: car.dynamics.attitude.pitch_rad as f32,
                heave_m: car.dynamics.attitude.heave_m as f32,
                bike_lean_rad: car.dynamics.lean_rad as f32,
                speed_mps: (car.speed / WORLD_UNITS_PER_METER) as f32,
                wheel_y_offset_m,
                wheel_steer_rad,
                wheel_camber_rad,
            });
        }
        self.has_prev_state = true;
    }

    pub fn build_snapshot(
        &mut self,
        sim: &WeekendSim,
        dt_s: f32,
        stage_x_range: [f32; 2],
        showroom_slot: Option<usize>,
    ) -> RenderSnapshot3d {
        self.build_snapshot_interpolated(sim, dt_s, 1.0, stage_x_range, showroom_slot)
    }

    pub fn build_snapshot_interpolated(
        &mut self,
        sim: &WeekendSim,
        dt_s: f32,
        alpha: f32,
        stage_x_range: [f32; 2],
        showroom_slot: Option<usize>,
    ) -> RenderSnapshot3d {
        if !self.initialized {
            self.sync_light_preset(sim.light);
            self.initialized = true;
        } else if self.auto_time_cycle && dt_s > 0.0 && dt_s < 0.25 {
            self.time_of_day_hours =
                (self.time_of_day_hours + dt_s * (self.time_cycle_speed_hrs_per_min / 60.0))
                    .rem_euclid(24.0);
        }

        let route = sim.active_route();
        let city_id = sim.active_city().map(|c| c.id.clone());
        let scale = WORLD_UNITS_PER_METER as f32;

        let mut cars = Vec::with_capacity(sim.cars.len());
        let mut player_index = 0;

        // The Lab can have only the player on track. Borrow that position for an
        // absent entrant's preview without changing the live car or the lineup.
        let preview = showroom_slot
            .and_then(|slot| frankenrace_sim::ROSTER.get(slot).copied())
            .filter(|name| !sim.cars.iter().any(|car| car.name == *name));
        for (idx, car) in sim.cars.iter().enumerate() {
            if car.is_player {
                player_index = idx;
            }
            let driver = if car.is_player {
                preview.unwrap_or(car.name)
            } else {
                car.name
            };
            let spec = sim.car_model_for(driver);
            let gear = sim.effective_running_gear(driver);
            let slot = frankenrace_sim::roster_slot(driver).min(3);

            let can_interp = self.has_prev_state
                && self.prev_cars.len() == sim.cars.len()
                && (!sim.is_lab_mode() || sim.lab.sim_tick >= self.prev_sim_tick);
            let prev_car = can_interp.then(|| self.prev_cars[idx]);
            let t = alpha.clamp(0.0, 1.0);

            let (curr_elev_m, curr_road_pitch_rad, curr_road_roll_rad) =
                if sim.world_collider.is_some() {
                    (
                        car.elev_m as f32,
                        car.road_pitch_rad as f32,
                        car.road_roll_rad as f32,
                    )
                } else {
                    let (e, g) = route.elevation_and_grade_at(car.s).unwrap_or((0.0, 0.0));
                    (e as f32, g.atan() as f32, 0.0)
                };
            let curr_pos_m = Vec3::new(
                (car.x / WORLD_UNITS_PER_METER) as f32,
                curr_elev_m,
                (car.y / WORLD_UNITS_PER_METER) as f32,
            );
            let same_spot = prev_car.is_some_and(|p| (curr_pos_m - p.pos_m).length_squared() <= 4.0);
            let (pos_m, heading_rad, road_pitch_rad, road_roll_rad, roll_rad, pitch_rad, heave_m, bike_lean_rad, speed_mps) =
                if let Some(p) = prev_car.filter(|_| same_spot && t < 1.0) {
                    (
                        p.pos_m.lerp(curr_pos_m, t),
                        lerp_angle_rad(p.heading_rad, car.angle as f32, t),
                        lerp_f32(p.road_pitch_rad, curr_road_pitch_rad, t),
                        lerp_f32(p.road_roll_rad, curr_road_roll_rad, t),
                        lerp_f32(p.roll_rad, car.dynamics.attitude.roll_rad as f32, t),
                        lerp_f32(p.pitch_rad, car.dynamics.attitude.pitch_rad as f32, t),
                        lerp_f32(p.heave_m, car.dynamics.attitude.heave_m as f32, t),
                        lerp_f32(p.bike_lean_rad, car.dynamics.lean_rad as f32, t),
                        lerp_f32(p.speed_mps, (car.speed / WORLD_UNITS_PER_METER) as f32, t),
                    )
                } else {
                    (
                        curr_pos_m,
                        car.angle as f32,
                        curr_road_pitch_rad,
                        curr_road_roll_rad,
                        car.dynamics.attitude.roll_rad as f32,
                        car.dynamics.attitude.pitch_rad as f32,
                        car.dynamics.attitude.heave_m as f32,
                        car.dynamics.lean_rad as f32,
                        (car.speed / WORLD_UNITS_PER_METER) as f32,
                    )
                };

            let wheel_positions = frankenrace_sim::chassis_suspension::wheel_body_positions(
                gear.wheelbase_m,
                gear.front_weight,
                gear.effective_front_track_m(),
                gear.rear_track_m.max(0.5),
            );
            let tires = gear.effective_tires();
            let radii = tires.wheel_radii();

            let rpm_norm = (car.dynamics.rpm / gear.redline_rpm.max(1000.0)).clamp(0.0, 1.0) as f32;
            let rpm_drop = self.prev_rpm[slot] - rpm_norm;
            self.prev_rpm[slot] = rpm_norm;
            if rpm_drop > 0.09 && car.speed > 40.0 {
                self.backfire_timer[slot] = 0.22;
            } else {
                self.backfire_timer[slot] = (self.backfire_timer[slot] - dt_s).max(0.0);
            }

            let ride_height_m = gear
                .suspension
                .as_ref()
                .map_or(0.13, |s| 0.5 * (s.ride_height_front_m + s.ride_height_rear_m))
                as f32;
            let mut wheels = [WheelSnapshot3d::default(); 4];
            for w_i in 0..4 {
                let sim_i = SIM_FOR_RENDER_WHEEL[w_i];
                let w = car.dynamics.wheels[sim_i];
                let omega = if gear.is_motorcycle {
                    (car.speed / WORLD_UNITS_PER_METER) / radii[sim_i].max(0.15)
                } else {
                    w.omega_rad_s
                };
                self.wheel_spin_rad[slot][w_i] =
                    (self.wheel_spin_rad[slot][w_i] + omega as f32 * dt_s)
                        .rem_euclid(std::f32::consts::TAU);

                // Brake rotor thermal glow accumulates under hard high-speed braking and cools by airflow.
                let heat_gain = if car.brake > 0.15 {
                    car.brake as f32 * (car.speed as f32 / scale / 45.0).clamp(0.0, 1.5) * 1.4
                } else {
                    0.0
                };
                let cool = (0.35 + (car.speed as f32 / scale) * 0.015) * self.brake_heat[slot][w_i];
                self.brake_heat[slot][w_i] =
                    (self.brake_heat[slot][w_i] + (heat_gain - cool) * dt_s).clamp(0.0, 1.0);

                let curr_wheel_y = Self::compute_wheel_y_offset(sim, car, ride_height_m, sim_i);
                let (wheel_y_offset_m, steer_rad, camber_rad) =
                    if let Some(p) = prev_car.filter(|_| same_spot && t < 1.0) {
                        (
                            lerp_f32(p.wheel_y_offset_m[w_i], curr_wheel_y, t),
                            lerp_f32(p.wheel_steer_rad[w_i], w.steer_rad as f32, t),
                            lerp_f32(p.wheel_camber_rad[w_i], w.camber_rad as f32, t),
                        )
                    } else {
                        (curr_wheel_y, w.steer_rad as f32, w.camber_rad as f32)
                    };

                wheels[w_i] = WheelSnapshot3d {
                    body_offset_m: [
                        wheel_positions[sim_i][0] as f32,
                        wheel_positions[sim_i][1] as f32,
                    ],
                    wheel_y_offset_m,
                    radius_m: radii[sim_i] as f32,
                    width_m: if w_i < 2 {
                        tires.front_width_m as f32
                    } else {
                        tires.rear_width_m as f32
                    },
                    steer_rad,
                    camber_rad,
                    spin_rad: self.wheel_spin_rad[slot][w_i],
                    temp_c: w.temp_c as f32,
                    brake_heat: self.brake_heat[slot][w_i],
                    locked: w.locked,
                    abs_active: w.abs_active,
                    on_grass: w.on_grass,
                    on_curb: w.on_curb,
                };
            }

            let active_wing_deploy = if gear.active_wing_rear_area_m2 > 0.0 {
                ((speed_mps - 24.0) / 14.0).clamp(0.0, 1.0)
            } else {
                0.0
            };

            cars.push(CarSnapshot3d {
                name: driver,
                model_id: spec.id.clone(),
                vehicle_class: spec.vehicle_class.clone(),
                is_player: car.is_player,
                is_motorcycle: gear.is_motorcycle,
                accent_rgb: parse_hex_rgb(&spec.accent_hex),
                pos_m,
                heading_rad,
                road_pitch_rad,
                road_roll_rad,
                roll_rad,
                pitch_rad,
                heave_m,
                bike_lean_rad,
                speed_mps,
                rpm_norm,
                throttle: car.throttle as f32,
                brake: car.brake as f32,
                braking_visual: car.braking_visual,
                reverse: car.dynamics.reverse_selected,
                turbo_boost: car.dynamics.turbo_boost as f32,
                active_wing_deploy,
                backfire_intensity: (self.backfire_timer[slot] / 0.22).clamp(0.0, 1.0),
                length_m: gear.length_m as f32,
                width_m: gear.width_m as f32,
                height_m: gear.effective_height_m() as f32,
                wheelbase_m: gear.wheelbase_m as f32,
                front_weight: gear.front_weight as f32,
                front_overhang_fraction: gear.front_overhang_fraction.unwrap_or(0.48) as f32,
                front_track_m: gear.effective_front_track_m() as f32,
                rear_track_m: gear.rear_track_m.max(0.5) as f32,
                cg_height_m: gear.operating_cg_height_m() as f32,
                body_center_offset_m: gear.body_center_offset_m() as f32,
                wheels,
                paint_index: self.slot_paint_index[slot],
                custom_rim_id: self.slot_custom_rim[slot].clone(),
                custom_wing_id: self.slot_custom_wing[slot].clone(),
                open_top: self.slot_open_top[slot],
            });
        }

        // Project skids & particles to 3D meters using nearest car/route elevation.
        let player_elev = cars
            .get(player_index)
            .map_or(0.0, |c| c.pos_m.y);
        let skids = sim
            .fx
            .skids
            .iter()
            .enumerate()
            .filter(|(_, s)| s.alpha > 0.02)
            .map(|(idx, s)| {
                let elev = sim
                    .fx
                    .skid_elevs
                    .get(idx)
                    .copied()
                    .unwrap_or(player_elev);
                let p0 = Vec3::new(s.x1 / scale, elev + 0.025, s.y1 / scale);
                let p1 = Vec3::new(s.x2 / scale, elev + 0.025, s.y2 / scale);
                Skid3d {
                    p0,
                    p1,
                    alpha: s.alpha,
                }
            })
            .collect();

        let particles = sim
            .fx
            .particles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.life > 0.0)
            .map(|(idx, p)| {
                let frac = (p.life / p.max_life.max(1e-3)).clamp(0.0, 1.0);
                let age = 1.0 - frac;
                let color_id = p.color_id.round().max(0.0) as u32;
                let base_elev = sim
                    .fx
                    .particle_elevs
                    .get(idx)
                    .copied()
                    .unwrap_or(player_elev);
                // Keep tire smoke/spray close to the road surface so puffs trail behind wheels
                // instead of hovering above the rear spoiler like floating bokeh circles.
                let rise = if color_id == 2 {
                    age * 0.34
                } else {
                    age * 0.48
                };
                Particle3d {
                    pos: Vec3::new(p.x / scale, base_elev + 0.14 + rise, p.y / scale),
                    vel: Vec3::new(p.vx / scale, 0.28, p.vy / scale),
                    size_m: (p.size / scale).clamp(0.12, 0.42),
                    alpha: frac,
                    color_id,
                    seed: ((idx as f32 * 0.371) + p.max_life * 11.3).fract(),
                }
            })
            .collect();

        let mut water = [0.0f32; SECTOR_COUNT];
        let mut showers = [0.0f32; SECTOR_COUNT];
        for i in 0..SECTOR_COUNT {
            water[i] = sim.water[i] as f32;
            showers[i] = sim.showers[i] as f32;
        }

        let camera_mode = if showroom_slot.is_some() {
            Camera3dMode::GarageShowroom
        } else {
            self.camera_mode
        };
        let showroom_car_index = showroom_slot
            .and_then(|slot| {
                let name = frankenrace_sim::ROSTER.get(slot)?;
                cars.iter().position(|c| c.name == *name)
            })
            .unwrap_or(player_index);

        let _player_sec = sim
            .cars
            .get(player_index)
            .map_or(0, |c| sector_of(c.s));

        self.snapshot_seq = self.snapshot_seq.wrapping_add(1);
        RenderSnapshot3d {
            route_id: sim.active_route_id.clone(),
            city_id,
            is_dijon: sim.is_dijon(),
            snapshot_seq: self.snapshot_seq,
            race_time_s: sim.race_time,
            dt_s,
            time_of_day_hours: self.time_of_day_hours,
            light_mode: sim.light,
            water,
            showers,
            max_water: sim.max_water as f32,
            camera_mode,
            orbit_yaw_rad: self.orbit_yaw_rad,
            orbit_pitch_rad: self.orbit_pitch_rad,
            orbit_distance_m: self.orbit_distance_m,
            cam_drag_yaw_rad: self.cam_drag_yaw_rad,
            cam_drag_pitch_rad: self.cam_drag_pitch_rad,
            cam_zoom_scale: self.cam_zoom_scale,
            stage_x_range,
            cars,
            player_index,
            skids,
            particles,
            gantry_red_mask: sim.red_mask,
            gantry_green: sim.green,
            showroom_car_index,
            garage_motion: None,
            showroom_scene_id: self.showroom_scene_id.clone(),
        }
    }
}

pub fn parse_hex_rgb(hex: &str) -> [f32; 3] {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        )
    {
        return [
            (f32::from(r) / 255.0).powf(2.2),
            (f32::from(g) / 255.0).powf(2.2),
            (f32::from(b) / 255.0).powf(2.2),
        ];
    }
    [0.58, 0.04, 0.07]
}

/// Shared state bridge connecting `AppState` (Xilem UI thread) and `FrankenraceRenderer` (Masonry render pass).
pub struct Stage3dBridge {
    pub latest: RenderSnapshot3d,
    pub wet_shader_invocations: u64,
    pub capture_encoder: Option<Arc<Mutex<crate::lab_capture::LabVideoEncoder>>>,
    pub capture_sim_tick: u64,
    pub capture_render_frame: u64,
    pub capture_marker_pending: bool,
    pub last_camera_pose: ([f32; 3], [f32; 3], f32),
}

impl Default for Stage3dBridge {
    fn default() -> Self {
        Self {
            latest: RenderSnapshot3d::default(),
            wet_shader_invocations: 0,
            capture_encoder: None,
            capture_sim_tick: 0,
            capture_render_frame: 0,
            capture_marker_pending: false,
            last_camera_pose: ([0.0, 4.0, 10.0], [0.0, 1.0, 0.0], 58.0),
        }
    }
}

pub type SharedStage3d = Arc<Mutex<Stage3dBridge>>;

pub fn shared_stage_3d() -> SharedStage3d {
    static GLOBAL: OnceLock<SharedStage3d> = OnceLock::new();
    Arc::clone(GLOBAL.get_or_init(|| Arc::new(Mutex::new(Stage3dBridge::default()))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    #[test]
    fn garage_previews_absent_rivals_without_replacing_the_lab_player() {
        let mut sim = WeekendSim::new(true).expect("sim");
        sim.enter_lab_mode();
        let mut tracker = Visual3dTracker::new();
        let initial = sim.car_model_for("YOU").id.clone();
        for (slot, name) in frankenrace_sim::ROSTER.iter().enumerate() {
            tracker.slot_paint_index[slot] = slot + 1;
            let snap = tracker.build_snapshot(&sim, 0., [0., 1.], Some(slot));
            let subject = &snap.cars[snap.showroom_car_index];
            assert_eq!(subject.name, *name);
            assert_eq!(subject.model_id, sim.car_model_for(name).id);
            assert_eq!(subject.paint_index, slot + 1);
        }
        let snap = tracker.build_snapshot(&sim, 0., [0., 1.], None);
        assert_eq!(snap.cars[snap.player_index].model_id, initial);
        assert_eq!(sim.player().name, "YOU");
    }

    #[test]
    fn coordinate_basis_matches_sim_heading_dive_and_roll_conventions() {
        let mut car = CarSnapshot3d {
            name: "YOU",
            model_id: "test".into(),
            vehicle_class: "Sports".into(),
            is_player: true,
            is_motorcycle: false,
            accent_rgb: [0.6, 0.05, 0.07],
            pos_m: Vec3::ZERO,
            heading_rad: 0.0,
            road_pitch_rad: 0.0,
            road_roll_rad: 0.0,
            roll_rad: 0.0,
            pitch_rad: 0.10, // braking dive -> nose dips down (-Y)
            heave_m: 0.0,
            bike_lean_rad: 0.0,
            speed_mps: 20.0,
            rpm_norm: 0.5,
            throttle: 0.0,
            brake: 1.0,
            braking_visual: true,
            reverse: false,
            turbo_boost: 0.0,
            active_wing_deploy: 0.0,
            backfire_intensity: 0.0,
            length_m: 4.4,
            width_m: 1.8,
            height_m: 1.3,
            wheelbase_m: 2.6,
            front_weight: 0.52,
            front_overhang_fraction: 0.48,
            front_track_m: 1.55,
            rear_track_m: 1.55,
            cg_height_m: 0.48,
            body_center_offset_m: 0.0,
            wheels: [WheelSnapshot3d::default(); 4],
            paint_index: 0,
            custom_rim_id: None,
            custom_wing_id: None,
            open_top: false,
        };
        let nose = car.body_matrix() * Vec4::new(2.0, 0.5, 0.0, 1.0);
        assert!(nose.y < 0.5, "braking dive (+pitch_rad) must lower the nose: {}", nose.y);

        // Turning right (+heading_rad increasing -> +roll_rad) must lean the roof left (-Z).
        car.pitch_rad = 0.0;
        car.roll_rad = 0.10;
        let roof = car.body_matrix() * Vec4::new(0.0, 1.2, 0.0, 1.0);
        assert!(roof.z < 0.0, "right turn (+roll_rad) must lean roof toward outside (-Z): {}", roof.z);
    }

    #[test]
    fn sim_wheel_remap_aligns_render_sides_and_motorcycle_lean_pivots_at_ground() {
        assert_eq!(SIM_FOR_RENDER_WHEEL, [1, 0, 3, 2]);
        let mut bike = CarSnapshot3d {
            name: "YOU",
            model_id: "bike".into(),
            vehicle_class: "Superbike".into(),
            is_player: true,
            is_motorcycle: true,
            accent_rgb: [0.2, 0.4, 0.9],
            pos_m: Vec3::ZERO,
            heading_rad: 0.0,
            road_pitch_rad: 0.0,
            road_roll_rad: 0.05,
            roll_rad: 0.0,
            pitch_rad: 0.0,
            heave_m: 0.0,
            bike_lean_rad: 0.35,
            speed_mps: 30.0,
            rpm_norm: 0.6,
            throttle: 0.5,
            brake: 0.0,
            braking_visual: false,
            reverse: false,
            turbo_boost: 0.0,
            active_wing_deploy: 0.0,
            backfire_intensity: 0.0,
            length_m: 2.1,
            width_m: 0.72,
            height_m: 1.15,
            wheelbase_m: 1.42,
            front_weight: 0.5,
            front_overhang_fraction: 0.3,
            front_track_m: 0.2,
            rear_track_m: 0.2,
            cg_height_m: 0.58,
            body_center_offset_m: 0.0,
            wheels: [WheelSnapshot3d::default(); 4],
            paint_index: 0,
            custom_rim_id: None,
            custom_wing_id: None,
            open_top: false,
        };
        let contact = bike.body_matrix() * Vec4::new(0.0, 0.0, 0.0, 1.0);
        assert!(contact.z.abs() < 1e-5 && contact.y.abs() < 1e-5, "bike contact patch must stay anchored at ground: {contact:?}");
        let top = bike.body_matrix() * Vec4::new(0.0, 1.0, 0.0, 1.0);
        assert!(top.z > 0.0, "positive bike lean (+Z right turn) must tilt +Y into +Z: {top:?}");
        let w_top = bike.wheel_base_matrix() * Vec4::new(0.0, 1.0, 0.0, 1.0);
        assert!((w_top.z - top.z).abs() < 1e-5, "bike wheel frame must match body lean");
        bike.is_motorcycle = false;
        let car_w_top = bike.wheel_base_matrix() * Vec4::new(0.0, 1.0, 0.0, 1.0);
        let car_g_top = bike.ground_matrix() * Vec4::new(0.0, 1.0, 0.0, 1.0);
        assert!((car_w_top - car_g_top).length() < 1e-5);
    }

    #[test]
    fn subtick_interpolation_lerps_position_heading_shortest_arc_and_wheels() {
        let mut sim = WeekendSim::new(true).expect("sim");
        assert!(sim.set_track(frankenrace_sim::PROVING_GROUND_ROUTE_ID));
        sim.enter_lab_mode();
        let mut tracker = Visual3dTracker::new();
        tracker.record_fixed_step(&sim);
        tracker.prev_cars[0].pos_m = Vec3::new(0.0, 1.0, 0.0);
        tracker.prev_cars[0].heading_rad = std::f32::consts::PI - 0.10;
        tracker.prev_cars[0].wheel_y_offset_m = [0.0, -0.02, 0.0, 0.0];

        // Move sim car slightly across +/-PI seam (+0.20 rad -> -PI + 0.10).
        let scale = WORLD_UNITS_PER_METER;
        {
            let car = &mut sim.cars[0];
            car.x = 1.6 * scale;
            car.y = 0.0;
            car.elev_m = 1.4;
            car.angle = (-std::f32::consts::PI + 0.10) as f64;
            car.wheel_road_heights_m = [0.06, 0.0, 0.0, 0.0];
        }
        let snap = tracker.build_snapshot_interpolated(&sim, 1.0 / 60.0, 0.5, [0.0, 1.0], None);
        let c = &snap.cars[0];
        assert!((c.pos_m.x - 0.8).abs() < 1e-4, "expected x lerp ~0.8, got {}", c.pos_m.x);
        assert!((c.pos_m.y - 1.2).abs() < 1e-4, "expected y lerp ~1.2, got {}", c.pos_m.y);
        // Midpoint of (+PI - 0.1) -> (-PI + 0.1) shortest arc is +/-PI.
        assert!(c.heading_rad.abs() > 3.10, "expected shortest-arc crossing near PI, got {}", c.heading_rad);
        // Render wheel 1 (FR) maps from sim wheel 0 (+0.06 m).
        assert!((c.wheels[1].wheel_y_offset_m - 0.02).abs() < 1e-4, "expected lerped wheel_y 0.02, got {}", c.wheels[1].wheel_y_offset_m);

        tracker.snap_interpolation();
        let snap_snapped = tracker.build_snapshot_interpolated(&sim, 1.0 / 60.0, 0.25, [0.0, 1.0], None);
        assert!((snap_snapped.cars[0].pos_m.x - 1.6).abs() < 1e-4, "snapped interpolation must jump immediately to current pos");
    }

    #[test]
    fn wheel_y_offset_caps_twist_ditch_droop_proportionally_to_ride_height() {
        let mut sim = WeekendSim::new(true).expect("sim");
        assert!(sim.set_track(frankenrace_sim::PROVING_GROUND_ROUTE_ID));
        sim.enter_lab_mode();
        sim.cars[0].wheel_road_heights_m = [0.14, -0.14, -0.14, 0.14];
        let mut tracker = Visual3dTracker::new();
        let snap = tracker.build_snapshot(&sim, 1.0 / 60.0, [0.0, 1.0], None);
        // Render slots: 0=FL(sim 1), 1=FR(sim 0), 2=RL(sim 3), 3=RR(sim 2).
        assert!(
            snap.cars[0].wheels[3].wheel_y_offset_m >= -0.065 - 1e-5,
            "droop offset must stay bounded <= 65 mm, got {}",
            snap.cars[0].wheels[3].wheel_y_offset_m
        );
        assert!(
            snap.cars[0].wheels[1].wheel_y_offset_m <= 0.085 + 1e-5,
            "jounce offset must stay bounded <= 85 mm, got {}",
            snap.cars[0].wheels[1].wheel_y_offset_m
        );
    }
}

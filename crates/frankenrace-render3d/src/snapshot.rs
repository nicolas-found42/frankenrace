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

#[derive(Debug, Clone, Copy, Default)]
pub struct WheelSnapshot3d {
    /// Body-local offset in meters: `[forward_m, right_m]` (sim `+wy` = 3D right).
    pub body_offset_m: [f32; 2],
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
    /// heading and road slope, with dynamic body roll/pitch/heave applied around CG.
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
        // Motorcycles lean INTO the turn (+Z), so `+bike_lean_rad`.
        let net_roll = if self.is_motorcycle {
            self.bike_lean_rad
        } else {
            self.road_roll_rad - self.roll_rad
        };

        let base_rot = Mat4::from_cols(
            fwd.extend(0.0),
            up.extend(0.0),
            right.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        let pivot_y = self.cg_height_m.clamp(0.25, 0.9);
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
    pub showroom_scene_id: Option<String>,
}

impl Default for RenderSnapshot3d {
    fn default() -> Self {
        Self {
            route_id: "dijon-prenois".to_string(),
            city_id: None,
            is_dijon: true,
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
            stage_x_range: [0.0, 1.0],
            cars: Vec::new(),
            player_index: 0,
            skids: Vec::new(),
            particles: Vec::new(),
            gantry_red_mask: 0,
            gantry_green: true,
            showroom_car_index: 0,
            showroom_scene_id: None,
        }
    }
}

/// Persistent visual-only accumulators (wheel spin angles, brake rotor glow, continuous clock).
#[derive(Debug, Default)]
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
    pub showroom_scene_id: Option<String>,
    pub slot_paint_index: [usize; 4],
    pub slot_custom_rim: [Option<String>; 4],
    pub slot_custom_wing: [Option<String>; 4],
    pub slot_open_top: [bool; 4],
    initialized: bool,
}

impl Visual3dTracker {
    pub fn new() -> Self {
        Self {
            time_of_day_hours: 22.5,
            auto_time_cycle: true,
            time_cycle_speed_hrs_per_min: 1.5,
            camera_mode: Camera3dMode::TightChase,
            orbit_yaw_rad: 0.55,
            orbit_pitch_rad: 0.22,
            orbit_distance_m: 5.8,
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

    pub fn build_snapshot(
        &mut self,
        sim: &WeekendSim,
        dt_s: f32,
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

        for (idx, car) in sim.cars.iter().enumerate() {
            if car.is_player {
                player_index = idx;
            }
            let spec = sim.car_model_for(car.name);
            let gear = sim.effective_running_gear(car.name);
            let slot = frankenrace_sim::roster_slot(car.name).min(3);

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

            let mut wheels = [WheelSnapshot3d::default(); 4];
            for w_i in 0..4 {
                let w = car.dynamics.wheels[w_i];
                let omega = if gear.is_motorcycle {
                    (car.speed / WORLD_UNITS_PER_METER) / radii[w_i].max(0.15)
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

                wheels[w_i] = WheelSnapshot3d {
                    body_offset_m: [wheel_positions[w_i][0] as f32, wheel_positions[w_i][1] as f32],
                    radius_m: radii[w_i] as f32,
                    width_m: if w_i < 2 {
                        tires.front_width_m as f32
                    } else {
                        tires.rear_width_m as f32
                    },
                    steer_rad: w.steer_rad as f32,
                    camber_rad: w.camber_rad as f32,
                    spin_rad: self.wheel_spin_rad[slot][w_i],
                    temp_c: w.temp_c as f32,
                    brake_heat: self.brake_heat[slot][w_i],
                    locked: w.locked,
                    abs_active: w.abs_active,
                    on_grass: w.on_grass,
                    on_curb: w.on_curb,
                };
            }

            let speed_mps = (car.speed / WORLD_UNITS_PER_METER) as f32;
            let active_wing_deploy = if gear.active_wing_rear_area_m2 > 0.0 {
                ((speed_mps - 24.0) / 14.0).clamp(0.0, 1.0)
            } else {
                0.0
            };

            cars.push(CarSnapshot3d {
                name: car.name,
                model_id: spec.id.clone(),
                vehicle_class: spec.vehicle_class.clone(),
                is_player: car.is_player,
                is_motorcycle: gear.is_motorcycle,
                accent_rgb: parse_hex_rgb(&spec.accent_hex),
                pos_m,
                heading_rad: car.angle as f32,
                road_pitch_rad,
                road_roll_rad,
                roll_rad: car.dynamics.attitude.roll_rad as f32,
                pitch_rad: car.dynamics.attitude.pitch_rad as f32,
                heave_m: car.dynamics.attitude.heave_m as f32,
                bike_lean_rad: car.dynamics.lean_rad as f32,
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
            .filter(|s| s.alpha > 0.02)
            .map(|s| {
                let p0 = Vec3::new(s.x1 / scale, player_elev + 0.025, s.y1 / scale);
                let p1 = Vec3::new(s.x2 / scale, player_elev + 0.025, s.y2 / scale);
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
                // Keep tire smoke/spray close to the road surface so puffs trail behind wheels
                // instead of hovering above the rear spoiler like floating bokeh circles.
                let rise = if color_id == 2 {
                    age * 0.34
                } else {
                    age * 0.48
                };
                Particle3d {
                    pos: Vec3::new(p.x / scale, player_elev + 0.14 + rise, p.y / scale),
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

        RenderSnapshot3d {
            route_id: sim.active_route_id.clone(),
            city_id,
            is_dijon: sim.is_dijon(),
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
            stage_x_range,
            cars,
            player_index,
            skids,
            particles,
            gantry_red_mask: sim.red_mask,
            gantry_green: sim.green,
            showroom_car_index,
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
}

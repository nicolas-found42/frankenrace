//! Full 3D camera rig (Tight/Far Chase, Bonnet, Bumper, Orbit/Photo, Broadcast, Garage Showroom)
//! with damped heading lag, speed-reactive FOV, and optional BVH wall/bridge collision.

use glam::{Mat4, Vec3};

use crate::snapshot::{Camera3dMode, RenderSnapshot3d};

#[derive(Debug, Clone, Copy)]
pub struct Camera3dState {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y_rad: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera3dState {
    fn default() -> Self {
        Self {
            eye: Vec3::new(0.0, 4.0, 10.0),
            target: Vec3::new(0.0, 1.0, 0.0),
            up: Vec3::Y,
            fov_y_rad: 58.0_f32.to_radians(),
            near: 0.15,
            far: 2400.0,
        }
    }
}

impl Camera3dState {
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye, self.target, self.up)
    }

    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov_y_rad, aspect.max(0.1), self.near, self.far)
    }
}

pub struct CameraRig3d {
    smoothed_heading: f32,
    smoothed_eye: Vec3,
    smoothed_target: Vec3,
    smoothed_fov_deg: f32,
    snapped: bool,
    last_route: String,
    last_mode: Camera3dMode,
}

impl Default for CameraRig3d {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraRig3d {
    pub fn new() -> Self {
        Self {
            smoothed_heading: 0.0,
            smoothed_eye: Vec3::new(-8.0, 3.0, 0.0),
            smoothed_target: Vec3::ZERO,
            smoothed_fov_deg: 58.0,
            snapped: false,
            last_route: String::new(),
            last_mode: Camera3dMode::TightChase,
        }
    }

    pub fn snap_next(&mut self) {
        self.snapped = false;
    }

    /// Updates camera pose and optionally pulls `eye` forward via `collide_ray(origin, desired) -> hit_t`.
    pub fn update<F>(&mut self, snap: &RenderSnapshot3d, collide_ray: F) -> Camera3dState
    where
        F: Fn(Vec3, Vec3) -> Option<f32>,
    {
        let focus_idx = if snap.camera_mode == Camera3dMode::GarageShowroom {
            snap.showroom_car_index
        } else {
            snap.player_index
        };
        let Some(car) = snap.cars.get(focus_idx) else {
            return Camera3dState {
                eye: Vec3::new(0.0, 4.0, 10.0),
                target: Vec3::new(0.0, 1.0, 0.0),
                up: Vec3::Y,
                fov_y_rad: 58.0_f32.to_radians(),
                near: 0.15,
                far: 2400.0,
            };
        };

        let mode_changed = self.last_mode != snap.camera_mode || self.last_route != snap.route_id;
        if mode_changed {
            self.snapped = false;
            self.last_mode = snap.camera_mode;
            self.last_route = snap.route_id.clone();
        }

        let dt = snap.dt_s.clamp(1.0 / 240.0, 0.1);
        let heading_delta = (car.heading_rad - self.smoothed_heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let lag_rate = match snap.camera_mode {
            Camera3dMode::Bonnet | Camera3dMode::Bumper => 24.0,
            Camera3dMode::TightChase => 6.2,
            Camera3dMode::FarChase => 4.8,
            _ => 5.5,
        };
        if !self.snapped {
            self.smoothed_heading = car.heading_rad;
        } else {
            self.smoothed_heading += heading_delta * (1.0 - (-dt * lag_rate).exp());
        }

        let fwd = car.forward_xz();
        let right = car.right_xz();
        let cam_fwd = Vec3::new(self.smoothed_heading.cos(), 0.0, self.smoothed_heading.sin());
        let cam_right = Vec3::new(-self.smoothed_heading.sin(), 0.0, self.smoothed_heading.cos());
        let speed = car.speed_mps;

        let (mut desired_eye, desired_target, target_fov_deg) = match snap.camera_mode {
            Camera3dMode::TightChase => {
                let dist = (5.4 + car.length_m * 0.36).clamp(6.2, 8.2);
                let height = (1.65 + car.height_m * 0.65).clamp(2.1, 2.9);
                let eye = car.pos_m - cam_fwd * dist + Vec3::Y * height + cam_right * 0.25;
                let lead = 3.2 + speed * 0.08;
                let target = car.pos_m + fwd * lead + Vec3::Y * (0.75 + car.height_m * 0.2);
                (eye, target, 56.0 + (speed * 0.22).min(11.0))
            }
            Camera3dMode::FarChase => {
                let dist = (8.2 + car.length_m * 0.45).clamp(9.4, 11.8);
                let height = (2.8 + car.height_m * 0.85).clamp(3.6, 4.8);
                let eye = car.pos_m - cam_fwd * dist + Vec3::Y * height;
                let lead = 4.0 + speed * 0.10;
                let target = car.pos_m + fwd * lead + Vec3::Y * 1.0;
                (eye, target, 58.0 + (speed * 0.18).min(9.0))
            }
            Camera3dMode::Bonnet => {
                let eye = car.pos_m
                    + fwd * (car.length_m * 0.14)
                    + Vec3::Y * (car.height_m * 1.06 + 0.06);
                let target = car.pos_m
                    + fwd * 24.0
                    + Vec3::Y * (car.height_m * 0.92 + car.road_pitch_rad.sin() * 24.0);
                (eye, target, 64.0 + (speed * 0.20).min(10.0))
            }
            Camera3dMode::Bumper => {
                let eye = car.pos_m + fwd * (car.length_m * 0.56 + 0.10) + Vec3::Y * 0.62;
                let target = car.pos_m + fwd * 28.0 + Vec3::Y * (0.62 + car.road_pitch_rad.sin() * 28.0);
                (eye, target, 68.0 + (speed * 0.22).min(11.0))
            }
            Camera3dMode::Orbit | Camera3dMode::GarageShowroom => {
                let yaw = car.heading_rad + snap.orbit_yaw_rad;
                let pitch = snap.orbit_pitch_rad.clamp(0.06, 1.15);
                let dist = snap.orbit_distance_m.clamp(3.4, 18.0);
                let horiz = dist * pitch.cos();
                let eye = car.pos_m
                    + Vec3::new(yaw.cos() * horiz, dist * pitch.sin() + 0.65, yaw.sin() * horiz);
                let target = car.pos_m + Vec3::Y * (car.height_m * 0.48);
                (eye, target, 46.0)
            }
            Camera3dMode::Broadcast => {
                // Trackside heroic camera anchored ahead and outside the car's heading.
                let eye = car.pos_m + fwd * 14.5 + right * 9.5 + Vec3::Y * 3.8;
                let target = car.pos_m + Vec3::Y * 0.85;
                (eye, target, 42.0)
            }
        };

        // Raycast camera collision (prevent clipping inside MC3 buildings/bridges/tunnels).
        if matches!(
            snap.camera_mode,
            Camera3dMode::TightChase | Camera3dMode::FarChase | Camera3dMode::Orbit
        ) {
            let pivot = car.pos_m + Vec3::Y * (car.height_m * 0.85).max(1.1);
            if let Some(t) = collide_ray(pivot, desired_eye)
                && t > 0.15
                && t < 0.98
            {
                let safe_t = (t - 0.06).max(0.18);
                desired_eye = pivot.lerp(desired_eye, safe_t);
            }
        }

        if !self.snapped {
            self.smoothed_eye = desired_eye;
            self.smoothed_target = desired_target;
            self.smoothed_fov_deg = target_fov_deg;
            self.snapped = true;
        } else {
            let pos_alpha = match snap.camera_mode {
                Camera3dMode::Bonnet | Camera3dMode::Bumper => 1.0,
                Camera3dMode::Broadcast => 1.0 - (-dt * 4.0).exp(),
                _ => 1.0 - (-dt * 12.0).exp(),
            };
            let tgt_alpha = match snap.camera_mode {
                Camera3dMode::Bonnet | Camera3dMode::Bumper => 1.0,
                _ => 1.0 - (-dt * 16.0).exp(),
            };
            self.smoothed_eye = self.smoothed_eye.lerp(desired_eye, pos_alpha);
            self.smoothed_target = self.smoothed_target.lerp(desired_target, tgt_alpha);
            self.smoothed_fov_deg +=
                (target_fov_deg - self.smoothed_fov_deg) * (1.0 - (-dt * 4.5).exp());
        }

        Camera3dState {
            eye: self.smoothed_eye,
            target: self.smoothed_target,
            up: Vec3::Y,
            fov_y_rad: self.smoothed_fov_deg.to_radians(),
            near: 0.15,
            far: 2600.0,
        }
    }
}

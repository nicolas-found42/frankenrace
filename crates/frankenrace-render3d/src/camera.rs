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
    last_snapshot_seq: u64,
    last_car_pos: Vec3,
    last_car_name: String,
    last_car_heading: f32,
    last_drag_state: [f32; 3],
    last_cam: Camera3dState,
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
            last_snapshot_seq: 0,
            last_car_pos: Vec3::ZERO,
            last_car_name: String::new(),
            last_car_heading: 0.0,
            last_drag_state: [0.0, 0.0, 1.0],
            last_cam: Camera3dState::default(),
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

        let raw_heading_step = ((car.heading_rad - self.last_car_heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI)
            .abs();
        let mode_changed = self.last_mode != snap.camera_mode || self.last_route != snap.route_id;
        let jumped = self.snapped
            && (self.last_car_name != car.model_id
                || (car.pos_m - self.last_car_pos).length_squared() > 16.0
                || raw_heading_step > std::f32::consts::FRAC_PI_2
                || (snap.snapshot_seq != 0 && snap.snapshot_seq < self.last_snapshot_seq));
        if mode_changed || jumped {
            self.snapped = false;
            self.last_mode = snap.camera_mode;
            self.last_route = snap.route_id.clone();
        }
        let drag_state = [
            snap.cam_drag_yaw_rad,
            snap.cam_drag_pitch_rad,
            snap.cam_zoom_scale,
        ];
        let drag_changed =
            (0..3).any(|i| (drag_state[i] - self.last_drag_state[i]).abs() > 1e-5);
        // Deduplicate repeated redraws of the exact same snapshot so camera smoothing never double-steps.
        if self.snapped
            && !mode_changed
            && !jumped
            && !drag_changed
            && snap.snapshot_seq != 0
            && snap.snapshot_seq == self.last_snapshot_seq
            && !matches!(snap.camera_mode, Camera3dMode::Orbit | Camera3dMode::GarageShowroom)
        {
            return self.last_cam;
        }
        self.last_drag_state = drag_state;
        self.last_snapshot_seq = snap.snapshot_seq;
        self.last_car_pos = car.pos_m;
        self.last_car_name = car.model_id.clone();
        self.last_car_heading = car.heading_rad;

        let dt = snap.dt_s.clamp(0.0, 0.1);
        let heading_delta = (car.heading_rad - self.smoothed_heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let lag_rate = match snap.camera_mode {
            Camera3dMode::Bonnet | Camera3dMode::Bumper => 24.0,
            Camera3dMode::TightChase => 8.5,
            Camera3dMode::FarChase => 6.0,
            _ => 5.5,
        };
        if !self.snapped {
            self.smoothed_heading = car.heading_rad;
        } else if dt > 0.0 {
            self.smoothed_heading += heading_delta * (1.0 - (-dt * lag_rate).exp());
        }

        let fwd = car.forward_xz();
        let right = car.right_xz();
        let cam_fwd = Vec3::new(self.smoothed_heading.cos(), 0.0, self.smoothed_heading.sin());
        let cam_right = Vec3::new(-self.smoothed_heading.sin(), 0.0, self.smoothed_heading.cos());
        let speed = car.speed_mps;

        let zoom = snap.cam_zoom_scale.clamp(0.45, 2.8);
        let has_drag = snap.cam_drag_yaw_rad.abs() > 1e-4
            || snap.cam_drag_pitch_rad.abs() > 1e-4
            || (zoom - 1.0).abs() > 1e-4;

        let (mut desired_eye, desired_target, target_fov_deg) = match snap.camera_mode {
            Camera3dMode::TightChase => {
                let dist = (5.4 + car.length_m * 0.36).clamp(6.2, 8.2);
                let height = (1.65 + car.height_m * 0.65).clamp(2.1, 2.9);
                let base_fov = 56.0 + (speed * 0.22).min(11.0);
                if has_drag {
                    let pivot = car.pos_m + Vec3::Y * (0.75 + car.height_m * 0.2);
                    let r = dist.hypot(height) * zoom;
                    let pitch = ((height / dist).atan() + snap.cam_drag_pitch_rad).clamp(0.04, 1.15);
                    let orbit_yaw =
                        self.smoothed_heading + std::f32::consts::PI + snap.cam_drag_yaw_rad;
                    let horiz = r * pitch.cos();
                    let eye = pivot
                        + Vec3::new(orbit_yaw.cos() * horiz, r * pitch.sin(), orbit_yaw.sin() * horiz);
                    (eye, pivot, base_fov)
                } else {
                    let eye = car.pos_m - cam_fwd * dist + Vec3::Y * height + cam_right * 0.25;
                    let lead = 3.2 + speed * 0.08;
                    let target = car.pos_m + fwd * lead + Vec3::Y * (0.75 + car.height_m * 0.2);
                    (eye, target, base_fov)
                }
            }
            Camera3dMode::FarChase => {
                let dist = (8.2 + car.length_m * 0.45).clamp(9.4, 11.8);
                let height = (2.8 + car.height_m * 0.85).clamp(3.6, 4.8);
                let base_fov = 58.0 + (speed * 0.18).min(9.0);
                if has_drag {
                    let pivot = car.pos_m + Vec3::Y * 1.0;
                    let r = dist.hypot(height) * zoom;
                    let pitch = ((height / dist).atan() + snap.cam_drag_pitch_rad).clamp(0.04, 1.15);
                    let orbit_yaw =
                        self.smoothed_heading + std::f32::consts::PI + snap.cam_drag_yaw_rad;
                    let horiz = r * pitch.cos();
                    let eye = pivot
                        + Vec3::new(orbit_yaw.cos() * horiz, r * pitch.sin(), orbit_yaw.sin() * horiz);
                    (eye, pivot, base_fov)
                } else {
                    let eye = car.pos_m - cam_fwd * dist + Vec3::Y * height;
                    let lead = 4.0 + speed * 0.10;
                    let target = car.pos_m + fwd * lead + Vec3::Y * 1.0;
                    (eye, target, base_fov)
                }
            }
            Camera3dMode::Bonnet => {
                let eye = car.pos_m
                    + fwd * (car.length_m * 0.14)
                    + Vec3::Y * (car.height_m * 1.06 + 0.06);
                let look_yaw = car.heading_rad + snap.cam_drag_yaw_rad;
                let look_fwd = Vec3::new(look_yaw.cos(), 0.0, look_yaw.sin());
                let pitch_y = (car.road_pitch_rad.sin() - snap.cam_drag_pitch_rad.sin()) * 24.0;
                let target = car.pos_m + look_fwd * 24.0 + Vec3::Y * (car.height_m * 0.92 + pitch_y);
                let fov = ((64.0 + (speed * 0.20).min(10.0)) * zoom.sqrt()).clamp(36.0, 92.0);
                (eye, target, fov)
            }
            Camera3dMode::Bumper => {
                let eye = car.pos_m + fwd * (car.length_m * 0.56 + 0.10) + Vec3::Y * 0.62;
                let look_yaw = car.heading_rad + snap.cam_drag_yaw_rad;
                let look_fwd = Vec3::new(look_yaw.cos(), 0.0, look_yaw.sin());
                let pitch_y = (car.road_pitch_rad.sin() - snap.cam_drag_pitch_rad.sin()) * 28.0;
                let target = car.pos_m + look_fwd * 28.0 + Vec3::Y * (0.62 + pitch_y);
                let fov = ((68.0 + (speed * 0.22).min(11.0)) * zoom.sqrt()).clamp(38.0, 96.0);
                (eye, target, fov)
            }
            Camera3dMode::Orbit | Camera3dMode::GarageShowroom => {
                let yaw = car.heading_rad + snap.orbit_yaw_rad;
                // A longer lens gives the front and rear wheels more natural proportions.
                let showcase = snap.camera_mode == Camera3dMode::GarageShowroom
                    && snap.showroom_scene_id.is_some();
                let pitch = snap.orbit_pitch_rad.clamp(0.06, 1.15);
                let dist =
                    snap.orbit_distance_m.clamp(2.4, 22.0) * if showcase { 1.29 } else { 1.0 };
                let horiz = dist * pitch.cos();
                let eye = car.pos_m
                    + Vec3::new(
                        yaw.cos() * horiz,
                        dist * pitch.sin() + 0.65,
                        yaw.sin() * horiz,
                    );
                let target = car.pos_m + Vec3::Y * (car.height_m * 0.48);
                (eye, target, if showcase { 34.0 } else { 46.0 })
            }
            Camera3dMode::Broadcast => {
                // Trackside heroic camera anchored ahead and outside the car's heading, rotatable via drag.
                let base_offset = fwd * 14.5 + right * 9.5 + Vec3::Y * 3.8;
                let rot_y = glam::Mat3::from_rotation_y(-snap.cam_drag_yaw_rad);
                let rotated = (rot_y * base_offset) * zoom;
                let eye = car.pos_m
                    + Vec3::new(
                        rotated.x,
                        (rotated.y + snap.cam_drag_pitch_rad * 6.0).max(0.8),
                        rotated.z,
                    );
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
            // Anchor chase, cockpit, and orbit cameras strictly to interpolated `car.pos_m` (heading still
            // smoothly yaw-damps) so speed-dependent world-space lag never creates car-to-camera jitter.
            let pos_alpha = if drag_changed || dt <= 0.0 {
                1.0
            } else {
                match snap.camera_mode {
                    Camera3dMode::Broadcast => 1.0 - (-dt * 4.0).exp(),
                    _ => 1.0,
                }
            };
            let tgt_alpha = if drag_changed || dt <= 0.0 {
                1.0
            } else {
                match snap.camera_mode {
                    Camera3dMode::Broadcast => 1.0 - (-dt * 10.0).exp(),
                    _ => 1.0,
                }
            };
            self.smoothed_eye = self.smoothed_eye.lerp(desired_eye, pos_alpha);
            self.smoothed_target = self.smoothed_target.lerp(desired_target, tgt_alpha);
            if dt > 0.0 {
                self.smoothed_fov_deg +=
                    (target_fov_deg - self.smoothed_fov_deg) * (1.0 - (-dt * 4.5).exp());
            }
        }

        let cam = Camera3dState {
            eye: self.smoothed_eye,
            target: self.smoothed_target,
            up: Vec3::Y,
            fov_y_rad: self.smoothed_fov_deg.to_radians(),
            near: 0.15,
            far: 2600.0,
        };
        self.last_cam = cam;
        cam
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{CarSnapshot3d, WheelSnapshot3d};

    fn dummy_car(model_id: &str, pos_m: Vec3, heading_rad: f32) -> CarSnapshot3d {
        CarSnapshot3d {
            name: "YOU",
            model_id: model_id.to_string(),
            vehicle_class: "Sports".to_string(),
            is_player: true,
            is_motorcycle: false,
            accent_rgb: [0.6, 0.1, 0.1],
            pos_m,
            heading_rad,
            road_pitch_rad: 0.0,
            road_roll_rad: 0.0,
            roll_rad: 0.0,
            pitch_rad: 0.0,
            heave_m: 0.0,
            bike_lean_rad: 0.0,
            speed_mps: 10.0,
            rpm_norm: 0.5,
            throttle: 0.0,
            brake: 0.0,
            braking_visual: false,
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
        }
    }

    #[test]
    fn camera_snaps_cleanly_on_same_route_teleport_car_swap_and_seq_reset() {
        let mut rig = CameraRig3d::new();
        let mut snap = RenderSnapshot3d {
            route_id: "proving-ground/flat_pad".to_string(),
            snapshot_seq: 10,
            dt_s: 1.0 / 60.0,
            camera_mode: Camera3dMode::TightChase,
            cars: vec![dummy_car("car_a", Vec3::new(0.0, 0.0, 0.0), 0.0)],
            player_index: 0,
            ..Default::default()
        };
        let cam1 = rig.update(&snap, |_, _| None);
        // Car facing +X -> chase camera must be behind (-X).
        assert!(cam1.eye.x < -4.0, "expected camera behind +X car: {:?}", cam1.eye);

        // Same route & camera mode, but scenario reset (`snapshot_seq = 1`) and car faces +Z (PI/2) at new spot!
        snap.snapshot_seq = 1;
        snap.cars[0] = dummy_car("car_b", Vec3::new(120.0, 0.0, -40.0), std::f32::consts::FRAC_PI_2);
        let cam2 = rig.update(&snap, |_, _| None);
        let to_car = (snap.cars[0].pos_m - cam2.eye).normalize();
        assert!(to_car.z > 0.9, "expected camera aligned directly behind +Z car on frame 0: to_car={to_car:?}");

        // Repeated snapshot_seq dedup must return identical camera pose.
        let cam3 = rig.update(&snap, |_, _| None);
        assert_eq!(cam3.eye, cam2.eye);
        assert_eq!(cam3.target, cam2.target);
    }

    #[test]
    fn camera_drag_and_zoom_rotate_every_mode_even_while_paused() {
        let mut rig = CameraRig3d::new();
        for mode in Camera3dMode::DRIVING {
            rig.snap_next();
            let base_snap = RenderSnapshot3d {
                route_id: "proving-ground/flat_pad".to_string(),
                snapshot_seq: 42,
                dt_s: 0.0,
                camera_mode: mode,
                cars: vec![dummy_car("car_a", Vec3::ZERO, 0.0)],
                player_index: 0,
                ..Default::default()
            };
            let cam_base = rig.update(&base_snap, |_, _| None);

            let dragged_snap = RenderSnapshot3d {
                orbit_yaw_rad: base_snap.orbit_yaw_rad + 0.9,
                orbit_distance_m: 9.5,
                cam_drag_yaw_rad: 0.9,
                cam_drag_pitch_rad: 0.25,
                cam_zoom_scale: 1.5,
                ..base_snap
            };
            let cam_dragged = rig.update(&dragged_snap, |_, _| None);
            if matches!(mode, Camera3dMode::Bonnet | Camera3dMode::Bumper) {
                assert!(
                    (cam_dragged.target - cam_base.target).length() > 1.0,
                    "mode {mode:?} look target must rotate on drag even at snapshot_seq=42"
                );
            } else {
                assert!(
                    (cam_dragged.eye - cam_base.eye).length() > 0.5,
                    "mode {mode:?} camera eye must move on drag/zoom even at snapshot_seq=42"
                );
            }
        }
    }
}

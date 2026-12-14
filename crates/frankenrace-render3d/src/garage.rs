//! Garage choreography runs on presentation time, even when the Lab clock is stopped.
//! Keep the departing mesh and its paint alive independently of the live lineup.
use crate::{Camera3dMode, Camera3dState, CarSnapshot3d, RenderSnapshot3d, snapshot::Particle3d};
use glam::Vec3;

const EXIT: f32 = 1.15;
const ENTRY: f32 = 1.05;
const SETTLE: f32 = 0.26;

#[derive(Default)]
pub struct GarageSwitch {
    displayed: Option<CarSnapshot3d>,
    route: String,
    scene: Option<String>,
    motion: Option<GarageMotion>,
}

impl GarageSwitch {
    pub fn advance(&mut self, snap: &mut RenderSnapshot3d, dt: f32) {
        snap.garage_motion = None;
        if snap.camera_mode != Camera3dMode::GarageShowroom
            || snap.showroom_car_index >= snap.cars.len()
        {
            *self = Self::default();
            return;
        }
        if self.scene != snap.showroom_scene_id || self.route != snap.route_id {
            self.scene.clone_from(&snap.showroom_scene_id);
            self.route.clone_from(&snap.route_id);
            self.displayed = None;
            self.motion = None;
        }

        let selected = &snap.cars[snap.showroom_car_index];
        let shown = self.displayed.get_or_insert_with(|| selected.clone());
        let changed = shown.model_id != selected.model_id || shown.name != selected.name;
        if self.motion.is_none() && changed {
            self.motion = Some(GarageMotion {
                elapsed: 0.,
                side: snap.orbit_yaw_rad.sin().signum(),
            });
        }
        if let Some(motion) = &mut self.motion {
            let t = &mut motion.elapsed;
            // Additional picks during departure replace the destination. Once visible,
            // finish the approach briskly before launching again, never swap in view.
            let before = *t;
            *t += dt.max(0.) * if changed && before >= EXIT { 2.5 } else { 1. };
            if before < EXIT && *t >= EXIT {
                shown.clone_from(selected);
            }
            if *t >= EXIT + ENTRY + SETTLE {
                self.motion = None;
            } else {
                snap.garage_motion = Some(*motion);
            }
        }
        if !changed {
            shown.clone_from(selected);
        }
        // Use one fixed parking spot, even if the driver is elsewhere on the grid.
        if let Some(anchor) = snap.cars.get(snap.player_index) {
            shown.pos_m = anchor.pos_m;
            shown.heading_rad = anchor.heading_rad;
            shown.road_pitch_rad = anchor.road_pitch_rad;
            shown.road_roll_rad = anchor.road_roll_rad;
        }
        snap.cars.clear();
        snap.cars.push(shown.clone());
        snap.showroom_car_index = 0;
        snap.player_index = 0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GarageMotion {
    elapsed: f32,
    side: f32,
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl GarageMotion {
    /// Normalized engine revs, throttle and tire slip for the existing synth.
    pub fn sound(self) -> (f32, bool, f32) {
        if self.elapsed < EXIT {
            let t = self.elapsed / EXIT;
            let slip = smooth(t / 0.14) * (1. - smooth((t - 0.26) / 0.33));
            (
                0.14 + 0.73 * smooth(t / 0.38) - 0.32 * smooth((t - 0.6) / 0.4),
                t < 0.72,
                0.55 * slip,
            )
        } else {
            let t = (self.elapsed - EXIT) / ENTRY;
            (0.46 * (1. - smooth(t)), false, 0.)
        }
    }

    /// Called after parking and orbit fitting, before lights, shadows and wheel transforms.
    pub(crate) fn stage(self, snap: &mut RenderSnapshot3d, cam: &mut Camera3dState, aspect: f32) {
        let Some(car) = snap.cars.first_mut() else {
            return;
        };
        let origin = car.pos_m;
        let forward = car.forward_xz() + Vec3::Y * car.road_pitch_rad.tan();
        let leaving = self.elapsed < EXIT;
        let u = (self.elapsed / EXIT).min(1.);
        let v = ((self.elapsed - EXIT) / ENTRY).clamp(0., 1.);
        // Track the rear wheel from a low angle, then pan back to meet the new nose.
        // Both shots share the same eye and aim at the cut, regardless of vehicle size.
        let sweep = smooth(u) * (1. - smooth(v / 0.91));
        let pan = smooth((u - 0.24) / 0.76) * (1. - smooth(v / 0.66));
        let aim = origin + forward * (3.8 * pan);
        let radius = 4.35 * 0.425 / (cam.fov_y_rad * 0.5).tan();
        let yaw = snap.orbit_yaw_rad;
        // Keep the departing tail outside the frame at the handoff on wide stages.
        let wide = smooth((aspect - 1.24) / 1.1);
        // Keep the chosen side through a drag across the nose or the tail.
        let delta = self.side * (2.06 - 0.48 * wide) - yaw;
        let angle = yaw + delta.sin().atan2(delta.cos()) * sweep;
        let offset = cam.eye - origin;
        let distance = offset.x.hypot(offset.z) * (1. - sweep) + radius * sweep;
        cam.eye = aim
            + (car.forward_xz() * angle.cos() + car.right_xz() * angle.sin()) * distance
            + Vec3::Y * (offset.y * (1. - sweep) + 0.95 * sweep);
        cam.target = cam.target.lerp(origin + Vec3::Y * 0.62, sweep) + forward * (3.8 * pan);

        let travel = if leaving {
            11.5 * u.powf(2.65) + 5. * wide * u.powi(6)
        } else {
            -7.0 * (1. - v).powi(2)
        };
        car.pos_m += forward * travel;
        let slip = if leaving { 5. * smooth(u / 0.56) } else { 0. };
        for (i, wheel) in car.wheels.iter_mut().enumerate() {
            let distance = travel + if i >= 2 { slip } else { 0. };
            wheel.spin_rad += distance / wheel.radius_m.max(0.15);
        }
        if leaving {
            car.pitch_rad -= 0.033 * smooth(u / 0.18) * (1. - smooth((u - 0.34) / 0.6));
            // Emit at historical rear contact patches so smoke lingers behind the car.
            for i in 0..24 {
                let birth = i as f32 * 0.023;
                let age = (self.elapsed - birth) / 0.53;
                if !(0.0..1.0).contains(&age) {
                    continue;
                }
                let wheel = &car.wheels[2 + i % 2];
                let seed = (i as f32 * 0.618).fract();
                let x = 11.5 * (birth / EXIT).powf(2.65) + wheel.body_offset_m[0];
                snap.particles.push(Particle3d {
                    pos: origin
                        + forward * (x - age * (0.3 + seed))
                        + car.right_xz() * (wheel.body_offset_m[1] + (seed - 0.5) * age)
                        + Vec3::Y * (0.09 + age * 0.32 + seed * 0.16),
                    vel: -forward * 3.,
                    size_m: 0.28 + 0.55 * age,
                    alpha: 1. - age,
                    color_id: 2,
                    seed,
                });
            }
        } else {
            let rebound = ((self.elapsed - EXIT - ENTRY) / SETTLE).clamp(0., 1.);
            let dive = smooth((v - 0.54) / 0.46)
                * (1. - smooth(rebound))
                * (rebound * std::f32::consts::PI * 1.5).cos();
            car.pitch_rad += 0.031 * dive;
            car.heave_m += 0.014 * dive;
            car.braking_visual |= v > 0.4 && rebound < 0.65;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CameraRig3d, Visual3dTracker};
    use frankenrace_sim::WeekendSim;

    fn at(elapsed: f32) -> GarageMotion {
        GarageMotion { elapsed, side: 1. }
    }

    fn fixture() -> RenderSnapshot3d {
        let mut sim = WeekendSim::new(true).unwrap();
        sim.enter_lab_mode();
        Visual3dTracker::new().build_snapshot(&sim, 0., [0., 1.], Some(0))
    }

    #[test]
    fn frozen_lab_coalesces_picks_and_keeps_departing_paint() {
        let mut snap = fixture();
        let mut switch = GarageSwitch::default();
        switch.advance(&mut snap, 0.);
        snap.cars[0].paint_index = 3;
        switch.advance(&mut snap, 0.1);
        assert!(snap.garage_motion.is_none());
        let first = snap.cars[0].model_id.clone();
        snap.cars[0].model_id = "skipped".into();
        snap.cars[0].paint_index = 5;
        switch.advance(&mut snap, 0.4);
        assert_eq!(snap.cars[0].model_id, first);
        assert_eq!(snap.cars[0].paint_index, 3);
        snap.cars[0].model_id = "last".into();
        switch.advance(&mut snap, EXIT - 0.39);
        assert_eq!(snap.cars[0].model_id, "last");
        assert!(snap.garage_motion.is_some());
        switch.advance(&mut snap, ENTRY + SETTLE);
        assert!(snap.garage_motion.is_none());
        assert_eq!(snap.cars[0].model_id, "last");
    }

    #[test]
    fn changing_views_cancels_a_switch_and_preserves_race_cars() {
        let mut snap = fixture();
        let mut switch = GarageSwitch::default();
        switch.advance(&mut snap, 0.);
        snap.cars[0].model_id = "next".into();
        switch.advance(&mut snap, 0.2);
        assert!(snap.garage_motion.is_some());
        snap.showroom_scene_id = Some("ss_times".into());
        switch.advance(&mut snap, 0.2);
        assert!(snap.garage_motion.is_none());
        snap.cars[0].model_id = "other".into();
        switch.advance(&mut snap, 0.2);
        snap.camera_mode = Camera3dMode::TightChase;
        snap.cars.push(snap.cars[0].clone());
        switch.advance(&mut snap, 0.1);
        assert_eq!(snap.cars.len(), 2);
        assert!(snap.garage_motion.is_none());
        snap.camera_mode = Camera3dMode::GarageShowroom;
        snap.cars[0].model_id = "returned".into();
        switch.advance(&mut snap, 0.1);
        assert!(snap.garage_motion.is_none());
    }

    #[test]
    fn handoff_keeps_the_camera_continuous_and_both_models_offscreen() {
        let mut snap = fixture();
        snap.cars[0].pos_m = Vec3::ZERO;
        snap.cars[0].heading_rad = 0.;
        snap.cars[0].road_pitch_rad = 0.;
        for aspect in [0.7, 1.2, 1.78, 2.4] {
            let project = |time: f32, yaw: f32, edge: f32| {
                let mut frame = snap.clone();
                frame.orbit_yaw_rad = yaw;
                let mut cam = CameraRig3d::new().update(&frame, |_, _| None);
                at(time).stage(&mut frame, &mut cam, aspect);
                let corner = frame.cars[0].pos_m + Vec3::new(edge, 0.6, -1.);
                let clip = cam.proj_matrix(aspect) * cam.view_matrix() * corner.extend(1.);
                assert!(
                    clip.w < 0. || clip.x.abs() > clip.w,
                    "{time} {aspect} {clip:?}"
                );
                cam
            };
            let out = project(EXIT - 0.0001, 0.001, -2.6);
            let incoming = project(EXIT, -0.001, 2.6);
            assert!(out.eye.distance(incoming.eye) < 0.001);
            assert!(out.target.distance(incoming.target) < 0.001);
        }
    }

    #[test]
    fn launch_spins_rear_tires_and_entry_returns_to_orbit() {
        let snap = fixture();
        let cam = CameraRig3d::new().update(&snap, |_, _| None);
        let parked = &snap.cars[0];
        let mut launch = snap.clone();
        at(EXIT * 0.3).stage(&mut launch, &mut cam.clone(), 1.2);
        assert!(!launch.particles.is_empty());
        let car = &launch.cars[0];
        assert!((car.pos_m - parked.pos_m).dot(parked.forward_xz()) > 0.);
        assert!(car.wheels[2].spin_rad > car.wheels[0].spin_rad);
        let mut entry = snap.clone();
        at(EXIT + ENTRY * 0.9).stage(&mut entry, &mut cam.clone(), 1.2);
        assert!(entry.cars[0].braking_visual);
        assert!(entry.cars[0].pitch_rad > parked.pitch_rad);
        let mut end_cam = cam;
        let mut end = snap.clone();
        at(EXIT + ENTRY + SETTLE).stage(&mut end, &mut end_cam, 1.2);
        assert!(end_cam.eye.distance(cam.eye) < 0.001);
        assert!(end_cam.target.distance(cam.target) < 0.001);
        assert_eq!(end.cars[0].pos_m, parked.pos_m);
        assert_eq!(end.cars[0].wheels[0].spin_rad, parked.wheels[0].spin_rad);
    }
}

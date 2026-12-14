//! Rolling exchange. The presentation clock keeps running while the Lab is paused.
//! Only the two vehicles actually crossing the stage need a render snapshot.
use crate::{Camera3dMode, Camera3dState, CarSnapshot3d, RenderSnapshot3d};
use glam::Vec3;
use std::f32::consts::PI;

pub const STUDIO: &str = "studio";
const NORMAL_SECONDS: f32 = 82. / 60.;
const QUICK_SECONDS: f32 = 0.32;
// Before this point the follower is still out of shot. Defer uploading its mesh
// so picks skipped during an initial burst never reach the GPU.
const ENTER: f32 = 0.14;

#[derive(Default)]
pub struct GarageSwitch {
    parked: Option<CarSnapshot3d>,
    exchange: Option<Exchange>,
    route: String,
    scene: Option<String>,
}

struct Exchange {
    incoming: CarSnapshot3d,
    motion: GarageMotion,
}

#[derive(Clone, Copy, Debug)]
pub struct GarageMotion {
    progress: f32,
    side: f32,
    quick: bool,
    // Keep the current camera path continuous if a second pick accelerates it.
    short_arc: bool,
    spacing: f32,
}

fn same_vehicle(a: &CarSnapshot3d, b: &CarSnapshot3d) -> bool {
    a.model_id == b.model_id && a.name == b.name
}

impl GarageSwitch {
    pub fn advance(&mut self, snap: &mut RenderSnapshot3d, dt: f32, batch: bool) {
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
            self.parked = None;
            self.exchange = None;
        }
        let selected = &snap.cars[snap.showroom_car_index];
        let parked = self.parked.get_or_insert_with(|| selected.clone());
        // Reversing back to the parked model before the follower appears
        // should ease out the departure, never bring in a duplicate car.
        let reversing = self.exchange.as_ref().is_some_and(|exchange| {
            exchange.motion.progress < ENTER && same_vehicle(parked, selected)
        });
        let mut finishing = false;
        if let Some(exchange) = &mut self.exchange {
            let motion = &mut exchange.motion;
            let changed = !same_vehicle(&exchange.incoming, selected);
            motion.quick |= changed || batch;
            if motion.progress < ENTER && changed && !reversing {
                motion.short_arc = true;
            }
            if !changed || (motion.progress < ENTER && !reversing) {
                exchange.incoming.clone_from(selected);
            }
            // Once a car is visible, keep its mesh until it reaches the mark.
            // The current selection is the only pending request, never a FIFO.
            if changed && motion.progress >= ENTER {
                finishing = true;
            }
        } else if same_vehicle(parked, selected) {
            parked.clone_from(selected);
        } else {
            self.exchange = Some(Exchange::new(selected, snap.orbit_yaw_rad, batch));
        }
        if let Some(exchange) = &mut self.exchange {
            let seconds = if finishing {
                0.21
            } else if exchange.motion.quick {
                QUICK_SECONDS
            } else {
                NORMAL_SECONDS
            };
            let step = dt.clamp(0., 0.1) / seconds;
            exchange.motion.progress += if reversing { -step } else { step };
            if reversing && exchange.motion.progress <= 0. {
                parked.clone_from(selected);
                self.exchange = None;
            } else if exchange.motion.progress >= 1. {
                parked.clone_from(&exchange.incoming);
                self.exchange = (!same_vehicle(parked, selected))
                    .then(|| Exchange::new(selected, snap.orbit_yaw_rad, true));
            }
        }

        // Anchor both models to the same spot even when the selected driver is
        // elsewhere on the track. Never change the simulation's cars or camera.
        let anchor = snap.cars.get(snap.player_index).unwrap_or(selected);
        let place = |car: &mut CarSnapshot3d| {
            car.pos_m = anchor.pos_m;
            car.heading_rad = anchor.heading_rad;
            car.road_pitch_rad = anchor.road_pitch_rad;
            car.road_roll_rad = anchor.road_roll_rad;
        };
        place(parked);
        if let Some(exchange) = &mut self.exchange {
            let follower = &mut exchange.incoming;
            place(follower);
            // Include asymmetric overhangs when matching a long nose to a short tail.
            exchange.motion.spacing =
                0.65 + 0.5 * (parked.length_m + follower.length_m) + follower.body_center_offset_m
                    - parked.body_center_offset_m;
        }
        snap.cars.clear();
        snap.cars.push(parked.clone());
        snap.showroom_car_index = 0;
        snap.player_index = 0;
        if let Some(exchange) = &self.exchange {
            snap.garage_motion = Some(exchange.motion);
            if exchange.motion.progress >= ENTER {
                snap.cars.push(exchange.incoming.clone());
                snap.showroom_car_index = usize::from(exchange.motion.progress >= 0.5);
            }
        }
    }
}

impl Exchange {
    fn new(car: &CarSnapshot3d, yaw: f32, quick: bool) -> Self {
        Self {
            incoming: car.clone(),
            motion: GarageMotion {
                progress: 0.,
                side: yaw.sin().signum(),
                quick,
                short_arc: quick,
                spacing: 0.,
            },
        }
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Accelerate up to the handoff, then clear the edge of the stage.
// Reversing this curve produces a braking arrival with zero final speed.
fn travel(t: f32, spacing: f32, runout: f32) -> f32 {
    let q = 2. * t;
    if q < 1. {
        spacing * 0.5 * q * q
    } else {
        spacing * (q - 0.5) + runout * (q - 1.).powi(3)
    }
}

fn roll(car: &mut CarSnapshot3d, distance: f32) {
    let direction = car.forward_xz() + Vec3::Y * car.road_pitch_rad.tan();
    car.pos_m += direction * distance;
    for wheel in &mut car.wheels {
        wheel.spin_rad += distance / wheel.radius_m.max(0.15);
    }
}

impl GarageMotion {
    /// Normalized engine revs, throttle and tire slip for the existing synth.
    pub fn sound(self) -> (f32, bool, f32) {
        let t = self.progress;
        let rpm = 0.13 + 0.64 * smooth(t / 0.38) - 0.71 * smooth((t - 0.38) / 0.58);
        (
            rpm,
            t < 0.42 && !self.quick,
            if self.quick {
                0.
            } else {
                0.12 * (PI * t).sin()
            },
        )
    }

    /// Apply after fitting the parked camera, before lighting and transform uploads.
    pub(crate) fn stage(self, snap: &mut RenderSnapshot3d, cam: &mut Camera3dState, aspect: f32) {
        let t = self.progress;
        let u = ((t - 0.04) / 0.92).clamp(0., 1.);
        let wave = (PI * t).sin();
        let arc = wave * wave;
        let [lead, rest @ ..] = snap.cars.as_mut_slice() else {
            return;
        };
        let origin = lead.pos_m;
        let forward = lead.forward_xz();
        let side = lead.right_xz();
        let offset = cam.eye - origin;
        let yaw = snap.orbit_yaw_rad;
        let delta = self.side * 1.535 - yaw;
        let turn = delta.sin().atan2(delta.cos());
        let half_width = (cam.fov_y_rad * 0.5).tan() * aspect;
        let radius = offset.x.hypot(offset.z);
        let height = cam.target.y - origin.y;
        let spacing = self.spacing.max(2.);
        let fit = (0.91 * spacing / half_width).max(4.05);
        let aim_y = rest.first().map_or(height, |follower| {
            (lead.height_m + follower.height_m) * 0.24
        });
        // The two fitted parked views meet at one common side shot. Neither
        // the selected model nor a zoomed-in wheel preset can snap the lens.
        let blend = smooth((t.min(1. - t) - ENTER) / (0.5 - ENTER));
        let intensity = if self.short_arc { 0.32 } else { 1. };
        let angle = yaw + turn * arc * intensity;
        let distance = radius + (fit - radius) * blend;
        let pan = 0.78 * (2. * PI * t).sin() * wave * intensity;
        let lift = offset.y + (aim_y + 0.53 - offset.y) * blend;
        cam.target += forward * pan + Vec3::Y * ((aim_y - height) * blend);
        cam.eye = origin
            + forward * (angle.cos() * distance + pan)
            + side * (angle.sin() * distance)
            + Vec3::Y * lift;

        // For end-on views, bend the distant end of the driveway out of
        // sight instead of sending a vehicle directly through the camera.
        let reach = radius * half_width;
        let runout = (reach * 1.4).max(4.6);
        let bend = (reach * 2. + 3.) * (1. - smooth((yaw.sin().abs() - 0.2) / 0.55));
        let lateral = side * (-self.side * yaw.cos() * bend);
        lead.pos_m += lateral * ((u - 0.52) / 0.36).clamp(0., 1.).powi(2);
        roll(lead, travel(u, spacing, runout));
        lead.pitch_rad -= 0.028 * smooth(t / 0.14) * (1. - smooth((t - 0.42) / 0.34));
        if let Some(follower) = rest.first_mut() {
            follower.pos_m -= lateral * ((0.48 - u) / 0.36).clamp(0., 1.).powi(2);
            roll(follower, -travel(1. - u, spacing, runout));
            follower.braking_visual = (0.51..0.96).contains(&t);
            follower.pitch_rad +=
                0.029 * smooth((t - 0.5) / 0.22) * (1. - smooth((t - 0.80) / 0.12))
                    - 0.007 * smooth((t - 0.9) / 0.045) * (1. - smooth((t - 0.945) / 0.055));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CameraRig3d, Visual3dTracker};
    use frankenrace_sim::WeekendSim;

    fn fixture() -> RenderSnapshot3d {
        let mut sim = WeekendSim::new(true).unwrap();
        sim.enter_lab_mode();
        let mut snap = Visual3dTracker::new().build_snapshot(&sim, 0., [0., 1.], Some(0));
        snap.cars[0].pos_m = Vec3::ZERO;
        snap.cars[0].heading_rad = 0.;
        snap.cars[0].road_pitch_rad = 0.;
        snap
    }

    fn tick(switch: &mut GarageSwitch, input: &RenderSnapshot3d, id: &str) -> RenderSnapshot3d {
        let mut snap = input.clone();
        snap.cars[0].model_id = id.into();
        switch.advance(&mut snap, 1. / 60., false);
        snap
    }

    #[test]
    fn single_pick_overlaps_then_parks_with_original_orbit() {
        let mut base = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &base, "old");
        base.cars[0].paint_index = 3;
        assert!(tick(&mut switch, &base, "old").garage_motion.is_none());
        base.cars[0].paint_index = 5;
        let mut rig = CameraRig3d::new();
        let mut previous = None;
        let mut overlap = false;
        for frame in 1..=84 {
            let mut snap = tick(&mut switch, &base, "new");
            let Some(motion) = snap.garage_motion else {
                assert!((82..=83).contains(&frame), "{frame}");
                assert!(overlap);
                assert_eq!(snap.cars.len(), 1);
                assert_eq!(snap.cars[0].model_id, "new");
                assert_eq!(snap.cars[0].paint_index, 5);
                assert_eq!(snap.cars[0].pos_m, Vec3::ZERO);
                assert_eq!(snap.orbit_yaw_rad, base.orbit_yaw_rad);
                return;
            };
            let mut cam = rig.update(&snap, |_, _| None);
            motion.stage(&mut snap, &mut cam, 1.2);
            if let Some(last) = previous {
                assert!(cam.eye.distance(last) < 0.6);
            }
            previous = Some(cam.eye);
            let lead = &snap.cars[0];
            assert_eq!(lead.paint_index, 3);
            if frame == 41 {
                assert_eq!(snap.cars.len(), 2);
                let follower = &snap.cars[1];
                assert_eq!(follower.model_id, "new");
                assert!(lead.pos_m.x > 0. && follower.pos_m.x < 0.);
                assert!(lead.wheels[0].spin_rad > follower.wheels[0].spin_rad);
                assert!((lead.pos_m.x - follower.pos_m.x - lead.length_m - 0.65).abs() < 0.01);
                overlap = true;
            }
            if frame == 62 {
                assert!(snap.cars[1].pitch_rad > 0.);
                assert!(snap.cars[1].braking_visual);
            }
        }
        panic!("single switch never settled");
    }

    #[test]
    fn fast_scrolling_skips_early_picks_and_latches_visible_models() {
        let base = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &base, "parked");
        for _ in 0..5 {
            let snap = tick(&mut switch, &base, "skipped");
            assert_eq!(snap.cars.len(), 1);
        }
        let early = tick(&mut switch, &base, "visible");
        assert_eq!(early.cars.len(), 1);
        let visible = tick(&mut switch, &base, "visible");
        assert_eq!(visible.cars[1].model_id, "visible");
        let next = tick(&mut switch, &base, "pending");
        assert_eq!(next.cars[1].model_id, "visible");
        for frame in 1..=34 {
            let snap = tick(&mut switch, &base, "latest");
            assert!(!snap.cars.iter().any(|car| car.model_id == "pending"));
            if snap.garage_motion.is_none() {
                assert!(frame <= 32);
                assert_eq!(snap.cars[0].model_id, "latest");
                let fresh = tick(&mut switch, &base, "normal");
                assert!(!fresh.garage_motion.unwrap().quick);
                return;
            }
        }
        panic!("scroll backlog");
    }

    #[test]
    fn early_reversal_returns_to_parked_car_without_showing_a_duplicate() {
        let base = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &base, "parked");
        for _ in 0..10 {
            tick(&mut switch, &base, "other");
        }
        for _ in 0..4 {
            let snap = tick(&mut switch, &base, "parked");
            assert_eq!(snap.cars.len(), 1);
            assert_eq!(snap.cars[0].model_id, "parked");
        }
        assert!(switch.exchange.is_none());
    }

    #[test]
    fn one_frame_batch_uses_quick_path_even_without_a_second_event() {
        let mut base = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &base, "parked");
        base.cars[0].model_id = "batch".into();
        for _ in 0..20 {
            let mut snap = base.clone();
            switch.advance(&mut snap, 1. / 60., true);
        }
        assert!(switch.exchange.is_none());
        assert_eq!(switch.parked.unwrap().model_id, "batch");
    }

    #[test]
    fn changing_views_cancels_motion_and_preserves_race_grid() {
        let mut base = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &base, "old");
        assert!(tick(&mut switch, &base, "new").garage_motion.is_some());
        base.showroom_scene_id = Some("ss_times".into());
        assert!(tick(&mut switch, &base, "new").garage_motion.is_none());
        tick(&mut switch, &base, "old");
        base.camera_mode = Camera3dMode::TightChase;
        base.cars.push(base.cars[0].clone());
        let race = tick(&mut switch, &base, "race");
        assert!(race.garage_motion.is_none());
        assert_eq!(race.cars.len(), 2);
        base.camera_mode = Camera3dMode::GarageShowroom;
        assert!(tick(&mut switch, &base, "returned").garage_motion.is_none());
    }
}

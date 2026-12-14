//! Presentation-only Garage choreography. The clock runs even in a paused Lab.
use crate::{Camera3dMode, Camera3dState, CarSnapshot3d, RenderSnapshot3d};
use glam::Vec3;
use std::f32::consts::PI;

pub const STUDIO: &str = "studio";
// Bound full-resolution GPU meshes during sustained trackpad inertia. Match the
// contact shadow slots in FrameUniforms and keep the newest end of the line.
pub const MAX_CONVOY: usize = 12;
const SINGLE_SECONDS: f32 = 82. / 60.;
const ENTER: f32 = 0.14;
const RETURN_SECONDS: f32 = 0.86;

fn cadence(interval: f32) -> f32 {
    1. - smooth((interval - 0.075) / 0.48)
}

#[derive(Default)]
pub struct GarageSwitch {
    line: Vec<Entry>,
    selected: usize,
    single: f32,
    roll_m: f32,
    side: f32,
    convoy: Option<Convoy>,
    route: String,
    scene: Option<String>,
}

struct Entry {
    car: CarSnapshot3d,
    offset: Spring,
}

// Exact critically damped response. Retargeting preserves both position and
// velocity, even when a new input interrupts the return to the parked view.
#[derive(Default)]
struct Spring {
    value: f32,
    velocity: f32,
}

impl Spring {
    fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.,
        }
    }
    fn follow(&mut self, target: f32, rate: f32, dt: f32) -> f32 {
        let delta = self.value - target;
        let b = self.velocity + rate * delta;
        let decay = (-rate * dt).exp();
        self.value = target + (delta + b * dt) * decay;
        self.velocity = (self.velocity - rate * b * dt) * decay;
        self.value
    }
}

#[derive(Default)]
struct Convoy {
    idle: f32,
    cadence: f32,
    arc: Spring,
    widen: Spring,
    pan: Spring,
    half_span: Spring,
    height: Spring,
    length: Spring,
}

#[derive(Clone, Debug)]
pub struct GarageMotion {
    side: f32,
    arc: f32,
    pan: f32,
    widen: f32,
    half_span: f32,
    pub(crate) length: f32,
    pub(crate) height: f32,
    pub(crate) marker: f32,
    offsets: Vec<f32>,
    braking: bool,
    pitch: f32,
    sound: (f32, bool, f32),
}

fn same_vehicle(a: &CarSnapshot3d, b: &CarSnapshot3d) -> bool {
    a.model_id == b.model_id && a.name == b.name
}

fn spacing(a: &CarSnapshot3d, b: &CarSnapshot3d) -> f32 {
    0.65 + 0.5 * (a.length_m + b.length_m) + b.body_center_offset_m - a.body_center_offset_m
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl GarageSwitch {
    fn pick(&mut self, car: &CarSnapshot3d, yaw: f32) {
        let Some(current) = self.line.get_mut(self.selected) else {
            self.line.push(Entry {
                car: car.clone(),
                offset: Spring::default(),
            });
            return;
        };
        if same_vehicle(&current.car, car) {
            current.car.clone_from(car);
            return;
        }
        let existing = self
            .line
            .iter()
            .position(|entry| same_vehicle(&entry.car, car));
        if self.line.len() == 1 {
            self.side = yaw.sin().signum();
        } else if self.convoy.is_none() && self.single < ENTER && existing == Some(0) {
            // Unwind a departure before the second vehicle is visible.
            self.selected = 0;
            return;
        } else if let Some(run) = &mut self.convoy {
            run.cadence = cadence(run.idle);
            run.idle = 0.;
        } else {
            // Carry the current camera and both car positions into the wider
            // shot. A first pair can also arrive together in one wheel event.
            // Sample the outgoing curve's tangent so the lens never has to
            // stop for a frame when the second input lands mid-sweep.
            const HZ: f32 = 120.;
            let frame = self.single_frame(self.single);
            let prev = self.single_frame((self.single - 1. / (HZ * SINGLE_SECONDS)).max(0.));
            let carry = |value, last| Spring {
                value,
                velocity: (value - last) * HZ,
            };
            for (i, entry) in self.line.iter_mut().enumerate() {
                entry.offset = carry(frame.offsets[i], prev.offsets[i]);
            }
            self.convoy = Some(Convoy {
                arc: carry(frame.arc, prev.arc),
                pan: carry(frame.pan, prev.pan),
                widen: carry(frame.widen, prev.widen),
                half_span: Spring::at(frame.half_span),
                length: Spring::at(frame.length),
                height: Spring::at(frame.height),
                cadence: cadence(self.single * SINGLE_SECONDS),
                ..Default::default()
            });
        }
        if let Some(index) = existing {
            self.selected = index;
            self.line[index].car.clone_from(car);
        } else {
            let tail = self.line.last().unwrap();
            let x = tail.offset.value - spacing(&tail.car, car);
            if self.line.len() == MAX_CONVOY {
                self.line.remove(0);
            }
            self.selected = self.line.len();
            self.line.push(Entry {
                car: car.clone(),
                offset: Spring::at(x),
            });
        }
    }

    pub fn advance(
        &mut self,
        snap: &mut RenderSnapshot3d,
        dt: f32,
        intermediate: &[CarSnapshot3d],
    ) {
        snap.garage_motion = None;
        if snap.camera_mode != Camera3dMode::GarageShowroom
            || snap.showroom_car_index >= snap.cars.len()
        {
            *self = Self::default();
            return;
        }
        if self.scene != snap.showroom_scene_id || self.route != snap.route_id {
            *self = Self {
                scene: snap.showroom_scene_id.clone(),
                route: snap.route_id.clone(),
                ..Default::default()
            };
        }
        let dt = dt.clamp(0., 0.1);
        let selected = &snap.cars[snap.showroom_car_index];
        for car in intermediate.iter().chain(std::iter::once(selected)) {
            self.pick(car, snap.orbit_yaw_rad);
        }
        let mut visible = self.line.len();
        if let Some(run) = &mut self.convoy {
            run.idle += dt;
            // A fast flick holds the wide view a little longer for comparison.
            let returning = run.idle - (0.55 + 0.32 * run.cadence);
            // Carry the final wheel angles through the parked shot.
            self.roll_m +=
                dt * (5.4 + 3.6 * run.cadence) * (1. - smooth(returning / RETURN_SECONDS));
            if returning < 1.32 {
                snap.garage_motion =
                    Some(run.advance(&mut self.line, self.selected, self.side, dt, returning));
            }
        } else if self.line.len() == 2 {
            if self.selected == 0 {
                self.single -= dt / 0.32;
            } else {
                self.single += dt / SINGLE_SECONDS;
            }
            if self.single < 1. && (self.single > 0. || self.selected == 1) {
                snap.garage_motion = Some(self.single_frame(self.single));
                visible = if self.single < ENTER { 1 } else { 2 };
            }
        }
        if snap.garage_motion.is_none() && self.line.len() > 1 {
            self.line.swap(0, self.selected);
            self.line.truncate(1);
            self.selected = 0;
            self.single = 0.;
            self.convoy = None;
            visible = 1;
        }
        let anchor = snap.cars.get(snap.player_index).unwrap_or(selected);
        let pose = (
            anchor.pos_m,
            anchor.heading_rad,
            anchor.road_pitch_rad,
            anchor.road_roll_rad,
        );
        snap.cars.clear();
        for entry in &self.line[..visible] {
            let mut car = entry.car.clone();
            (
                car.pos_m,
                car.heading_rad,
                car.road_pitch_rad,
                car.road_roll_rad,
            ) = pose;
            for wheel in &mut car.wheels {
                wheel.spin_rad += self.roll_m / wheel.radius_m.max(0.15);
            }
            snap.cars.push(car);
        }
        snap.player_index = 0;
        snap.showroom_car_index = if self.convoy.is_some() {
            self.selected
        } else {
            usize::from(self.single >= 0.5)
        };
    }

    fn single_frame(&self, t: f32) -> GarageMotion {
        let u = ((t - 0.04) / 0.92).clamp(0., 1.);
        let wave = (PI * t).sin();
        let gap = spacing(&self.line[0].car, &self.line[1].car);
        // Reverse the departure curve to arrive at rest.
        let travel = |p: f32| {
            let q = 2. * p;
            if q < 1. {
                gap * 0.5 * q * q
            } else {
                gap * (q - 0.5) + 5. * (q - 1.).powi(3)
            }
        };
        let car = &self.line[usize::from(t >= 0.5)].car;
        let rpm = 0.13 + 0.64 * smooth(t / 0.38) - 0.71 * smooth((t - 0.38) / 0.58);
        GarageMotion {
            side: self.side,
            arc: wave * wave,
            pan: 0.78 * (2. * PI * t).sin() * wave,
            widen: smooth((t.min(1. - t) - ENTER) / (0.5 - ENTER)),
            half_span: gap * 0.91,
            length: car.length_m,
            height: car.height_m,
            marker: 0.,
            offsets: vec![travel(u), -travel(1. - u)],
            braking: (0.51..0.96).contains(&t),
            pitch: 0.029 * smooth((t - 0.5) / 0.22) * (1. - smooth((t - 0.80) / 0.12))
                - 0.007 * smooth((t - 0.9) / 0.045) * (1. - smooth((t - 0.945) / 0.055)),
            sound: (rpm, t < 0.42, 0.12 * wave),
        }
    }
}

impl Convoy {
    fn advance(
        &mut self,
        line: &mut [Entry],
        selected: usize,
        side: f32,
        dt: f32,
        returning: f32,
    ) -> GarageMotion {
        let mut offsets = Vec::with_capacity(line.len());
        let mut distance = 0.;
        offsets.push(0.);
        for pair in line.windows(2) {
            distance += spacing(&pair[0].car, &pair[1].car);
            offsets.push(distance);
        }
        let first = &line[0].car;
        let last = &line.last().unwrap().car;
        let front = first.length_m * 0.5 + first.body_center_offset_m;
        let rear = distance + last.length_m * 0.5 - last.body_center_offset_m;
        let half = (front + rear) * 0.5;
        // Dampen the last few centimetres before dropping the extra models.
        let rate = 8. + 3.5 * self.cadence + 5. * smooth((returning - 0.65) / 0.35);
        let settle = smooth(returning / RETURN_SECONDS);
        let wide = 1. - settle;
        let center = (rear - front) * 0.5;
        let focus = center + (offsets[selected] - center) * settle;
        let length = self.length.follow(line[selected].car.length_m, rate, dt);
        let height = self.height.follow(line[selected].car.height_m, rate, dt);
        // The camera tracks the common forward travel. The cars separate only
        // on release, so reversing the scroll selects a car already in line.
        let depart = (half + 12.) * smooth(returning / 0.82);
        let mut previous = None;
        for (i, (x, entry)) in offsets.iter_mut().zip(line).enumerate() {
            let exit = match i.cmp(&selected) {
                std::cmp::Ordering::Less => depart,
                std::cmp::Ordering::Equal => 0.,
                std::cmp::Ordering::Greater => -depart,
            };
            let target = focus - *x + exit;
            *x = entry.offset.follow(target, rate, dt);
            if let Some((ahead, lead)) = previous {
                *x = x.min(ahead - spacing(lead, &entry.car));
                entry.offset.value = *x;
            }
            previous = Some((*x, &entry.car));
        }
        let widen = self.widen.follow(wide, rate, dt).clamp(0., 1.);
        let arc = self.arc.follow(wide, rate, dt).clamp(0., 1.);
        let half_span = self
            .half_span
            .follow(half * (1.10 + 0.055 * self.cadence), rate, dt);
        let braking = smooth(returning / 0.45) * (1. - smooth((returning - 0.53) / 0.45));
        GarageMotion {
            side,
            arc,
            pan: self.pan.follow(0., rate, dt),
            widen,
            half_span,
            length,
            height,
            offsets,
            marker: widen,
            braking: braking > 0.25,
            pitch: 0.024 * braking,
            sound: ((0.27 + 0.16 * self.cadence) * widen, false, 0.),
        }
    }
}

impl GarageMotion {
    pub fn sound(&self) -> (f32, bool, f32) {
        self.sound
    }
    pub(crate) fn stage(&self, snap: &mut RenderSnapshot3d, cam: &mut Camera3dState, aspect: f32) {
        let Some(lead) = snap.cars.first() else {
            return;
        };
        let origin = lead.pos_m;
        let forward = lead.forward_xz();
        let side = lead.right_xz();
        let offset = cam.eye - origin;
        let yaw = snap.orbit_yaw_rad;
        let delta = self.side * 1.535 - yaw;
        let angle = yaw + delta.sin().atan2(delta.cos()) * self.arc;
        let half_width = (cam.fov_y_rad * 0.5).tan() * aspect;
        let radius = offset.x.hypot(offset.z);
        let fit = (self.half_span / half_width).max(4.05);
        let distance = radius + (fit - radius) * self.widen;
        let aim_y = self.height * 0.48 + (0.62 - self.height * 0.48) * self.widen;
        let lift = offset.y + (1.15 + 0.12 * (self.half_span - 5.).max(0.) - offset.y) * self.widen;
        cam.target = origin + forward * self.pan + Vec3::Y * aim_y;
        cam.eye = origin
            + forward * (angle.cos() * distance + self.pan)
            + side * (angle.sin() * distance)
            + Vec3::Y * lift;

        // Keep the driveway clear of an end-on or wheel-level camera.
        let reach = radius * half_width;
        let bend = (reach * 2. + 3.) * (1. - smooth((angle.sin().abs() - 0.2) / 0.55));
        let lateral = side * (-self.side * angle.cos() * bend);
        for (i, (car, &x)) in snap.cars.iter_mut().zip(&self.offsets).enumerate() {
            let direction = forward + Vec3::Y * car.road_pitch_rad.tan();
            car.pos_m += direction * x + lateral * x.signum() * smooth((x.abs() - 2.) / 5.);
            for wheel in &mut car.wheels {
                wheel.spin_rad += x / wheel.radius_m.max(0.15);
            }
            if i == snap.showroom_car_index {
                car.braking_visual = self.braking;
                car.pitch_rad += self.pitch;
            }
            if i == 0 && self.offsets.len() == 2 {
                car.pitch_rad -= 0.028 * smooth(x / 0.25) * (1. - smooth((x - 2.) / 4.));
            }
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
        switch.advance(&mut snap, 1. / 60., &[]);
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
            let Some(motion) = snap.garage_motion.clone() else {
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
    fn convoy_keeps_every_pick_and_reuses_visible_cars_on_reversal() {
        let base = fixture();
        let mut switch = GarageSwitch::default();
        let names = ["first", "second", "third", "fourth", "fifth", "sixth"];
        for id in names {
            for _ in 0..5 {
                tick(&mut switch, &base, id);
            }
        }
        for _ in 0..30 {
            tick(&mut switch, &base, "sixth");
        }
        let mut snap = tick(&mut switch, &base, "sixth");
        assert_eq!(
            snap.cars
                .iter()
                .map(|c| c.model_id.as_str())
                .collect::<Vec<_>>(),
            names
        );
        let wide = snap.garage_motion.clone().unwrap();
        assert!(wide.widen > 0.96);
        let mut cam = CameraRig3d::new().update(&snap, |_, _| None);
        wide.stage(&mut snap, &mut cam, 1.2);
        let projection = cam.proj_matrix(1.2) * cam.view_matrix();
        for car in &snap.cars {
            for sign in [-1., 1.] {
                let bumper = car.pos_m
                    + car.forward_xz() * (car.body_center_offset_m + sign * car.length_m * 0.5);
                assert!(projection.project_point3(bumper).x.abs() < 1.);
            }
        }
        let reverse = tick(&mut switch, &base, "third");
        assert_eq!(reverse.cars.len(), 6);
        assert_eq!(reverse.showroom_car_index, 2);
        let next = reverse.garage_motion.unwrap();
        assert!((next.half_span - wide.half_span).abs() < 0.2);
        for _ in 0..142 {
            tick(&mut switch, &base, "third");
        }
        let parked = tick(&mut switch, &base, "third");
        assert!(parked.garage_motion.is_none());
        assert_eq!(parked.cars.len(), 1);
        assert_eq!(parked.cars[0].model_id, "third");
        let fresh = tick(&mut switch, &base, "next");
        assert_eq!(fresh.garage_motion.unwrap().marker, 0.);
    }

    #[test]
    fn faster_input_widens_sooner_and_retargeting_does_not_reset_the_camera() {
        let base = fixture();
        let run = |gap| {
            let mut switch = GarageSwitch::default();
            tick(&mut switch, &base, "a");
            for _ in 0..gap {
                tick(&mut switch, &base, "b");
            }
            for _ in 0..24 {
                tick(&mut switch, &base, "c");
            }
            let frame = tick(&mut switch, &base, "c").garage_motion.unwrap();
            for _ in 0..52 {
                tick(&mut switch, &base, "c");
            }
            let before = tick(&mut switch, &base, "c").garage_motion.unwrap();
            let after = tick(&mut switch, &base, "d").garage_motion.unwrap();
            assert!((before.arc - after.arc).abs() < 0.05);
            assert!((before.half_span - after.half_span).abs() < 0.25);
            frame.half_span
        };
        assert!(run(3) > run(32));
    }

    #[test]
    fn switching_mid_sweep_carries_camera_velocity_at_different_refresh_rates() {
        for hz in [30, 60, 120] {
            let mut switch = GarageSwitch::default();
            let base = fixture();
            tick(&mut switch, &base, "a");
            let mut step = |id: &str| {
                let mut snap = base.clone();
                snap.cars[0].model_id = id.into();
                switch.advance(&mut snap, 1. / hz as f32, &[]);
                snap.garage_motion.unwrap()
            };
            for _ in 0..hz / 3 - 2 {
                step("b");
            }
            let prev = step("b");
            let before = step("b");
            let after = step("c");
            let ratio = (after.arc - before.arc) / (before.arc - prev.arc);
            assert!((0.75..1.6).contains(&ratio), "{hz} Hz handoff {ratio}");
        }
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
        assert_eq!(switch.line.len(), 1);
    }

    #[test]
    fn one_frame_batch_preserves_order_and_long_scroll_bounds_resident_models() {
        let mut snap = fixture();
        let mut switch = GarageSwitch::default();
        tick(&mut switch, &snap, "0");
        let intermediate: Vec<_> = (1..5)
            .map(|i| {
                let mut car = snap.cars[0].clone();
                car.model_id = i.to_string();
                car.length_m = 3. + i as f32;
                car.body_center_offset_m = i as f32 * 0.1;
                car
            })
            .collect();
        snap.cars[0].model_id = "5".into();
        let base = snap.clone();
        switch.advance(&mut snap, 1. / 60., &intermediate);
        assert_eq!(snap.cars.len(), 6);
        for (i, car) in snap.cars.iter().enumerate() {
            assert_eq!(car.model_id, i.to_string());
        }
        for i in 6..90 {
            let next = tick(&mut switch, &base, &i.to_string());
            assert!(next.cars.len() <= MAX_CONVOY);
            assert_eq!(next.cars[next.showroom_car_index].model_id, i.to_string());
            let motion = next.garage_motion.unwrap();
            for (pair, x) in next.cars.windows(2).zip(motion.offsets.windows(2)) {
                assert!(x[0] - x[1] + 0.001 >= spacing(&pair[0], &pair[1]));
            }
        }
        for _ in 0..140 {
            tick(&mut switch, &base, "89");
        }
        assert_eq!(switch.line.len(), 1);
        assert_eq!(switch.line[0].car.model_id, "89");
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

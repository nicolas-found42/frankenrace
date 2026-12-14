//! Endpoints from PhysicsSettings.ini. The interpolation, geometry and
//! treatment of multiple cars are estimates pending controlled runs.
use crate::{CarState, WORLD_UNITS_PER_METER, dynamics::aero_load, vehicle::RunningGear};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub(crate) struct Draft {
    pub drag: f64,
    pub front: f64,
    pub rear: f64,
}

impl Draft {
    pub const CLEAN: Self = Self {
        drag: 1.,
        front: 1.,
        rear: 1.,
    };

    fn blend(self, other: Self, t: f64) -> Self {
        Self {
            drag: lerp([self.drag, other.drag], t),
            front: lerp([self.front, other.front], t),
            rear: lerp([self.rear, other.rear], t),
        }
    }
}

impl From<f64> for Draft {
    // Legacy callers supply a normalized slipstream strength.
    fn from(strength: f64) -> Self {
        Self {
            drag: 1. - 0.22 * strength.clamp(0., 1.),
            ..Self::CLEAN
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Aero {
    drag_speed: [f64; 2],
    drag_scale: [f64; 2],
    speed: [f64; 2],
    start: [f64; 2],
    fade: [f64; 2],
    end: [f64; 2],
    lateral_start: [f64; 2],
    lateral_end: [f64; 2],
    downforce_weight: f64,
    drag_weight: f64,
    load: [f64; 2],
    following: [Draft; 2],
    leading: Draft,
}

fn lerp([a, b]: [f64; 2], t: f64) -> f64 {
    a + (b - a) * t
}

fn fraction([a, b]: [f64; 2], x: f64) -> f64 {
    ((x - a) / (b - a)).clamp(0., 1.)
}

impl Aero {
    pub(super) fn valid(&self) -> bool {
        [self.drag_speed, self.speed, self.load]
            .iter()
            .all(|&[a, b]| a >= 0. && b > a)
            && self.speed[0] > 0.
            && (0..2).all(|i| {
                self.start[i] > 0.
                    && self.start[i] <= self.fade[i]
                    && self.end[i] > self.fade[i]
                    && self.lateral_start[i] >= 0.
                    && self.lateral_end[i] > self.lateral_start[i]
                    && self.drag_scale[i] > 0.
            })
            && self.following.iter().chain([&self.leading]).all(|d| {
                [d.drag, d.front, d.rear]
                    .iter()
                    .all(|x| (0.0..=1.0).contains(x))
            })
    }

    pub(crate) fn drag_at(&self, speed: f64) -> f64 {
        lerp(self.drag_scale, fraction(self.drag_speed, speed))
    }

    fn strength(&self, speed: f64, along: f64, across_widths: f64) -> f64 {
        let t = fraction(self.speed, speed);
        let distance = fraction([0., lerp(self.start, t)], along)
            * (1. - fraction([lerp(self.fade, t), lerp(self.end, t)], along));
        let lateral = 1.
            - fraction(
                [lerp(self.lateral_start, t), lerp(self.lateral_end, t)],
                across_widths,
            );
        fraction([0., self.speed[0]], speed) * distance * lateral
    }

    pub(crate) fn draft(
        &self,
        i: usize,
        gear: &RunningGear,
        cars: &[CarState],
        prepared: &[Option<RunningGear>],
    ) -> Draft {
        let car = &cars[i];
        let eligible = |c: &CarState| c.pit_phase < 2 && !c.finished && c.v_fwd > 0.;
        if !eligible(car) {
            return Draft::CLEAN;
        }
        let (sin, cos) = car.angle.sin_cos();
        let mut best = 0.;
        let mut following = false;
        // Use a single strongest wake, so a long pack cannot compound reductions.
        for (j, other) in cars.iter().enumerate() {
            let Some(peer) = &prepared[j] else { continue };
            if i == j || !eligible(other) || (other.angle - car.angle).cos() < 0.9 {
                continue;
            }
            let dx = (other.x - car.x) / WORLD_UNITS_PER_METER;
            let dy = (other.y - car.y) / WORLD_UNITS_PER_METER;
            let along = dx * cos + dy * sin;
            // Compare against the local road plane to reject traffic on bridges.
            if (other.elev_m - car.elev_m - along * car.road_pitch_rad.tan()).abs() > 2. {
                continue;
            }
            let width = if along > 0. {
                peer.width_m
            } else {
                gear.width_m
            };
            let speed = car.v_fwd.min(other.v_fwd) / WORLD_UNITS_PER_METER;
            let strength = self.strength(
                speed,
                along.abs(),
                (dy * cos - dx * sin).abs() / width.max(0.1),
            );
            if strength > best {
                best = strength;
                following = along > 0.;
            }
        }
        let effect = if following {
            // The importer interprets the authored forces as newtons at 50 mph.
            let area =
                gear.lift_area_m2 * self.downforce_weight + gear.drag_area_m2 * self.drag_weight;
            let t = fraction(self.load, aero_load(area, 50. * 0.44704));
            self.following[0].blend(self.following[1], t)
        } else {
            self.leading
        };
        Draft::CLEAN.blend(effect, best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_uses_speed_distance_width_and_relative_position() {
        let scales = |drag, front, rear| Draft { drag, front, rear };
        let mut aero = Aero {
            drag_speed: [90., 100.],
            drag_scale: [1., 1.4],
            speed: [20., 60.],
            start: [4., 4.],
            fade: [6., 8.],
            end: [20., 40.],
            lateral_start: [0.5, 0.5],
            lateral_end: [1.5, 1.5],
            downforce_weight: 1.,
            drag_weight: 0.,
            load: [0., 400.],
            following: [scales(0.9, 0.8, 0.9), scales(0.7, 0.5, 0.6)],
            leading: scales(0.96, 0.98, 0.95),
        };
        assert!(aero.valid());
        assert_eq!(aero.drag_at(80.), 1.);
        assert_eq!(aero.drag_at(95.), 1.2);
        assert_eq!(aero.drag_at(110.), 1.4);
        assert_eq!(aero.strength(0., 5., 0.), 0.);
        assert_eq!(aero.strength(20., 20., 0.), 0.);
        assert_eq!(aero.strength(60., 24., 1.), 0.25);

        let track = frankenrace_runtimes::ffi::c_build_track();
        let mut first = crate::physics::create_car(&track, crate::CAR_DEFS[0], 0);
        first.angle = 0.;
        first.x = 0.;
        first.v_fwd = 60. * WORLD_UNITS_PER_METER;
        let mut second = first.clone();
        second.x = 5. * WORLD_UNITS_PER_METER;
        let mut gear = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0011")
            .unwrap()
            .running_gear();
        gear.lift_area_m2 = 3.;
        let prepared = [Some(gear); 3];
        let mut cars = [first, second.clone(), second];
        let wake = |i, cars: &[CarState]| aero.draft(i, &gear, cars, &prepared);
        assert_eq!(wake(0, &cars), aero.following[1]);
        assert_eq!(wake(1, &cars), aero.leading);
        assert_eq!(wake(0, &cars[..2]), wake(0, &cars));
        cars[1].elev_m += 5.;
        assert_eq!(wake(0, &cars[..2]), Draft::CLEAN);
        cars[1] = cars[2].clone();
        cars[1].angle = std::f64::consts::PI;
        assert_eq!(wake(0, &cars[..2]), Draft::CLEAN);
        cars[1] = cars[2].clone();
        cars[1].pit_phase = 2;
        assert_eq!(wake(0, &cars[..2]), Draft::CLEAN);
        aero.end[0] = aero.fade[0];
        assert!(!aero.valid());
    }
}

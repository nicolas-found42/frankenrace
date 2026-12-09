//! Instantaneous planar contact between the car's rectangular footprint and a fixed wall.
//! Normal points into the track. Tangent is the normal rotated 90 degrees counterclockwise.

const RESTITUTION: f64 = 0.48; // Retain the game's effective rigid-wall restitution.
const FRICTION: f64 = 0.25; // Estimated car-body/wall impulse ratio at the sliding limit.

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) struct WallStrike {
    pub point_world_m: [f64; 2],
    pub inward_normal_world: [f64; 2],
    pub approaching_mps: f64,
    pub normal_impulse_ns: f64,
    /// Positive along the inward normal rotated 90 degrees counterclockwise.
    pub tangent_impulse_ns: f64,
    pub angular_impulse_z_nms: f64,
}

pub(crate) struct WallContact {
    pub extent_m: f64,
    tangent_m: f64,
    face_half_span_m: f64,
}

pub(crate) struct Impact {
    pub delta_normal_mps: f64,
    pub delta_tangent_mps: f64,
    pub delta_yaw_rad_s: f64,
    pub approaching_mps: f64,
    pub contact_tangent_m: f64,
}

impl WallContact {
    /// Projections of the car's forward axis onto the inward normal and the wall tangent.
    pub fn new(forward_n: f64, forward_t: f64, length_m: f64, width_m: f64) -> Self {
        let mut contact = Self {
            extent_m: 0.0,
            tangent_m: 0.0,
            face_half_span_m: 0.0,
        };
        for (n, t, half_extent) in [
            (forward_n, forward_t, 0.5 * length_m),
            (-forward_t, forward_n, 0.5 * width_m),
        ] {
            contact.extent_m += half_extent * n.abs();
            if n.abs() < 1e-12 {
                contact.face_half_span_m += half_extent * t.abs();
            } else {
                contact.tangent_m -= half_extent * n.signum() * t;
            }
        }
        contact
    }

    pub fn resolve(&self, vn: f64, vt: f64, yaw: f64, mass: f64, inertia: f64) -> Option<Impact> {
        let span = self.face_half_span_m;
        let arm = self.tangent_m + span * yaw.signum();
        let incoming = vn - yaw * arm;
        if incoming >= 0.0 {
            return None;
        }
        if span == 0.0 {
            return Some(self.corner_impact(arm, incoming, vt, yaw, mass, inertia));
        }

        // For an aligned face solve both endpoint normal constraints. Start with
        // the more rapidly approaching end. K is the endpoint's inverse effective
        // mass; the opposite end sees the opposite rotational contribution.
        let kn = 1.0 / mass + span * span / inertia;
        let normal_only = -(1.0 + RESTITUTION) * incoming / kn;
        let other = vn + yaw * arm;
        let other_target = -RESTITUTION * other.min(0.0);
        let other_after_normal = other + normal_only * (1.0 / mass - span * span / inertia);
        if other_after_normal >= other_target {
            let mut hit = self.corner_impact(arm, incoming, vt, yaw, mass, inertia);
            let other_after = other + hit.delta_normal_mps + arm * hit.delta_yaw_rad_s;
            if other_after < other_target {
                // Keep the first endpoint's rebound while reducing the coupled
                // friction impulse just enough to keep the opposite end clear.
                let alpha =
                    (other_after_normal - other_target) / (other_after_normal - other_after);
                let base_n = normal_only / mass;
                let base_w = -arm * normal_only / inertia;
                hit.delta_normal_mps = base_n + alpha * (hit.delta_normal_mps - base_n);
                hit.delta_yaw_rad_s = base_w + alpha * (hit.delta_yaw_rad_s - base_w);
                hit.delta_tangent_mps *= alpha;
            }
            return Some(hit);
        }

        // Both endpoints participate. Their target velocities set the net normal
        // impulse and moment. Friction can move the centre of pressure inside
        // the face while preserving those velocities.
        let target = -RESTITUTION * incoming;
        let out_n = (target + other_target) * 0.5;
        let out_yaw = (other_target - target) / (2.0 * arm);
        let jn = mass * (out_n - vn);
        let moment = inertia * (out_yaw - yaw);
        let rn = -self.extent_m;
        let min_jt = ((moment + span * jn) / rn).max(-FRICTION * jn).min(0.0);
        let max_jt = ((moment - span * jn) / rn).min(FRICTION * jn).max(0.0);
        let stop_at_wall = -mass * (vt + out_yaw * rn);
        let stop_at_center = -mass * vt;
        let jt = stop_at_wall
            .clamp(stop_at_center.min(0.0), stop_at_center.max(0.0))
            .clamp(min_jt, max_jt);
        Some(Impact {
            delta_normal_mps: jn / mass,
            delta_tangent_mps: jt / mass,
            delta_yaw_rad_s: out_yaw - yaw,
            approaching_mps: -incoming,
            contact_tangent_m: (rn * jt - moment) / jn,
        })
    }

    fn corner_impact(
        &self,
        tangent_arm: f64,
        normal_speed: f64,
        vt: f64,
        yaw: f64,
        mass: f64,
        inertia: f64,
    ) -> Impact {
        let normal_arm = -self.extent_m;
        let tangent_speed = vt + yaw * normal_arm;
        let kn = 1.0 / mass + tangent_arm.powi(2) / inertia;
        let kt = 1.0 / mass + normal_arm.powi(2) / inertia;
        let cross = -tangent_arm * normal_arm / inertia;
        let compression = -normal_speed / kn;
        // Compress to zero normal contact velocity. Try stick, then slide on the
        // Coulomb boundary. The two impulse components couple through yaw.
        let stick_t = -(tangent_speed + cross * compression) / (kt - cross * cross / kn);
        let stick_n = compression - cross * stick_t / kn;
        let (jn, jt) = if stick_t.abs() <= FRICTION * stick_n {
            (stick_n, stick_t)
        } else {
            let slope = FRICTION * stick_t.signum();
            let slide_n = -normal_speed / (kn + slope * cross);
            (slide_n, slope * slide_n)
        };
        // Only the normal mode returns stored energy. This restores the specified
        // contact separation speed and bounds rebound energy by compression work.
        let normal_impulse = jn + RESTITUTION * compression;
        Impact {
            delta_normal_mps: normal_impulse / mass,
            delta_tangent_mps: jt / mass,
            delta_yaw_rad_s: (normal_arm * jt - tangent_arm * normal_impulse) / inertia,
            approaching_mps: -normal_speed,
            contact_tangent_m: tangent_arm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car_catalog;

    #[test]
    fn head_on_contact_keeps_its_heading_and_a_rotating_face_can_hit_at_rest() {
        let face = WallContact::new(-1.0, 0.0, 5.0, 2.0);
        let head_on = face.resolve(-20.0, 0.0, 0.0, 1000.0, 2400.0).unwrap();
        assert_eq!(head_on.delta_yaw_rad_s, 0.0);
        assert_eq!(head_on.contact_tangent_m, 0.0);
        assert!((head_on.delta_normal_mps - 29.6).abs() < 1e-12);
        assert!(face.resolve(1.0, 2.0, 0.0, 1000.0, 2400.0).is_none());

        let left = face.resolve(0.0, 0.0, 1.0, 1000.0, 2400.0).unwrap();
        let right = face.resolve(0.0, 0.0, -1.0, 1000.0, 2400.0).unwrap();
        assert_eq!(left.approaching_mps, 1.0);
        assert!(left.delta_yaw_rad_s < 0.0);
        assert_eq!(left.delta_yaw_rad_s, -right.delta_yaw_rad_s);
        assert_eq!(left.delta_normal_mps, right.delta_normal_mps);
        assert_eq!(left.delta_tangent_mps, -right.delta_tangent_mps);
    }

    #[test]
    fn a_grazing_contact_cannot_remove_a_fixed_fraction_of_high_tangent_speed() {
        let contact = WallContact::new(0.0, 1.0, 4.0, 1.8);
        let graze = contact.resolve(-0.001, 35.0, 0.0, 1000.0, 1600.0).unwrap();
        assert!(graze.delta_tangent_mps.abs() <= FRICTION * graze.delta_normal_mps);
        assert!(graze.delta_tangent_mps < 0.0);
        assert!(graze.delta_tangent_mps.abs() < 0.001);
        assert_eq!(graze.delta_yaw_rad_s, 0.0);
    }

    #[test]
    fn garage_footprints_separate_dissipate_and_account_for_both_impulses() {
        for car in &car_catalog().cars {
            let gear = car.running_gear();
            let mass = gear.operating_mass_kg();
            let inertia = gear.yaw_inertia_kg_m2();
            for degrees in [0.0_f64, 0.01, 25.4, 60.0, 90.0, 134.0, 180.0, 225.0] {
                let (forward_n, forward_t) = degrees.to_radians().sin_cos();
                let wall = WallContact::new(forward_n, forward_t, gear.length_m, gear.width_m);
                for (vn, vt, yaw) in [
                    (-12.0, 26.0, 0.0),
                    (-12.0, -26.0, 0.0),
                    (-4.0, 0.0, 2.0),
                    (-10.6, -30.0, 6.0),
                    (-0.01, 35.0, -0.1),
                    (0.0, -0.2, 3.0),
                    (-2.0, 0.01, -0.2),
                    (0.1, 15.0, 1.0),
                    (1.0, 0.2, 0.0),
                ] {
                    let fastest_approach =
                        vn - yaw * wall.tangent_m - f64::abs(yaw) * wall.face_half_span_m;
                    let Some(hit) = wall.resolve(vn, vt, yaw, mass, inertia) else {
                        assert!(fastest_approach >= -1e-10);
                        continue;
                    };
                    let jn = mass * hit.delta_normal_mps;
                    let jt = mass * hit.delta_tangent_mps;
                    let moment = -wall.extent_m * jt - hit.contact_tangent_m * jn;
                    assert!(jn > 0.0 && jt.abs() <= FRICTION * jn + 1e-9);
                    assert!((moment - inertia * hit.delta_yaw_rad_s).abs() < 1e-7);
                    let after_n = vn + hit.delta_normal_mps;
                    let after_t = vt + hit.delta_tangent_mps;
                    let after_w = yaw + hit.delta_yaw_rad_s;
                    let closing = vn - yaw * hit.contact_tangent_m;
                    let separating = after_n - after_w * hit.contact_tangent_m;
                    assert!(separating >= -1e-9);
                    if wall.face_half_span_m == 0.0 {
                        assert!((separating + RESTITUTION * closing).abs() < 1e-9);
                    } else {
                        assert!(hit.contact_tangent_m.abs() <= wall.face_half_span_m + 1e-10);
                        for arm in [-wall.face_half_span_m, wall.face_half_span_m] {
                            let target = -RESTITUTION * (vn - yaw * arm).min(0.0);
                            assert!(after_n - after_w * arm >= target - 1e-9);
                        }
                    }
                    let energy =
                        |n: f64, t: f64, w: f64| 0.5 * (mass * (n * n + t * t) + inertia * w * w);
                    assert!(energy(after_n, after_t, after_w) <= energy(vn, vt, yaw) + 1e-7);
                }
            }
        }
    }
}

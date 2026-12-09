//! Flat-road lean equilibrium and the nominal rider used by the chassis solver.

// UNECE GTR No. 2 road-test rider mass. No passenger or cargo is modeled.
pub(crate) const RIDER_MASS_KG: f64 = 75.0;
pub(crate) const GASOLINE_KG_PER_L: f64 = 0.74;
// An upright rider's seated center of mass is estimated at 1 m above the road.
pub(crate) const RIDER_CG_HEIGHT_M: f64 = 1.0;
// Time constant of the display/controller approximation, not a measured frame property.
const LEAN_RESPONSE_S: f64 = 0.20;

pub(crate) fn step_lean(lean_rad: f64, lateral_mps2: f64, gravity_mps2: f64, dt: f64) -> f64 {
    let equilibrium = lateral_mps2.atan2(gravity_mps2);
    lean_rad + (equilibrium - lean_rad) * -(-dt / LEAN_RESPONSE_S).exp_m1()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_4;

    #[test]
    fn lean_tracks_signed_steady_state_without_overshoot() {
        let gravity = 9.81;
        let left = step_lean(0.0, gravity, gravity, 2.0);
        let right = step_lean(0.0, -gravity, gravity, 2.0);
        assert!((left - FRAC_PI_4).abs() < 0.0001);
        assert_eq!(left, -right);
        assert!(step_lean(left, 0.0, gravity, 0.2).abs() < left.abs());
    }

    #[test]
    fn constant_corner_is_independent_of_substep_size() {
        let coarse = step_lean(0.3, -4.0, 9.81, 0.1);
        let fine = (0..10).fold(0.3, |lean, _| step_lean(lean, -4.0, 9.81, 0.01));
        assert!((coarse - fine).abs() < 1e-12);
    }
}

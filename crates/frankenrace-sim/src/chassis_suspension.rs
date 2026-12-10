//! Four-wheel contact geometry, Ackermann/4WS steering, and 6-DOF sprung-body
//! roll/pitch/heave suspension dynamics.

use std::f64::consts::TAU;

pub const FL: usize = 0;
pub const FR: usize = 1;
pub const RL: usize = 2;
pub const RR: usize = 3;

/// Per-axle spring, damper, anti-roll bar, and static alignment parameters.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct SuspensionSpec {
    /// Per-wheel effective spring rate at the contact patch (N/m).
    pub front_spring_rate_n_m: f64,
    pub rear_spring_rate_n_m: f64,
    /// Stabilizer (anti-roll bar) stiffness level (GT4 scale 1..=7; 0 disables ARB).
    pub front_stabilizer: f64,
    pub rear_stabilizer: f64,
    /// Bound (compression) and rebound (extension) damper levels (GT4 scale 1..=10).
    pub damper_bound_front: f64,
    pub damper_rebound_front: f64,
    pub damper_bound_rear: f64,
    pub damper_rebound_rear: f64,
    /// Static negative camber magnitude in degrees (positive value = top leaned inward).
    pub camber_front_deg: f64,
    pub camber_rear_deg: f64,
    /// Static toe-in per wheel in radians (positive = front of tire points inward).
    pub toe_front_rad: f64,
    pub toe_rear_rad: f64,
    /// Nominal static ride heights (m).
    pub ride_height_front_m: f64,
    pub ride_height_rear_m: f64,
}

impl SuspensionSpec {
    /// Physically scaled street-car suspension when donor spring rates are absent.
    pub fn default_for_chassis(mass_kg: f64, front_weight: f64) -> Self {
        let m = mass_kg.max(200.0);
        let fw = front_weight.clamp(0.25, 0.75);
        // 1.55 Hz natural ride frequency per corner for typical passenger/sports cars.
        let omega = TAU * 1.55;
        let omega_sq = omega * omega;
        Self {
            front_spring_rate_n_m: 0.5 * m * fw * omega_sq,
            rear_spring_rate_n_m: 0.5 * m * (1.0 - fw) * omega_sq,
            front_stabilizer: 1.0,
            rear_stabilizer: 1.0,
            damper_bound_front: 2.0,
            damper_rebound_front: 3.0,
            damper_bound_rear: 2.0,
            damper_rebound_rear: 3.0,
            camber_front_deg: 0.5,
            camber_rear_deg: 0.5,
            toe_front_rad: 0.0,
            toe_rear_rad: 0.0,
            ride_height_front_m: 0.13,
            ride_height_rear_m: 0.13,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.front_spring_rate_n_m.is_finite()
            && self.front_spring_rate_n_m > 0.0
            && self.rear_spring_rate_n_m.is_finite()
            && self.rear_spring_rate_n_m > 0.0
            && self.front_stabilizer.is_finite()
            && self.front_stabilizer >= 0.0
            && self.rear_stabilizer.is_finite()
            && self.rear_stabilizer >= 0.0
            && self.camber_front_deg.is_finite()
            && self.camber_rear_deg.is_finite()
            && self.toe_front_rad.is_finite()
            && self.toe_rear_rad.is_finite()
    }

    /// Effective axle roll stiffnesses `(front, rear)` in N·m/rad.
    pub fn axle_roll_stiffness(&self, front_track_m: f64, rear_track_m: f64) -> (f64, f64) {
        let arb_factor = |stab: f64| {
            if stab <= 0.0 {
                0.0
            } else {
                0.14 + 0.08 * stab.clamp(0.0, 10.0)
            }
        };
        let kf = self.front_spring_rate_n_m * (1.0 + arb_factor(self.front_stabilizer));
        let kr = self.rear_spring_rate_n_m * (1.0 + arb_factor(self.rear_stabilizer));
        (
            0.5 * kf * front_track_m * front_track_m,
            0.5 * kr * rear_track_m * rear_track_m,
        )
    }
}

/// Dynamic sprung-body roll, pitch, and heave states.
///
/// Sign conventions (matching right-handed body axes: +x forward, +y left, +z up):
/// - `roll_rad > 0`: body leans right (under a left turn, `ay > 0`), loading FR/RR.
/// - `pitch_rad > 0`: nose dips down (under braking, `ax < 0`), loading FL/FR.
/// - `heave_m > 0`: body compresses downward toward the road (under downforce).
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct BodyAttitude {
    pub roll_rad: f64,
    pub roll_rate_rad_s: f64,
    pub pitch_rad: f64,
    pub pitch_rate_rad_s: f64,
    pub heave_m: f64,
    pub heave_rate_mps: f64,
}

/// Wheel `(x, y)` coordinates in the body frame relative to CG (+x forward, +y left).
pub fn wheel_body_positions(
    wheelbase_m: f64,
    front_weight: f64,
    front_track_m: f64,
    rear_track_m: f64,
) -> [[f64; 2]; 4] {
    let front_arm = wheelbase_m * (1.0 - front_weight);
    let rear_arm = wheelbase_m * front_weight;
    let half_tf = 0.5 * front_track_m;
    let half_tr = 0.5 * rear_track_m;
    [
        [front_arm, half_tf],   // FL
        [front_arm, -half_tf],  // FR
        [-rear_arm, half_tr],   // RL
        [-rear_arm, -half_tr],  // RR
    ]
}

/// Per-wheel steer angles `[FL, FR, RL, RR]` in radians (+turns left), combining
/// Ackermann front linkage geometry, optional rear 4WS, and static toe-in.
pub fn wheel_steer_angles(
    front_steer_rad: f64,
    rear_steer_rad: f64,
    wheelbase_m: f64,
    front_track_m: f64,
    rear_track_m: f64,
    toe_front_rad: f64,
    toe_rear_rad: f64,
) -> [f64; 4] {
    let (fl, fr) = ackermann_pair(front_steer_rad, wheelbase_m, front_track_m);
    let (rl, rr) = ackermann_pair(rear_steer_rad, wheelbase_m, rear_track_m);
    // Positive toe-in turns the left wheel slightly right (-angle) and right wheel slightly left (+angle).
    [
        fl - toe_front_rad,
        fr + toe_front_rad,
        rl - toe_rear_rad,
        rr + toe_rear_rad,
    ]
}

fn ackermann_pair(center_angle: f64, wheelbase_m: f64, track_m: f64) -> (f64, f64) {
    if center_angle.abs() < 1e-9 || wheelbase_m <= 0.0 || track_m <= 0.0 {
        return (center_angle, center_angle);
    }
    let (s, c) = center_angle.sin_cos();
    let half_t = 0.5 * track_m;
    let left = (wheelbase_m * s).atan2((wheelbase_m * c - half_t * s).max(1e-3));
    let right = (wheelbase_m * s).atan2((wheelbase_m * c + half_t * s).max(1e-3));
    (left, right)
}

/// Dynamic camber angle (radians) at each wheel relative to the road plane.
///
/// Sign convention: negative camber means the top of the tire leans *toward* the turn center
/// (beneficial for the outside wheel); positive camber means the top leans *away* from the turn
/// center (detrimental roll-induced positive camber on the outside wheel).
///
/// Returned as signed road-relative camber per corner: negative = top leaned inward toward
/// chassis centerline (good), positive = top leaned outward away from chassis centerline (bad).
pub fn wheel_dynamic_camber_rad(susp: &SuspensionSpec, roll_rad: f64) -> [f64; 4] {
    let front_static = -susp.camber_front_deg.to_radians();
    let rear_static = -susp.camber_rear_deg.to_radians();
    // Multi-link / double-wishbone camber recovery absorbs ~65% of body roll,
    // leaving ~35% of body roll as camber change relative to the pavement.
    // When roll_rad > 0 (left turn, body leans right):
    //   - Right (outside) wheels gain positive camber (+roll * 0.35)
    //   - Left (inside) wheels gain negative camber (-roll * 0.35)
    let roll_camber = 0.35 * roll_rad;
    [
        front_static - roll_camber, // FL
        front_static + roll_camber, // FR
        rear_static - roll_camber,  // RL
        rear_static + roll_camber,  // RR
    ]
}

fn damping_ratio_from_gt4(level: f64) -> f64 {
    // Map GT4 damper level 1..=10 into realistic critical damping ratio 0.38..0.85.
    (0.35 + 0.05 * level.clamp(0.0, 10.0)).clamp(0.30, 0.90)
}

/// Unconditionally stable implicit Backward Euler step for a 1-DOF linear oscillator
/// `inertia * q'' + damping * q' + stiffness * q = forcing`.
fn step_implicit_oscillator(
    q: f64,
    q_dot: f64,
    forcing: f64,
    inertia: f64,
    damping: f64,
    stiffness: f64,
    dt: f64,
) -> (f64, f64) {
    let denom = inertia + dt * damping + dt * dt * stiffness;
    if denom <= 0.0 || !denom.is_finite() {
        return (q, 0.0);
    }
    let next_dot = (inertia * q_dot + dt * (forcing - stiffness * q)) / denom;
    let next_q = q + dt * next_dot;
    (next_q, next_dot)
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct SuspensionStepDiag {
    pub k_roll_f: f64,
    pub k_roll_r: f64,
    pub k_pitch: f64,
    pub k_heave: f64,
    pub c_roll_f: f64,
    pub c_roll_r: f64,
    pub c_pitch: f64,
    pub c_heave: f64,
    pub roll_moment_nm: f64,
    pub pitch_moment_nm: f64,
    pub delta_nx: f64,
    pub delta_ny_f: f64,
    pub delta_ny_r: f64,
    pub roll_bump_stop: bool,
    pub pitch_bump_stop: bool,
    pub heave_bump_stop: bool,
    pub load_clamped: bool,
}

/// Advances sprung-body roll, pitch, and heave, and returns the exact four-corner
/// normal loads `[FL, FR, RL, RR]` in newtons (guaranteed to sum to `static_load + total_aero`).
#[allow(clippy::too_many_arguments)]
pub fn step_suspension_and_loads(
    attitude: &mut BodyAttitude,
    susp: &SuspensionSpec,
    mass_kg: f64,
    length_m: f64,
    width_m: f64,
    height_m: f64,
    wheelbase_m: f64,
    front_weight: f64,
    cg_height_m: f64,
    front_track_m: f64,
    rear_track_m: f64,
    static_load_n: f64,
    front_aero_n: f64,
    rear_aero_n: f64,
    ground_ax_mps2: f64,
    ground_ay_mps2: f64,
    dt: f64,
) -> [f64; 4] {
    step_suspension_and_loads_detailed(
        attitude,
        susp,
        mass_kg,
        length_m,
        width_m,
        height_m,
        wheelbase_m,
        front_weight,
        cg_height_m,
        front_track_m,
        rear_track_m,
        static_load_n,
        front_aero_n,
        rear_aero_n,
        ground_ax_mps2,
        ground_ay_mps2,
        [0.0; 4],
        [0.0; 4],
        dt,
    )
    .0
}

#[allow(clippy::too_many_arguments)]
pub fn step_suspension_and_loads_detailed(
    attitude: &mut BodyAttitude,
    susp: &SuspensionSpec,
    mass_kg: f64,
    length_m: f64,
    width_m: f64,
    height_m: f64,
    wheelbase_m: f64,
    front_weight: f64,
    cg_height_m: f64,
    front_track_m: f64,
    rear_track_m: f64,
    static_load_n: f64,
    front_aero_n: f64,
    rear_aero_n: f64,
    ground_ax_mps2: f64,
    ground_ay_mps2: f64,
    road_heights_m: [f64; 4],
    road_velocities_mps: [f64; 4],
    dt: f64,
) -> ([f64; 4], SuspensionStepDiag) {
    let total_aero = front_aero_n + rear_aero_n;
    let tyre_load = (static_load_n + total_aero).max(0.0);
    if tyre_load <= 0.0 || dt <= 0.0 {
        return ([0.0; 4], SuspensionStepDiag::default());
    }

    let front_arm = wheelbase_m * (1.0 - front_weight);
    let rear_arm = wheelbase_m * front_weight;
    let (k_roll_f, k_roll_r) = susp.axle_roll_stiffness(front_track_m, rear_track_m);
    let k_roll = (k_roll_f + k_roll_r).max(1.0);
    let k_pitch = (2.0 * susp.front_spring_rate_n_m * front_arm * front_arm
        + 2.0 * susp.rear_spring_rate_n_m * rear_arm * rear_arm)
        .max(1.0);
    let k_heave = (2.0 * (susp.front_spring_rate_n_m + susp.rear_spring_rate_n_m)).max(1.0);

    // Sprung body roll & pitch moments of inertia (approximate box with ~85% sprung mass).
    let sprung_mass = (0.86 * mass_kg).max(100.0);
    let i_roll = (sprung_mass * (width_m * width_m + height_m * height_m) / 12.0).max(50.0);
    let i_pitch = (sprung_mass * (length_m * length_m + height_m * height_m) / 12.0).max(100.0);

    // Asymmetric bound vs rebound damping per axle.
    let zeta_roll_f = damping_ratio_from_gt4(
        0.5 * (susp.damper_bound_front + susp.damper_rebound_front),
    );
    let zeta_roll_r = damping_ratio_from_gt4(
        0.5 * (susp.damper_bound_rear + susp.damper_rebound_rear),
    );
    let c_roll_f = 2.0 * zeta_roll_f * (i_roll * (k_roll_f / k_roll) * k_roll_f).sqrt();
    let c_roll_r = 2.0 * zeta_roll_r * (i_roll * (k_roll_r / k_roll) * k_roll_r).sqrt();
    let c_roll = c_roll_f + c_roll_r;

    // When pitching forward (pitch_rate > 0, nose diving): front is in bound, rear in rebound.
    let (front_pitch_level, rear_pitch_level) = if attitude.pitch_rate_rad_s >= 0.0 {
        (susp.damper_bound_front, susp.damper_rebound_rear)
    } else {
        (susp.damper_rebound_front, susp.damper_bound_rear)
    };
    let zeta_pitch = damping_ratio_from_gt4(0.5 * (front_pitch_level + rear_pitch_level));
    let c_pitch = 2.0 * zeta_pitch * (i_pitch * k_pitch).sqrt();

    let heave_level = if attitude.heave_rate_mps >= 0.0 {
        0.5 * (susp.damper_bound_front + susp.damper_bound_rear)
    } else {
        0.5 * (susp.damper_rebound_front + susp.damper_rebound_rear)
    };
    let c_heave = 2.0 * damping_ratio_from_gt4(heave_level) * (sprung_mass * k_heave).sqrt();

    // Elastic share of load transfer goes through springs/dampers (~76% sprung CG height above roll/pitch axis);
    // geometric share (~24%) transfers instantaneously through suspension links and unsprung mass.
    const ELASTIC_SHARE: f64 = 0.76;
    const GEOMETRIC_SHARE: f64 = 1.0 - ELASTIC_SHARE;

    let roll_moment = mass_kg * ground_ay_mps2 * cg_height_m;
    let pitch_moment = -mass_kg * ground_ax_mps2 * cg_height_m;

    let has_road_input = road_heights_m.iter().any(|&z| z != 0.0)
        || road_velocities_mps.iter().any(|&v| v != 0.0);
    let mean_track = 0.5 * (front_track_m + rear_track_m).max(0.5);
    let (z_h, zd_h, theta_r, theta_rd, phi_r, phi_rd, z_warp, zd_warp) = if has_road_input {
        let z_f = 0.5 * (road_heights_m[FL] + road_heights_m[FR]);
        let z_r = 0.5 * (road_heights_m[RL] + road_heights_m[RR]);
        let zd_f = 0.5 * (road_velocities_mps[FL] + road_velocities_mps[FR]);
        let zd_r = 0.5 * (road_velocities_mps[RL] + road_velocities_mps[RR]);
        let z_h = front_weight * z_f + (1.0 - front_weight) * z_r;
        let zd_h = front_weight * zd_f + (1.0 - front_weight) * zd_r;
        let wb = wheelbase_m.max(0.5);
        let theta_r = (z_f - z_r) / wb;
        let theta_rd = (zd_f - zd_r) / wb;
        let z_left = 0.5 * (road_heights_m[FL] + road_heights_m[RL]);
        let z_right = 0.5 * (road_heights_m[FR] + road_heights_m[RR]);
        let zd_left = 0.5 * (road_velocities_mps[FL] + road_velocities_mps[RL]);
        let zd_right = 0.5 * (road_velocities_mps[FR] + road_velocities_mps[RR]);
        let phi_r = (z_right - z_left) / mean_track;
        let phi_rd = (zd_right - zd_left) / mean_track;
        let z_warp = 0.25 * (road_heights_m[FL] - road_heights_m[FR] - road_heights_m[RL] + road_heights_m[RR]);
        let zd_warp = 0.25
            * (road_velocities_mps[FL] - road_velocities_mps[FR] - road_velocities_mps[RL]
                + road_velocities_mps[RR]);
        (z_h, zd_h, theta_r, theta_rd, phi_r, phi_rd, z_warp, zd_warp)
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    };

    let road_roll_torque = if has_road_input {
        -(k_roll * phi_r + c_roll * phi_rd).clamp(-8.0 * static_load_n * mean_track, 8.0 * static_load_n * mean_track)
    } else {
        0.0
    };
    let road_pitch_torque = if has_road_input {
        -(k_pitch * theta_r + c_pitch * theta_rd)
            .clamp(-8.0 * static_load_n * wheelbase_m.max(0.5), 8.0 * static_load_n * wheelbase_m.max(0.5))
    } else {
        0.0
    };
    let road_heave_force = if has_road_input {
        -(k_heave * z_h + c_heave * zd_h).clamp(-3.0 * static_load_n, 3.0 * static_load_n)
    } else {
        0.0
    };

    // Physical bump-stop travel limits derived from front/rear static ride heights and axle geometry.
    let mean_rh_m = 0.5 * (susp.ride_height_front_m + susp.ride_height_rear_m);
    let heave_limit_m = (mean_rh_m * 0.72).clamp(0.025, 0.11);
    let droop_limit_m = (mean_rh_m * 0.55).clamp(0.035, 0.085);
    let roll_limit_rad = (mean_rh_m / (0.5 * front_track_m.max(0.5))).clamp(0.06, 0.18);
    let pitch_limit_rad = (mean_rh_m / (0.5 * wheelbase_m.max(0.5))).clamp(0.04, 0.14);

    // Progressive elastomer bump-stop forces engaging smoothly above ~72–75% of travel.
    let heave_rel_cur = attitude.heave_m + z_h;
    let engage_h = 0.72 * heave_limit_m;
    let heave_bs_force = if heave_rel_cur > engage_h {
        let gap = (heave_limit_m - engage_h).max(0.005);
        let pen = ((heave_rel_cur - engage_h) / gap).min(1.5);
        let damp_rel = (attitude.heave_rate_mps + zd_h).max(0.0);
        -(k_heave * 0.85 * pen * pen * (heave_rel_cur - engage_h) + c_heave * 0.65 * pen * damp_rel)
    } else {
        0.0
    };
    let pitch_rel_cur = attitude.pitch_rad + theta_r;
    let engage_p = 0.75 * pitch_limit_rad;
    let pitch_bs_torque = if pitch_rel_cur.abs() > engage_p {
        let sign = pitch_rel_cur.signum();
        let ex = pitch_rel_cur.abs() - engage_p;
        let gap = (pitch_limit_rad - engage_p).max(0.004);
        let pen = (ex / gap).min(1.5);
        -(sign * k_pitch * 0.85 * pen * pen * ex)
    } else {
        0.0
    };
    let roll_rel_cur = attitude.roll_rad + phi_r;
    let engage_r = 0.75 * roll_limit_rad;
    let roll_bs_torque = if roll_rel_cur.abs() > engage_r {
        let sign = roll_rel_cur.signum();
        let ex = roll_rel_cur.abs() - engage_r;
        let gap = (roll_limit_rad - engage_r).max(0.006);
        let pen = (ex / gap).min(1.5);
        -(sign * k_roll * 0.85 * pen * pen * ex)
    } else {
        0.0
    };

    let (next_roll_raw, mut next_roll_rate) = step_implicit_oscillator(
        attitude.roll_rad,
        attitude.roll_rate_rad_s,
        ELASTIC_SHARE * roll_moment + road_roll_torque + roll_bs_torque,
        i_roll,
        c_roll,
        k_roll,
        dt,
    );
    let (next_pitch_raw, mut next_pitch_rate) = step_implicit_oscillator(
        attitude.pitch_rad,
        attitude.pitch_rate_rad_s,
        ELASTIC_SHARE * pitch_moment + road_pitch_torque + pitch_bs_torque,
        i_pitch,
        c_pitch,
        k_pitch,
        dt,
    );
    let (next_heave_raw, mut next_heave_rate) = step_implicit_oscillator(
        attitude.heave_m,
        attitude.heave_rate_mps,
        total_aero + road_heave_force + heave_bs_force,
        sprung_mass,
        c_heave,
        k_heave,
        dt,
    );

    // Relative jounce/droop limits with outward-velocity arresting (droop does not emit jounce bottoming).
    let roll_rel_next = next_roll_raw + phi_r;
    let roll_bump_stop = roll_rel_next.abs() >= roll_limit_rad;
    let next_roll = if roll_rel_next >= roll_limit_rad {
        if next_roll_rate + phi_rd > 0.0 {
            next_roll_rate = (-phi_rd).min(next_roll_rate);
        }
        roll_limit_rad - phi_r
    } else if roll_rel_next <= -roll_limit_rad {
        if next_roll_rate + phi_rd < 0.0 {
            next_roll_rate = (-phi_rd).max(next_roll_rate);
        }
        -roll_limit_rad - phi_r
    } else {
        next_roll_raw
    };

    let pitch_rel_next = next_pitch_raw + theta_r;
    let pitch_bump_stop = pitch_rel_next.abs() >= pitch_limit_rad;
    let next_pitch = if pitch_rel_next >= pitch_limit_rad {
        if next_pitch_rate + theta_rd > 0.0 {
            next_pitch_rate = (-theta_rd).min(next_pitch_rate);
        }
        pitch_limit_rad - theta_r
    } else if pitch_rel_next <= -pitch_limit_rad {
        if next_pitch_rate + theta_rd < 0.0 {
            next_pitch_rate = (-theta_rd).max(next_pitch_rate);
        }
        -pitch_limit_rad - theta_r
    } else {
        next_pitch_raw
    };

    let heave_rel_next = next_heave_raw + z_h;
    let heave_bump_stop = heave_rel_next >= heave_limit_m;
    let next_heave = if heave_rel_next >= heave_limit_m {
        if next_heave_rate + zd_h > 0.0 {
            next_heave_rate = (-zd_h).min(next_heave_rate);
        }
        heave_limit_m - z_h
    } else if heave_rel_next <= -droop_limit_m {
        if next_heave_rate + zd_h < 0.0 {
            next_heave_rate = (-zd_h).max(next_heave_rate);
        }
        -droop_limit_m - z_h
    } else {
        next_heave_raw
    };

    attitude.roll_rad = next_roll.clamp(-roll_limit_rad, roll_limit_rad);
    attitude.roll_rate_rad_s = next_roll_rate;
    attitude.pitch_rad = next_pitch.clamp(-pitch_limit_rad, pitch_limit_rad);
    attitude.pitch_rate_rad_s = next_pitch_rate;
    attitude.heave_m = next_heave.clamp(-droop_limit_m, heave_limit_m);
    attitude.heave_rate_mps = next_heave_rate;

    // Total vertical tire load (includes road-induced dynamic heave modulation + sprung bounce when bumps are active).
    let dynamic_heave_delta_n = if has_road_input {
        (k_heave * (attitude.heave_m + z_h) + c_heave * (attitude.heave_rate_mps + zd_h)
            - total_aero)
            .clamp(-0.95 * tyre_load, 1.5 * tyre_load)
    } else {
        0.0
    };
    let effective_tyre_load = (tyre_load + dynamic_heave_delta_n).max(0.0);

    // Longitudinal axle load transfer: geometric link transfer + sprung pitch spring/damper torque + road pitch gradient.
    let elastic_pitch_torque =
        k_pitch * (attitude.pitch_rad + theta_r) + c_pitch * (attitude.pitch_rate_rad_s + theta_rd);
    let total_pitch_torque = GEOMETRIC_SHARE * pitch_moment + elastic_pitch_torque;
    let delta_nx = total_pitch_torque / wheelbase_m.max(0.5);

    let front_base = (static_load_n + dynamic_heave_delta_n) * front_weight + front_aero_n;
    let front_axle_unclamped = front_base + delta_nx;
    let front_axle_load = front_axle_unclamped.clamp(0.0, effective_tyre_load);
    let rear_axle_load = effective_tyre_load - front_axle_load;

    // Lateral load transfer per axle: geometric share proportional to static axle weight,
    // elastic share split by each axle's roll spring + ARB + roll damper stiffness!
    let front_roll_torque =
        GEOMETRIC_SHARE * roll_moment * front_weight
            + k_roll_f * (attitude.roll_rad + phi_r)
            + c_roll_f * (attitude.roll_rate_rad_s + phi_rd);
    let rear_roll_torque =
        GEOMETRIC_SHARE * roll_moment * (1.0 - front_weight)
            + k_roll_r * (attitude.roll_rad + phi_r)
            + c_roll_r * (attitude.roll_rate_rad_s + phi_rd);

    let delta_ny_f = front_roll_torque / front_track_m.max(0.5);
    let delta_ny_r = rear_roll_torque / rear_track_m.max(0.5);

    // Diagonal cross-axle warp stiffness transfer in series across front and rear roll axles.
    let k_warp = 4.0 * k_roll_f * k_roll_r / ((k_roll_f + k_roll_r).max(1.0) * mean_track * mean_track);
    let c_warp = 4.0 * c_roll_f * c_roll_r / ((c_roll_f + c_roll_r).max(1.0) * mean_track * mean_track);
    let f_warp = if has_road_input {
        k_warp * z_warp + c_warp * zd_warp
    } else {
        0.0
    };

    // Positive roll_moment (left turn, ay > 0) loads RIGHT wheels (FR, RR) and unloads LEFT (FL, RL).
    let n_fl_unclamped = 0.5 * front_axle_load - delta_ny_f + f_warp;
    let n_fl = n_fl_unclamped.clamp(0.0, front_axle_load);
    let n_fr = front_axle_load - n_fl;
    let n_rl_unclamped = 0.5 * rear_axle_load - delta_ny_r - f_warp;
    let n_rl = n_rl_unclamped.clamp(0.0, rear_axle_load);
    let n_rr = rear_axle_load - n_rl;

    let load_clamped = front_axle_unclamped != front_axle_load
        || n_fl_unclamped != n_fl
        || n_rl_unclamped != n_rl;

    (
        [n_fl, n_fr, n_rl, n_rr],
        SuspensionStepDiag {
            k_roll_f,
            k_roll_r,
            k_pitch,
            k_heave,
            c_roll_f,
            c_roll_r,
            c_pitch,
            c_heave,
            roll_moment_nm: roll_moment,
            pitch_moment_nm: pitch_moment,
            delta_nx,
            delta_ny_f,
            delta_ny_r,
            roll_bump_stop,
            pitch_bump_stop,
            heave_bump_stop,
            load_clamped,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_corner_loads_conserve_total_vertical_load_and_roll_stiffness_balance() {
        // Compare BMW M3 (stiffer front springs: 52.9 / 39.7 kN/m) vs RUF Yellow Bird (stiffer rear: 40.4 / 47.0 kN/m).
        let mut m3_susp = SuspensionSpec::default_for_chassis(1570.0, 0.50);
        m3_susp.front_spring_rate_n_m = 52_920.0;
        m3_susp.rear_spring_rate_n_m = 39_749.0;

        let mut ruf_susp = SuspensionSpec::default_for_chassis(1150.0, 0.40);
        ruf_susp.front_spring_rate_n_m = 40_425.0;
        ruf_susp.rear_spring_rate_n_m = 47_040.0;

        let mut m3_att = BodyAttitude::default();
        let mut ruf_att = BodyAttitude::default();
        let mut m3_loads = [0.0; 4];
        let mut ruf_loads = [0.0; 4];
        for _ in 0..480 {
            m3_loads = step_suspension_and_loads(
                &mut m3_att, &m3_susp, 1570.0, 4.492, 1.78, 1.383, 2.731, 0.50, 0.48,
                1.508, 1.525, 1570.0 * 9.81, 0.0, 0.0, 0.0, 9.0, 1.0 / 240.0,
            );
            ruf_loads = step_suspension_and_loads(
                &mut ruf_att, &ruf_susp, 1150.0, 4.151, 1.692, 1.31, 2.272, 0.40, 0.44,
                1.395, 1.456, 1150.0 * 9.81, 0.0, 0.0, 0.0, 9.0, 1.0 / 240.0,
            );
        }

        // Exact vertical load conservation.
        assert!((m3_loads.iter().sum::<f64>() - 1570.0 * 9.81).abs() < 1e-9);
        assert!((ruf_loads.iter().sum::<f64>() - 1150.0 * 9.81).abs() < 1e-9);

        // Positive ay (left turn) loads right wheels (FR, RR) and rolls body right (roll_rad > 0).
        assert!(m3_att.roll_rad > 0.0 && m3_loads[FR] > m3_loads[FL] && m3_loads[RR] > m3_loads[RL]);
        assert!(ruf_att.roll_rad > 0.0 && ruf_loads[FR] > ruf_loads[FL] && ruf_loads[RR] > ruf_loads[RL]);

        // M3 transfers more lateral load across the FRONT axle than the rear; Yellow Bird transfers more across the REAR.
        let m3_front_share = (m3_loads[FR] - m3_loads[FL])
            / ((m3_loads[FR] - m3_loads[FL]) + (m3_loads[RR] - m3_loads[RL]));
        let ruf_front_share = (ruf_loads[FR] - ruf_loads[FL])
            / ((ruf_loads[FR] - ruf_loads[FL]) + (ruf_loads[RR] - ruf_loads[RL]));
        assert!(m3_front_share > 0.54, "M3 front lateral transfer share {m3_front_share}");
        assert!(ruf_front_share < 0.46, "RUF front lateral transfer share {ruf_front_share}");
    }

    #[test]
    fn implicit_suspension_is_unconditionally_stable_for_formula_gt_across_timesteps() {
        let fgt_susp = SuspensionSpec {
            front_spring_rate_n_m: 185_000.0,
            rear_spring_rate_n_m: 195_000.0,
            front_stabilizer: 6.0,
            rear_stabilizer: 6.0,
            damper_bound_front: 8.0,
            damper_rebound_front: 8.0,
            damper_bound_rear: 8.0,
            damper_rebound_rear: 8.0,
            camber_front_deg: 2.0,
            camber_rear_deg: 1.5,
            toe_front_rad: 0.0,
            toe_rear_rad: 0.0,
            ride_height_front_m: 0.055,
            ride_height_rear_m: 0.055,
        };
        let mut results = Vec::new();
        for hz in [30_u32, 60, 120, 240, 480] {
            let dt = 1.0 / f64::from(hz);
            let mut att = BodyAttitude::default();
            let mut loads = [0.0; 4];
            for _ in 0..(2 * hz) {
                loads = step_suspension_and_loads(
                    &mut att, &fgt_susp, 550.0, 4.515, 1.995, 0.95, 3.0, 0.45, 0.28,
                    1.60, 1.60, 550.0 * 9.81, 3500.0, 5000.0, -12.0, 22.0, dt,
                );
            }
            assert!(att.roll_rad.is_finite() && att.pitch_rad.is_finite() && att.heave_m.is_finite());
            assert!((loads.iter().sum::<f64>() - (550.0 * 9.81 + 8500.0)).abs() < 1e-8);
            results.push((att.roll_rad, att.pitch_rad, att.heave_m));
        }
        // Steady-state roll, pitch, heave agree across 30 Hz .. 480 Hz.
        for &(r, p, h) in &results {
            assert!((r - results[4].0).abs() < 1e-4, "roll mismatch {r} vs {}", results[4].0);
            assert!((p - results[4].1).abs() < 1e-4, "pitch mismatch {p} vs {}", results[4].1);
            assert!((h - results[4].2).abs() < 1e-4, "heave mismatch {h} vs {}", results[4].2);
        }
    }

    #[test]
    fn ackermann_toe_and_camber_mirror_identically_left_and_right() {
        let susp = SuspensionSpec {
            camber_front_deg: 1.5,
            camber_rear_deg: 1.0,
            toe_front_rad: 0.002,
            toe_rear_rad: 0.003,
            ..SuspensionSpec::default_for_chassis(1400.0, 0.52)
        };
        let left_steer = wheel_steer_angles(0.25, -0.04, 2.6, 1.52, 1.54, susp.toe_front_rad, susp.toe_rear_rad);
        let right_steer = wheel_steer_angles(-0.25, 0.04, 2.6, 1.52, 1.54, susp.toe_front_rad, susp.toe_rear_rad);
        assert!((left_steer[FL] + right_steer[FR]).abs() < 1e-12);
        assert!((left_steer[FR] + right_steer[FL]).abs() < 1e-12);
        assert!((left_steer[RL] + right_steer[RR]).abs() < 1e-12);
        assert!((left_steer[RR] + right_steer[RL]).abs() < 1e-12);
        // Inside front wheel steers sharper than outside front wheel.
        assert!(left_steer[FL] > left_steer[FR]);

        let left_camber = wheel_dynamic_camber_rad(&susp, 0.05);
        let right_camber = wheel_dynamic_camber_rad(&susp, -0.05);
        assert!((left_camber[FL] - right_camber[FR]).abs() < 1e-12);
        assert!((left_camber[FR] - right_camber[FL]).abs() < 1e-12);
        assert!((left_camber[RL] - right_camber[RR]).abs() < 1e-12);
        assert!((left_camber[RR] - right_camber[RL]).abs() < 1e-12);
    }

    #[test]
    fn ride_height_governs_bump_stop_clearance_and_heave_limit() {
        let base_susp = SuspensionSpec::default_for_chassis(1400.0, 0.52);
        let low_susp = SuspensionSpec {
            ride_height_front_m: 0.055,
            ride_height_rear_m: 0.055,
            ..base_susp
        };
        let high_susp = SuspensionSpec {
            ride_height_front_m: 0.150,
            ride_height_rear_m: 0.150,
            ..base_susp
        };
        let mut att_low = BodyAttitude::default();
        let mut att_high = BodyAttitude::default();
        let mut diag_low = SuspensionStepDiag::default();
        let mut diag_high = SuspensionStepDiag::default();
        for _ in 0..120 {
            (_, diag_low) = step_suspension_and_loads_detailed(
                &mut att_low, &low_susp, 1400.0, 4.4, 1.8, 1.35, 2.7, 0.52, 0.50,
                1.55, 1.55, 1400.0 * 9.81, 4000.0, 4000.0, 0.0, 0.0, [0.0; 4], [0.0; 4], 1.0 / 120.0,
            );
            (_, diag_high) = step_suspension_and_loads_detailed(
                &mut att_high, &high_susp, 1400.0, 4.4, 1.8, 1.35, 2.7, 0.52, 0.50,
                1.55, 1.55, 1400.0 * 9.81, 4000.0, 4000.0, 0.0, 0.0, [0.0; 4], [0.0; 4], 1.0 / 120.0,
            );
        }
        assert!(diag_low.heave_bump_stop, "55 mm ride height should bottom under 8 kN aero");
        assert!(!diag_high.heave_bump_stop, "150 mm ride height should stay off heave stops");
        assert!(att_low.heave_m < att_high.heave_m);
    }

    #[test]
    fn road_heave_and_cross_axle_warp_excite_body_and_unload_diagonal_wheels() {
        let susp = SuspensionSpec::default_for_chassis(1570.0, 0.50);
        let mut att_bump = BodyAttitude::default();
        let mut max_abs_heave = 0.0f64;
        for step in 0..40 {
            let z = if (5..20).contains(&step) { 0.075 } else { 0.0 };
            let zd = if step == 5 { 1.5 } else if step == 20 { -1.5 } else { 0.0 };
            let _ = step_suspension_and_loads_detailed(
                &mut att_bump, &susp, 1570.0, 4.49, 1.78, 1.38, 2.73, 0.50, 0.48,
                1.51, 1.52, 1570.0 * 9.81, 0.0, 0.0, 0.0, 0.0,
                [z; 4], [zd; 4], 1.0 / 120.0,
            );
            max_abs_heave = max_abs_heave.max(att_bump.heave_m.abs());
        }
        assert!(max_abs_heave > 0.015, "symmetric 75mm road bump must excite heave: {max_abs_heave}");

        // Diagonal 160 mm twist ditch lifts FL and RR high, unloading FR and RL toward zero.
        let mut att_warp = BodyAttitude::default();
        let loads = step_suspension_and_loads(
            &mut att_warp, &susp, 1570.0, 4.49, 1.78, 1.38, 2.73, 0.50, 0.48,
            1.51, 1.52, 1570.0 * 9.81, 0.0, 0.0, 0.0, 0.0, 1.0 / 120.0,
        );
        assert!((loads[FL] - loads[FR]).abs() < 1e-9);
        let (warp_loads, _) = step_suspension_and_loads_detailed(
            &mut att_warp, &susp, 1570.0, 4.49, 1.78, 1.38, 2.73, 0.50, 0.48,
            1.51, 1.52, 1570.0 * 9.81, 0.0, 0.0, 0.0, 0.0,
            [0.08, -0.08, -0.08, 0.08], [0.0; 4], 1.0 / 120.0,
        );
        assert!(warp_loads[FL] > warp_loads[FR] + 7000.0);
        assert!(warp_loads[RR] > warp_loads[RL] + 7000.0);
        assert!(warp_loads[FR] < 350.0 && warp_loads[RL] < 350.0, "diagonal drop corners should unload sharply: {warp_loads:?}");

        let sport_susp = SuspensionSpec {
            front_stabilizer: 4.0,
            rear_stabilizer: 4.0,
            ..susp
        };
        let mut att_sport = BodyAttitude::default();
        let (sport_warp_loads, _) = step_suspension_and_loads_detailed(
            &mut att_sport, &sport_susp, 1570.0, 4.49, 1.78, 1.38, 2.73, 0.50, 0.48,
            1.51, 1.52, 1570.0 * 9.81, 0.0, 0.0, 0.0, 0.0,
            [0.08, -0.08, -0.08, 0.08], [0.0; 4], 1.0 / 120.0,
        );
        assert_eq!(sport_warp_loads[FR], 0.0);
        assert_eq!(sport_warp_loads[RL], 0.0);
    }

    #[test]
    fn rebound_droop_does_not_flag_bottoming_and_stop_arrests_outward_velocity() {
        let susp = SuspensionSpec::default_for_chassis(1400.0, 0.52);
        let mean_rh_m = 0.5 * (susp.ride_height_front_m + susp.ride_height_rear_m);
        let expected_droop = (mean_rh_m * 0.55).clamp(0.035, 0.085);
        let mut att = BodyAttitude {
            heave_rate_mps: -4.5,
            ..Default::default()
        };
        // Upward body rebound velocity reaches full ride-height-scaled droop extension without jounce bottoming.
        let mut min_heave = 0.0_f64;
        let mut arrested_at_stop = false;
        for _ in 0..20 {
            let (_, diag) = step_suspension_and_loads_detailed(
                &mut att, &susp, 1400.0, 4.4, 1.8, 1.35, 2.7, 0.52, 0.50,
                1.55, 1.55, 1400.0 * 9.81, 0.0, 0.0, 0.0, 0.0, [0.0; 4], [0.0; 4], 1.0 / 120.0,
            );
            min_heave = min_heave.min(att.heave_m);
            if att.heave_m <= -(expected_droop - 0.005) {
                assert!(!diag.heave_bump_stop, "full rebound droop must not flag jounce bottoming");
                assert!(att.heave_rate_mps >= -1e-9, "outward droop velocity must be arrested at stop: {}", att.heave_rate_mps);
                arrested_at_stop = true;
            }
        }
        assert!(
            min_heave <= -(expected_droop - 0.005),
            "should extend toward -{expected_droop:.3} m droop stop: min_heave={min_heave}"
        );
        assert!(arrested_at_stop, "expected to reach and arrest at droop stop");
    }
}

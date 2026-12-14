//! Four-wheel rotational dynamics, per-axle ABS, limited-slip / active-yaw
//! differentials, dynamic AWD center torque transfer, rotating inertia, and
//! turbocharger spool/lag.

pub const WHEEL_SLIP_SOFT_SPEED: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    #[default]
    Open,
    Helical,
    Mechanical,
    Viscous,
    ActiveYaw,
}

/// Per-axle differential specification (mapped directly from GT4 `LSD` table).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Deserialize, serde::Serialize)]
pub struct AxleDiffSpec {
    pub kind: DiffKind,
    /// GT4 LSD initial torque parameter (0..=60).
    pub initial: f64,
    /// GT4 LSD acceleration sensitivity (0..=60).
    pub accel: f64,
    /// GT4 LSD deceleration sensitivity (0..=60).
    pub decel: f64,
}

impl AxleDiffSpec {
    pub fn is_valid(&self) -> bool {
        self.initial.is_finite()
            && self.initial >= 0.0
            && self.accel.is_finite()
            && self.accel >= 0.0
            && self.decel.is_finite()
            && self.decel >= 0.0
    }
}

/// Dynamic AWD center torque-distribution controller (mapped from GT4 `DRIVETRAIN`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct AwdControlSpec {
    /// GT4 `awd_type`: 0/1 = viscous/fixed, 2 = VCD, 3 = ATTESA E-TS, 4 = ACD, 5 = hybrid.
    pub awd_type: u8,
    pub front_min: f64,
    pub front_max: f64,
    pub front_default: f64,
}

impl AwdControlSpec {
    pub fn is_valid(&self) -> bool {
        self.front_min.is_finite()
            && self.front_max.is_finite()
            && self.front_default.is_finite()
            && (0.0..=1.0).contains(&self.front_min)
            && (0.0..=1.0).contains(&self.front_max)
            && self.front_min <= self.front_max
            && (0.0..=1.0).contains(&self.front_default)
    }
}

/// Turbocharger spool and boost parameters (mapped from GT4 `TURBINEKIT`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct TurboSpec {
    /// Peak boost pressure in bar (e.g. 0.90 bar on RUF Yellow Bird).
    pub peak_boost_bar: f64,
    /// Approximate RPM at which full boost becomes available.
    pub spool_rpm: f64,
    /// First-order spool-up time constant in seconds (~0.16..0.42 s).
    pub response_s: f64,
    /// Whether the car uses twin/sequential turbochargers.
    pub twin_stage: bool,
}

impl TurboSpec {
    pub fn is_valid(&self) -> bool {
        self.peak_boost_bar.is_finite()
            && self.peak_boost_bar > 0.0
            && self.spool_rpm.is_finite()
            && self.spool_rpm >= 1000.0
            && self.response_s.is_finite()
            && self.response_s > 0.01
    }
}

/// Rotating driveline & wheel inertia and engine-braking parameters.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct DrivetrainInertiaSpec {
    /// Per-wheel rotational inertia on the front axle (kg·m²).
    pub front_wheel_kg_m2: f64,
    /// Per-wheel rotational inertia on the rear axle (kg·m²).
    pub rear_wheel_kg_m2: f64,
    /// Engine flywheel + crank + clutch rotational inertia (kg·m²).
    pub flywheel_kg_m2: f64,
    /// Fraction of peak engine torque applied as coasting engine braking (default 0.08).
    pub engine_brake_scale: f64,
}

impl Default for DrivetrainInertiaSpec {
    fn default() -> Self {
        Self {
            front_wheel_kg_m2: 1.45,
            rear_wheel_kg_m2: 1.55,
            flywheel_kg_m2: 0.16,
            engine_brake_scale: 0.08,
        }
    }
}

impl DrivetrainInertiaSpec {
    pub fn is_valid(&self) -> bool {
        self.front_wheel_kg_m2.is_finite()
            && self.front_wheel_kg_m2 > 0.1
            && self.rear_wheel_kg_m2.is_finite()
            && self.rear_wheel_kg_m2 > 0.1
            && self.flywheel_kg_m2.is_finite()
            && self.flywheel_kg_m2 >= 0.0
            && self.engine_brake_scale.is_finite()
            && self.engine_brake_scale >= 0.0
    }
}

/// Splits an axle's total drive/engine-braking torque between its left and right wheels.
///
/// Returns `(left_torque_nm, right_torque_nm, transferred_nm)` where `transferred_nm > 0`
/// means torque moved from the left wheel to the right wheel.
#[allow(clippy::too_many_arguments)]
pub fn split_axle_torque(
    axle_torque_nm: f64,
    omega_left: f64,
    omega_right: f64,
    diff: AxleDiffSpec,
    steer_fraction: f64,
    wheel_inertia_kg_m2: f64,
    dt: f64,
) -> (f64, f64, f64) {
    let half = 0.5 * axle_torque_nm;
    if dt <= 0.0 || matches!(diff.kind, DiffKind::Open) {
        return (half, half, 0.0);
    }

    let delta_omega = omega_left - omega_right;
    // Stability bound: never apply more locking torque than needed to equalize the two wheels in dt.
    let equalize_limit = 0.42 * wheel_inertia_kg_m2 * delta_omega.abs() / dt;

    let transfer = match diff.kind {
        DiffKind::Open => 0.0,
        DiffKind::Helical | DiffKind::Mechanical => {
            let preload = diff.initial * 7.5;
            let accel_ratio = (diff.accel / 60.0).clamp(0.0, 1.0) * 0.72;
            let decel_ratio = (diff.decel / 60.0).clamp(0.0, 1.0) * 0.55;
            let t_cap = preload
                + accel_ratio * axle_torque_nm.max(0.0)
                + decel_ratio * (-axle_torque_nm).max(0.0);
            // Smooth proportional ramp over 0.6 rad/s speed difference so LSD engages cleanly.
            let desired = (delta_omega / 0.6).clamp(-1.0, 1.0) * t_cap;
            desired.clamp(-equalize_limit, equalize_limit)
        }
        DiffKind::Viscous => {
            // Viscous coupling has zero static clutch preload at rest; torque grows
            // proportionally with left/right wheel speed difference (fluid shear).
            let viscous_coeff = 6.0 + diff.initial * 0.25 + diff.accel * 0.35;
            let desired = delta_omega * viscous_coeff;
            desired.clamp(-equalize_limit, equalize_limit)
        }
        DiffKind::ActiveYaw => {
            // Active Yaw Control (Evo AYC type 121 / Prelude ATTS type 116):
            // biases positive drive torque toward the OUTSIDE wheel while steering,
            // plus mild viscous stabilization when wheels differ in speed.
            let ayc_strength = (diff.initial / 30.0).clamp(0.25, 1.5) * 0.30;
            let active_bias = ayc_strength * axle_torque_nm.max(0.0) * steer_fraction.clamp(-1.0, 1.0);
            let damping = (delta_omega * 25.0).clamp(-equalize_limit, equalize_limit);
            (active_bias + damping).clamp(-0.42 * axle_torque_nm.abs() - equalize_limit, 0.42 * axle_torque_nm.abs() + equalize_limit)
        }
    };

    (half - transfer, half + transfer, transfer)
}

/// Steps the dynamic AWD center torque split (`front_drive_fraction`) based on rear-vs-front wheel slip.
pub fn step_awd_front_fraction(
    current: f64,
    awd: Option<AwdControlSpec>,
    base_front_fraction: f64,
    front_slip_mean: f64,
    rear_slip_mean: f64,
    throttle: f64,
    dt: f64,
) -> f64 {
    let Some(spec) = awd.filter(AwdControlSpec::is_valid) else {
        return base_front_fraction;
    };
    let target = match spec.awd_type {
        // Nissan ATTESA E-TS: rear-biased baseline that rapidly transfers up to 50% front when rears slip.
        3 => {
            let baseline = spec.front_default.clamp(0.05, 0.35);
            let rear_excess = (rear_slip_mean - front_slip_mean).max(0.0);
            let transfer = ((rear_excess - 0.015) / 0.08).clamp(0.0, 1.0) * throttle.clamp(0.0, 1.0);
            baseline + (0.50 - baseline) * transfer
        }
        // Variable VCD / Mitsubishi ACD when a non-degenerate range is defined.
        2 | 4 if spec.front_max > spec.front_min + 1e-4 => {
            let slip_diff = rear_slip_mean - front_slip_mean;
            let shift = (slip_diff / 0.10).clamp(-1.0, 1.0) * throttle.clamp(0.0, 1.0);
            if shift >= 0.0 {
                spec.front_default + (spec.front_max - spec.front_default) * shift
            } else {
                spec.front_default + (spec.front_default - spec.front_min) * shift
            }
        }
        _ => spec.front_default,
    };
    let current = if current.is_finite() { current } else { spec.front_default };
    let next = current + (target - current) * -(-dt / 0.045).exp_m1();
    next.clamp(0.0, 1.0)
}

/// Steps turbocharger boost buildup (`0.0..=1.0`) and returns `(next_boost, torque_multiplier)`.
pub fn step_turbo_boost(
    current_boost: f64,
    turbo: Option<TurboSpec>,
    rpm: f64,
    throttle: f64,
    shifting: bool,
    dt: f64,
) -> (f64, f64) {
    let Some(spec) = turbo.filter(TurboSpec::is_valid) else {
        return (0.0, 1.0);
    };
    let current = current_boost.clamp(0.0, 1.0);
    let rpm_spool_start = 0.40 * spec.spool_rpm;
    let rpm_factor = ((rpm - rpm_spool_start) / (0.60 * spec.spool_rpm).max(500.0)).clamp(0.0, 1.0);
    let target = if shifting {
        0.20 * current
    } else {
        throttle.clamp(0.0, 1.0).powf(0.85) * rpm_factor
    };
    let tau = if target >= current {
        spec.response_s
    } else {
        0.13 // Blow-off valve pressure bleed on throttle lift / shift
    };
    let next = (current + (target - current) * -(-dt / tau).exp_m1()).clamp(0.0, 1.0);
    // Off-boost naturally aspirated fraction of the full-boost ENGINE torque curve.
    let na_floor = (1.0 / (1.0 + 0.42 * spec.peak_boost_bar)).clamp(0.62, 0.94);
    let torque_multiplier = na_floor + (1.0 - na_floor) * next;
    (next, torque_multiplier)
}

/// Output of one wheel's implicit rotational + Pacejka tire force step.
#[derive(Debug, Clone, Copy, Default)]
pub struct WheelStepOutput {
    pub omega_rad_s: f64,
    pub slip_ratio: f64,
    pub fx_n: f64,
    pub fy_n: f64,
    pub abs_active: bool,
    pub locked: bool,
    pub slip_power_w: f64,
    pub abs_brake_scale: f64,
    pub eff_brake_nm: f64,
    pub rev_limited: bool,
    pub burnout_clamped: bool,
    pub tire_detail: crate::tire::TireCombinedDetail,
}

/// Unconditionally stable implicit 1D wheel rotational step with per-axle ABS and
/// Pacejka combined-slip tire force evaluation.
#[allow(clippy::too_many_arguments)]
pub fn step_wheel_rotation(
    omega_init: f64,
    v_long: f64,
    slip_angle_rad: f64,
    radius_m: f64,
    effective_inertia_kg_m2: f64,
    drive_torque_nm: f64,
    max_drive_omega_rad_s: f64,
    brake_torque_cap_nm: f64,
    abs_enabled: bool,
    load_n: f64,
    ref_load_n: f64,
    drive_mu_x: f64,
    brake_mu_x: f64,
    base_mu_y: f64,
    cornering_stiffness_per_load: f64,
    camber_rad: f64,
    side_sign: f64,
    temp_c: f64,
    dt: f64,
) -> WheelStepOutput {
    step_wheel_with_compound(
        None,
        false,
        omega_init,
        v_long,
        slip_angle_rad,
        radius_m,
        effective_inertia_kg_m2,
        drive_torque_nm,
        max_drive_omega_rad_s,
        brake_torque_cap_nm,
        abs_enabled,
        load_n,
        ref_load_n,
        drive_mu_x,
        brake_mu_x,
        base_mu_y,
        cornering_stiffness_per_load,
        camber_rad,
        side_sign,
        temp_c,
        dt,
    )
}

/// Use the selected load-dependent slip curves when a local tire pack is available.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_wheel_with_compound(
    tire: Option<&crate::forza::Compound>,
    shaft_limited: bool,
    omega_init: f64,
    v_long: f64,
    slip_angle_rad: f64,
    radius_m: f64,
    effective_inertia_kg_m2: f64,
    drive_torque_nm: f64,
    max_drive_omega_rad_s: f64,
    brake_torque_cap_nm: f64,
    abs_enabled: bool,
    load_n: f64,
    ref_load_n: f64,
    drive_mu_x: f64,
    brake_mu_x: f64,
    base_mu_y: f64,
    cornering_stiffness_per_load: f64,
    camber_rad: f64,
    side_sign: f64,
    temp_c: f64,
    dt: f64,
) -> WheelStepOutput {
    let r = radius_m.max(0.05);
    let i_eff = effective_inertia_kg_m2.max(0.25);
    let v_ref = v_long.abs().max(WHEEL_SLIP_SOFT_SPEED);

    let mut omega = omega_init;
    let mut abs_active = false;

    // The tabulated curves need finer integration through the peak on long steps.
    let sub_iters = if tire.is_some() && dt > 1.0 / 359.0 {
        4
    } else {
        2
    };
    let sub_dt = dt / f64::from(sub_iters);
    let mut last_fx = 0.0;
    let mut last_fy = 0.0;
    let mut last_kappa = 0.0;
    let mut last_abs_scale = 1.0;
    let mut last_eff_brake = 0.0;
    let mut any_rev_limited = false;
    let mut any_burnout_clamped = false;
    let mut last_detail = crate::tire::TireCombinedDetail::default();

    for _ in 0..sub_iters {
        let kappa = ((omega * r - v_long) / v_ref).clamp(-1.5, 1.5);
        let braking_motion = brake_torque_cap_nm > 0.0 && (omega * v_long >= 0.0) && v_long.abs() > 0.05;

        // Per-axle ABS modulation: prevents lockup on ABS-equipped cars above 2.2 m/s
        // by smoothly trimming brake torque once braking slip passes ~10.5%.
        let mut eff_brake = brake_torque_cap_nm.max(0.0);
        let mut abs_scale = 1.0;
        if abs_enabled && braking_motion && v_long.abs() > 2.2 {
            let brake_slip = if v_long >= 0.0 { -kappa } else { kappa };
            if brake_slip > 0.105 {
                let trim = (1.0 - (brake_slip - 0.105) / 0.095).clamp(0.10, 1.0);
                eff_brake *= trim;
                abs_scale = trim;
                abs_active = true;
            }
        }
        last_abs_scale = abs_scale;
        last_eff_brake = eff_brake;

        let mu_x = if eff_brake > 0.0 && (kappa * v_long <= 0.0 || brake_torque_cap_nm > drive_torque_nm.abs()) {
            brake_mu_x
        } else {
            drive_mu_x
        };

        let forces = |slip| {
            if let Some(tire) = tire {
                tire.forces(
                    slip,
                    slip_angle_rad,
                    load_n,
                    mu_x,
                    base_mu_y,
                    camber_rad,
                    side_sign,
                    temp_c,
                )
            } else {
                crate::tire::combined_slip_force_detailed(
                    slip,
                    slip_angle_rad,
                    load_n,
                    ref_load_n,
                    mu_x,
                    base_mu_y,
                    cornering_stiffness_per_load,
                    camber_rad,
                    side_sign,
                    temp_c,
                )
            }
        };
        let crate::tire::TireCombinedDetail {
            fx_n: fx,
            dfx_dkappa,
            ..
        } = forces(kappa);

        let dfx_domega = dfx_dkappa * r / v_ref;
        let denom = i_eff + sub_dt * r * dfx_domega;

        // Engine rev-limiter / driveline ceiling: driven wheel cannot spin above its
        // gear-limited redline speed (nor run away unbounded during a burnout).
        let effective_drive = if max_drive_omega_rad_s.is_finite()
            && max_drive_omega_rad_s > 0.0
            && drive_torque_nm * omega > 0.0
            && omega.abs() >= max_drive_omega_rad_s
        {
            any_rev_limited = true;
            0.0
        } else {
            drive_torque_nm
        };

        // Brake torque opposes current wheel rotation (or road motion when wheel is stopped)
        // and is clamped so brakes can hold omega = 0 without spinning the wheel backwards.
        let free_omega = omega + sub_dt * (effective_drive - fx * r) / denom;
        let mut next_omega = if eff_brake > 0.0 {
            let max_brake_delta = sub_dt * eff_brake / denom;
            if free_omega.abs() <= max_brake_delta {
                0.0
            } else {
                free_omega - free_omega.signum() * max_brake_delta
            }
        } else {
            free_omega
        };
        // Bound extreme burnout overspeed to realistic physical tire-slip envelope
        // only when drive torque is actively accelerating the wheel in its spin direction.
        let max_burnout_omega = (v_long.abs() + 1.35 * v_ref) / r;
        if effective_drive * next_omega > 0.0 {
            let ceiling = if max_drive_omega_rad_s.is_finite() && max_drive_omega_rad_s > 0.0 {
                if shaft_limited {
                    // Driven speed can exceed the road-relative cap during a standing burnout.
                    max_drive_omega_rad_s
                } else {
                    max_burnout_omega.min(max_drive_omega_rad_s * 1.02)
                }
            } else {
                max_burnout_omega
            };
            if next_omega.abs() > ceiling {
                any_burnout_clamped = true;
            }
            next_omega = next_omega.clamp(-ceiling, ceiling);
        }

        omega = next_omega;
        last_kappa = ((omega * r - v_long) / v_ref).clamp(-1.5, 1.5);
        last_detail = forces(last_kappa);
        last_fx = last_detail.fx_n;
        last_fy = last_detail.fy_n;
    }

    let locked = v_long.abs() > 2.0 && omega.abs() * r < 0.25 * v_long.abs() && brake_torque_cap_nm > 0.0;
    // Only excess sliding past peak grip heats tread into thermal overheat fade.
    let excess_kappa = (last_kappa.abs() - crate::tire::PEAK_SLIP_RATIO).max(0.0);
    let excess_alpha = (slip_angle_rad.abs() - 0.18).max(0.0);
    let v_slip_long = excess_kappa * v_ref;
    let v_slip_lat = v_ref * excess_alpha.clamp(0.0, 1.2).tan();
    let slip_power_w = (last_fx * v_slip_long).abs() + (last_fy * v_slip_lat).abs();

    WheelStepOutput {
        omega_rad_s: omega,
        slip_ratio: last_kappa,
        fx_n: last_fx,
        fy_n: last_fy,
        abs_active,
        locked,
        slip_power_w,
        abs_brake_scale: last_abs_scale,
        eff_brake_nm: last_eff_brake,
        rev_limited: any_rev_limited,
        burnout_clamped: any_burnout_clamped,
        tire_detail: last_detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tire::OPTIMAL_TIRE_TEMP_C;

    #[test]
    fn mechanical_lsd_transfers_torque_from_spinning_inside_wheel_to_outside() {
        let lsd = AxleDiffSpec {
            kind: DiffKind::Mechanical,
            initial: 7.0,
            accel: 30.0,
            decel: 15.0,
        };
        let open = AxleDiffSpec::default();
        // Inside left wheel spinning faster than outside right wheel.
        let (ol, or, ot) = split_axle_torque(1200.0, 58.0, 50.0, open, 0.5, 1.5, 1.0 / 240.0);
        assert_eq!((ol, or, ot), (600.0, 600.0, 0.0));

        let (ml, mr, mt) = split_axle_torque(1200.0, 58.0, 50.0, lsd, 0.5, 1.5, 1.0 / 240.0);
        assert!(mt > 100.0 && mr > ml, "outside right wheel must get more torque: ml={ml}, mr={mr}");
        assert!((ml + mr - 1200.0).abs() < 1e-9, "diff must conserve total axle torque");
    }

    #[test]
    fn evo_ayc_biases_torque_to_outside_wheel_under_steering_and_throttle() {
        let ayc = AxleDiffSpec {
            kind: DiffKind::ActiveYaw,
            initial: 30.0,
            accel: 0.0,
            decel: 0.0,
        };
        // Turning left (+steer_fraction): outside wheel is RIGHT.
        let (left, right, transfer) =
            split_axle_torque(1000.0, 50.0, 50.0, ayc, 0.8, 1.5, 1.0 / 240.0);
        assert!(transfer > 150.0 && right > left, "left={left}, right={right}, transfer={transfer}");
        assert!((left + right - 1000.0).abs() < 1e-9);
        // Mirror right turn (-steer_fraction): outside wheel is LEFT.
        let (rl, rr, rt) = split_axle_torque(1000.0, 50.0, 50.0, ayc, -0.8, 1.5, 1.0 / 240.0);
        assert!((rl - right).abs() < 1e-9 && (rr - left).abs() < 1e-9 && (rt + transfer).abs() < 1e-9);
    }

    #[test]
    fn attesa_awd_shifts_torque_forward_when_rear_wheels_slip() {
        let attesa = Some(AwdControlSpec {
            awd_type: 3,
            front_min: 0.20,
            front_max: 0.20,
            front_default: 0.20,
        });
        let mut frac = 0.20;
        for _ in 0..60 {
            frac = step_awd_front_fraction(frac, attesa, 0.20, 0.01, 0.14, 1.0, 1.0 / 240.0);
        }
        assert!(frac > 0.42 && frac <= 0.50, "ATTESA should transfer up to 50% front: {frac}");
    }

    #[test]
    fn turbo_boost_spools_with_lag_and_bleeds_on_lift() {
        let yellow_bird = Some(TurboSpec {
            peak_boost_bar: 0.90,
            spool_rpm: 4200.0,
            response_s: 0.32,
            twin_stage: true,
        });
        let (b0, m0) = step_turbo_boost(0.0, yellow_bird, 2200.0, 1.0, false, 1.0 / 240.0);
        assert!(m0 < 0.80, "off-boost low RPM should be below full boost: {m0}");
        let mut boost = b0;
        let mut mult = m0;
        for _ in 0..240 {
            (boost, mult) = step_turbo_boost(boost, yellow_bird, 5500.0, 1.0, false, 1.0 / 240.0);
        }
        assert!(boost > 0.90 && mult > 0.96, "sustained high RPM full throttle must reach full boost: {boost}, {mult}");
        // Lifting throttle bleeds boost via blow-off valve.
        for _ in 0..60 {
            (boost, _) = step_turbo_boost(boost, yellow_bird, 5500.0, 0.0, false, 1.0 / 240.0);
        }
        assert!(boost < 0.25, "throttle lift should bleed boost: {boost}");
    }

    #[test]
    fn abs_prevents_lockup_and_preserves_steering_while_non_abs_locks() {
        let mut w_abs = 25.0 / 0.32;
        let mut w_lock = 25.0 / 0.32;
        let mut out_abs = WheelStepOutput::default();
        let mut out_lock = WheelStepOutput::default();
        for _ in 0..40 {
            out_abs = step_wheel_rotation(
                w_abs, 25.0, 0.10, 0.32, 1.5, 0.0, f64::INFINITY, 3500.0, true,
                4000.0, 4000.0, 1.0, 1.0, 1.0, 9.0, 0.0, 1.0, OPTIMAL_TIRE_TEMP_C, 1.0 / 240.0,
            );
            out_lock = step_wheel_rotation(
                w_lock, 25.0, 0.10, 0.32, 1.5, 0.0, f64::INFINITY, 3500.0, false,
                4000.0, 4000.0, 1.0, 1.0, 1.0, 9.0, 0.0, 1.0, OPTIMAL_TIRE_TEMP_C, 1.0 / 240.0,
            );
            w_abs = out_abs.omega_rad_s;
            w_lock = out_lock.omega_rad_s;
        }
        assert!(out_abs.abs_active && !out_abs.locked, "ABS should modulate without locking: {out_abs:?}");
        assert!(out_lock.locked && out_lock.omega_rad_s < 1.0, "non-ABS excessive brake should lock wheel: {out_lock:?}");
        assert!(
            out_abs.fy_n.abs() > out_lock.fy_n.abs() * 2.5,
            "ABS must retain strong lateral steering force vs locked wheel: abs={}, lock={}",
            out_abs.fy_n, out_lock.fy_n
        );
    }

    #[test]
    fn implicit_wheel_solver_is_stable_across_timesteps_under_extreme_downforce() {
        let mut finals = Vec::new();
        for hz in [60_u32, 120, 240, 480] {
            let dt = 1.0 / f64::from(hz);
            let mut omega = 60.0 / 0.33;
            let mut out = WheelStepOutput::default();
            for _ in 0..(hz / 4) {
                out = step_wheel_rotation(
                    omega, 60.0, 0.08, 0.33, 1.2, 1800.0, f64::INFINITY, 0.0, true,
                    7500.0, 2000.0, 1.33, 1.33, 1.33, 10.0, -0.02, 1.0, OPTIMAL_TIRE_TEMP_C, dt,
                );
                omega = out.omega_rad_s;
                assert!(omega.is_finite() && out.fx_n.is_finite() && out.fy_n.is_finite());
            }
            finals.push((omega, out.fx_n, out.fy_n));
        }
        for &(omega, fx, fy) in &finals {
            assert!((omega - finals[3].0).abs() < 0.5, "omega drift across hz: {omega} vs {}", finals[3].0);
            assert!((fx - finals[3].1).abs() < 25.0, "fx drift across hz: {fx} vs {}", finals[3].1);
            assert!((fy - finals[3].2).abs() < 25.0, "fy drift across hz: {fy} vs {}", finals[3].2);
        }
    }
}

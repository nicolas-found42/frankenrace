//! Non-linear Pacejka Magic-Formula combined-slip tire model with concave
//! load sensitivity, staggered tire width scaling, dynamic camber, and thermal state.

pub const OPTIMAL_TIRE_TEMP_C: f64 = 85.0;
const AMBIENT_TIRE_TEMP_C: f64 = 25.0;

// Normalized Pacejka Magic Formula shape parameters (MF5.2 dry-asphalt radial):
//   Longitudinal: peak 1.00000 at sigma = 1.0 (PEAK_SLIP_RATIO = 0.11), ~5.1% sliding drop-off.
//   Lateral:      peak 1.00000 at sigma = 1.0 (~13.4 deg at C_a = 9), ~13.4% post-peak breakaway drop-off.
const PACEJKA_BX: f64 = 2.00300632;
const PACEJKA_CX: f64 = 1.22;
const PACEJKA_EX: f64 = -1.60;
const PACEJKA_SLOPE_X: f64 = PACEJKA_BX * PACEJKA_CX;

const PACEJKA_BY: f64 = 1.57817823;
const PACEJKA_CY: f64 = 1.36;
const PACEJKA_EY: f64 = -1.20;

/// Longitudinal slip ratio at peak traction/braking force (~11% for radial tires).
pub const PEAK_SLIP_RATIO: f64 = 0.11;

/// Concave load sensitivity coefficient: at N = N_ref, multiplier is 1.0;
/// heavier loads yield lower effective mu and lateral load transfer costs net axle grip.
const LOAD_SENSITIVITY_K: f64 = 0.12;

/// Per-axle tire geometry and surface response multipliers.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct TireSpec {
    pub front_width_m: f64,
    pub rear_width_m: f64,
    pub front_radius_m: f64,
    pub rear_radius_m: f64,
    /// Relative grip multiplier on wet tarmac (GT4 default street ~0.80).
    pub wet_grip_scale: f64,
    /// Relative grip multiplier on grass/off-track (baseline 0.53).
    pub grass_grip_scale: f64,
}

impl TireSpec {
    pub fn default_with_radius(radius_m: f64) -> Self {
        let r = if radius_m.is_finite() && radius_m > 0.05 {
            radius_m
        } else {
            0.32
        };
        Self {
            front_width_m: 0.215,
            rear_width_m: 0.215,
            front_radius_m: r,
            rear_radius_m: r,
            wet_grip_scale: 0.80,
            grass_grip_scale: 0.53,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.front_width_m.is_finite()
            && self.front_width_m > 0.04
            && self.rear_width_m.is_finite()
            && self.rear_width_m > 0.04
            && self.front_radius_m.is_finite()
            && self.front_radius_m > 0.05
            && self.rear_radius_m.is_finite()
            && self.rear_radius_m > 0.05
            && self.wet_grip_scale.is_finite()
            && self.wet_grip_scale > 0.0
            && self.grass_grip_scale.is_finite()
            && self.grass_grip_scale > 0.0
    }

    /// Reference corner vertical load accounting for staggered front/rear tire width.
    /// Wider tires sustain higher vertical load before load-sensitivity reduces effective mu.
    pub fn corner_reference_loads(&self, static_weight_n: f64) -> [f64; 4] {
        let mean_w = 0.5 * (self.front_width_m + self.rear_width_m).max(0.05);
        let front_scale = (self.front_width_m / mean_w).clamp(0.65, 1.45).powf(0.75);
        let rear_scale = (self.rear_width_m / mean_w).clamp(0.65, 1.45).powf(0.75);
        let base = (0.25 * static_weight_n).max(100.0);
        let nf = base * front_scale;
        let nr = base * rear_scale;
        [nf, nf, nr, nr]
    }

    /// Cornering stiffness width scaling factor `[front, rear]` relative to mean tire width.
    pub fn cornering_stiffness_scales(&self) -> [f64; 2] {
        let mean_w = 0.5 * (self.front_width_m + self.rear_width_m).max(0.05);
        [
            (self.front_width_m / mean_w).clamp(0.70, 1.40).powf(0.25),
            (self.rear_width_m / mean_w).clamp(0.70, 1.40).powf(0.25),
        ]
    }

    pub fn wheel_radii(&self) -> [f64; 4] {
        [
            self.front_radius_m,
            self.front_radius_m,
            self.rear_radius_m,
            self.rear_radius_m,
        ]
    }
}

/// Concave tire load-sensitivity multiplier.
/// Equals 1.0 at `load_n == ref_load_n`, strictly decreases with load so lateral
/// weight transfer reduces net axle grip and heavier axles saturate earlier.
pub fn load_sensitivity_factor(load_n: f64, ref_load_n: f64) -> f64 {
    if load_n <= 0.0 || ref_load_n <= 0.0 {
        return 0.0;
    }
    let ratio = (load_n / ref_load_n).clamp(0.15, 2.8);
    (1.0 + LOAD_SENSITIVITY_K) / (1.0 + LOAD_SENSITIVITY_K * ratio)
}

/// Grip multiplier from road-relative wheel camber (`camber_rad < 0` = negative camber).
/// Equals 1.0 at zero camber, peaks gently near -1.7°, and drops under excessive positive roll camber.
pub fn camber_grip_factor(camber_rad: f64) -> f64 {
    let deg = camber_rad.to_degrees();
    (1.0 + 0.010 * (-deg).clamp(-4.0, 3.0) - 0.0028 * deg * deg).clamp(0.92, 1.03)
}

/// Thermal grip multiplier: flat 1.0 inside 75–105 °C optimal window,
/// tapering when cold or overheated during sustained sliding.
pub fn thermal_grip_factor(temp_c: f64) -> f64 {
    if temp_c < 75.0 {
        let t = ((temp_c - AMBIENT_TIRE_TEMP_C) / (75.0 - AMBIENT_TIRE_TEMP_C)).clamp(0.0, 1.0);
        0.92 + 0.08 * t
    } else if temp_c > 105.0 {
        let t = ((temp_c - 105.0) / 50.0).clamp(0.0, 1.0);
        1.0 - 0.14 * t
    } else {
        1.0
    }
}

/// Exponentially stable per-wheel tread temperature update.
/// Clean peak-grip driving stays inside the optimal 80–102 °C operating window;
/// sustained over-slip (burnouts, drifts, locked wheels) heats the tread into overheat fade.
pub fn step_tire_temp(temp_c: f64, excess_slip_power_w: f64, speed_mps: f64, dt: f64) -> f64 {
    if dt <= 0.0 || !temp_c.is_finite() {
        return OPTIMAL_TIRE_TEMP_C;
    }
    let heat_rate_c_s = (excess_slip_power_w.max(0.0) * 0.00028).min(40.0);
    let cool_coeff = 0.014 + 0.0020 * speed_mps.abs().min(100.0);
    let eq_ambient = AMBIENT_TIRE_TEMP_C + 58.0 * (speed_mps.abs() / 15.0).clamp(0.0, 1.0);
    let target = (eq_ambient + heat_rate_c_s / cool_coeff).clamp(AMBIENT_TIRE_TEMP_C, 165.0);
    let next = temp_c + (target - temp_c) * -(-cool_coeff * dt).exp_m1();
    next.clamp(AMBIENT_TIRE_TEMP_C, 165.0)
}

fn magic_curve(sigma: f64, b: f64, c: f64, e: f64) -> f64 {
    if sigma <= 0.0 || !sigma.is_finite() {
        return 0.0;
    }
    let bx = b * sigma;
    let shaped = bx - e * (bx - bx.atan());
    (c * shaped.atan()).sin().max(0.0)
}

/// Relative wet-weather grip multiplier on top of the track's base `car.grip`.
///
/// Normalized to `1.0` for a grooved street tire (`tire_mu = 1.0`, `wet_grip_scale = 0.80`)
/// or when dry (`water <= 0.0`). Racing slicks (`tire_mu > 1.05`) lose significantly more
/// grip in standing water and at hydroplaning speeds, while switching to the Wet (`W`)
/// pit compound restores grooved drainage.
pub fn wet_weather_grip_factor(
    water: f64,
    wet_compound: bool,
    tire_mu: f64,
    wet_grip_scale: f64,
    speed_mps: f64,
) -> f64 {
    let w = water.clamp(0.0, 1.0);
    if w <= 0.0 || !w.is_finite() {
        return 1.0;
    }
    if wet_compound {
        // Grooved wet tires resist hydroplaning and neutralize slick dry-compound penalties.
        let bonus = ((wet_grip_scale - 0.80) * 0.25 * w).clamp(-0.04, 0.06);
        return (1.0 + bonus).clamp(0.92, 1.08);
    }
    // Relative drainage difference vs baseline 0.80 street wet_grip_scale.
    let drainage_delta = ((wet_grip_scale - 0.80) / 0.80).clamp(-0.50, 0.35);
    let drainage_factor = 1.0 + drainage_delta * w;
    // Smooth racing slicks (tire_mu > 1.05) lack water channels and lose extra grip in rain.
    let slickness = ((tire_mu - 1.05).max(0.0) / 0.30).clamp(0.0, 1.2);
    let slick_loss = 0.34 * slickness * w;
    let hydroplaning = ((speed_mps.abs() - 24.0) / 50.0).clamp(0.0, 1.0)
        * w
        * (0.04 + 0.14 * slickness);
    (drainage_factor - slick_loss - hydroplaning).clamp(0.45, 1.15)
}

/// Normalized Pacejka Magic Formula magnitude `M_y(sigma) in [0, 1]`.
pub fn magic_formula(sigma: f64) -> f64 {
    magic_curve(sigma, PACEJKA_BY, PACEJKA_CY, PACEJKA_EY)
}

/// Normalized longitudinal Pacejka Magic Formula magnitude `M_x(sigma) in [0, 1]`.
pub fn magic_formula_longitudinal(sigma: f64) -> f64 {
    magic_curve(sigma, PACEJKA_BX, PACEJKA_CX, PACEJKA_EX)
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct TireCombinedDetail {
    pub fx_n: f64,
    pub fy_n: f64,
    pub dfx_dkappa: f64,
    pub load_scale: f64,
    pub thermal: f64,
    pub camber_scale: f64,
    pub mu_x_eff: f64,
    pub mu_y_eff: f64,
    pub tan_alpha_peak: f64,
    pub sigma: f64,
    pub camber_thrust_n: f64,
    pub fy_clamped: bool,
}

/// Combined-slip Pacejka wheel force evaluation.
///
/// Returns `(fx_n, fy_n, dfx_dkappa_n)` in the wheel's steered frame, where `dfx_dkappa_n >= 0`
/// is the positive regularized longitudinal stiffness used by the implicit wheel-spin solver.
#[allow(clippy::too_many_arguments)]
pub fn combined_slip_force(
    slip_ratio: f64,
    slip_angle_rad: f64,
    load_n: f64,
    ref_load_n: f64,
    base_mu_x: f64,
    base_mu_y: f64,
    cornering_stiffness_per_load: f64,
    camber_rad: f64,
    side_sign: f64,
    temp_c: f64,
) -> (f64, f64, f64) {
    let d = combined_slip_force_detailed(
        slip_ratio,
        slip_angle_rad,
        load_n,
        ref_load_n,
        base_mu_x,
        base_mu_y,
        cornering_stiffness_per_load,
        camber_rad,
        side_sign,
        temp_c,
    );
    (d.fx_n, d.fy_n, d.dfx_dkappa)
}

#[allow(clippy::too_many_arguments)]
pub fn combined_slip_force_detailed(
    slip_ratio: f64,
    slip_angle_rad: f64,
    load_n: f64,
    ref_load_n: f64,
    base_mu_x: f64,
    base_mu_y: f64,
    cornering_stiffness_per_load: f64,
    camber_rad: f64,
    side_sign: f64,
    temp_c: f64,
) -> TireCombinedDetail {
    if load_n <= 0.0 || !load_n.is_finite() {
        return TireCombinedDetail::default();
    }
    let load_scale = load_sensitivity_factor(load_n, ref_load_n);
    let thermal = thermal_grip_factor(temp_c);
    let camber_scale = camber_grip_factor(camber_rad);

    let mu_x = (base_mu_x * load_scale * thermal).max(0.0);
    let mu_y = (base_mu_y * load_scale * thermal * camber_scale).max(0.0);
    if mu_x <= 0.0 && mu_y <= 0.0 {
        return TireCombinedDetail {
            load_scale,
            thermal,
            camber_scale,
            ..Default::default()
        };
    }

    // `cornering_stiffness_per_load` is the secant stiffness to peak (~9 rad^-1 -> ~7.3 deg peak),
    // giving realistic radial-tire initial tangent stiffness (~16.5 rad^-1) and peak slip angle (~7-8 deg).
    let tan_alpha = slip_angle_rad.clamp(-1.45, 1.45).tan();
    let tan_alpha_peak = if mu_y > 0.0 && cornering_stiffness_per_load > 0.0 {
        (1.15 * mu_y / cornering_stiffness_per_load).max(0.04)
    } else {
        0.13
    };

    let sigma_x = slip_ratio / PEAK_SLIP_RATIO;
    let sigma_y = tan_alpha / tan_alpha_peak;
    let sigma = sigma_x.hypot(sigma_y);

    // Subtle camber thrust (cancels symmetrically across left/right wheels at zero roll).
    let camber_thrust = 0.45 * load_n * side_sign * camber_rad.clamp(-0.18, 0.18) * (mu_y / 1.0).min(1.5);

    if sigma < 1e-12 {
        let dfx_dkappa = PACEJKA_SLOPE_X * mu_x * load_n / PEAK_SLIP_RATIO;
        return TireCombinedDetail {
            fx_n: 0.0,
            fy_n: camber_thrust,
            dfx_dkappa,
            load_scale,
            thermal,
            camber_scale,
            mu_x_eff: mu_x,
            mu_y_eff: mu_y,
            tan_alpha_peak,
            sigma,
            camber_thrust_n: camber_thrust,
            fy_clamped: false,
        };
    }

    let cos_dir = sigma_x / sigma;
    let sin_dir = sigma_y / sigma;
    let mag_x = magic_formula_longitudinal(sigma);
    let mag_y = magic_formula(sigma);
    let fx = mu_x * load_n * mag_x * cos_dir;
    let fy_slip = -mu_y * load_n * mag_y * sin_dir;
    let fy_raw = fy_slip + camber_thrust;
    let fy_lim = mu_y * load_n * 1.05;
    let fy_clamped = fy_raw.abs() > fy_lim;
    // Keep combined force inside the tire's lateral budget including camber thrust.
    let fy = fy_raw.clamp(-fy_lim, fy_lim);

    // Positive regularized longitudinal stiffness for unconditionally stable implicit wheel solve.
    let dfx_dkappa = (PACEJKA_SLOPE_X * mu_x * load_n / PEAK_SLIP_RATIO) / (1.0 + sigma * sigma);
    TireCombinedDetail {
        fx_n: fx,
        fy_n: fy,
        dfx_dkappa,
        load_scale,
        thermal,
        camber_scale,
        mu_x_eff: mu_x,
        mu_y_eff: mu_y,
        tan_alpha_peak,
        sigma,
        camber_thrust_n: camber_thrust,
        fy_clamped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacejka_peaks_near_nominal_slip_and_drops_off_past_peak() {
        let peak = magic_formula(1.0);
        let deep_drift = magic_formula(4.5);
        let full_lock = magic_formula(9.0);
        assert!((peak - 1.0).abs() < 1e-6, "peak={peak}");
        assert!(deep_drift < peak - 0.09, "deep_drift={deep_drift}");
        assert!(full_lock < deep_drift, "full_lock={full_lock}");
        assert!(full_lock > 0.84, "full_lock should remain realistic sliding friction: {full_lock}");
        assert!((magic_formula_longitudinal(1.0) - 1.0).abs() < 1e-6);
        assert!(magic_formula_longitudinal(10.0) > 0.92 && magic_formula_longitudinal(10.0) < 0.98);
    }

    #[test]
    fn concave_load_sensitivity_reduces_net_axle_grip_under_lateral_transfer() {
        let n0 = 3500.0;
        let equal_grip = 2.0 * n0 * load_sensitivity_factor(n0, n0);
        let transferred_grip = (n0 + 2000.0) * load_sensitivity_factor(n0 + 2000.0, n0)
            + (n0 - 2000.0) * load_sensitivity_factor(n0 - 2000.0, n0);
        assert!((equal_grip - 2.0 * n0).abs() < 1e-9);
        assert!(
            transferred_grip < equal_grip * 0.98,
            "load transfer must reduce net axle grip: {transferred_grip} vs {equal_grip}"
        );
    }

    #[test]
    fn staggered_wider_rear_tires_raise_rear_grip_capacity_over_narrow_fronts() {
        let staggered = TireSpec {
            front_width_m: 0.215,
            rear_width_m: 0.255,
            ..TireSpec::default_with_radius(0.315)
        };
        let refs = staggered.corner_reference_loads(1270.0 * 9.81);
        let scales = staggered.cornering_stiffness_scales();
        assert!(refs[2] > refs[0] * 1.10);
        assert!(scales[1] > scales[0] * 1.03);
        // Under identical heavy load, the wider rear tire retains higher effective mu.
        let (_, fy_f, _) = combined_slip_force(0.0, 0.12, 4200.0, refs[0], 1.0, 1.0, 9.0 * scales[0], 0.0, 1.0, OPTIMAL_TIRE_TEMP_C);
        let (_, fy_r, _) = combined_slip_force(0.0, 0.12, 4200.0, refs[2], 1.0, 1.0, 9.0 * scales[1], 0.0, 1.0, OPTIMAL_TIRE_TEMP_C);
        assert!(fy_r.abs() > fy_f.abs());
    }

    #[test]
    fn negative_camber_boosts_grip_while_excessive_positive_roll_camber_penalizes_it() {
        assert!((camber_grip_factor(0.0) - 1.0).abs() < 1e-12);
        assert!(camber_grip_factor((-1.5_f64).to_radians()) > 1.005);
        assert!(camber_grip_factor((2.5_f64).to_radians()) < 0.97);
    }

    #[test]
    fn thermal_model_is_flat_in_optimal_window_and_fades_when_overheated() {
        assert_eq!(thermal_grip_factor(85.0), 1.0);
        assert_eq!(thermal_grip_factor(100.0), 1.0);
        assert!(thermal_grip_factor(145.0) < 0.90);
        let mut temp = OPTIMAL_TIRE_TEMP_C;
        for _ in 0..600 {
            temp = step_tire_temp(temp, 45_000.0, 20.0, 1.0 / 60.0);
        }
        assert!(temp > 110.0, "sustained heavy sliding should overheat tread: {temp}");
    }

    #[test]
    fn wet_weather_penalizes_racing_slicks_far_more_than_street_or_wet_tires() {
        // Dry track is always exact 1.0 regardless of compound or slick rating.
        assert_eq!(wet_weather_grip_factor(0.0, false, 1.333, 0.80, 50.0), 1.0);
        assert_eq!(wet_weather_grip_factor(0.0, true, 1.0, 0.80, 50.0), 1.0);

        // Baseline street tire in heavy rain stays near 1.0 (base C++ tireGrip already scales it).
        let street_rain = wet_weather_grip_factor(0.85, false, 1.0, 0.80, 22.0);
        assert!((street_rain - 1.0).abs() < 1e-9);

        // Formula GT racing slicks (mu=1.333) lose substantial extra grip in heavy rain.
        let slick_rain = wet_weather_grip_factor(0.85, false, 1.333, 0.80, 40.0);
        let wet_fitted = wet_weather_grip_factor(0.85, true, 1.333, 0.80, 40.0);
        assert!(
            slick_rain < 0.72,
            "racing slicks must suffer severe wet grip loss in standing water: {slick_rain}"
        );
        assert!(
            wet_fitted > slick_rain + 0.28,
            "switching to wet compound must restore wet traction: wet={wet_fitted}, slick={slick_rain}"
        );
        // Effective wet mu of dry slicks falls below street tires at high speed in heavy rain.
        assert!(1.333 * slick_rain < 1.0 * street_rain);
    }
}

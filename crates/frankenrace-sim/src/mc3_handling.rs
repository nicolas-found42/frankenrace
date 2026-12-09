use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::car_catalog::CarModelSpec;
use crate::types::MAX_SPEED;

pub const MC3_HANDLING_JSON: &str = include_str!("../../../assets/mc3_handling.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Mc3SurfaceSpec {
    pub friction: f64,
    pub drag: f64,
    pub elasticity: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Mc3VehicleHandling {
    pub code: String,
    pub mc3_class: String,
    pub group: String,
    pub mass_kg: f64,
    pub hp_base: f64,
    pub hp_full: f64,
    pub top_mph_base: f64,
    pub top_mph_full: f64,
    pub num_gears: i32,
    pub opt_rpm: f64,
    pub max_rpm: f64,
    pub boost_duration_s: f64,
    pub boost_hp: f64,
    pub yaw_damp: f64,
    pub drag: f64,
    pub drag_slipstream: f64,
    pub downforce: f64,
    pub turn_const: f64,
    pub brake_decel: f64,
    pub steer_rate: f64,
    pub hb_rate: f64,
    pub drift_rate: f64,
    pub friction_mult: f64,
    pub slide_friction: f64,
    pub hb_rear_coef: f64,
    pub perf_accel: f64,
    pub perf_speed: f64,
    pub perf_handling: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct ClassAverage {
    mass_kg: f64,
    hp_base: f64,
    hp_full: f64,
    top_mph_base: f64,
    top_mph_full: f64,
    num_gears: i32,
    opt_rpm: f64,
    max_rpm: f64,
    boost_duration_s: f64,
    boost_hp: f64,
    yaw_damp: f64,
    drag: f64,
    drag_slipstream: f64,
    downforce: f64,
    turn_const: f64,
    brake_decel: f64,
    steer_rate: f64,
    hb_rate: f64,
    drift_rate: f64,
    friction_mult: f64,
    slide_friction: f64,
    hb_rear_coef: f64,
    perf_accel: f64,
    perf_speed: f64,
    perf_handling: f64,
}

#[derive(Debug, Deserialize)]
struct RawMc3Handling {
    surfaces: HashMap<String, Mc3SurfaceSpec>,
    class_defaults: HashMap<String, ClassAverage>,
    vehicles: Vec<Mc3VehicleHandling>,
}

/// Calibrated Frankenrace simulation parameters derived directly from MC3 `vehCarSim` binary data.
#[derive(Debug, Clone, Copy)]
pub struct Mc3PhysicsParams {
    pub mass_kg: f64,
    pub top_speed_u: f64,
    pub accel_rate: f64,
    pub brake_rate: f64,
    pub max_ang_vel: f64,
    pub yaw_settle: f64,
    pub yaw_settle_hb: f64,
    pub lat_grip_base: f64,
    pub lat_grip_slide: f64,
    pub lat_grip_hb: f64,
    pub hb_kick: f64,
    pub fwd_drag_on: f64,
    pub slipstream_drag_cut: f64,
    pub boost_bonus_u: f64,
    pub boost_dur_s: f64,
    pub grass_friction: f64,
    pub num_gears: i32,
}

impl Mc3VehicleHandling {
    pub fn tuned_hp(&self) -> f64 {
        0.45 * self.hp_base + 0.55 * self.hp_full
    }

    pub fn tuned_top_mph(&self) -> f64 {
        0.45 * self.top_mph_base + 0.55 * self.top_mph_full
    }

    pub fn to_sim_params(&self, grass_friction: f64) -> Mc3PhysicsParams {
        let hp = self.tuned_hp();
        let top_mph = self.tuned_top_mph();
        let p2w = (hp / self.mass_kg.max(300.0)).clamp(0.25, 1.85);
        let is_bike = self.mass_kg < 700.0;

        // Calibrated around Frankenrace's 635.0 u/s baseline (~195 mph MC3 street-tuned median)
        let top_speed_u = (MAX_SPEED * (top_mph / 195.0).powf(0.42)).clamp(555.0, 710.0);
        let accel_rate = (735.0 * (p2w / 0.65).powf(0.30)).clamp(605.0, 910.0);
        let brake_rate = (940.0 * (self.brake_decel / 15.0).powf(0.55)).clamp(770.0, 1140.0);

        let steer_authority = if is_bike {
            1.10
        } else {
            (self.turn_const / 0.72).powf(0.22).clamp(0.86, 1.16)
        };
        let max_ang_vel = 3.35 * steer_authority;

        // Low yaw_damp (e.g. '69 Charger = 0.50) lets muscle cars hold dramatic drift angles;
        // high yaw_damp (exotics / superbikes = 1.8..2.7) snaps cleanly out of corners.
        let yaw_settle = (15.0 * (self.yaw_damp / 1.55).powf(0.35)).clamp(10.0, 19.5);
        let yaw_settle_hb = (11.0 * (self.hb_rate / 0.48).powf(0.30)).clamp(8.5, 14.0);

        let lat_grip_base =
            (8.8 * (self.friction_mult / 0.85) * (0.90 + 0.12 * self.downforce)).clamp(7.2, 11.2);
        let lat_grip_slide =
            (5.4 * (self.slide_friction / 0.50) * (0.82 + 0.14 * self.yaw_damp)).clamp(3.7, 7.2);
        let lat_grip_hb =
            (2.05 * (0.75 / self.hb_rear_coef.max(0.35)).powf(0.45)).clamp(1.45, 2.70);
        let hb_kick = (210.0
            * (self.drift_rate / 0.75).powf(0.45)
            * (1.35 / self.yaw_damp.max(0.55)).powf(0.30))
        .clamp(175.0, 305.0);

        let fwd_drag_on = (0.34 * (self.drag / 0.22).powf(0.30)).clamp(0.27, 0.46);
        let slipstream_drag_cut = (self.drag_slipstream * 0.45).clamp(0.08, 0.30);

        let boost_bonus_u = (48.0 * (self.boost_hp / 180.0).powf(0.55)).clamp(40.0, 82.0);
        let boost_dur_s = (0.38 * (self.boost_duration_s / 1.55)).clamp(0.32, 0.68);

        Mc3PhysicsParams {
            mass_kg: self.mass_kg,
            top_speed_u,
            accel_rate,
            brake_rate,
            max_ang_vel,
            yaw_settle,
            yaw_settle_hb,
            lat_grip_base,
            lat_grip_slide,
            lat_grip_hb,
            hb_kick,
            fwd_drag_on,
            slipstream_drag_cut,
            boost_bonus_u,
            boost_dur_s,
            grass_friction: grass_friction.clamp(0.55, 1.0),
            num_gears: self.num_gears.clamp(4, 7),
        }
    }
}

pub struct Mc3HandlingCatalog {
    pub vehicles: Vec<Mc3VehicleHandling>,
    by_code: HashMap<String, usize>,
    class_defaults: HashMap<String, ClassAverage>,
    pub grass_friction: f64,
    pub asphalt_friction: f64,
}

impl Mc3HandlingCatalog {
    fn load() -> Self {
        let raw: RawMc3Handling =
            serde_json::from_str(MC3_HANDLING_JSON).expect("valid assets/mc3_handling.json");
        let mut by_code = HashMap::with_capacity(raw.vehicles.len());
        for (i, v) in raw.vehicles.iter().enumerate() {
            by_code.insert(v.code.to_lowercase(), i);
        }
        let grass_friction = raw
            .surfaces
            .get("grass")
            .map_or(0.90, |s| s.friction);
        let asphalt_friction = raw
            .surfaces
            .get("default")
            .map_or(1.0, |s| s.friction);
        Self {
            vehicles: raw.vehicles,
            by_code,
            class_defaults: raw.class_defaults,
            grass_friction,
            asphalt_friction,
        }
    }

    /// Exact lookup by MC3 vehicle code (e.g., `"vp_350z_04"` or `"MC3_VP_350Z_04"`).
    pub fn by_mc3_code(&self, code: &str) -> Option<&Mc3VehicleHandling> {
        let lower = code.to_lowercase();
        let trimmed = lower.strip_prefix("mc3_").unwrap_or(&lower);
        self.by_code.get(trimmed).map(|&i| &self.vehicles[i])
    }

    /// Returns the exact MC3 `vehCarSim` profile for all 94 MC3 vehicles, or a class-matched
    /// MC3 profile (calibrated by physical length/width) for GT4, GT1, MCLA, and FR2 vehicles.
    pub fn handling_for_car(&self, spec: &CarModelSpec) -> Mc3VehicleHandling {
        if let Some(exact) = self.by_mc3_code(&spec.code) {
            return exact.clone();
        }
        let mc3_class = infer_mc3_class(spec);
        let avg = self
            .class_defaults
            .get(mc3_class)
            .or_else(|| self.class_defaults.get("CULTURE"))
            .expect("MC3 class_defaults must contain CULTURE");

        // Modulate mass & turning subtly by real physical dimensions so compact hatches feel
        // nimbler than heavy long-wheelbase cruisers even outside MC3's 94-car roster.
        let len_factor = (spec.length_m / 4.45).clamp(0.75, 1.35);
        let mass_kg = if spec.is_bike() {
            avg.mass_kg
        } else {
            (avg.mass_kg * (0.72 + 0.28 * len_factor)).clamp(850.0, 3800.0)
        };
        let turn_const = (avg.turn_const * (1.06 - 0.06 * len_factor)).clamp(0.32, 1.45);

        Mc3VehicleHandling {
            code: spec.code.to_lowercase(),
            mc3_class: mc3_class.to_string(),
            group: match mc3_class {
                "PERFORMANCE" | "SPORTBIKE" => "A".into(),
                "MUSCLE" | "LUXURY" => "B".into(),
                _ => "C".into(),
            },
            mass_kg: (mass_kg * 10.0).round() / 10.0,
            hp_base: avg.hp_base,
            hp_full: avg.hp_full,
            top_mph_base: avg.top_mph_base,
            top_mph_full: avg.top_mph_full,
            num_gears: avg.num_gears,
            opt_rpm: avg.opt_rpm,
            max_rpm: avg.max_rpm,
            boost_duration_s: avg.boost_duration_s,
            boost_hp: avg.boost_hp,
            yaw_damp: avg.yaw_damp,
            drag: avg.drag,
            drag_slipstream: avg.drag_slipstream,
            downforce: avg.downforce,
            turn_const,
            brake_decel: avg.brake_decel,
            steer_rate: avg.steer_rate,
            hb_rate: avg.hb_rate,
            drift_rate: avg.drift_rate,
            friction_mult: avg.friction_mult,
            slide_friction: avg.slide_friction,
            hb_rear_coef: avg.hb_rear_coef,
            perf_accel: avg.perf_accel,
            perf_speed: avg.perf_speed,
            perf_handling: avg.perf_handling,
        }
    }

    pub fn physics_for_car(&self, spec: &CarModelSpec) -> Mc3PhysicsParams {
        self.handling_for_car(spec)
            .to_sim_params(self.grass_friction)
    }
}

fn infer_mc3_class(spec: &CarModelSpec) -> &'static str {
    if spec.is_bike() {
        return if spec.length_m > 2.35 {
            "CHOPPER"
        } else {
            "SPORTBIKE"
        };
    }
    let cls = spec.vehicle_class.to_lowercase();
    let nm = spec.name.to_lowercase();
    if cls.contains("suv") || cls.contains("truck") || cls.contains("pickup") || spec.length_m > 5.25 {
        "SUV"
    } else if cls.contains("race")
        || cls.contains("lm")
        || cls.contains("gt")
        || cls.contains("exotic")
        || cls.contains("super")
        || nm.contains("787b")
        || nm.contains("gtr")
        || nm.contains("gt40")
        || nm.contains("viper")
        || nm.contains("corvette")
        || nm.contains("vantage")
        || nm.contains("saleen")
        || nm.contains("ford gt")
    {
        "PERFORMANCE"
    } else if cls.contains("muscle")
        || nm.contains("cobra")
        || nm.contains("mustang")
        || nm.contains("camaro")
        || nm.contains("charger")
        || nm.contains("chevelle")
        || nm.contains("gto")
        || nm.contains("challenger")
    {
        "MUSCLE"
    } else if cls.contains("luxury") || cls.contains("sedan") || spec.length_m > 4.85 {
        "LUXURY"
    } else {
        "CULTURE"
    }
}

pub fn mc3_handling_catalog() -> &'static Mc3HandlingCatalog {
    static CATALOG: OnceLock<Mc3HandlingCatalog> = OnceLock::new();
    CATALOG.get_or_init(Mc3HandlingCatalog::load)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car_catalog::{GameFilter, car_catalog};

    #[test]
    fn all_94_mc3_vehicles_have_exact_extracted_vehcarsim_physics() {
        let hcat = mc3_handling_catalog();
        assert_eq!(hcat.vehicles.len(), 94, "expected all 94 MC3 vehCarSim profiles");

        let ccat = car_catalog();
        let mc3_idxs = ccat.filter_indices(GameFilter::MidnightClub3, "");
        assert_eq!(mc3_idxs.len(), 94);
        for idx in mc3_idxs {
            let car = &ccat.cars[idx];
            assert!(
                hcat.by_mc3_code(&car.code).is_some(),
                "missing exact MC3 vehCarSim handling for {}",
                car.code
            );
        }

        // Verify authentic MC3 physics differentiation:
        // Heavy Hummer H2 vs loose '69 Charger vs agile Murcielago vs ultralight Ducati 999R
        let hummer = hcat.by_mc3_code("vp_hummer_02").expect("hummer");
        let charger = hcat.by_mc3_code("vp_charger_69").expect("charger");
        let murc = hcat.by_mc3_code("vp_murcielago_04").expect("murcielago");
        let ducati = hcat.by_mc3_code("vp_ducati_999r_04").expect("ducati");

        assert!(hummer.mass_kg > 3000.0 && ducati.mass_kg < 500.0);
        assert!(charger.yaw_damp < 0.8 && murc.yaw_damp > 1.8);
        let p_hummer = hummer.to_sim_params(hcat.grass_friction);
        let p_murc = murc.to_sim_params(hcat.grass_friction);
        let p_ducati = ducati.to_sim_params(hcat.grass_friction);
        assert!(p_murc.top_speed_u > p_hummer.top_speed_u + 80.0);
        assert!(p_ducati.accel_rate > p_hummer.accel_rate + 120.0);
        assert!(p_murc.max_ang_vel > p_hummer.max_ang_vel);
    }
}

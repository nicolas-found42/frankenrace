//! Optional stock physics and articulated models built from local disc media.
pub(crate) mod aero;
use crate::{CarModelSpec, vehicle::Fields};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
pub(crate) struct Pack {
    pub cars: Vec<CarModelSpec>,
    pub identities: HashMap<String, u32>,
    pub profiles: HashMap<u32, Stock>,
    pub compounds: HashMap<u32, Compound>,
    pub hz: f64,
    pub aero: Option<aero::Aero>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Stock {
    pub fields: Fields,
    pub clutch: f64,
    pub launch_rpm: f64,
    pub spin_up: Option<SpinUp>,
    pub shift_s: f64,
    pub steer_rate: f64,
    pub steering: Steering,
    pub center: Option<CenterDiff>,
    pub efficiency: f64,
    pub first_efficiency: Option<f64>,
    pub high_speed_brake_mu: Option<f64>,
    pub compound: u32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct SpinUp {
    pub idle_rpm: f64,
    pub free_inertia_kg_m2: f64,
    pub overrun_scale: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Handling {
    pub(crate) tire: &'static Compound,
    pub(crate) clutch: f64,
    pub(crate) first_efficiency: Option<f64>,
    pub(crate) spin_up: Option<SpinUp>,
    pub(crate) launch_rpm: Option<f64>,
    pub(crate) torque_end_rpm: Option<f64>,
    pub(crate) high_speed_brake_mu: Option<f64>,
    pub(crate) steer_rate: Option<f64>,
    pub(crate) steering: Option<Steering>,
    pub(crate) center: Option<CenterDiff>,
    pub(crate) hz: f64,
    pub(crate) aero: Option<&'static aero::Aero>,
}

#[derive(Debug, Deserialize, Clone, Copy)]
pub(crate) struct CenterDiff {
    capacity_nm: f64,
    relative_limit: f64,
    reference_nm: f64,
}

impl CenterDiff {
    fn valid(self) -> bool {
        self.capacity_nm > 0. && self.relative_limit > 0. && self.reference_nm > 0.
    }

    // Approximate the center clutch as a torque-limited viscous coupling at
    // the prop shaft. Transfer only existing drive torque, toward the slower
    // axle, and never reverse the speed difference within one substep.
    pub(crate) fn front_torque(
        self,
        total: f64,
        front: f64,
        delta_omega: f64,
        final_drive: f64,
        inertia: f64,
        dt: f64,
    ) -> f64 {
        if total <= 0. || dt <= 0. {
            return front;
        }
        let engagement = (total / (final_drive * self.reference_nm)).min(1.);
        let capacity = self.capacity_nm * final_drive * engagement;
        let fraction = (delta_omega * final_drive / self.relative_limit).clamp(-1., 1.);
        let equalize = inertia * delta_omega.abs() / dt;
        let transfer = (fraction * capacity).clamp(-equalize, equalize);
        (front - transfer).clamp(0., total)
    }
}

// Effective service-brake friction from two energy ranges. Keep the function
// continuous through a stop and independent of the speed at pedal application.
pub(crate) fn service_grip(low: f64, high: f64, speed_mps: f64) -> f64 {
    let t = ((speed_mps.abs() - 15.) / 20.).clamp(0., 1.);
    low + (high - low) * t * t * (3. - 2. * t)
}

#[derive(Debug, Deserialize, Clone, Copy)]
pub(crate) struct Steering {
    filtered: f64,
    minimum: f64,
    max_g: f64,
}

impl Steering {
    // Approximate the pad filter with bicycle-model curvature and a slip allowance.
    // The disc provides the angle bounds and acceleration limit, not the filter law.
    pub(crate) fn scale(self, speed_mps: f64, wheelbase: f64, lock: f64) -> f64 {
        let angle = (wheelbase * self.max_g * 9.80665).atan2(speed_mps.powi(2));
        (angle + self.minimum).min(self.filtered).min(lock) / lock
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Compound {
    longitudinal: Axis,
    lateral: Axis,
    temperature: Effect,
    wear: Effect,
    camber_x: Effect,
    camber_y: Effect,
}

#[derive(Debug, Deserialize)]
struct Axis {
    limit: f64,
    loads: [f64; 2],
    samples: [Vec<f64>; 2],
}

#[derive(Debug, Deserialize)]
struct Effect {
    low: f64,
    high: f64,
    values: Vec<f64>,
}

fn sample(values: &[f64], ratio: f64) -> f64 {
    let index = ratio.clamp(0., 1.) * (values.len() - 1) as f64;
    let i = (index as usize).min(values.len() - 2);
    values[i] + (values[i + 1] - values[i]) * (index - i as f64)
}

impl Effect {
    fn at(&self, x: f64) -> f64 {
        sample(&self.values, (x - self.low) / (self.high - self.low))
    }
}

impl Axis {
    fn at(&self, slip: f64, load: f64) -> f64 {
        let [min, max] = self.loads;
        let [a, b] = self
            .samples
            .each_ref()
            .map(|v| sample(v, slip / self.limit));
        a + (b - a) * ((load - min) / (max - min)).clamp(0., 1.)
    }
}

impl Compound {
    pub(crate) fn wear_scale(&self, wear: f64) -> f64 {
        self.wear.at(wear)
    }

    fn valid(&self) -> bool {
        [&self.longitudinal, &self.lateral].iter().all(|a| {
            a.limit > 0.
                && a.loads[1] > a.loads[0]
                && a.samples.iter().all(|v| v.len() >= 2 && v[0] == 0.)
        }) && [
            &self.temperature,
            &self.wear,
            &self.camber_x,
            &self.camber_y,
        ]
        .iter()
        .all(|e| e.high > e.low && e.values.len() >= 2)
    }

    // Each axis is a pair of pure-slip curves. Project the combined demand
    // onto their radial envelope before returning wheel-frame forces.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn forces(
        &self,
        slip: f64,
        angle: f64,
        load: f64,
        mu_x: f64,
        mu_y: f64,
        camber: f64,
        side: f64,
        temp: f64,
    ) -> crate::tire::TireCombinedDetail {
        use crate::tire::TireCombinedDetail;
        if load <= 0. {
            return TireCombinedDetail::default();
        }
        let thermal = self.temperature.at(temp * 1.8 + 32.);

        let camber_scale = self.camber_y.at(camber.to_degrees());
        let mx = mu_x * thermal * self.camber_x.at(camber.to_degrees());
        let my = mu_y * thermal * camber_scale;
        let sx = slip / 0.16;
        let sy = angle.to_degrees() / 8.;
        let sigma = sx.hypot(sy);
        let radius = sigma.max(1e-9);
        let fx = load * mx * self.longitudinal.at(sigma * 0.16, load) * sx / radius;
        let thrust = 0.45 * load * side * camber.clamp(-0.18, 0.18) * my;
        let fy = thrust - load * my * self.lateral.at(sigma * 8., load) * sy / radius;
        let stiffness = load * mx * self.longitudinal.at(0.01, load) / 0.01;
        TireCombinedDetail {
            fx_n: fx,
            fy_n: fy,
            dfx_dkappa: stiffness / (1. + sigma * sigma),
            thermal,
            camber_scale,
            load_scale: 1.,
            mu_x_eff: mx,
            mu_y_eff: my,
            tan_alpha_peak: 8_f64.to_radians().tan(),
            sigma,
            camber_thrust_n: thrust,
            fy_clamped: false,
        }
    }
}

impl Handling {
    /// Engine speed for a staged acceleration benchmark with the clutch held open.
    pub fn staged_rpm(self) -> Option<f64> {
        self.spin_up.and(self.launch_rpm)
    }
}

impl Pack {
    pub(crate) fn for_grip(&'static self, mu: f64) -> Option<Handling> {
        // Vehicles without a stock FM4 identity keep their own suspension,
        // gearbox and grip multipliers. Pick a tire family for the shape of the curve.
        let family = if mu >= 1.25 {
            8
        } else if mu >= 1.12 {
            6
        } else if mu >= 1.0 {
            4
        } else {
            2
        };
        Some(Handling {
            clutch: 0.6,
            first_efficiency: None,
            tire: self.compounds.get(&family)?,
            launch_rpm: None,
            spin_up: None,
            torque_end_rpm: None,
            high_speed_brake_mu: None,
            steer_rate: None,
            steering: None,
            center: None,
            hz: self.hz,
            aero: self.aero.as_ref(),
        })
    }

    fn valid(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        (240.0..=600.0).contains(&self.hz)
            && self.aero.as_ref().is_none_or(aero::Aero::valid)
            && self.compounds.values().all(Compound::valid)
            && self.cars.iter().all(|c| {
                c.game == "forza-4"
                    && c.id.strip_prefix("forza-4/").is_some_and(|code| {
                        !code.is_empty()
                            && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    })
                    && ids.insert(&c.id)
                    && self
                        .identities
                        .get(&c.id)
                        .and_then(|id| self.profiles.get(id))
                        .is_some_and(|p| {
                            self.compounds.contains_key(&p.compound)
                                && (0.0..=1.0).contains(&p.clutch)
                                && p.launch_rpm >= 0.
                                && p.spin_up.is_none_or(|s| {
                                    s.idle_rpm > 0.
                                        && s.idle_rpm < p.launch_rpm
                                        && s.free_inertia_kg_m2 > 0.
                                        && (0.0..=1.0).contains(&s.overrun_scale)
                                })
                                && p.shift_s >= 0.
                                && p.efficiency > 0.
                                && p.first_efficiency.is_none_or(|e| e > 0. && e <= 1.)
                                && p.high_speed_brake_mu
                                    .is_none_or(|mu| (0.2..=2.0).contains(&mu))
                                && p.steer_rate > 0.
                                && p.steering.minimum > 0.
                                && p.steering.filtered >= p.steering.minimum
                                && p.steering.max_g > 0.
                                && p.center.is_none_or(CenterDiff::valid)
                                && p.fields.valid_forza()
                        })
            })
            && self.identities.len() == ids.len()
    }
}

pub(crate) fn pack() -> Option<&'static Pack> {
    static PACK: OnceLock<Option<Pack>> = OnceLock::new();
    PACK.get_or_init(|| {
        let path = crate::world_collider::find_assets3d_dir()?.join("forza-4.json");
        if !path.exists() {
            return None;
        }
        let parsed = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|data| serde_json::from_slice::<Pack>(&data).map_err(|e| e.to_string()));
        match parsed {
            Ok(pack)
                if pack.valid()
                    && pack.cars.iter().all(|c| {
                        path.with_file_name("cars")
                            .join(&c.id)
                            .with_extension("fr3d")
                            .is_file()
                    }) =>
            {
                Some(pack)
            }
            Ok(_) => {
                eprintln!(
                    "Incomplete FM4 pack or invalid profiles in {}",
                    path.display()
                );
                None
            }
            Err(e) => {
                eprintln!("Cannot load {}: {e}", path.display());
                None
            }
        }
    })
    .as_ref()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn launch_fixture() -> Handling {
        static TIRE: OnceLock<Compound> = OnceLock::new();
        Handling {
            tire: TIRE.get_or_init(test_tire),
            clutch: 0.8,
            first_efficiency: None,
            launch_rpm: Some(3000.),
            spin_up: Some(SpinUp {
                idle_rpm: 800.,
                free_inertia_kg_m2: 0.25,
                overrun_scale: 0.15,
            }),
            torque_end_rpm: None,
            high_speed_brake_mu: None,
            steer_rate: None,
            steering: None,
            center: None,
            hz: 360.,
            aero: None,
        }
    }

    fn test_tire() -> Compound {
        let axis = |limit| Axis {
            limit,
            loads: [1000., 3000.],
            samples: [vec![0., 1., 0.8], vec![0., 0.8, 0.6]],
        };
        let effect = || Effect {
            low: 0.,
            high: 1.,
            values: vec![1., 1.],
        };
        Compound {
            longitudinal: axis(0.32),
            lateral: axis(16.),
            temperature: effect(),
            wear: Effect {
                low: 0.,
                high: 1.,
                values: vec![1., 0.7],
            },
            camber_x: effect(),
            camber_y: effect(),
        }
    }

    #[test]
    fn center_limits_drive_transfer_to_the_slower_axle() {
        let diff = CenterDiff {
            capacity_nm: 300.,
            relative_limit: 50.,
            reference_nm: 50.,
        };
        let split = |delta| diff.front_torque(4000., 1600., delta, 3., 1.5, 1. / 360.);
        assert_eq!(split(0.), 1600.);
        assert_eq!(split(30.), 700.);
        assert_eq!(split(-30.), 2500.);
        assert_eq!(diff.front_torque(4000., 1600., 1., 3., 1., 0.1), 1590.);
        assert_eq!(diff.front_torque(50., 20., 30., 3., 1.5, 1. / 360.), 0.);
        assert_eq!(diff.front_torque(50., 20., -30., 3., 1.5, 1. / 360.), 50.);
        assert_eq!(diff.front_torque(-40., -20., 10., 3., 1.5, 1. / 360.), -20.);
    }

    #[test]
    fn service_grip_is_continuous_bounded_and_symmetric() {
        assert_eq!(service_grip(0.5, 1., 0.), 0.5);
        assert_eq!(service_grip(0.5, 1., 25.), 0.75);
        assert_eq!(service_grip(0.5, 1., -25.), 0.75);
        assert_eq!(service_grip(0.5, 1., 50.), 1.);
        for i in 1..=500 {
            let v = i as f64 * 0.1;
            let change = service_grip(1., 0.5, v - 0.1) - service_grip(1., 0.5, v);
            assert!((0.0..0.004).contains(&change));
        }
    }

    #[test]
    fn filtered_steering_tapers_to_a_nonzero_high_speed_limit() {
        let filter = Steering {
            filtered: 0.5,
            minimum: 0.09,
            max_g: 1.,
        };
        let scale = |v| filter.scale(v, 2.6, 0.7);
        assert_eq!(scale(0.), 0.5 / 0.7);
        assert!(scale(0.) > scale(15.) && scale(15.) > scale(40.));
        assert!(scale(100.) >= 0.09 / 0.7);
        assert_eq!(scale(-25.), scale(25.));
        assert_eq!(filter.scale(0., 2.6, 0.4), 1.);
    }

    #[test]
    fn interpolates_load_and_slip_without_extrapolating() {
        let mut t = test_tire();
        assert!(t.valid());
        assert_eq!(t.longitudinal.at(0.08, 2000.), 0.45);
        assert_eq!(t.longitudinal.at(1., 4000.), 0.6);
        assert_eq!(t.wear_scale(1.5), 0.7);
        assert_eq!(t.wear_scale(-0.2), 1.);
        t.longitudinal.samples[0].clear();
        assert!(!t.valid());
    }

    #[test]
    fn simultaneous_slip_shares_force_and_mirrors_across_the_axle() {
        let t = test_tire();
        let force = |x, y: f64, load| t.forces(x, y.to_radians(), load, 1., 1., 0., 1., 85.);
        let peak = force(0.16, 0., 2000.);
        let combined = force(0.16, 8., 2000.);
        let reverse = force(-0.16, -8., 2000.);
        assert!((peak.fx_n - 1800.).abs() < 1e-8);
        assert!(combined.fx_n > 0. && combined.fy_n < 0.);
        assert!(combined.fx_n.hypot(combined.fy_n) < peak.fx_n);
        assert_eq!(combined.fx_n, -reverse.fx_n);
        assert_eq!(combined.fy_n, -reverse.fy_n);
        assert_eq!(force(0.2, 15., 0.).fx_n, 0.);
        assert!(force(0., 0., 2000.).dfx_dkappa > 0.);
    }

    #[test]
    fn local_garage_uses_stock_identity_across_editions() {
        use crate::{GameFilter, car_catalog};
        let catalog = car_catalog();
        let fm = GameFilter::from_slug("fm4");
        assert_eq!(fm, GameFilter::Forza4);
        let Some(pack) = pack() else {
            assert_eq!(catalog.count_by_game(fm), 0);
            assert_eq!(GameFilter::FordRacing2.next(), GameFilter::All);
            return;
        };
        assert_eq!(catalog.count_by_game(fm), pack.cars.len());
        assert_eq!(GameFilter::FordRacing2.next(), fm);
        for model in &pack.cars {
            let id = model.id.trim_end_matches("_slod");
            assert_eq!(pack.identities[id], pack.identities[&model.id]);
            let base = catalog.by_id(id).unwrap().running_gear();
            let g = catalog.by_id(&model.id).unwrap().running_gear();
            assert!(g.forza.is_some() && !g.torque_curve.is_empty());
            assert!(std::ptr::eq(g.torque_curve, base.torque_curve));
            assert_eq!(g.gears, base.gears);
            assert_eq!(g.mass_kg, base.mass_kg);
        }
    }
}

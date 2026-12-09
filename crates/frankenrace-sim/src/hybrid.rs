//! Combined powered front-axle force for two Toyota Prius applications.
//! This steady-state envelope assumes hybrid assist is available.

use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct HybridEnvelope {
    // Samples are [road speed in km/h, combined gross tractive force in N,
    // maximum available engine crankshaft speed in rpm].
    samples: Vec<[f64; 3]>,
    reverse: ReverseDrive,
}

#[derive(Debug, Deserialize, serde::Serialize)]
struct ReverseDrive {
    mg2_peak_torque_nm: f64,
    mg2_to_wheel_ratio: f64,
    battery_power_kw: f64,
    mg1_speed_limit_rpm: f64,
    mg1_per_mg2_engine_stopped: f64,
}

impl ReverseDrive {
    fn valid(&self) -> bool {
        [
            self.mg2_peak_torque_nm,
            self.mg2_to_wheel_ratio,
            self.battery_power_kw,
            self.mg1_speed_limit_rpm,
            self.mg1_per_mg2_engine_stopped,
        ]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
    }
}

pub(crate) fn for_catalog_id(id: &str) -> Option<&'static HybridEnvelope> {
    static ENVELOPES: OnceLock<HashMap<String, HybridEnvelope>> = OnceLock::new();
    ENVELOPES
        .get_or_init(|| {
            let profiles: HashMap<String, HybridEnvelope> =
                serde_json::from_str(include_str!("../../../assets/prius_hybrid.json"))
                    .expect("Prius hybrid envelopes");
            for envelope in profiles.values() {
                assert!(envelope.valid(), "invalid Prius hybrid envelope");
            }
            profiles
        })
        .get(id)
}

impl HybridEnvelope {
    fn valid(&self) -> bool {
        self.reverse.valid()
            && self.samples.len() >= 2
            && self.samples[0][0] == 0.0
            && self.samples.iter().all(|[speed, force, rpm]| {
                speed.is_finite()
                    && *speed >= 0.0
                    && force.is_finite()
                    && *force > 0.0
                    && rpm.is_finite()
                    && *rpm > 0.0
            })
            && self.samples.windows(2).all(|pair| pair[0][0] < pair[1][0])
    }

    /// Requested gross front-wheel force and an approximate loaded engine RPM.
    pub(crate) fn drive(&self, speed_mps: f64, pedal: f64) -> (f64, f64) {
        if !speed_mps.is_finite() || !pedal.is_finite() || pedal <= 0.0 {
            return (0.0, 0.0);
        }
        let speed_kph = speed_mps.max(0.0) * 3.6;
        let pedal = pedal.clamp(0.0, 1.0);
        let upper = self
            .samples
            .partition_point(|sample| sample[0] <= speed_kph);
        let [low_speed, low_force, low_rpm] = self.samples[upper - 1];
        let (force, rpm) =
            if let Some(&[high_speed, high_force, high_rpm]) = self.samples.get(upper) {
                let fraction = (speed_kph - low_speed) / (high_speed - low_speed);
                (
                    low_force + (high_force - low_force) * fraction,
                    low_rpm + (high_rpm - low_rpm) * fraction,
                )
            } else {
                // Beyond the figure, hold the last sample's delivered wheel power.
                (low_force * low_speed / speed_kph, low_rpm)
            };
        // A proportional pedal request is an approximation. RPM is a display
        // estimate based on Toyota's available engine speed, not a gear ratio.
        (pedal * force, pedal.sqrt() * rpm)
    }

    /// Battery-only MG2 reverse, assuming the combustion engine is stationary.
    pub(crate) fn reverse_force(
        &self,
        speed_mps: f64,
        pedal: f64,
        wheel_radius_m: f64,
        efficiency: f64,
    ) -> f64 {
        let reverse = &self.reverse;
        if !speed_mps.is_finite()
            || !pedal.is_finite()
            || wheel_radius_m <= 0.0
            || reverse.battery_power_kw <= 0.0
        {
            return 0.0;
        }
        let backward_speed = (-speed_mps).max(0.0);
        let mg2_per_mps = reverse.mg2_to_wheel_ratio / wheel_radius_m;
        let mg1_rpm = backward_speed * mg2_per_mps * reverse.mg1_per_mg2_engine_stopped * 60.0
            / std::f64::consts::TAU;
        let speed_fraction = mg1_rpm / reverse.mg1_speed_limit_rpm;
        // Taper just below the kinematic ceiling. Factory reverse control is unknown.
        let overspeed_limit = ((1.0 - speed_fraction) / 0.05).clamp(0.0, 1.0);
        let motor_force_n = reverse.mg2_peak_torque_nm * mg2_per_mps;
        let battery_force_n = 1000.0 * reverse.battery_power_kw / backward_speed.max(0.01);
        -pedal.clamp(0.0, 1.0) * motor_force_n.min(battery_force_n) * efficiency * overspeed_limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_curve_and_unavailable_reverse_battery_have_no_valid_output() {
        let spec = HybridEnvelope {
            samples: vec![],
            reverse: ReverseDrive {
                mg2_peak_torque_nm: 350.0,
                mg2_to_wheel_ratio: 3.905,
                battery_power_kw: 0.0,
                mg1_speed_limit_rpm: 6500.0,
                mg1_per_mg2_engine_stopped: 2.6,
            },
        };
        assert!(!spec.valid());
        assert_eq!(spec.reverse_force(0.0, 1.0, 0.3, 0.9), 0.0);
    }

    #[test]
    fn only_the_two_documented_prius_profiles_get_combined_traction() {
        let ths = for_catalog_id("gran-turismo-4/gt4_toyt0010").unwrap();
        let ths_ii = for_catalog_id("gran-turismo-4/gt4_toyt0008").unwrap();
        assert!(for_catalog_id("gran-turismo-4/gt4_hond0012").is_none());
        assert!(for_catalog_id("gran-turismo-4/gt4_toyt0030").is_none());
        assert_eq!(ths.drive(0.0, 1.0), (4900.0, 1900.0));
        assert_eq!(ths_ii.drive(0.0, 1.0), (6250.0, 2800.0));
        assert_eq!(ths_ii.drive(0.0, 0.0), (0.0, 0.0));
        assert_eq!(ths.drive(f64::NAN, 1.0), (0.0, 0.0));
        assert!(ths.reverse_force(0.0, 1.0, 0.3, 0.9) < 0.0);
        assert_eq!(ths.reverse_force(0.0, 0.0, 0.3, 0.9), 0.0);
        assert_eq!(ths.reverse_force(-100.0, 1.0, 0.3, 0.9), 0.0);
        assert_eq!(ths.reverse_force(f64::NAN, 1.0, 0.3, 0.9), 0.0);
        assert!((ths_ii.drive(35.0 / 3.6, 1.0).0 - 5200.0).abs() < 1e-9);
    }
}

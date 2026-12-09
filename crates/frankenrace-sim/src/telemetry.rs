//! Optional native race capture. One JSON line per active racing frame and vehicle.
use crate::{WORLD_UNITS_PER_METER, WeekendSim, sector_of};
use serde_json::json;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub struct RaceRecorder {
    output: BufWriter<File>,
    recorded_models: HashSet<&'static str>,
}

impl RaceRecorder {
    pub fn create(path: &Path) -> io::Result<Self> {
        Ok(Self {
            output: BufWriter::new(File::create_new(path)?),
            recorded_models: HashSet::new(),
        })
    }

    pub fn frame(&mut self, frame: u64, sim: &WeekendSim) -> io::Result<()> {
        if !sim.active || sim.replay_open {
            return Ok(());
        }
        let route = sim.active_route();
        for car in &sim.cars {
            if car.finished || car.pit_phase >= 2 {
                continue;
            }
            let d = car.dynamics;
            let sector = sector_of(car.s);
            let model = sim.car_model_for(car.name);
            let gear = model.running_gear();
            let mass = gear.operating_mass_kg();
            let yaw_inertia_kg_m2 = gear.yaw_inertia_kg_m2();
            let [free_vx, free_vy, free_yaw] = d.pre_contact_velocity;
            let vx = car.vx / WORLD_UNITS_PER_METER;
            let vy = car.vy / WORLD_UNITS_PER_METER;
            let [delta_vx, delta_vy, delta_yaw_rate] = d.frame_contact_velocity_delta
                .unwrap_or([vx - free_vx, vy - free_vy, car.ang_vel - free_yaw]);
            let road_profile = d.road_station.and_then(|s| route.elevation_and_grade_at(s));
            let cg_m = [car.x / WORLD_UNITS_PER_METER, car.y / WORLD_UNITS_PER_METER];
            let offset = gear.body_center_offset_m();
            let body_m = gear.body_center_m(cg_m, car.angle);
            let mut sample = json!({
                "frame": frame, "session": sim.session.name(), "time_s": sim.race_time,
                "route": sim.active_route_id, "driver": car.name,
                "vehicle_id": model.id, "lap": car.lap,
                "manual": car.is_player && !sim.auto_drive, "sector": sector + 1,
                "water": sim.water[sector], "compound": car.compound, "grip": car.grip,
                "grass": car.on_grass, "yellow": sim.flags[sector] != 0,
                "road": {"chassis_station": d.road_station,
                         "centerline_elevation_m": road_profile.map(|(height, _)| height),
                         "centerline_grade": road_profile.map(|(_, grade)| grade),
                         "gravity_body_long_mps2": d.gravity_body_long_mps2},
                "controls": {"steer": car.steer, "throttle": car.throttle, "brake": car.brake,
                             "handbrake": car.handbrake, "reverse": d.reverse_selected},
                "pose": {"x_m": cg_m[0], "y_m": cg_m[1], "body_center_m": body_m,
                         "front_wheel_centers_m": gear.front_wheel_centers_m(cg_m, car.angle),
                         "heading_rad": car.angle, "yaw_rate_rad_s": car.ang_vel,
                         "vx_world_mps": vx, "vy_world_mps": vy},
                "contact": {"wall": d.wall_strike, "net_impulse_world_x_ns": mass * delta_vx,
                            "net_impulse_world_y_ns": mass * delta_vy,
                            "delta_yaw_rate_rad_s": delta_yaw_rate,
                            "net_angular_impulse_z_nms": yaw_inertia_kg_m2 * delta_yaw_rate},
                "chassis": {"gear": d.gear, "rpm": d.rpm, "steer_rad": car.wheel_angle,
                            "rear_steer_rad": d.rear_wheel_angle_rad,
                            "ideal_front_steer_angles_rad": gear.ideal_front_steer_angles_rad(car.wheel_angle),
                            "selected_overall_ratio": d.selected_overall_ratio,
                            "wheel_implied_input_rpm": d.wheel_implied_input_rpm,
                            "cvt_input_output_ratio": d.cvt_ratio,
                            "ax_mps2": d.ax_mps2, "ay_mps2": d.ay_mps2, "lean_rad": d.lean_rad,
                            "attitude": d.attitude,
                            "turbo_boost": d.turbo_boost,
                            "active_front_drive_fraction": d.active_front_drive_fraction,
                            "lsd_transfer_nm": d.lsd_transfer_nm,
                            "drive_request_n": d.drive_request_n,
                            "front_slip_angle_rad": d.front_slip_rad,
                            "rear_slip_angle_rad": d.rear_slip_rad,
                            "front_axle": d.front_axle, "rear_axle": d.rear_axle,
                            "wheels": d.wheels}
            });
            if !self.recorded_models.contains(model.id.as_str()) {
                sample["model_inputs"] = json!({
                    "running_gear": gear,
                    "operating_mass_kg": mass,
                    "body_center_offset_m": offset,
                    "operating_cg_height_m": gear.operating_cg_height_m(),
                    "yaw_inertia_kg_m2": yaw_inertia_kg_m2
                });
            }
            serde_json::to_writer(&mut self.output, &sample)?;
            self.output.write_all(b"\n")?;
            self.recorded_models.insert(model.id.as_str());
        }
        // Preserve completed capture data at the frequency at which callers receive it.
        self.output.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InputState;

    #[test]
    fn captures_a_live_race_frame_without_overwriting_an_existing_trace() {
        let _guard = crate::weekend::tests::REPLAY_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "frankenrace-trace-{}-{nonce}.jsonl",
            std::process::id()
        ));
        let mut recorder = RaceRecorder::create(&path).unwrap();
        assert!(
            matches!(RaceRecorder::create(&path), Err(e) if e.kind() == io::ErrorKind::AlreadyExists)
        );
        let mut sim = WeekendSim::new(true).unwrap();
        sim.start_from_grid();
        recorder.frame(0, &sim).unwrap();
        for frame in 1..600 {
            sim.step(1.0 / 60.0, InputState::default(), 800.0, 600.0);
            if sim.race_time > 1.0 {
                // The frame sum can differ from the last slice's velocity change.
                let car = &mut sim.cars[0];
                car.dynamics.frame_contact_velocity_delta = Some([2.0, 0.0, -0.125]);
                // Put the next car into a known oblique strike before recording that frame.
                let gear = sim.car_model_for(sim.cars[1].name).running_gear();
                let car = &mut sim.cars[1];
                let i = 100;
                let (nx, ny) = (sim.track.norm_x[i], sim.track.norm_y[i]);
                let width = 8.0 * WORLD_UNITS_PER_METER;
                let barriers =
                    crate::physics::Barriers::from_symmetric(vec![width; crate::TRACK_N], false);
                car.seg_idx = i as i32;
                car.x = sim.track.pts_x[i] + nx * width;
                car.y = sim.track.pts_y[i] + ny * width;
                car.angle = ny.atan2(nx) + 0.6;
                let (s, c) = car.angle.sin_cos();
                car.vx = c * 10.0 * WORLD_UNITS_PER_METER;
                car.vy = s * 10.0 * WORLD_UNITS_PER_METER;
                car.ang_vel = 0.0;
                car.dynamics.pre_contact_velocity = [10.0 * c, 10.0 * s, 0.0];
                car.dynamics.frame_contact_velocity_delta = None;
                let basis = crate::physics::CarBasis {
                    nfx: c,
                    nfy: s,
                    nrx: -s,
                    nry: c,
                    abs_lat: 0.0,
                };
                crate::physics::resolve_barrier_collision(
                    car,
                    &sim.track,
                    &barriers,
                    &gear,
                    &basis,
                    &mut sim.fx,
                    &mut sim.rng,
                );
                recorder.frame(frame, &sim).unwrap();
                break;
            }
        }
        recorder.frame(601, &sim).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let samples: Vec<serde_json::Value> = raw
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(samples.len(), 2 * sim.cars.len());
        let mut seen = HashSet::new();
        for row in &samples {
            let id = row["vehicle_id"].as_str().unwrap();
            let gear = crate::car_catalog().by_id(id).unwrap().running_gear();
            let centers = &row["pose"]["front_wheel_centers_m"];
            if let Some(track) = gear.front_track_m {
                let dx = centers[0][0].as_f64().unwrap() - centers[1][0].as_f64().unwrap();
                let dy = centers[0][1].as_f64().unwrap() - centers[1][1].as_f64().unwrap();
                assert!((dx.hypot(dy) - track).abs() < 1e-10);
            } else {
                assert!(centers.is_null());
            }
            if seen.insert(id) {
                let input = &row["model_inputs"];
                assert_eq!(input["running_gear"]["gear_count"], gear.gear_count);
                assert_eq!(input["running_gear"]["source"], gear.source);
                let captured_mass = input["operating_mass_kg"].as_f64().unwrap();
                assert!((captured_mass - gear.operating_mass_kg()).abs() < 1e-9);
            } else {
                assert!(row.get("model_inputs").is_none());
            }
        }
        let gear = sim.car_model_for(sim.cars[0].name).running_gear();
        let mass = gear.operating_mass_kg();
        let inertia_kg_m2 =
            mass * (gear.length_m * gear.length_m + gear.width_m * gear.width_m) / 12.0;
        assert!(
            (samples[0]["contact"]["net_impulse_world_x_ns"]
                .as_f64()
                .unwrap()
                - mass * 2.0)
                .abs()
                < 1e-9
        );
        assert!(
            (samples[0]["contact"]["delta_yaw_rate_rad_s"]
                .as_f64()
                .unwrap()
                + 0.125)
                .abs()
                < 1e-12
        );
        assert!(
            (samples[0]["contact"]["net_angular_impulse_z_nms"]
                .as_f64()
                .unwrap()
                + inertia_kg_m2 * 0.125)
                .abs()
                < 1e-9
        );
        let contact = &samples[1]["contact"];
        let wall = &contact["wall"];
        let nx = wall["inward_normal_world"][0].as_f64().unwrap();
        let ny = wall["inward_normal_world"][1].as_f64().unwrap();
        let jn = wall["normal_impulse_ns"].as_f64().unwrap();
        let jt = wall["tangent_impulse_ns"].as_f64().unwrap();
        let spin = wall["angular_impulse_z_nms"].as_f64().unwrap();
        assert!(jn > 0.0 && spin.abs() > 1.0);
        assert!(
            (nx * jn - ny * jt - contact["net_impulse_world_x_ns"].as_f64().unwrap()).abs() < 1e-8
        );
        assert!(
            (ny * jn + nx * jt - contact["net_impulse_world_y_ns"].as_f64().unwrap()).abs() < 1e-8
        );
        assert!((spin - contact["net_angular_impulse_z_nms"].as_f64().unwrap()).abs() < 1e-8);
        for (row, car) in samples.iter().zip(sim.cars.iter()) {
            assert_eq!(row["vehicle_id"], sim.car_model_for(car.name).id);
            assert!(row["chassis"]["front_axle"]["load_n"].as_f64().unwrap() > 0.0);
            assert!(
                (row["chassis"]["front_axle"]["aero_load_n"].as_f64().unwrap()
                    - car.dynamics.front_axle.aero_load_n)
                    .abs()
                    < 1e-12
            );
            assert!(
                (row["chassis"]["rear_axle"]["aero_load_n"].as_f64().unwrap()
                    - car.dynamics.rear_axle.aero_load_n)
                    .abs()
                    < 1e-12
            );
            assert!((row["time_s"].as_f64().unwrap() - sim.race_time).abs() < 1e-12);
        }
    }
}

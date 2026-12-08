use crate::types::*;
use frankenrace_runtimes::ffi::{self, Particle, SkidMark, TrackData, TrackQuery};
use std::f64::consts::{PI, TAU};

pub const MAX_SKIDS: usize = 950;
pub const MAX_PARTICLES: usize = 360;

// Particle color IDs (mapped to RGBA in frankenrace-render)
pub const COL_BOOST_ORANGE: f32 = 0.0;
pub const COL_BOOST_BLUE: f32 = 1.0;
pub const COL_TIRE_SMOKE: f32 = 2.0;
pub const COL_TURF_GREEN: f32 = 3.0;
pub const COL_TURF_BROWN: f32 = 4.0;
pub const COL_SPARK_GOLD: f32 = 5.0;
pub const COL_SPARK_ORANGE: f32 = 6.0;

pub const BARRIERS_JSON: &str = include_str!("../../../assets/barriers.json");

#[derive(Debug, Clone)]
pub struct Barriers {
    sides: [Vec<f64>; 2],
}

impl Barriers {
    pub fn load() -> Self {
        let parsed: Vec<Vec<f64>> =
            serde_json::from_str(BARRIERS_JSON).expect("valid assets/barriers.json");
        assert_eq!(parsed.len(), 2);
        Self {
            sides: [parsed[0].clone(), parsed[1].clone()],
        }
    }

    pub fn limit(&self, station: f64, lat: f64) -> f64 {
        if lat > 0.0 && (station >= 257.0 || station <= 13.0) {
            return if (280.3..=307.8).contains(&station) {
                105.0
            } else {
                259.0
            };
        }
        let floor_s = station.floor();
        let i = (floor_s as isize).rem_euclid(TRACK_N as isize) as usize;
        let side = &self.sides[usize::from(lat > 0.0)];
        let u = station - floor_s;
        side[i] * (1.0 - u) + side[(i + 1) % TRACK_N] * u
    }
}

#[derive(Debug, Clone, Default)]
pub struct Effects {
    pub skids: Vec<SkidMark>,
    skid_head: usize,
    pub particles: Vec<Particle>,
}

impl Effects {
    pub fn clear(&mut self) {
        self.skids.clear();
        self.skid_head = 0;
        self.particles.clear();
    }

    pub fn add_skid(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, alpha: f64) {
        let item = SkidMark {
            x1: x1 as f32,
            y1: y1 as f32,
            x2: x2 as f32,
            y2: y2 as f32,
            alpha: alpha as f32,
            age: 0.0,
        };
        if self.skids.len() < MAX_SKIDS {
            self.skids.push(item);
        } else {
            self.skids[self.skid_head] = item;
            self.skid_head = (self.skid_head + 1) % MAX_SKIDS;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_particle(
        &mut self,
        x: f64,
        y: f64,
        vx: f64,
        vy: f64,
        size: f64,
        life: f64,
        color_id: f32,
    ) {
        if self.particles.len() >= MAX_PARTICLES {
            return;
        }
        self.particles.push(Particle {
            x: x as f32,
            y: y as f32,
            vx: vx as f32,
            vy: vy as f32,
            size: size as f32,
            life: life as f32,
            max_life: life as f32,
            color_id,
        });
    }
}

pub fn norm_angle(mut a: f64) -> f64 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn create_car(track: &TrackData, def: CarDef, grid_index: usize) -> CarState {
    let grid_s = TRACK_N as f64 - 4.2 - grid_index as f64 * 2.4;
    let grid_lane = if grid_index.is_multiple_of(2) { -26.0 } else { 26.0 };
    let (x, y, angle) = ffi::track_sample_at_s(track, grid_s, grid_lane);
    let info = ffi::track_query(track, x, y, grid_s.floor() as i32);
    CarState {
        name: def.name,
        color: def.color,
        is_player: def.is_player,
        x,
        y,
        angle,
        vx: 0.0,
        vy: 0.0,
        ang_vel: 0.0,
        wheel_angle: 0.0,
        speed: 0.0,
        v_fwd: 0.0,
        v_lat: 0.0,
        throttle: 0.0,
        brake: 0.0,
        steer: 0.0,
        handbrake: false,
        braking_visual: false,
        on_grass: false,
        grip: 1.0,
        drift_level: 0.0,
        drift_charge: 0.0,
        boost_timer: 0.0,
        prev_rl_x: 0.0,
        prev_rl_y: 0.0,
        prev_rr_x: 0.0,
        prev_rr_y: 0.0,
        has_prev_skid: false,
        seg_idx: info.seg_idx,
        s: info.s,
        lat: info.lat,
        lap: 1,
        next_cp: 1,
        lap_start_time: 0.0,
        best_lap: f64::INFINITY,
        last_lap_time: 0.0,
        progress: -(grid_index as f64) * 0.01,
        rank: (grid_index + 1) as i32,
        finished: false,
        finish_time: 0.0,
        finish_rank: 0,
        compound: 0,
        wanted: -1,
        pit_phase: 0,
        phase_since: 0.0,
        wear: 0.0,
        stops: 0,
        pit_anchor: 0.0,
        pit_start_lat: 0.0,
        plan_at: -1.0,
        stall_index: grid_index as i32,
        ai_ticks: 0,
        ai_orders: 0,
        body_roll: 0.0,
        heave: 0.0,
        impact_at: -10.0,
        impact_gain: 0.0,
        on_kerb_last: false,
        roof_signal: 0,
    }
}

pub struct CarBasis {
    pub nfx: f64,
    pub nfy: f64,
    pub nrx: f64,
    pub nry: f64,
    pub abs_lat: f64,
}

pub fn step_car_dynamics(
    car: &mut CarState,
    track: &TrackData,
    sector_cap: f64,
    dt: f64,
    fx: &mut Effects,
    rng: &mut Rng,
) -> CarBasis {
    car.wheel_angle = lerp(car.wheel_angle, car.steer * 0.46, (dt * 15.0).clamp(0.0, 1.0));
    let fxv = car.angle.cos();
    let fyv = car.angle.sin();
    let rx = -fyv;
    let ry = fxv;
    let mut v_fwd = car.vx * fxv + car.vy * fyv;
    let mut v_lat = car.vx * rx + car.vy * ry;

    let pre = ffi::track_query(track, car.x, car.y, car.seg_idx);
    car.seg_idx = pre.seg_idx;
    car.s = pre.s;
    car.lat = pre.lat;
    car.on_grass = pre.lat.abs() > ROAD_HALF_W + 6.0;

    if car.boost_timer > 0.0 {
        car.boost_timer -= dt;
    }
    let max_fwd = sector_cap.min((MAX_SPEED + if car.boost_timer > 0.0 { 48.0 } else { 0.0 }) * car.grip);
    let accel_rate = 735.0 * car.grip;
    let brake_rate = 940.0 * car.grip;
    let max_rev = -215.0;

    car.braking_visual = false;
    if car.throttle > 0.0 {
        let headroom = (1.0 - (v_fwd / max_fwd) * 0.82).clamp(0.14, 1.0);
        v_fwd += car.throttle * accel_rate * headroom * dt;
    }
    if car.brake > 0.0 {
        car.braking_visual = true;
        if v_fwd > 18.0 {
            v_fwd -= car.brake * brake_rate * dt;
        } else {
            v_fwd = (v_fwd - car.brake * 430.0 * dt).max(max_rev);
        }
    }
    if car.handbrake {
        car.braking_visual = true;
        v_fwd *= (-0.85 * dt).exp();
    }

    let total_spd = v_fwd.hypot(v_lat);
    let low_ramp = (total_spd / 85.0).clamp(0.0, 1.0);
    let high_taper = 1.0 - 0.26 * (total_spd / 640.0).clamp(0.0, 1.0);
    let rev_dir = if v_fwd >= -12.0 { 1.0 } else { -1.0 };
    let drift_boost = if car.handbrake { 1.3 } else { 1.0 };
    let target_ang_vel = car.steer * rev_dir * 3.35 * low_ramp * high_taper * drift_boost;
    car.ang_vel = lerp(
        car.ang_vel,
        target_ang_vel,
        (dt * if car.handbrake { 11.0 } else { 15.0 }).clamp(0.0, 1.0),
    );
    car.angle = norm_angle(car.angle + car.ang_vel * dt);

    let nfx = car.angle.cos();
    let nfy = car.angle.sin();
    let nrx = -nfy;
    let nry = nfx;
    if car.handbrake && car.steer.abs() > 0.1 && v_fwd > 130.0 {
        v_lat -= car.steer * 210.0 * dt;
    }
    let mut fwd_drag = if car.throttle > 0.0 { 0.34 } else { 1.15 };
    if car.on_grass {
        fwd_drag += 2.65;
    }
    let lat_grip = if car.handbrake {
        2.05
    } else if car.on_grass {
        4.1
    } else if v_lat.abs() > 135.0 {
        5.4
    } else {
        8.8
    };
    v_fwd *= (-fwd_drag * dt).exp();
    v_lat *= (-lat_grip * car.grip * dt).exp();
    v_fwd = v_fwd.clamp(max_rev, max_fwd + 55.0);

    let abs_lat = v_lat.abs();
    let slip_ratio = if total_spd > 60.0 {
        (abs_lat / 210.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let target_drift = if car.handbrake && total_spd > 140.0 {
        slip_ratio.max(0.65)
    } else {
        slip_ratio
    };
    car.drift_level = lerp(car.drift_level, target_drift, (dt * 12.0).clamp(0.0, 1.0));
    if !car.on_grass && car.drift_level > 0.45 && v_fwd > 180.0 {
        car.drift_charge = (car.drift_charge + dt).min(1.2);
    } else {
        if car.drift_charge > 0.42 && !car.handbrake && car.throttle > 0.0 && !car.on_grass {
            car.boost_timer = 0.38;
            for p in 0..6 {
                fx.spawn_particle(
                    car.x - nfx * 24.0,
                    car.y - nfy * 24.0,
                    -nfx * (120.0 + rng.next_f64() * 90.0) + (rng.next_f64() - 0.5) * 45.0,
                    -nfy * (120.0 + rng.next_f64() * 90.0) + (rng.next_f64() - 0.5) * 45.0,
                    4.0 + rng.next_f64() * 3.0,
                    0.24,
                    if p % 2 == 0 {
                        COL_BOOST_ORANGE
                    } else {
                        COL_BOOST_BLUE
                    },
                );
            }
        }
        car.drift_charge = 0.0;
    }

    car.v_fwd = v_fwd;
    car.v_lat = v_lat;
    car.vx = nfx * v_fwd + nrx * v_lat;
    car.vy = nfy * v_fwd + nry * v_lat;
    car.speed = car.vx.hypot(car.vy);
    car.x += car.vx * dt;
    car.y += car.vy * dt;

    CarBasis {
        nfx,
        nfy,
        nrx,
        nry,
        abs_lat,
    }
}

pub fn emit_tire_effects(car: &mut CarState, basis: &CarBasis, fx: &mut Effects, rng: &mut Rng) {
    let rear_x = car.x - basis.nfx * 15.0;
    let rear_y = car.y - basis.nfy * 15.0;
    let rl_x = rear_x - basis.nrx * 9.5;
    let rl_y = rear_y - basis.nry * 9.5;
    let rr_x = rear_x + basis.nrx * 9.5;
    let rr_y = rear_y + basis.nry * 9.5;
    let leaving_skids =
        !car.on_grass && (basis.abs_lat > 78.0 || (car.handbrake && car.speed > 115.0));
    if leaving_skids && car.has_prev_skid {
        let sk_alpha = (0.18 + car.drift_level * 0.38).clamp(0.16, 0.52);
        fx.add_skid(car.prev_rl_x, car.prev_rl_y, rl_x, rl_y, sk_alpha);
        fx.add_skid(car.prev_rr_x, car.prev_rr_y, rr_x, rr_y, sk_alpha);
        if rng.next_f64() < 0.75 {
            fx.spawn_particle(
                rear_x + (rng.next_f64() - 0.5) * 14.0,
                rear_y + (rng.next_f64() - 0.5) * 14.0,
                -car.vx * 0.15 + (rng.next_f64() - 0.5) * 38.0,
                -car.vy * 0.15 + (rng.next_f64() - 0.5) * 38.0,
                5.0 + rng.next_f64() * 6.0,
                0.45,
                COL_TIRE_SMOKE,
            );
        }
    }
    car.prev_rl_x = rl_x;
    car.prev_rl_y = rl_y;
    car.prev_rr_x = rr_x;
    car.prev_rr_y = rr_y;
    car.has_prev_skid = leaving_skids;

    if car.on_grass && car.speed > 65.0 && rng.next_f64() < 0.85 {
        let col = if rng.next_f64() < 0.55 {
            COL_TURF_GREEN
        } else {
            COL_TURF_BROWN
        };
        fx.spawn_particle(
            rear_x + (rng.next_f64() - 0.5) * 18.0,
            rear_y + (rng.next_f64() - 0.5) * 18.0,
            -car.vx * 0.25 + (rng.next_f64() - 0.5) * 70.0,
            -car.vy * 0.25 + (rng.next_f64() - 0.5) * 70.0,
            3.5 + rng.next_f64() * 3.5,
            0.38,
            col,
        );
    }
}

pub fn resolve_barrier_collision(
    car: &mut CarState,
    track: &TrackData,
    barriers: &Barriers,
    basis: &CarBasis,
    fx: &mut Effects,
    rng: &mut Rng,
) -> (TrackQuery, f64) {
    let tk = ffi::track_query(track, car.x, car.y, car.seg_idx);
    car.seg_idx = tk.seg_idx;
    car.s = tk.s;
    car.lat = tk.lat;
    let ext = (basis.nfx * tk.nx + basis.nfy * tk.ny).abs() * (CAR_LEN * 0.46)
        + (basis.nrx * tk.nx + basis.nry * tk.ny).abs() * (CAR_WID * 0.48);
    let max_lat = barriers.limit(tk.s, tk.lat) - ext;
    if tk.lat.abs() <= max_lat {
        return (tk, 0.0);
    }

    let sign = if tk.lat >= 0.0 { 1.0 } else { -1.0 };
    let pen = tk.lat.abs() - max_lat;
    car.x -= tk.nx * sign * (pen + 0.5);
    car.y -= tk.ny * sign * (pen + 0.5);
    car.lat = sign * max_lat;
    let vn = (car.vx * tk.nx + car.vy * tk.ny) * sign;
    if vn <= 0.0 {
        return (tk, 0.0);
    }

    let vt = car.vx * tk.tx + car.vy * tk.ty;
    let bounce_vn = -(vn * 0.48).max(38.0) * sign;
    let scraped_vt = vt * 0.84;
    car.vx = tk.tx * scraped_vt + tk.nx * bounce_vn;
    car.vy = tk.ty * scraped_vt + tk.ny * bounce_vn;
    car.speed = car.vx.hypot(car.vy);
    let diff = norm_angle(tk.ty.atan2(tk.tx) - car.angle);
    if diff.abs() < PI * 0.65 {
        car.angle = norm_angle(car.angle + diff * 0.24);
    }
    let impact_norm = (vn / 320.0).clamp(0.0, 1.0);
    if impact_norm <= 0.1 {
        return (tk, 0.0);
    }

    let hit_x = car.x + tk.nx * sign * ext;
    let hit_y = car.y + tk.ny * sign * ext;
    for sp in 0..7 {
        fx.spawn_particle(
            hit_x,
            hit_y,
            -tk.nx * sign * (60.0 + rng.next_f64() * 140.0) + (rng.next_f64() - 0.5) * 140.0,
            -tk.ny * sign * (60.0 + rng.next_f64() * 140.0) + (rng.next_f64() - 0.5) * 140.0,
            2.5 + rng.next_f64() * 2.0,
            0.26,
            if sp % 2 == 0 {
                COL_SPARK_GOLD
            } else {
                COL_SPARK_ORANGE
            },
        );
    }
    (tk, impact_norm)
}

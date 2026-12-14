use crate::types::*;
use crate::{WORLD_UNITS_PER_METER, vehicle::RunningGear};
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
    has_dijon_pit_bay: bool,
}

impl Barriers {
    pub fn load() -> Self {
        let parsed: Vec<Vec<f64>> =
            serde_json::from_str(BARRIERS_JSON).expect("valid assets/barriers.json");
        assert_eq!(parsed.len(), 2);
        Self {
            sides: [parsed[0].clone(), parsed[1].clone()],
            has_dijon_pit_bay: true,
        }
    }

    pub fn from_symmetric(widths: Vec<f64>, has_dijon_pit_bay: bool) -> Self {
        assert_eq!(widths.len(), TRACK_N);
        Self {
            sides: [widths.clone(), widths],
            has_dijon_pit_bay,
        }
    }

    pub fn is_dijon(&self) -> bool {
        self.has_dijon_pit_bay
    }

    pub fn limit(&self, station: f64, lat: f64) -> f64 {
        if let Some(width) = self.pit_limit(station, lat) {
            return width;
        }
        let floor_s = station.floor();
        let i = (floor_s as isize).rem_euclid(TRACK_N as isize) as usize;
        let side = &self.sides[usize::from(lat > 0.0)];
        let u = station - floor_s;
        side[i] * (1.0 - u) + side[(i + 1) % TRACK_N] * u
    }

    fn pit_limit(&self, station: f64, lat: f64) -> Option<f64> {
        (self.has_dijon_pit_bay && lat > 0.0 && (station >= 257.0 || station <= 13.0)).then(|| {
            if (280.3..=307.8).contains(&station) {
                105.0
            } else {
                259.0
            }
        })
    }

    fn wall_segment(&self, track: &TrackData, at: &TrackQuery, side: f64) -> Option<WallSegment> {
        if self.pit_limit(at.s, at.lat).is_some() {
            return None;
        }
        let floor = at.s.floor();
        let i = (floor as isize).rem_euclid(TRACK_N as isize) as usize;
        let j = (i + 1) % TRACK_N;
        if self.pit_limit(i as f64, at.lat).is_some() || self.pit_limit(j as f64, at.lat).is_some()
        {
            return None;
        }
        let widths = &self.sides[usize::from(at.lat > 0.0)];
        if widths[i] == widths[j] {
            return None;
        }
        // The offset endpoints are the same ones used to draw the corridor.
        let x = track.pts_x[i] + side * widths[i] * track.norm_x[i];
        let y = track.pts_y[i] + side * widths[i] * track.norm_y[i];
        let dx = track.pts_x[j] + side * widths[j] * track.norm_x[j] - x;
        let dy = track.pts_y[j] + side * widths[j] * track.norm_y[j] - y;
        let length = dx.hypot(dy);
        // On a tight bend a large offset can fold the wall chord back over
        // the track. It no longer defines a forward-oriented side boundary.
        if length <= 1e-9 || dx * at.tx + dy * at.ty <= length * 1e-6 {
            return None;
        }
        Some(WallSegment {
            x,
            y,
            nx: side * dy / length,
            ny: -side * dx / length,
        })
    }
}

struct WallSegment {
    x: f64,
    y: f64,
    nx: f64,
    ny: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Effects {
    pub skids: Vec<SkidMark>,
    pub skid_elevs: Vec<f32>,
    skid_head: usize,
    pub particles: Vec<Particle>,
    pub particle_elevs: Vec<f32>,
}

impl Effects {
    pub fn clear(&mut self) {
        self.skids.clear();
        self.skid_elevs.clear();
        self.skid_head = 0;
        self.particles.clear();
        self.particle_elevs.clear();
    }

    pub fn add_skid(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, alpha: f64) {
        self.add_skid_elev(x1, y1, x2, y2, alpha, 0.0);
    }

    pub fn add_skid_elev(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, alpha: f64, elev_m: f32) {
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
            self.skid_elevs.push(elev_m);
        } else {
            self.skids[self.skid_head] = item;
            if self.skid_elevs.len() == self.skids.len() {
                self.skid_elevs[self.skid_head] = elev_m;
            }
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
        self.spawn_particle_elev(x, y, vx, vy, size, life, color_id, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_particle_elev(
        &mut self,
        x: f64,
        y: f64,
        vx: f64,
        vy: f64,
        size: f64,
        life: f64,
        color_id: f32,
        elev_m: f32,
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
        self.particle_elevs.push(elev_m);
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
    // Keep physical ~7.2m longitudinal stagger between grid slots across both Dijon and
    // longer MC3/GT4 circuits so cars never launch nose-to-tail or clip on staggered starts.
    let scale = if track.seg_len > 25.0 {
        (20.12 / track.seg_len).clamp(0.18, 1.0)
    } else {
        1.0
    };
    let grid_s = TRACK_N as f64 - 4.5 * scale - grid_index as f64 * 3.6 * scale;
    let grid_lane = if grid_index.is_multiple_of(2) {
        -24.0
    } else {
        24.0
    };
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
        dynamics: Default::default(),
        prev_rl_x: 0.0,
        prev_rl_y: 0.0,
        prev_rr_x: 0.0,
        prev_rr_y: 0.0,
        has_prev_skid: false,
        prev_wheel_pos: [[0.0; 2]; 4],
        wheel_skidding: [false; 4],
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
        ai_blocked_since_s: None,
        ai_reverse_until_s: None,
        body_roll: 0.0,
        heave: 0.0,
        impact_at: -10.0,
        impact_gain: 0.0,
        on_kerb_last: false,
        roof_signal: 0,
        elev_m: 0.0,
        road_pitch_rad: 0.0,
        road_roll_rad: 0.0,
        ref_elev_m: 0.0,
        ref_pitch_rad: 0.0,
        ref_roll_rad: 0.0,
        road_plane_initialized: false,
        wheel_road_heights_m: [0.0; 4],
        surface_id: 17,
        surface_name: "road",
    }
}

/// Samples a 3-point longitudinal tire enveloping kernel (`[-0.09, 0.0, +0.09] m`) on `col`.
#[allow(clippy::too_many_arguments)]
fn sample_enveloped_wheel_height(
    col: &crate::WorldCollider,
    wx_m: f64,
    wz_m: f64,
    ca: f64,
    sa: f64,
    ref_y_m: f32,
    free_roam: bool,
    fallback_y_m: f64,
) -> f64 {
    let filter_hit = |x: f64, z: f64| -> Option<f64> {
        col.sample_ground_detailed(x as f32, z as f32, ref_y_m, free_roam)
            .sample
            .filter(|h| {
                free_roam
                    || (!h.surface.is_water
                        && (f64::from(h.height_m) - f64::from(ref_y_m)).abs() <= 2.4)
            })
            .map(|h| f64::from(h.height_m))
    };
    let h_mid = filter_hit(wx_m, wz_m).unwrap_or(fallback_y_m);
    let h_back = filter_hit(wx_m - 0.09 * ca, wz_m - 0.09 * sa)
        .filter(|h| (*h - h_mid).abs() <= 0.45)
        .unwrap_or(h_mid);
    let h_front = filter_hit(wx_m + 0.09 * ca, wz_m + 0.09 * sa)
        .filter(|h| (*h - h_mid).abs() <= 0.45)
        .unwrap_or(h_mid);
    0.25 * h_back + 0.50 * h_mid + 0.25 * h_front
}

/// Updates `car.elev_m`, `car.road_pitch_rad`, `car.road_roll_rad`, `car.wheel_road_heights_m`,
/// and surface flags from a 4-wheel macroscopic road plane with 3-point longitudinal enveloping.
pub fn update_car_road_plane(
    car: &mut CarState,
    gear: &RunningGear,
    col: &crate::WorldCollider,
    route_elev_grade: Option<(f64, f64)>,
    free_roam: bool,
    dt: f64,
    snap_immediate: bool,
) -> Option<crate::GroundQueryDiag> {
    let x_m = car.x / WORLD_UNITS_PER_METER;
    let z_m = car.y / WORLD_UNITS_PER_METER;
    let ref_y_m = route_elev_grade.map_or(car.elev_m as f32, |(ry, _)| ry as f32);
    let diag = col.sample_ground_detailed(x_m as f32, z_m as f32, ref_y_m, free_roam);
    let hit = diag.sample.filter(|h| {
        free_roam
            || (!h.surface.is_water
                && (f64::from(h.height_m) - f64::from(ref_y_m)).abs() <= 2.4)
    });
    let Some(hit) = hit else {
        if let Some((ry, grade)) = route_elev_grade {
            car.elev_m = ry;
            car.ref_elev_m = ry;
            car.road_pitch_rad = grade.atan().clamp(-0.45, 0.45);
            car.ref_pitch_rad = car.road_pitch_rad;
            car.road_roll_rad = 0.0;
            car.ref_roll_rad = 0.0;
            car.wheel_road_heights_m = [0.0; 4];
            car.road_plane_initialized = true;
        }
        return Some(diag);
    };

    car.surface_id = hit.surface.id;
    car.surface_name = hit.surface.name;
    if free_roam {
        car.on_grass = hit.surface.is_offroad;
    }

    let (sa, ca) = car.angle.sin_cos();
    let fallback_h = f64::from(hit.height_m);
    if gear.is_motorcycle {
        let front_arm = gear.wheelbase_m * (1.0 - gear.front_weight);
        let rear_arm = gear.wheelbase_m * gear.front_weight;
        let z_f = sample_enveloped_wheel_height(
            col,
            x_m + front_arm * ca,
            z_m + front_arm * sa,
            ca,
            sa,
            fallback_h as f32,
            free_roam,
            fallback_h,
        );
        let z_r = sample_enveloped_wheel_height(
            col,
            x_m - rear_arm * ca,
            z_m - rear_arm * sa,
            ca,
            sa,
            fallback_h as f32,
            free_roam,
            fallback_h,
        );
        let z_plane = gear.front_weight * z_f + (1.0 - gear.front_weight) * z_r;
        let pitch_plane = ((z_f - z_r) / gear.wheelbase_m.max(0.5))
            .atan()
            .clamp(-0.45, 0.45);
        let right_n = -f64::from(hit.normal[0]) * sa + f64::from(hit.normal[2]) * ca;
        let roll_plane = right_n.asin().clamp(-0.45, 0.45);

        if snap_immediate || !car.road_plane_initialized || dt <= 0.0 {
            car.ref_elev_m = z_plane;
            car.ref_pitch_rad = pitch_plane;
            car.ref_roll_rad = roll_plane;
            car.road_plane_initialized = true;
        } else {
            let alpha = 1.0 - (-TAU * 1.5 * dt).exp();
            car.ref_elev_m += alpha * (z_plane - car.ref_elev_m);
            car.ref_pitch_rad += alpha * (pitch_plane - car.ref_pitch_rad);
            car.ref_roll_rad += alpha * (roll_plane - car.ref_roll_rad);
            if (car.ref_elev_m - z_plane).abs() > 0.35 {
                car.ref_elev_m = z_plane + (car.ref_elev_m - z_plane).clamp(-0.35, 0.35);
            }
        }

        car.elev_m = car.ref_elev_m;
        car.road_pitch_rad = car.ref_pitch_rad;
        car.road_roll_rad = car.ref_roll_rad;
        let g_fwd = car.road_pitch_rad.tan();
        let rel_f = (z_f - (car.elev_m + front_arm * g_fwd)).clamp(-0.35, 0.35);
        let rel_r = (z_r - (car.elev_m - rear_arm * g_fwd)).clamp(-0.35, 0.35);
        car.wheel_road_heights_m = [rel_f, rel_f, rel_r, rel_r];
        return Some(diag);
    }

    let front_track = gear.effective_front_track_m();
    let rear_track = gear.rear_track_m.max(0.5);
    let positions = crate::chassis_suspension::wheel_body_positions(
        gear.wheelbase_m,
        gear.front_weight,
        front_track,
        rear_track,
    );
    let z_w: [f64; 4] = std::array::from_fn(|i| {
        let [bx, by] = positions[i];
        let wx_m = x_m + bx * ca - by * sa;
        let wz_m = z_m + bx * sa + by * ca;
        sample_enveloped_wheel_height(
            col,
            wx_m,
            wz_m,
            ca,
            sa,
            fallback_h as f32,
            free_roam,
            fallback_h,
        )
    });

    let z_f = 0.5 * (z_w[0] + z_w[1]);
    let z_r = 0.5 * (z_w[2] + z_w[3]);
    let z_pos_by = 0.5 * (z_w[0] + z_w[2]);
    let z_neg_by = 0.5 * (z_w[1] + z_w[3]);
    let z_plane = gear.front_weight * z_f + (1.0 - gear.front_weight) * z_r;
    let pitch_plane = ((z_f - z_r) / gear.wheelbase_m.max(0.5))
        .atan()
        .clamp(-0.45, 0.45);
    let mean_track = 0.5 * (front_track + rear_track).max(0.5);
    let roll_plane = ((z_neg_by - z_pos_by) / mean_track)
        .atan()
        .clamp(-0.45, 0.45);

    if snap_immediate || !car.road_plane_initialized || dt <= 0.0 {
        car.ref_elev_m = z_plane;
        car.ref_pitch_rad = pitch_plane;
        car.ref_roll_rad = roll_plane;
        car.road_plane_initialized = true;
    } else {
        let alpha = 1.0 - (-TAU * 1.5 * dt).exp();
        car.ref_elev_m += alpha * (z_plane - car.ref_elev_m);
        car.ref_pitch_rad += alpha * (pitch_plane - car.ref_pitch_rad);
        car.ref_roll_rad += alpha * (roll_plane - car.ref_roll_rad);
        if (car.ref_elev_m - z_plane).abs() > 0.35 {
            car.ref_elev_m = z_plane + (car.ref_elev_m - z_plane).clamp(-0.35, 0.35);
        }
    }

    car.elev_m = car.ref_elev_m;
    car.road_pitch_rad = car.ref_pitch_rad;
    car.road_roll_rad = car.ref_roll_rad;

    let g_fwd = car.road_pitch_rad.tan();
    let g_lat = (-car.road_roll_rad).tan();
    for (i, [bx, by]) in positions.into_iter().enumerate() {
        let plane_y = car.elev_m + bx * g_fwd + by * g_lat;
        car.wheel_road_heights_m[i] = (z_w[i] - plane_y).clamp(-0.35, 0.35);
    }

    Some(diag)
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
    barriers: &Barriers,
    gear: &RunningGear,
    slipstream: f64,
    sector_cap: f64,
    dt: f64,
) -> CarBasis {
    step_car_on_surface(
        car,
        track,
        TrackSurface {
            barriers,
            route: None,
            water: 0.0,
            world_collider: None,
            free_roam: false,
            wind_world_mps: [0.0; 2],
            water_depth_mm: 0.0,
        },
        gear,
        slipstream,
        sector_cap,
        dt,
    )
}

pub(crate) struct TrackSurface<'a> {
    pub barriers: &'a Barriers,
    pub route: Option<&'a crate::track_catalog::RouteSpec>,
    pub water: f64,
    pub world_collider: Option<&'a crate::WorldCollider>,
    pub free_roam: bool,
    pub wind_world_mps: [f64; 2],
    pub water_depth_mm: f64,
}

pub(crate) fn step_car_on_surface(
    car: &mut CarState,
    track: &TrackData,
    surface: TrackSurface<'_>,
    gear: &RunningGear,
    slipstream: f64,
    sector_cap: f64,
    dt: f64,
) -> CarBasis {
    step_car_on_surface_with_trace(
        car,
        track,
        surface,
        gear,
        slipstream.into(),
        sector_cap,
        dt,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn step_car_on_surface_with_trace(
    car: &mut CarState,
    track: &TrackData,
    surface: TrackSurface<'_>,
    gear: &RunningGear,
    slipstream: crate::forza::aero::Draft,
    sector_cap: f64,
    dt: f64,
    trace_out: Option<&mut Vec<crate::lab_trace::SubstepTrace>>,
) -> CarBasis {
    let pre = ffi::track_query(track, car.x, car.y, car.seg_idx);
    car.seg_idx = pre.seg_idx;
    car.s = pre.s;
    car.lat = pre.lat;
    car.on_grass = if surface.free_roam && surface.world_collider.is_some() {
        crate::world_collider::surface_material(car.surface_id).is_offroad
    } else if surface.barriers.is_dijon() {
        pre.lat.abs() > ROAD_HALF_W + 6.0
    } else {
        pre.lat.abs() > surface.barriers.limit(pre.s, pre.lat) - 2.0
    };

    let gradient = if surface.free_roam && surface.world_collider.is_some() {
        // In 3D collider Free Roam, use the 3D ground triangle slope along car heading
        let (sa, ca) = car.angle.sin_cos();
        let g_fwd = car.road_pitch_rad.tan().clamp(-0.5, 0.5);
        let g_lat = (-car.road_roll_rad).tan().clamp(-0.5, 0.5);
        [g_fwd * ca - g_lat * sa, g_fwd * sa + g_lat * ca]
    } else {
        surface
            .route
            .map_or([0.0; 2], |route| route.gradient_at(pre.s))
    };
    car.dynamics.road_station = Some(pre.s);
    let mut road = crate::dynamics::Road::new(
        car.grip,
        car.on_grass,
        slipstream,
        sector_cap / WORLD_UNITS_PER_METER,
        gradient,
    )
    .with_weather(surface.water, car.compound != 0)
    .with_wind_and_depth(surface.wind_world_mps, surface.water_depth_mm);

    // Sample individual corner surfaces [FL, FR, RL, RR] for 4-wheel cars so two wheels
    // on a curb or off-track grass generate authentic split-mu braking yaw and curb roll.
    if !gear.is_motorcycle {
        let positions = crate::chassis_suspension::wheel_body_positions(
            gear.wheelbase_m,
            gear.front_weight,
            gear.effective_front_track_m(),
            gear.rear_track_m.max(0.5),
        );
        let tires = gear.effective_tires();
        let (sin_a, cos_a) = car.angle.sin_cos();
        let speed_scale = (car.speed / 120.0).clamp(0.0, 1.5);
        let mut corners = [crate::dynamics::CornerSurface::default(); 4];
        for (i, [bx, by]) in positions.into_iter().enumerate() {
            let wx = car.x + (bx * cos_a - by * sin_a) * WORLD_UNITS_PER_METER;
            let wy = car.y + (bx * sin_a + by * cos_a) * WORLD_UNITS_PER_METER;
            if surface.free_roam
                && let Some(col) = surface.world_collider
                && let Some(hit) = col.sample_ground(
                    (wx / WORLD_UNITS_PER_METER) as f32,
                    (wy / WORLD_UNITS_PER_METER) as f32,
                    car.elev_m as f32,
                )
            {
                let wx_m = wx / WORLD_UNITS_PER_METER;
                let wy_m = wy / WORLD_UNITS_PER_METER;
                let pave_jitter_m = if hit.surface.id == 1 {
                    // Deterministic multi-octave ISO 8608 Class E/F micro-roughness overlay (±18 mm)
                    let o1 = (wx_m * 5.23 + wy_m * 3.17).sin();
                    let o2 = (wx_m * 11.7 - wy_m * 8.41).cos();
                    let o3 = (wx_m * 19.3 + wy_m * 14.9).sin();
                    0.008 * o1 + 0.006 * o2 + 0.004 * o3
                } else {
                    0.0
                };
                let base_road_h = if car.road_plane_initialized {
                    car.wheel_road_heights_m[i]
                } else {
                    f64::from(hit.height_m) - car.elev_m
                };
                let road_height_m = (base_road_h + pave_jitter_m).clamp(-0.35, 0.35);
                corners[i] = crate::dynamics::CornerSurface {
                    on_grass: hit.surface.is_offroad,
                    on_curb: hit.surface.is_curb,
                    grip_multiplier: hit.surface.grip_mul.clamp(0.08, 1.35),
                    rolling_multiplier: (1.0 + hit.surface.rolling_drag * 18.0).clamp(1.0, 6.0),
                    curb_bump_mps2: 0.0,
                    road_height_m,
                    surface_id: hit.surface.id,
                    water_depth_mm: if hit.surface.is_water {
                        8.0
                    } else {
                        surface.water_depth_mm
                    },
                };
                continue;
            }
            let q = ffi::track_query(track, wx, wy, car.seg_idx);
            let abs_lat = q.lat.abs();
            corners[i] = if surface.barriers.is_dijon() {
                if abs_lat > ROAD_HALF_W + 6.0 {
                    crate::dynamics::CornerSurface {
                        on_grass: true,
                        on_curb: false,
                        grip_multiplier: tires.grass_grip_scale,
                        rolling_multiplier: 3.0,
                        curb_bump_mps2: 0.0,
                        road_height_m: 0.0,
                        surface_id: 8,
                        water_depth_mm: surface.water_depth_mm,
                    }
                } else if abs_lat > ROAD_HALF_W {
                    crate::dynamics::CornerSurface {
                        on_grass: false,
                        on_curb: true,
                        grip_multiplier: 0.90,
                        rolling_multiplier: 1.25,
                        curb_bump_mps2: (q.s * 0.55).sin() * 2.2 * speed_scale,
                        road_height_m: 0.0,
                        surface_id: 18,
                        water_depth_mm: surface.water_depth_mm,
                    }
                } else {
                    crate::dynamics::CornerSurface {
                        water_depth_mm: surface.water_depth_mm,
                        ..Default::default()
                    }
                }
            } else {
                let lim = surface.barriers.limit(q.s, q.lat);
                if abs_lat > lim - 2.0 {
                    crate::dynamics::CornerSurface {
                        on_grass: true,
                        on_curb: false,
                        grip_multiplier: tires.grass_grip_scale,
                        rolling_multiplier: 3.0,
                        curb_bump_mps2: 0.0,
                        road_height_m: 0.0,
                        surface_id: 8,
                        water_depth_mm: surface.water_depth_mm,
                    }
                } else if abs_lat > lim - 4.5 {
                    crate::dynamics::CornerSurface {
                        on_grass: false,
                        on_curb: true,
                        grip_multiplier: 0.92,
                        rolling_multiplier: 1.20,
                        curb_bump_mps2: (q.s * 0.45).sin() * 1.5 * speed_scale,
                        road_height_m: 0.0,
                        surface_id: 18,
                        water_depth_mm: surface.water_depth_mm,
                    }
                } else {
                    crate::dynamics::CornerSurface {
                        water_depth_mm: surface.water_depth_mm,
                        ..Default::default()
                    }
                }
            };
        }
        road = road.with_corners(corners);
    }

    crate::dynamics::advance_on_road_with_trace(
        car,
        gear,
        road,
        dt,
        crate::dynamics::ShiftPolicy::Automatic,
        trace_out,
    );
    let (nfy, nfx) = car.angle.sin_cos();
    let (nrx, nry) = (-nfy, nfx);
    let abs_lat = car.v_lat.abs();
    car.drift_level = (car.dynamics.rear_slip_rad.abs() / 0.40).clamp(0., 1.);
    CarBasis {
        nfx,
        nfy,
        nrx,
        nry,
        abs_lat,
    }
}

pub fn emit_tire_effects(
    car: &mut CarState,
    gear: &RunningGear,
    basis: &CarBasis,
    fx: &mut Effects,
    rng: &mut Rng,
) {
    if !gear.is_motorcycle {
        let positions = crate::chassis_suspension::wheel_body_positions(
            gear.wheelbase_m,
            gear.front_weight,
            gear.effective_front_track_m(),
            gear.rear_track_m.max(0.5),
        );
        let (sin_a, cos_a) = car.angle.sin_cos();
        let mut any_skid = false;
        for (i, [bx, by]) in positions.into_iter().enumerate() {
            let wx = car.x + (bx * cos_a - by * sin_a) * WORLD_UNITS_PER_METER;
            let wy = car.y + (bx * sin_a + by * cos_a) * WORLD_UNITS_PER_METER;
            let w = car.dynamics.wheels[i];
            let lockup = w.locked && car.speed > 25.0;
            let wheelspin = w.slip_ratio.abs() > 0.28 && car.speed > 18.0;
            let slide = w.slip_angle_rad.abs() > 0.24 && car.speed > 55.0;
            let overheated_slip = w.temp_c > 112.0
                && (w.slip_ratio.abs() > 0.14 || w.slip_angle_rad.abs() > 0.14)
                && car.speed > 35.0;
            let legacy_rear = i >= 2
                && (basis.abs_lat > 78.0 || (car.handbrake && car.speed > 115.0));
            let skidding = !w.on_grass && (lockup || wheelspin || slide || overheated_slip || legacy_rear);

            if skidding {
                any_skid = true;
                let intensity = (if lockup { 0.95_f64 } else { 0.0_f64 })
                    .max((w.slip_ratio.abs() - 0.18) * 1.4)
                    .max((w.slip_angle_rad.abs() - 0.18) * 2.0)
                    .max(car.drift_level)
                    .clamp(0.2, 1.0);
                if car.wheel_skidding[i] {
                    let sk_alpha = (0.18 + intensity * 0.38).clamp(0.16, 0.56);
                    fx.add_skid_elev(
                        car.prev_wheel_pos[i][0],
                        car.prev_wheel_pos[i][1],
                        wx,
                        wy,
                        sk_alpha,
                        car.elev_m as f32,
                    );
                }
                let heat_boost = ((w.temp_c - 95.0) / 40.0).clamp(0.0, 0.45);
                let smoke_prob = (if lockup { 0.80 } else { 0.42 } + heat_boost).min(0.92);
                if rng.next_f64() < smoke_prob {
                    fx.spawn_particle_elev(
                        wx + (rng.next_f64() - 0.5) * 6.0,
                        wy + (rng.next_f64() - 0.5) * 6.0,
                        -car.vx * 0.14 + (rng.next_f64() - 0.5) * 34.0,
                        -car.vy * 0.14 + (rng.next_f64() - 0.5) * 34.0,
                        4.2 + intensity * 4.5 + rng.next_f64() * 3.5,
                        0.40 + heat_boost * 0.25,
                        COL_TIRE_SMOKE,
                        car.elev_m as f32,
                    );
                }
            }
            let paved_city = car.surface_name == "sidewalk" || car.surface_name == "concrete";
            if w.on_grass && !paved_city && car.speed > 45.0 && rng.next_f64() < 0.55 {
                let col = if rng.next_f64() < 0.55 {
                    COL_TURF_GREEN
                } else {
                    COL_TURF_BROWN
                };
                fx.spawn_particle_elev(
                    wx + (rng.next_f64() - 0.5) * 8.0,
                    wy + (rng.next_f64() - 0.5) * 8.0,
                    -car.vx * 0.25 + (rng.next_f64() - 0.5) * 65.0,
                    -car.vy * 0.25 + (rng.next_f64() - 0.5) * 65.0,
                    3.0 + rng.next_f64() * 3.0,
                    0.35,
                    col,
                    car.elev_m as f32,
                );
            }
            car.prev_wheel_pos[i] = [wx, wy];
            car.wheel_skidding[i] = skidding;
        }
        car.prev_rl_x = car.prev_wheel_pos[2][0];
        car.prev_rl_y = car.prev_wheel_pos[2][1];
        car.prev_rr_x = car.prev_wheel_pos[3][0];
        car.prev_rr_y = car.prev_wheel_pos[3][1];
        car.has_prev_skid = any_skid;
        return;
    }

    let rear_axle = gear.wheelbase_m * gear.front_weight * WORLD_UNITS_PER_METER;
    let half_track = gear.rear_track_m * 0.5 * WORLD_UNITS_PER_METER;
    let rear_x = car.x - basis.nfx * rear_axle;
    let rear_y = car.y - basis.nfy * rear_axle;
    let rl_x = rear_x - basis.nrx * half_track;
    let rl_y = rear_y - basis.nry * half_track;
    let rr_x = rear_x + basis.nrx * half_track;
    let rr_y = rear_y + basis.nry * half_track;
    let leaving_skids =
        !car.on_grass && (basis.abs_lat > 78.0 || (car.handbrake && car.speed > 115.0));
    if leaving_skids && car.has_prev_skid {
        let sk_alpha = (0.18 + car.drift_level * 0.38).clamp(0.16, 0.52);
        fx.add_skid(car.prev_rl_x, car.prev_rl_y, rl_x, rl_y, sk_alpha);
        if half_track > 0.0 {
            fx.add_skid(car.prev_rr_x, car.prev_rr_y, rr_x, rr_y, sk_alpha);
        }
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
    gear: &RunningGear,
    basis: &CarBasis,
    fx: &mut Effects,
    rng: &mut Rng,
) -> (TrackQuery, f64) {
    let track_query = resolve_wall_pose(car, track, barriers, gear, basis);
    let impact = car
        .dynamics
        .wall_strike
        .map_or(0.0, |strike| emit_wall_strike(strike, fx, rng));
    (track_query, impact)
}

pub(crate) fn resolve_wall_pose(
    car: &mut CarState,
    track: &TrackData,
    barriers: &Barriers,
    gear: &RunningGear,
    basis: &CarBasis,
) -> TrackQuery {
    car.dynamics.wall_strike = None;
    let tk = ffi::track_query(track, car.x, car.y, car.seg_idx);
    car.seg_idx = tk.seg_idx;
    car.s = tk.s;
    car.lat = tk.lat;
    let side = if tk.lat >= 0.0 { 1.0 } else { -1.0 };
    let wall = barriers.wall_segment(track, &tk, side);
    let (nx, ny) = wall
        .as_ref()
        .map_or((-side * tk.nx, -side * tk.ny), |wall| (wall.nx, wall.ny));
    let (tx, ty) = (-ny, nx);
    let contact = crate::barrier_impact::WallContact::new(
        basis.nfx * nx + basis.nfy * ny,
        basis.nfx * tx + basis.nfy * ty,
        gear.length_m,
        gear.width_m,
    ).with_center_offset(
        basis.nfx * nx + basis.nfy * ny,
        basis.nfx * tx + basis.nfy * ty,
        gear.body_center_offset_m(),
    );
    let scale = WORLD_UNITS_PER_METER;
    let penetration = if let Some(wall) = wall {
        let separation = (car.x - wall.x) * nx + (car.y - wall.y) * ny;
        contact.extent_m * scale - separation
    } else {
        tk.lat.abs() - (barriers.limit(tk.s, tk.lat) - contact.extent_m * scale)
    };
    if penetration <= 0.0 {
        return tk;
    }

    car.x += nx * penetration;
    car.y += ny * penetration;
    let tk = ffi::track_query(track, car.x, car.y, tk.seg_idx);
    car.seg_idx = tk.seg_idx;
    car.s = tk.s;
    car.lat = tk.lat;
    let Some(impact) = contact.resolve(
        (car.vx * nx + car.vy * ny) / scale,
        (car.vx * tx + car.vy * ty) / scale,
        car.ang_vel,
        gear.operating_mass_kg(),
        gear.yaw_inertia_kg_m2(),
    ) else {
        return tk;
    };
    car.vx += scale * (nx * impact.delta_normal_mps + tx * impact.delta_tangent_mps);
    car.vy += scale * (ny * impact.delta_normal_mps + ty * impact.delta_tangent_mps);
    car.ang_vel += impact.delta_yaw_rad_s;
    car.speed = car.vx.hypot(car.vy);
    car.v_fwd = car.vx * basis.nfx + car.vy * basis.nfy;
    car.v_lat = car.vx * basis.nrx + car.vy * basis.nry;
    let point_world_m = [
        car.x / scale + tx * impact.contact_tangent_m - nx * contact.extent_m,
        car.y / scale + ty * impact.contact_tangent_m - ny * contact.extent_m,
    ];
    car.dynamics.wall_strike = Some(crate::barrier_impact::WallStrike {
        point_world_m,
        inward_normal_world: [nx, ny],
        approaching_mps: impact.approaching_mps,
        penetration_m: penetration / scale,
        normal_impulse_ns: gear.operating_mass_kg() * impact.delta_normal_mps,
        tangent_impulse_ns: gear.operating_mass_kg() * impact.delta_tangent_mps,
        angular_impulse_z_nms: gear.yaw_inertia_kg_m2() * impact.delta_yaw_rad_s,
    });
    tk
}

pub(crate) fn emit_wall_strike(
    strike: crate::barrier_impact::WallStrike,
    fx: &mut Effects,
    rng: &mut Rng,
) -> f64 {
    let impact_norm = (strike.approaching_mps * WORLD_UNITS_PER_METER / 320.0).clamp(0.0, 1.0);
    if impact_norm <= 0.1 {
        return 0.0;
    }

    let [hit_x, hit_y] = strike.point_world_m.map(|v| v * WORLD_UNITS_PER_METER);
    let [nx, ny] = strike.inward_normal_world;
    for sp in 0..7 {
        fx.spawn_particle(
            hit_x,
            hit_y,
            nx * (60.0 + rng.next_f64() * 140.0) + (rng.next_f64() - 0.5) * 140.0,
            ny * (60.0 + rng.next_f64() * 140.0) + (rng.next_f64() - 0.5) * 140.0,
            2.5 + rng.next_f64() * 2.0,
            0.26,
            if sp % 2 == 0 {
                COL_SPARK_GOLD
            } else {
                COL_SPARK_ORANGE
            },
        );
    }
    impact_norm
}

#[cfg(test)]
mod barrier_tests {
    use super::*;
    use crate::{CAR_DEFS, car_catalog};

    fn straight_track() -> TrackData {
        let segment = 3.0 * WORLD_UNITS_PER_METER;
        let edge = (TRACK_N / 4) as f64 * segment;
        let mut track = TrackData {
            seg_len: segment,
            total_len: TRACK_N as f64 * segment,
            max_x: edge,
            max_y: edge,
            ..Default::default()
        };
        for i in 0..TRACK_N {
            let d = (i % (TRACK_N / 4)) as f64 * segment;
            let (x, y, tx, ty) = match i / (TRACK_N / 4) {
                0 => (d, 0.0, 1.0, 0.0),
                1 => (edge, d, 0.0, 1.0),
                2 => (edge - d, edge, -1.0, 0.0),
                _ => (0.0, edge - d, 0.0, -1.0),
            };
            track.pts_x[i] = x;
            track.pts_y[i] = y;
            track.tan_x[i] = tx;
            track.tan_y[i] = ty;
            track.norm_x[i] = -ty;
            track.norm_y[i] = tx;
        }
        track
    }

    #[test]
    fn tapered_barriers_project_and_resolve_with_the_same_inward_normal() {
        let track = straight_track();
        let scale = WORLD_UNITS_PER_METER;
        let mut gear = car_catalog().cars[0].running_gear();
        gear.is_motorcycle = false;
        gear.length_m = 4.0;
        gear.width_m = 1.8;
        gear.wheelbase_m = 2.5;
        gear.front_weight = 0.5;
        let basis = CarBasis {
            nfx: 1.0,
            nfy: 0.0,
            nrx: 0.0,
            nry: 1.0,
            abs_lat: 0.0,
        };

        for slope in [-0.1_f64, 0.0, 0.1] {
            let widths = (0..TRACK_N)
                .map(|i| (12.0 + (3.0 * i as f64 - 120.0) * slope).clamp(5.0, 20.0) * scale)
                .collect();
            let barriers = Barriers::from_symmetric(widths, false);
            for (side, front_share) in [(-1.0, 0.25), (1.0, 0.75)] {
                gear.front_overhang_fraction = Some(front_share);
                let mut car = create_car(&track, CAR_DEFS[0], 0);
                car.x = 120.25 * scale;
                car.y = side * 11.25 * scale;
                car.angle = 0.0;
                car.vx = 20.0 * scale;
                car.vy = 0.0;
                car.seg_idx = 40;
                let start_x = car.x;
                let (sample, _) = resolve_barrier_collision(
                    &mut car,
                    &track,
                    &barriers,
                    &gear,
                    &basis,
                    &mut Effects::default(),
                    &mut Rng::new(1),
                );
                let expected = ffi::track_query(&track, car.x, car.y, sample.seg_idx);
                assert_eq!(car.s, expected.s);
                assert_eq!(sample.s, expected.s);
                assert_eq!(sample.lat, expected.lat);
                let hypot = slope.hypot(1.0);
                let nx = slope / hypot;
                let ny = -side / hypot;
                let clearance = (car.x / scale - 120.0) * nx + (car.y / scale - side * 12.0) * ny;
                let overhang = gear.length_m - gear.wheelbase_m;
                let nose = 0.5 * gear.wheelbase_m + front_share * overhang;
                let tail = nose - gear.length_m;
                let extent = -(nose * nx).min(tail * nx) + 0.5 * gear.width_m * ny.abs();
                assert!((clearance - extent).abs() < 1e-10, "{slope}, {side}");
                if slope < 0.0 {
                    assert!(car.x < start_x && car.vx < 20.0 * scale);
                    assert!(car.vy * side < 0.0);
                    let strike = car.dynamics.wall_strike.unwrap();
                    assert!((strike.approaching_mps + 20.0 * nx).abs() < 1e-10);
                } else {
                    assert_eq!(car.vx, 20.0 * scale);
                    assert_eq!(car.vy, 0.0);
                    assert!(car.dynamics.wall_strike.is_none());
                    if slope == 0.0 {
                        assert_eq!(car.x, start_x);
                    } else {
                        assert!(car.x > start_x);
                    }
                }
            }
        }
    }

    #[test]
    fn pit_step_and_folded_offset_keep_centerline_projection() {
        let mut track = straight_track();
        let mut widths = vec![200.0; TRACK_N];
        widths[40] = 200.0;
        widths[41] = 240.0;
        widths[280] = 220.0;
        widths[281] = 240.0;
        let barriers = Barriers::from_symmetric(widths, true);
        let pit = TrackQuery {
            s: 280.31,
            lat: 1.0,
            ..Default::default()
        };
        assert_eq!(barriers.limit(280.29, 1.0), 259.0);
        assert_eq!(barriers.limit(pit.s, pit.lat), 105.0);
        assert!(barriers.wall_segment(&track, &pit, 1.0).is_none());
        let mouth = TrackQuery { s: 13.01, ..pit };
        assert!(barriers.wall_segment(&track, &mouth, 1.0).is_none());

        track.norm_x[41] = -1.0;
        track.norm_y[41] = 0.0;
        let folded = TrackQuery {
            s: 40.5,
            lat: 1.0,
            tx: 1.0,
            ny: 1.0,
            ..Default::default()
        };
        assert!(barriers.wall_segment(&track, &folded, 1.0).is_none());
    }

    #[test]
    fn per_wheel_lockup_and_grass_emit_localized_skids_and_particles() {
        let track = straight_track();
        let mut car = create_car(&track, crate::CAR_DEFS[0], 0);
        let gear = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0005")
            .unwrap()
            .running_gear();
        car.speed = 180.0;
        car.vx = 180.0;
        car.angle = 0.0;
        car.dynamics.wheels[0].locked = true;
        car.dynamics.wheels[0].temp_c = 122.0;
        car.dynamics.wheels[1].on_grass = true;
        let basis = CarBasis {
            nfx: 1.0,
            nfy: 0.0,
            nrx: 0.0,
            nry: 1.0,
            abs_lat: 0.0,
        };
        let mut fx = Effects::default();
        let mut rng = Rng::new(7);
        for step in 0..8 {
            car.x += 5.0 * f64::from(step > 0);
            emit_tire_effects(&mut car, &gear, &basis, &mut fx, &mut rng);
        }
        assert!(car.wheel_skidding[0], "locked FL tire must leave skidmarks");
        assert!(!car.wheel_skidding[1], "off-track FR tire must not leave tarmac skidmarks");
        assert!(!fx.skids.is_empty(), "locked front wheel must generate skid segments");
        assert!(
            fx.particles.iter().any(|p| p.color_id == COL_TIRE_SMOKE),
            "locked hot front wheel must emit tire smoke"
        );
        assert!(
            fx.particles.iter().any(|p| p.color_id == COL_TURF_GREEN || p.color_id == COL_TURF_BROWN),
            "off-track right wheel must spray turf particles"
        );
    }

    #[test]
    fn right_side_bump_loads_and_compresses_right_front_wheel_and_hill_zeros_rel_heights() {
        let cat = crate::car_catalog();
        let spec = cat.by_id("ford-racing-2/focus_wrc").unwrap().running_gear();
        let susp = spec.effective_suspension();
        let mut att = crate::chassis_suspension::BodyAttitude::default();
        let (loads, _) = crate::chassis_suspension::step_suspension_and_loads_detailed(
            &mut att,
            &susp,
            spec.operating_mass_kg(),
            spec.length_m,
            spec.width_m,
            spec.effective_height_m(),
            spec.wheelbase_m,
            spec.front_weight,
            spec.operating_cg_height_m(),
            spec.effective_front_track_m(),
            spec.rear_track_m.max(0.5),
            spec.operating_mass_kg() * 9.81,
            0.0,
            0.0,
            0.0,
            0.0,
            [0.06, 0.0, 0.06, 0.0],
            [0.5, 0.0, 0.5, 0.0],
            1.0 / 120.0,
        );
        assert!(
            loads[crate::chassis_suspension::FL] > loads[crate::chassis_suspension::FR] + 500.0,
            "+Z right bump must load +Z front wheel slot: {:?}",
            loads
        );

        let wheel_pos = crate::chassis_suspension::wheel_body_positions(
            spec.wheelbase_m,
            spec.front_weight,
            spec.effective_front_track_m(),
            spec.rear_track_m.max(0.5),
        );
        let grade = 0.20_f64;
        let z_w: [f64; 4] = std::array::from_fn(|i| 1.5 + wheel_pos[i][0] * grade);
        let z_f = 0.5 * (z_w[0] + z_w[1]);
        let z_r = 0.5 * (z_w[2] + z_w[3]);
        let z_plane = spec.front_weight * z_f + (1.0 - spec.front_weight) * z_r;
        let pitch_plane = ((z_f - z_r) / spec.wheelbase_m).atan();
        let g_fwd = pitch_plane.tan();
        for (i, [bx, _by]) in wheel_pos.into_iter().enumerate() {
            let rel = z_w[i] - (z_plane + bx * g_fwd);
            assert!(rel.abs() < 1e-12, "steady 20% grade must leave zero relative wheel deflection: {rel}");
        }
    }

    #[test]
    fn motorcycle_road_plane_samples_front_and_rear_contact_heights() {
        let mut sim = crate::WeekendSim::new(true).expect("sim");
        assert!(sim.set_track(crate::PROVING_GROUND_ROUTE_ID));
        sim.set_car_model(0, "midnight-club-3-remix/mc3_vp_aprilia_mille_04");
        let spec = sim.effective_running_gear("YOU");
        assert!(spec.is_motorcycle);
        let col = crate::proving_ground::build_proving_ground_collider();
        let mut car = sim.cars[0].clone();
        // Snap on flat approach just west of Course A Watts speed hump (hump X in [-195, -191.3], Z in [-449.5, -445.0])
        let scale = crate::WORLD_UNITS_PER_METER;
        car.x = -197.0 * scale;
        car.y = -447.25 * scale;
        car.angle = 0.0;
        car.elev_m = 0.0;
        update_car_road_plane(&mut car, &spec, &col, None, true, 1.0 / 120.0, true);
        // Move so front tire climbs onto the 75 mm speed hump crest while rear tire stays low
        car.x = -193.8 * scale;
        update_car_road_plane(&mut car, &spec, &col, None, true, 1.0 / 120.0, false);
        let spread = (car.wheel_road_heights_m[0] - car.wheel_road_heights_m[2]).abs();
        assert!(
            spread > 0.02 && car.road_pitch_rad > 0.001,
            "motorcycle should sample distinct front/rear hump terrain: pitch={} heights={:?}",
            car.road_pitch_rad,
            car.wheel_road_heights_m
        );
    }
}

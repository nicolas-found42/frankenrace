//! Procedural Proving Ground (`proving-ground/flat_pad`) geometry & `WorldCollider`
//! shared 1:1 between physics (`WorldCollider`) and 3D Metal rendering (`procedural_track.rs`).
//!
//! Includes the 320-station test perimeter (hosting all 11 M2 scenarios) plus interior
//! 22-zone proving ground features (banked bowl, 10/20/30% hills, Belgian pavé, washboard,
//! twist-ditch, ski-jump, wet basalt pad, 8 mm straight & curved aquaplaning troughs, 76 mm
//! drop-off, 5-surface matrix, ISO cone apron, bollard/Jersey alley, 3-level spiral garage,
//! and off-camber chicane).

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::car_catalog::WORLD_UNITS_PER_METER;
use crate::physics::{Barriers, norm_angle};
use crate::track_catalog::RouteSpec;
use crate::types::TRACK_N;
use crate::world_collider::{ColliderTri, WorldCollider};

pub const PROVING_GROUND_ROUTE_ID: &str = "proving-ground/flat_pad";

const HALF_SIDE_M: f64 = 520.0;
const CORNER_R_M: f64 = 60.0;
const STRAIGHT_LEN_M: f64 = 2.0 * (HALF_SIDE_M - CORNER_R_M); // 920 m
const TRACK_HALF_W_M: f64 = 30.0;

#[derive(Debug, Clone, Copy)]
pub struct ProvingGroundQuad {
    pub p: [[f32; 3]; 4],
    pub color: [u8; 4],
    pub surface_id: Option<u32>,
    /// Render bucket: 0 = opaque, 1 = roadbed
    pub bucket: u32,
}

#[derive(Debug, Clone)]
pub struct ProvingGroundGeometry {
    pub quads: Vec<ProvingGroundQuad>,
    pub lamps: Vec<[f32; 3]>,
}

/// Computes `(x_m, z_m, heading_rad)` for station `0..TRACK_N` around the 4-straight Proving
/// Ground loop (`s = 0..74` South +X, `80..154` East +Z, `160..234` North -X, `240..314` West -Z).
pub fn loop_station_pose(idx: usize) -> (f64, f64, f64) {
    let i = idx % TRACK_N;
    let side = i / 80;
    let local = i % 80;
    let straight_n = 72usize;
    let half_str = HALF_SIDE_M - CORNER_R_M;

    let (x, z, ang) = if local < straight_n {
        let u = (local as f64) / (straight_n as f64);
        let d = -half_str + u * STRAIGHT_LEN_M;
        match side {
            0 => (d, -HALF_SIDE_M, 0.0),
            1 => (HALF_SIDE_M, d, FRAC_PI_2),
            2 => (-d, HALF_SIDE_M, std::f64::consts::PI),
            _ => (-HALF_SIDE_M, -d, -FRAC_PI_2),
        }
    } else {
        let c_n = 80 - straight_n;
        let u = ((local - straight_n) as f64) / (c_n as f64);
        let theta = u * FRAC_PI_2;
        match side {
            0 => {
                let cx = half_str + CORNER_R_M * theta.sin();
                let cz = -half_str - CORNER_R_M * theta.cos();
                (cx, cz, theta)
            }
            1 => {
                let cx = half_str + CORNER_R_M * theta.cos();
                let cz = half_str + CORNER_R_M * theta.sin();
                (cx, cz, FRAC_PI_2 + theta)
            }
            2 => {
                let cx = -half_str - CORNER_R_M * theta.sin();
                let cz = half_str + CORNER_R_M * theta.cos();
                (cx, cz, std::f64::consts::PI + theta)
            }
            _ => {
                let cx = -half_str - CORNER_R_M * theta.cos();
                let cz = -half_str - CORNER_R_M * theta.sin();
                (cx, cz, -FRAC_PI_2 + theta)
            }
        }
    };
    (x, z, norm_angle(ang))
}

/// Perimeter height profile along `idx`:
/// - `idx in 52..57`: smooth 0.85 m blind crest ski-jump ramp (`CurbJumpBump`)
/// - `idx in 147..158`: smooth 20% gradient climb then return (`Fmvss135HillHoldStart` at s=150)
pub fn perimeter_elevation_m(idx: usize) -> f64 {
    let i = idx % TRACK_N;
    if (52..=57).contains(&i) {
        let t = (i as f64 - 52.0) / 5.0;
        0.85 * (std::f64::consts::PI * t).sin()
    } else if (147..=154).contains(&i) {
        // 20% grade climb along ~12.8 m/station (~2.56 m rise per station -> max ~14 m)
        let (_, z0, _) = loop_station_pose(147);
        let (_, z, _) = loop_station_pose(i);
        let dz = (z - z0).max(0.0);
        if i <= 152 {
            dz * 0.20
        } else {
            let (_, z_peak, _) = loop_station_pose(152);
            let peak_h = (z_peak - z0) * 0.20;
            let down = (z - z_peak).max(0.0);
            (peak_h - down * 0.22).max(0.0)
        }
    } else if (155..=158).contains(&i) {
        let (_, z0, _) = loop_station_pose(147);
        let (_, z_peak, _) = loop_station_pose(152);
        let (_, z, _) = loop_station_pose(i);
        let peak_h = (z_peak - z0) * 0.20;
        let down = (z - z_peak).max(0.0);
        (peak_h - down * 0.22).max(0.0)
    } else {
        0.0
    }
}

pub fn build_proving_ground_route() -> RouteSpec {
    let mut pts_x_m = Vec::with_capacity(TRACK_N);
    let mut pts_z_m = Vec::with_capacity(TRACK_N);
    let mut elevation_m = Vec::with_capacity(TRACK_N);
    let mut half_w_m = Vec::with_capacity(TRACK_N);

    for i in 0..TRACK_N {
        let (x, z, _) = loop_station_pose(i);
        pts_x_m.push(x);
        pts_z_m.push(z);
        elevation_m.push(perimeter_elevation_m(i));
        half_w_m.push(TRACK_HALF_W_M);
    }

    let mut total_len = 0.0;
    for i in 0..TRACK_N {
        let j = (i + 1) % TRACK_N;
        total_len += (pts_x_m[j] - pts_x_m[i]).hypot(pts_z_m[j] - pts_z_m[i]);
    }

    RouteSpec {
        id: PROVING_GROUND_ROUTE_ID.to_string(),
        city_id: "proving-ground".to_string(),
        name: "Proving Ground (22-Zone Pad)".to_string(),
        source: "proving-ground".to_string(),
        difficulty: "lab".to_string(),
        laps: 1,
        length_m: total_len,
        sky_clear: 1.0,
        min_cos: 0.72,
        pts_x_m,
        pts_z_m,
        elevation_m,
        half_w_m,
    }
}

pub fn build_proving_ground_barriers() -> Barriers {
    Barriers::from_symmetric(vec![550.0 * WORLD_UNITS_PER_METER; TRACK_N], false)
}

#[allow(clippy::too_many_arguments)]
fn push_ground_quad(
    quads: &mut Vec<ProvingGroundQuad>,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
    color: [u8; 4],
    surface_id: Option<u32>,
    bucket: u32,
) {
    // Ensure upward-facing winding (+Y) when viewed from above (cross(p1-p0, p2-p0).y >= 0)
    let ux = p1[0] - p0[0];
    let uy = p1[1] - p0[1];
    let uz = p1[2] - p0[2];
    let vx = p2[0] - p0[0];
    let vy = p2[1] - p0[1];
    let vz = p2[2] - p0[2];
    let ny = uz * vx - ux * vz;
    let pts = if ny >= 0.0 {
        [p0, p1, p2, p3]
    } else {
        let _ = (uy, vy);
        [p0, p3, p2, p1]
    };
    quads.push(ProvingGroundQuad {
        p: pts,
        color,
        surface_id,
        bucket,
    });
}

fn push_wall_quad(
    quads: &mut Vec<ProvingGroundQuad>,
    a: [f32; 3],
    b: [f32; 3],
    h: f32,
    color: [u8; 4],
    collide: bool,
) {
    let a_top = [a[0], a[1] + h, a[2]];
    let b_top = [b[0], b[1] + h, b[2]];
    quads.push(ProvingGroundQuad {
        p: [a, b, b_top, a_top],
        color,
        surface_id: collide.then_some(25),
        bucket: 0,
    });
    // Back face so walls are double-sided visually & for collision
    quads.push(ProvingGroundQuad {
        p: [b, a, a_top, b_top],
        color,
        surface_id: collide.then_some(25),
        bucket: 0,
    });
}

#[allow(clippy::too_many_arguments)]
fn push_box_prop(
    quads: &mut Vec<ProvingGroundQuad>,
    cx: f32,
    y0: f32,
    cz: f32,
    hx: f32,
    hy: f32,
    hz: f32,
    color: [u8; 4],
    collide_walls: bool,
) {
    let c0 = [cx - hx, y0, cz - hz];
    let c1 = [cx + hx, y0, cz - hz];
    let c2 = [cx + hx, y0, cz + hz];
    let c3 = [cx - hx, y0, cz + hz];
    push_wall_quad(quads, c0, c1, hy, color, collide_walls);
    push_wall_quad(quads, c1, c2, hy, color, collide_walls);
    push_wall_quad(quads, c2, c3, hy, color, collide_walls);
    push_wall_quad(quads, c3, c0, hy, color, collide_walls);
    push_ground_quad(
        quads,
        [c0[0], y0 + hy, c0[2]],
        [c1[0], y0 + hy, c1[2]],
        [c2[0], y0 + hy, c2[2]],
        [c3[0], y0 + hy, c3[2]],
        color,
        collide_walls.then_some(25),
        0,
    );
}

fn push_cone(quads: &mut Vec<ProvingGroundQuad>, x: f32, y: f32, z: f32) {
    push_box_prop(quads, x, y, z, 0.24, 0.45, 0.24, [255, 115, 24, 255], false);
    push_box_prop(
        quads,
        x,
        y + 0.45,
        z,
        0.14,
        0.28,
        0.14,
        [248, 250, 252, 255],
        false,
    );
}

/// Checks if a base grid tile `[x0, x1] x [z0, z1]` intersects an interior feature that supplies
/// its own non-overlapping ground surface triangles at `y ~ 0`.
fn overlaps_special_zone(x0: f32, x1: f32, z0: f32, z1: f32) -> bool {
    let cx = 0.5 * (x0 + x1);
    let cz = 0.5 * (z0 + z1);
    // Banked bowl at (-180, +180), R in [60, 140]
    let bowl_r = (cx + 180.0).hypot(cz - 180.0);
    if (55.0..=145.0).contains(&bowl_r) {
        return true;
    }
    // 5-Surface Friction Matrix: X in [-30, +30], Z in [-290, -190]
    if (-32.0..=32.0).contains(&cx) && (-292.0..=-188.0).contains(&cz) {
        return true;
    }
    // Wet Basalt Pad: X in [115, 205], Z in [-305, -215]
    if (112.0..=208.0).contains(&cx) && (-308.0..=-212.0).contains(&cz) {
        return true;
    }
    // Aquaplaning curve trough: X in [100, 220], Z in [-190, -110]
    if (100.0..=220.0).contains(&cx) && (-190.0..=-110.0).contains(&cz) {
        return true;
    }
    // Course A: Ride & Resonance Straight (X in [-290, +290], Z in [-470, -430])
    if (-290.0..=290.0).contains(&cx) && (-470.0..=-430.0).contains(&cz) {
        return true;
    }
    // Calibration Bay & 450m Distance Straight (X in [-210, +290], Z in [-410, -370])
    if (-210.0..=290.0).contains(&cx) && (-410.0..=-370.0).contains(&cz) {
        return true;
    }
    // Course B: Low-Speed Articulation & Impact Loop (X in [-350, -170], Z in [-150, -30])
    if (-350.0..=-170.0).contains(&cx) && (-150.0..=-30.0).contains(&cz) {
        return true;
    }
    // Course C: High-Speed Rough-Road Handling Circuit (X in [-10, +390], Z in [+250, +450])
    if (-10.0..=390.0).contains(&cx) && (250.0..=450.0).contains(&cz) {
        return true;
    }
    // 10% and 30% auxiliary hills: X in [370, 480], Z in [-110, +90]
    if (370.0..=480.0).contains(&cx) && (-110.0..=90.0).contains(&cz) {
        return true;
    }
    false
}

/// Tiles an axis-aligned flat rectangle `[x0, x1] x [z0, z1]` at height `y` with `<= 10 m` cells.
#[allow(clippy::too_many_arguments)]
fn push_flat_rect(
    quads: &mut Vec<ProvingGroundQuad>,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y: f32,
    color: [u8; 4],
    surface_id: Option<u32>,
) {
    let step = 10.0f32;
    let mut x = x0;
    while x < x1 - 1e-4 {
        let nx = (x + step).min(x1);
        let mut z = z0;
        while z < z1 - 1e-4 {
            let nz = (z + step).min(z1);
            push_ground_quad(
                quads,
                [x, y, z],
                [nx, y, z],
                [nx, y, nz],
                [x, y, nz],
                color,
                surface_id,
                1,
            );
            z = nz;
        }
        x = nx;
    }
}

/// Course A: Ride & Resonance Straight (`X in [-290, +290], Z in [-470, -430]`).
/// Four parallel `4.5 m` lanes with `80 m` flat west run-up and `80 m` east run-out:
/// - Lane A1 (`Z in [-464.5, -460.0]`): `60 m` haversine pitch train + `120 m` chirp (`8.0 -> 0.6 m`)
/// - Lane A2 (`Z in [-457.0, -452.5]`): `45 m` sym washboard (`0.75 m`) + `45 m` staggered (`1.0 m`)
/// - Lane A3 (`Z in [-449.5, -445.0]`): Watts hump, haversine hump, flat-top speed table, 4 SAE J2730 cleats
/// - Lane A4 (`Z in [-442.0, -437.5]`): `140 m` Belgian pave + `50 m` smooth ABS brake box
fn push_course_a_ride_straight(quads: &mut Vec<ProvingGroundQuad>) {
    let asphalt = [56, 60, 66, 255];
    let shoulder = [46, 50, 56, 255];
    // West (`-290..-210`) & East (`+210..+290`) full-width aprons + shoulders & medians
    push_flat_rect(quads, -290.0, -210.0, -470.0, -430.0, 0.0, asphalt, Some(17));
    push_flat_rect(quads, 210.0, 290.0, -470.0, -430.0, 0.0, asphalt, Some(17));
    push_flat_rect(quads, -210.0, 210.0, -470.0, -464.5, 0.0, shoulder, Some(17));
    push_flat_rect(quads, -210.0, 210.0, -460.0, -457.0, 0.0, shoulder, Some(17));
    push_flat_rect(quads, -210.0, 210.0, -452.5, -449.5, 0.0, shoulder, Some(17));
    push_flat_rect(quads, -210.0, 210.0, -445.0, -442.0, 0.0, shoulder, Some(17));
    push_flat_rect(quads, -210.0, 210.0, -437.5, -430.0, 0.0, shoulder, Some(17));

    // Visual white lane entry markers at x = -210
    for zc in [-462.25f32, -454.75, -447.25, -439.75] {
        push_ground_quad(
            quads,
            [-210.5, 0.015, zc - 2.0],
            [-210.0, 0.015, zc - 2.0],
            [-210.0, 0.015, zc + 2.0],
            [-210.5, 0.015, zc + 2.0],
            [240, 244, 248, 255],
            None,
            1,
        );
    }

    // Lane A1 (`Z in [-464.5, -460.0]`): Pitch Train (`-210..-150`) + Chirp (`-120..0`)
    {
        let (z0, z1) = (-464.5f32, -460.0f32);
        // 10 cycles of lambda=6.0 m, H=0.075 m haversine
        let n_pitch = 120usize; // dx = 0.5 m
        for i in 0..n_pitch {
            let x0 = -210.0 + (i as f32) * 0.5;
            let x1 = x0 + 0.5;
            let h = |x: f32| {
                let u = ((x + 210.0) / 6.0) * (TAU as f32);
                0.0375 * (1.0 - u.cos())
            };
            push_ground_quad(
                quads,
                [x0, h(x0), z0],
                [x1, h(x1), z0],
                [x1, h(x1), z1],
                [x0, h(x0), z1],
                [82, 88, 96, 255],
                Some(17),
                1,
            );
        }
        push_flat_rect(quads, -150.0, -120.0, z0, z1, 0.0, asphalt, Some(17));
        // 120 m linear frequency chirp: lambda sweeps 8.0 m -> 0.6 m, A_pp = 0.030 m
        // Taper amplitude in/out on the first & last 2.0 m so ends sit flush at y = 0.
        let mut x = -120.0f32;
        let mut phase = 0.0f64;
        while x < -1e-4 {
            let progress = ((x + 120.0) / 120.0).clamp(0.0, 1.0);
            let lam = 8.0 - 7.4 * progress;
            let dx = (lam / 8.0).clamp(0.075, 0.4).min(-x);
            let x1 = (x + dx).min(0.0);
            let mid_progress = ((0.5 * (x + x1) + 120.0) / 120.0).clamp(0.0, 1.0);
            let lam_mid = f64::from(8.0 - 7.4 * mid_progress);
            let dphi = TAU * f64::from(x1 - x) / lam_mid;
            let next_phase = phase + dphi;
            let env0 = (((x + 120.0) / 2.0).clamp(0.0, 1.0)) * (((-x) / 2.0).clamp(0.0, 1.0));
            let env1 = (((x1 + 120.0) / 2.0).clamp(0.0, 1.0)) * (((-x1) / 2.0).clamp(0.0, 1.0));
            let y0 = 0.015 * env0 * (1.0 - (phase as f32).cos());
            let y1 = 0.015 * env1 * (1.0 - (next_phase as f32).cos());
            push_ground_quad(
                quads,
                [x, y0, z0],
                [x1, y1, z0],
                [x1, y1, z1],
                [x, y0, z1],
                [88, 92, 102, 255],
                Some(17),
                1,
            );
            phase = next_phase;
            x = x1;
        }
        push_flat_rect(quads, 0.0, 210.0, z0, z1, 0.0, asphalt, Some(17));
    }

    // Lane A2 (`Z in [-457.0, -452.5]`): Sym Washboard (`-210..-165`) + Staggered (`-135..-90`)
    {
        let (z0, z1) = (-457.0f32, -452.5f32);
        let zc = 0.5 * (z0 + z1);
        // 45 m symmetric washboard: lambda = 0.75 m, A_pp = 0.030 m, dx = 0.125 m (360 quads)
        for i in 0..360usize {
            let x0 = -210.0 + (i as f32) * 0.125;
            let x1 = x0 + 0.125;
            let h = |x: f32| 0.015 * (1.0 - ((x + 210.0) / 0.75 * (TAU as f32)).cos());
            push_ground_quad(
                quads,
                [x0, h(x0), z0],
                [x1, h(x1), z0],
                [x1, h(x1), z1],
                [x0, h(x0), z1],
                [96, 98, 104, 255],
                Some(17),
                1,
            );
        }
        push_flat_rect(quads, -165.0, -135.0, z0, z1, 0.0, asphalt, Some(17));
        // 45 m staggered 180-deg L/R washboard: lambda = 1.0 m, A_pp = 0.035 m, dx = 0.125 m
        for i in 0..360usize {
            let x0 = -135.0 + (i as f32) * 0.125;
            let x1 = x0 + 0.125;
            let ramp = |x: f32| {
                let d_in = ((x + 135.0) / 1.0).clamp(0.0, 1.0);
                let d_out = ((-90.0 - x) / 1.0).clamp(0.0, 1.0);
                d_in * d_out
            };
            let hl = |x: f32| 0.0175 * ramp(x) * (1.0 - ((x + 135.0) * (TAU as f32)).cos());
            let hr = |x: f32| 0.0175 * ramp(x) * (1.0 + ((x + 135.0) * (TAU as f32)).cos());
            push_ground_quad(
                quads,
                [x0, hl(x0), z0],
                [x1, hl(x1), z0],
                [x1, hl(x1), zc],
                [x0, hl(x0), zc],
                [106, 98, 92, 255],
                Some(17),
                1,
            );
            push_ground_quad(
                quads,
                [x0, hr(x0), zc],
                [x1, hr(x1), zc],
                [x1, hr(x1), z1],
                [x0, hr(x0), z1],
                [92, 100, 108, 255],
                Some(17),
                1,
            );
        }
        push_flat_rect(quads, -90.0, 210.0, z0, z1, 0.0, asphalt, Some(17));
    }

    // Lane A3 (`Z in [-449.5, -445.0]`): Watts Hump, Haversine Hump, Speed Table, 4 SAE J2730 Cleats
    {
        let (z0, z1) = (-449.5f32, -445.0f32);
        let mut cursor = -210.0f32;
        let emit_profile = |quads: &mut Vec<ProvingGroundQuad>,
                            x_start: f32,
                            len: f32,
                            steps: usize,
                            col: [u8; 4],
                            f: &dyn Fn(f32) -> f32| {
            let dx = len / (steps as f32);
            for s in 0..steps {
                let u0 = (s as f32) / (steps as f32);
                let u1 = ((s + 1) as f32) / (steps as f32);
                let xa = x_start + (s as f32) * dx;
                let xb = xa + dx;
                let y0 = f(u0);
                let y1 = f(u1);
                push_ground_quad(
                    quads,
                    [xa, y0, z0],
                    [xb, y1, z0],
                    [xb, y1, z1],
                    [xa, y0, z1],
                    col,
                    Some(18),
                    1,
                );
            }
        };

        // 1) Watts parabolic hump: x = -195 .. -191.3 (L = 3.7 m, H = 0.075 m)
        push_flat_rect(quads, cursor, -195.0, z0, z1, 0.0, asphalt, Some(17));
        emit_profile(quads, -195.0, 3.7, 16, [224, 178, 56, 255], &|u| {
            let d = 2.0 * u - 1.0;
            0.075 * (1.0 - d * d).max(0.0)
        });
        cursor = -191.3;

        // 2) Sinusoidal (haversine) hump: x = -165 .. -161.3 (L = 3.7 m, H = 0.075 m)
        push_flat_rect(quads, cursor, -165.0, z0, z1, 0.0, asphalt, Some(17));
        emit_profile(quads, -165.0, 3.7, 16, [212, 134, 48, 255], &|u| {
            0.0375 * (1.0 - (TAU as f32 * u).cos())
        });
        cursor = -161.3;

        // 3) Flat-top speed table: x = -135 .. -128.3 (L = 6.7 m: 1.83 m ramps + 3.04 m plateau, H = 0.090 m)
        push_flat_rect(quads, cursor, -135.0, z0, z1, 0.0, asphalt, Some(17));
        emit_profile(quads, -135.0, 6.7, 24, [198, 198, 184, 255], &|u| {
            let x = u * 6.7;
            if x < 1.83 {
                0.045 * (1.0 - (std::f32::consts::PI * x / 1.83).cos())
            } else if x <= 4.87 {
                0.090
            } else {
                let r = ((6.7 - x) / 1.83).clamp(0.0, 1.0);
                0.045 * (1.0 - (std::f32::consts::PI * r).cos())
            }
        });
        cursor = -128.3;

        // 4) 4 SAE J2730 20 mm cleats: two 90-deg at -95, -75 and two 45-deg oblique at -55, -35
        for &cx in &[-95.0f32, -75.0] {
            push_flat_rect(quads, cursor, cx - 0.15, z0, z1, 0.0, asphalt, Some(17));
            push_ground_quad(quads, [cx - 0.15, 0.0, z0], [cx - 0.05, 0.020, z0], [cx - 0.05, 0.020, z1], [cx - 0.15, 0.0, z1], [230, 232, 236, 255], Some(18), 1);
            push_ground_quad(quads, [cx - 0.05, 0.020, z0], [cx + 0.05, 0.020, z0], [cx + 0.05, 0.020, z1], [cx - 0.05, 0.020, z1], [230, 232, 236, 255], Some(18), 1);
            push_ground_quad(quads, [cx + 0.05, 0.020, z0], [cx + 0.15, 0.0, z0], [cx + 0.15, 0.0, z1], [cx + 0.05, 0.020, z1], [230, 232, 236, 255], Some(18), 1);
            cursor = cx + 0.15;
        }
        for &cx in &[-55.0f32, -35.0] {
            let half_x = 2.5f32;
            push_flat_rect(quads, cursor, cx - half_x, z0, z1, 0.0, asphalt, Some(17));
            let nx = 40usize;
            let nz = 12usize;
            let dx = (2.0 * half_x) / (nx as f32);
            let dz = (z1 - z0) / (nz as f32);
            let zc = 0.5 * (z0 + z1);
            let h_oblique = |x: f32, z: f32| -> f32 {
                let d = ((x - cx) - 0.8 * (z - zc)).abs();
                if d < 0.06 {
                    0.020
                } else if d < 0.22 {
                    0.020 * (1.0 - (d - 0.06) / 0.16)
                } else {
                    0.0
                }
            };
            for ix in 0..nx {
                let xa = (cx - half_x) + (ix as f32) * dx;
                let xb = xa + dx;
                for iz in 0..nz {
                    let za = z0 + (iz as f32) * dz;
                    let zb = za + dz;
                    let y00 = h_oblique(xa, za);
                    let y10 = h_oblique(xb, za);
                    let y11 = h_oblique(xb, zb);
                    let y01 = h_oblique(xa, zb);
                    let col = if y00 > 0.002 || y10 > 0.002 || y11 > 0.002 || y01 > 0.002 {
                        [230, 232, 236, 255]
                    } else {
                        asphalt
                    };
                    let surf = if y00 > 0.002 || y10 > 0.002 || y11 > 0.002 || y01 > 0.002 {
                        Some(18)
                    } else {
                        Some(17)
                    };
                    push_ground_quad(quads, [xa, y00, za], [xb, y10, za], [xb, y11, zb], [xa, y01, zb], col, surf, 1);
                }
            }
            cursor = cx + half_x;
        }
        push_flat_rect(quads, cursor, 210.0, z0, z1, 0.0, asphalt, Some(17));
    }

    // Lane A4 (`Z in [-442.0, -437.5]`): 140 m Belgian Pave (id=1 + ISO 8608 Class E/F physics overlay) + 50 m Brake Box
    {
        let (z0, z1) = (-442.0f32, -437.5f32);
        let zc = 0.5 * (z0 + z1);
        for i in 0..70usize {
            let x0 = -210.0 + (i as f32) * 2.0;
            let x1 = x0 + 2.0;
            let c_a = if i % 2 == 0 { [116, 108, 98, 255] } else { [98, 90, 82, 255] };
            let c_b = if i % 2 == 0 { [98, 90, 82, 255] } else { [116, 108, 98, 255] };
            push_ground_quad(quads, [x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, zc], [x0, 0.0, zc], c_a, Some(1), 1);
            push_ground_quad(quads, [x0, 0.0, zc], [x1, 0.0, zc], [x1, 0.0, z1], [x0, 0.0, z1], c_b, Some(1), 1);
        }
        // Brake line marker at x = -70
        push_ground_quad(quads, [-70.3, 0.015, z0], [-69.7, 0.015, z0], [-69.7, 0.015, z1], [-70.3, 0.015, z1], [238, 68, 68, 255], None, 1);
        push_flat_rect(quads, -70.0, 210.0, z0, z1, 0.0, asphalt, Some(17));
    }
}

/// Course B: Low-Speed Articulation & Impact Loop (`X in [-350, -170], Z in [-150, -30]`).
/// Contains North 45 m Twist Ditch (H = 0.160 m, lambda = 4.5 m), West alternating 25 mm cleats,
/// South 25/100 mm square-edge potholes + 125 mm 90/45 deg kerb slab, and clean flat surrounding infill.
fn push_course_b_articulation_loop(quads: &mut Vec<ProvingGroundQuad>) {
    let apron = [62, 66, 72, 255];
    let lane = [52, 56, 62, 255];

    // Watertight flat apron around the 3 obstacle strips so the full [-350, -170] x [-150, -30] zone has zero holes:
    push_flat_rect(quads, -350.0, -170.0, -40.0, -30.0, 0.0, apron, Some(17)); // north margin
    push_flat_rect(quads, -205.0, -170.0, -45.0, -40.0, 0.0, lane, Some(17));  // twist-ditch east run-in
    push_flat_rect(quads, -350.0, -250.0, -45.0, -40.0, 0.0, lane, Some(17));  // twist-ditch west run-out
    push_flat_rect(quads, -338.0, -170.0, -129.0, -45.0, 0.0, apron, Some(17)); // central courtyard infill
    push_flat_rect(quads, -350.0, -345.0, -129.0, -45.0, 0.0, lane, Some(17)); // west shoulder
    push_flat_rect(quads, -350.0, -170.0, -150.0, -136.0, 0.0, apron, Some(17)); // south margin
    push_flat_rect(quads, -350.0, -320.0, -136.0, -129.0, 0.0, lane, Some(17)); // south-west corner
    push_flat_rect(quads, -205.0, -170.0, -136.0, -129.0, 0.0, lane, Some(17)); // south-east corner

    // 1) North Twist Ditch (`X in [-250, -205], Z in [-45.0, -40.0]`): 10 cycles @ lambda=4.5 m, H=0.160 m
    // Split down centerline Z = -42.5 with 180-deg L/R phase offset and smooth ends at x = -205, -250.
    {
        let (z0, zc, z1) = (-45.0f32, -42.5f32, -40.0f32);
        for i in 0..100usize {
            let x0 = -250.0 + (i as f32) * 0.45;
            let x1 = x0 + 0.45;
            let env = |x: f32| (((x + 250.0) / 1.5).clamp(0.0, 1.0)) * (((-205.0 - x) / 1.5).clamp(0.0, 1.0));
            let hl = |x: f32| 0.080 * env(x) * (1.0 - (((x + 250.0) / 4.5) * (TAU as f32)).cos());
            let hr = |x: f32| 0.080 * env(x) * (1.0 + (((x + 250.0) / 4.5) * (TAU as f32)).cos());
            push_ground_quad(quads, [x0, hl(x0), z0], [x1, hl(x1), z0], [x1, hl(x1), zc], [x0, hl(x0), zc], [104, 94, 82, 255], Some(18), 1);
            push_ground_quad(quads, [x0, hr(x0), zc], [x1, hr(x1), zc], [x1, hr(x1), z1], [x0, hr(x0), z1], [86, 94, 102, 255], Some(18), 1);
        }
    }

    // 2) West Asymmetric Single-Wheel Cleats (`X in [-345.0, -338.0], Z in [-129.0, -45.0]`)
    {
        let (x0, xc, x1) = (-345.0f32, -341.5f32, -338.0f32);
        let cleats = [(-62.0f32, true), (-77.0, false), (-92.0, true), (-107.0, false)];
        let mut cur_z = -45.0f32;
        for (cz, left_side) in cleats {
            push_flat_rect(quads, x0, x1, cz + 0.25, cur_z, 0.0, lane, Some(17));
            let (ax0, ax1, bx0, bx1) = if left_side { (xc, x1, x0, xc) } else { (x0, xc, xc, x1) };
            // Flat opposing half
            push_ground_quad(quads, [bx0, 0.0, cz - 0.25], [bx1, 0.0, cz - 0.25], [bx1, 0.0, cz + 0.25], [bx0, 0.0, cz + 0.25], lane, Some(17), 1);
            // 25 mm flat-topped trapezoidal bump half
            push_ground_quad(quads, [ax0, 0.025, cz + 0.08], [ax1, 0.025, cz + 0.08], [ax1, 0.0, cz + 0.25], [ax0, 0.0, cz + 0.25], [220, 176, 62, 255], Some(18), 1);
            push_ground_quad(quads, [ax0, 0.025, cz - 0.08], [ax1, 0.025, cz - 0.08], [ax1, 0.025, cz + 0.08], [ax0, 0.025, cz + 0.08], [220, 176, 62, 255], Some(18), 1);
            push_ground_quad(quads, [ax0, 0.0, cz - 0.25], [ax1, 0.0, cz - 0.25], [ax1, 0.025, cz - 0.08], [ax0, 0.025, cz - 0.08], [220, 176, 62, 255], Some(18), 1);
            cur_z = cz - 0.25;
        }
        push_flat_rect(quads, x0, x1, -129.0, cur_z, 0.0, lane, Some(17));
    }

    // 3) South Potholes & Kerb Island (`X in [-320.0, -205.0], Z in [-136.0, -129.0]`)
    {
        let (z0, z1) = (-136.0f32, -129.0f32);
        let mut cursor = -320.0f32;
        // Three single-wheel potholes (two 25 mm at x=-305, -285 and one 100 mm misuse pothole at x=-265)
        for (px, pz0, pz1, depth) in [
            (-305.0f32, -131.6f32, -130.9f32, 0.025f32),
            (-285.0, -134.1, -133.4, 0.025),
            (-265.0, -131.6, -130.9, 0.100),
        ] {
            push_flat_rect(quads, cursor, px, z0, z1, 0.0, lane, Some(17));
            let px1 = px + 0.80;
            push_ground_quad(quads, [px, 0.0, z0], [px1, 0.0, z0], [px1, 0.0, pz0], [px, 0.0, pz0], lane, Some(17), 1);
            push_ground_quad(quads, [px, 0.0, pz1], [px1, 0.0, pz1], [px1, 0.0, z1], [px, 0.0, z1], lane, Some(17), 1);
            // Pothole recessed floor + sloped/stepped entry/exit lips
            let rim = 0.06f32;
            push_ground_quad(quads, [px, 0.0, pz0], [px + rim, -depth, pz0], [px + rim, -depth, pz1], [px, 0.0, pz1], [86, 48, 44, 255], Some(9), 1);
            push_ground_quad(quads, [px + rim, -depth, pz0], [px1 - rim, -depth, pz0], [px1 - rim, -depth, pz1], [px + rim, -depth, pz1], [44, 38, 36, 255], Some(9), 1);
            push_ground_quad(quads, [px1 - rim, -depth, pz0], [px1, 0.0, pz0], [px1, 0.0, pz1], [px1 - rim, -depth, pz1], [86, 48, 44, 255], Some(9), 1);
            cursor = px1;
        }
        // Raised 125 mm kerb slab (`X in [-240, -220], Z in [-134.0, -130.5]`): 90-deg west entry, 45-deg east ramp
        push_flat_rect(quads, cursor, -240.0, z0, z1, 0.0, lane, Some(17));
        push_ground_quad(quads, [-240.0, 0.0, z0], [-216.0, 0.0, z0], [-216.0, 0.0, -134.0], [-240.0, 0.0, -134.0], lane, Some(17), 1);
        push_ground_quad(quads, [-240.0, 0.0, -130.5], [-216.0, 0.0, -130.5], [-216.0, 0.0, z1], [-240.0, 0.0, z1], lane, Some(17), 1);
        // 90-deg steep climb (0.08 m ramp -> 0.125 m plateau) + 45-deg oblique exit
        push_ground_quad(quads, [-240.0, 0.0, -134.0], [-239.9, 0.125, -134.0], [-239.9, 0.125, -130.5], [-240.0, 0.0, -130.5], [204, 206, 210, 255], Some(21), 1);
        push_flat_rect(quads, -239.9, -220.0, -134.0, -130.5, 0.125, [188, 192, 198, 255], Some(21));
        push_ground_quad(quads, [-220.0, 0.125, -134.0], [-219.9, 0.0, -134.0], [-216.0, 0.0, -130.5], [-220.0, 0.125, -130.5], [204, 206, 210, 255], Some(21), 1);
        push_ground_quad(quads, [-219.9, 0.0, -134.0], [-216.0, 0.0, -134.0], [-216.0, 0.0, -130.5], [-216.0, 0.0, -130.5], lane, Some(17), 1);
        push_flat_rect(quads, -216.0, -205.0, z0, z1, 0.0, lane, Some(17));
    }
}

/// Course C: High-Speed Rough-Road Handling Circuit (`X in [-10, +390], Z in [+250, +450]`).
/// South straight (`Z ~ 270`), East R=45 m Turn 1 w/ radial apex chatter, North off-camber rough S-bend,
/// and West 50 m washboard braking zone into Turn 2 (`X ~ 15`). Watertight infill fills the rectangle.
fn push_course_c_rough_handling(quads: &mut Vec<ProvingGroundQuad>) {
    let apron = [62, 66, 72, 255];
    let road = [52, 56, 62, 255];

    // Perimeter infill borders around active strips (`[-10, 390] x [250, 450]`)
    push_flat_rect(quads, -10.0, 390.0, 250.0, 265.0, 0.0, apron, Some(17));
    push_flat_rect(quads, -10.0, 390.0, 435.0, 450.0, 0.0, apron, Some(17));
    push_flat_rect(quads, -10.0, 10.0, 265.0, 435.0, 0.0, apron, Some(17));
    push_flat_rect(quads, 370.0, 390.0, 265.0, 435.0, 0.0, apron, Some(17));
    // Inner courtyard (`X in [20, 315], Z in [275, 420]`) + West return lane outside washboard
    push_flat_rect(quads, 20.0, 315.0, 275.0, 420.0, 0.0, apron, Some(17));
    push_flat_rect(quads, 20.0, 315.0, 265.0, 275.0, 0.0, road, Some(17));
    push_flat_rect(quads, 10.0, 20.0, 265.0, 275.0, 0.0, road, Some(17));
    push_flat_rect(quads, 10.0, 20.0, 375.0, 435.0, 0.0, road, Some(17));
    push_flat_rect(quads, 10.0, 20.0, 275.0, 325.0, 0.0, road, Some(17));
    push_flat_rect(quads, 20.0, 60.0, 420.0, 435.0, 0.0, road, Some(17));
    push_flat_rect(quads, 270.0, 315.0, 420.0, 435.0, 0.0, road, Some(17));

    // 1) West 50 m Washboard Braking Zone (`X in [10, 20], Z in [325, 375]` heading -Z)
    // lambda = 0.75 m, A_pp = 0.025 m, dz = 0.125 m (400 quads)
    for i in 0..400usize {
        let z0 = 325.0 + (i as f32) * 0.125;
        let z1 = z0 + 0.125;
        let env = |z: f32| (((z - 325.0) / 1.0).clamp(0.0, 1.0)) * (((375.0 - z) / 1.0).clamp(0.0, 1.0));
        let h = |z: f32| 0.0125 * env(z) * (1.0 - (((z - 325.0) / 0.75) * (TAU as f32)).cos());
        push_ground_quad(quads, [10.0, h(z0), z0], [20.0, h(z0), z0], [20.0, h(z1), z1], [10.0, h(z1), z1], [96, 98, 106, 255], Some(17), 1);
    }

    // 2) North Crested & 4% Off-Camber Rough S-Bend (`X in [60, 270], Z in [420, 435]`, id=1 cobblestone)
    // Crest waves (lambda=14.0 m, H=0.120 m) + 4% adverse cross-slope on the inner edge
    for i in 0..210usize {
        let x0 = 60.0 + (i as f32);
        let x1 = x0 + 1.0;
        let env = |x: f32| (((x - 60.0) / 6.0).clamp(0.0, 1.0)) * (((270.0 - x) / 6.0).clamp(0.0, 1.0));
        let crest = |x: f32| 0.060 * env(x) * (1.0 - (((x - 60.0) / 14.0) * (TAU as f32)).cos());
        let camber = |x: f32| 0.30 * env(x) * (((x - 60.0) / 35.0) * (TAU as f32)).sin().abs();
        let y0_in = crest(x0);
        let y0_out = crest(x0) + camber(x0);
        let y1_in = crest(x1);
        let y1_out = crest(x1) + camber(x1);
        let col = if (i / 2) % 2 == 0 { [108, 102, 94, 255] } else { [92, 86, 80, 255] };
        push_ground_quad(quads, [x0, y0_in, 420.0], [x1, y1_in, 420.0], [x1, y1_out, 435.0], [x0, y0_out, 435.0], col, Some(1), 1);
    }

    // 3) East Turn 1 Chatter Apron (`X in [315, 370], Z in [265, 435]`) with radial chatter waves on inner half
    {
        let mut z = 265.0f32;
        while z < 435.0 - 1e-4 {
            let dz = if (295.0..=405.0).contains(&z) { 0.40f32 } else { 5.0 };
            let nz = (z + dz).min(435.0);
            let env = |zv: f32| (((zv - 295.0) / 2.0).clamp(0.0, 1.0)) * (((405.0 - zv) / 2.0).clamp(0.0, 1.0));
            let ch = |zv: f32| 0.010 * env(zv) * (1.0 - (((zv - 295.0) / 0.80) * (TAU as f32)).cos());
            // Outer lane (`342.5..370`) flat; inner apex lane (`315..342.5`) chatter-rippled at R_apex
            push_ground_quad(quads, [315.0, ch(z), z], [328.75, ch(z), z], [328.75, ch(nz), nz], [315.0, ch(nz), nz], [88, 92, 98, 255], Some(17), 1);
            push_ground_quad(quads, [328.75, ch(z), z], [342.5, ch(z), z], [342.5, ch(nz), nz], [328.75, ch(nz), nz], [88, 92, 98, 255], Some(17), 1);
            push_ground_quad(quads, [342.5, 0.0, z], [356.25, 0.0, z], [356.25, 0.0, nz], [342.5, 0.0, nz], road, Some(17), 1);
            push_ground_quad(quads, [356.25, 0.0, z], [370.0, 0.0, z], [370.0, 0.0, nz], [356.25, 0.0, nz], road, Some(17), 1);
            z = nz;
        }
    }
}

/// 3D Metric Calibration Bay centered at `(-175.0, -390.0)` + 450 m Distance-Marked Launch Straight
/// (`X in [-210, +290], Z in [-410, -370]`). Non-colliding visual rulers allow exact 1:1 visual checks
/// of length, width, height, track width, wheelbase, ground clearance, and 50/100/200/402.3 m acceleration.
fn push_calibration_bay_and_straight(quads: &mut Vec<ProvingGroundQuad>) {
    let asphalt = [54, 58, 64, 255];
    push_flat_rect(quads, -210.0, 290.0, -410.0, -370.0, 0.0, asphalt, Some(17));

    let (bx, bz) = (-175.0f32, -390.0f32);

    // 1) Calibration bay floor metric grid (`X in [bx-3.5 .. bx+3.5]`, `Z in [bz-2.5 .. bz+2.5]`)
    for i in -7..=7 {
        let off = (i as f32) * 0.5;
        let is_major = i % 2 == 0;
        let hw = if i == 0 { 0.035f32 } else if is_major { 0.025 } else { 0.012 };
        let col = if i == 0 {
            [250, 204, 21, 255]
        } else if is_major {
            [226, 232, 240, 255]
        } else {
            [110, 122, 136, 255]
        };
        push_ground_quad(
            quads,
            [bx + off - hw, 0.012, bz - 2.5],
            [bx + off + hw, 0.012, bz - 2.5],
            [bx + off + hw, 0.012, bz + 2.5],
            [bx + off - hw, 0.012, bz + 2.5],
            col,
            None,
            1,
        );
    }
    for j in -5..=5 {
        let off = (j as f32) * 0.5;
        let is_major = j % 2 == 0;
        let hw = if j == 0 { 0.035f32 } else if is_major { 0.025 } else { 0.012 };
        let col = if j == 0 {
            [56, 189, 248, 255]
        } else if is_major {
            [226, 232, 240, 255]
        } else {
            [110, 122, 136, 255]
        };
        push_ground_quad(
            quads,
            [bx - 3.5, 0.013, bz + off - hw],
            [bx + 3.5, 0.013, bz + off - hw],
            [bx + 3.5, 0.013, bz + off + hw],
            [bx - 3.5, 0.013, bz + off + hw],
            col,
            None,
            1,
        );
    }

    // 2) Side-profile height & length ruler wall behind car at Z = -393.5 (non-colliding)
    // 8 bands of 0.25 m height up to 2.00 m, with bright contrast at 0.5 m / 1.0 m / 1.5 m / 2.0 m
    let wall_z = bz - 3.5;
    for band in 0..8 {
        let y0 = (band as f32) * 0.25;
        let col = match band {
            0 => [44, 48, 56, 255],
            1 => [234, 179, 8, 255],  // top edge = 0.50 m
            2 => [52, 58, 68, 255],
            3 => [239, 68, 68, 255],  // top edge = 1.00 m
            4 => [44, 48, 56, 255],
            5 => [56, 189, 248, 255], // top edge = 1.50 m
            6 => [52, 58, 68, 255],
            _ => [248, 250, 252, 255], // top edge = 2.00 m
        };
        push_wall_quad(
            quads,
            [bx - 4.0, y0, wall_z],
            [bx + 4.0, y0, wall_z],
            0.25,
            col,
            false,
        );
    }
    // Vertical 0.5 m & 1.0 m length ruler posts in front of backdrop wall (`Z = wall_z + 0.05`)
    for i in -6..=6 {
        let px = bx + (i as f32) * 0.5;
        let col = if i == 0 {
            [250, 204, 21, 255]
        } else if i % 2 == 0 {
            [248, 250, 252, 255]
        } else {
            [148, 163, 184, 255]
        };
        let half = if i % 2 == 0 { 0.025f32 } else { 0.012 };
        push_wall_quad(
            quads,
            [px - half, 0.0, wall_z + 0.04],
            [px + half, 0.0, wall_z + 0.04],
            2.05,
            col,
            false,
        );
    }

    // 3) Rear width & height gate for front-elevation view (`X = bx - 4.5`, non-colliding)
    // Brackets ±1.0 m (2.0 m car width reference) and ±1.25 m (2.5 m wide gate)
    let gate_x = bx - 4.5;
    for &(z_off, col_a, col_b) in &[
        (-1.0f32, [239, 68, 68, 255], [248, 250, 252, 255]),
        (1.0f32, [239, 68, 68, 255], [248, 250, 252, 255]),
        (-1.25f32, [56, 189, 248, 255], [30, 41, 59, 255]),
        (1.25f32, [56, 189, 248, 255], [30, 41, 59, 255]),
    ] {
        for b in 0..4 {
            let col = if b % 2 == 0 { col_a } else { col_b };
            push_box_prop(quads, gate_x, (b as f32) * 0.5, bz + z_off, 0.04, 0.5, 0.04, col, false);
        }
    }
    // Crossbars at 1.0 m, 1.5 m, and 2.0 m on the rear width gate
    for &(y_bar, col) in &[(1.0f32, [239, 68, 68, 255]), (1.5, [56, 189, 248, 255]), (2.0, [248, 250, 252, 255])] {
        push_box_prop(quads, gate_x, y_bar, bz, 0.03, 0.04, 1.25, col, false);
    }

    // 4) 450 m Distance-Marked Straight from X = -175 (0 m) to +275 (450 m)
    for &(dist_m, hw, col) in &[
        (0.0f32, 0.12f32, [250, 204, 21, 255]),
        (10.0, 0.08, [148, 163, 184, 255]),
        (25.0, 0.08, [148, 163, 184, 255]),
        (50.0, 0.14, [248, 250, 252, 255]),
        (100.0, 0.18, [56, 189, 248, 255]),
        (150.0, 0.14, [248, 250, 252, 255]),
        (200.0, 0.18, [56, 189, 248, 255]),
        (250.0, 0.14, [248, 250, 252, 255]),
        (300.0, 0.18, [56, 189, 248, 255]),
        (350.0, 0.14, [248, 250, 252, 255]),
        (400.0, 0.14, [248, 250, 252, 255]),
        (402.336, 0.25, [239, 68, 68, 255]),
    ] {
        let mx = bx + dist_m;
        push_ground_quad(
            quads,
            [mx - hw, 0.014, bz - 6.0],
            [mx + hw, 0.014, bz - 6.0],
            [mx + hw, 0.014, bz + 6.0],
            [mx - hw, 0.014, bz + 6.0],
            col,
            None,
            1,
        );
        if dist_m >= 49.0 {
            push_box_prop(quads, mx, 0.0, bz - 6.8, 0.15, 1.8, 0.15, col, false);
            push_box_prop(quads, mx, 0.0, bz + 6.8, 0.15, 1.8, 0.15, col, false);
        }
    }
}

/// Builds the complete Proving Ground geometry (all 11 M2 perimeter zones + 11 interior zones,
/// bounded within 25 m quad sizes so every triangle passes `WorldCollider`'s 40-cell limit).
pub fn build_proving_ground_geometry() -> ProvingGroundGeometry {
    let mut quads = Vec::with_capacity(6000);
    let mut lamps = Vec::with_capacity(64);

    // 1. Interior flat apron [-490, +490] x [-490, +490] tiled at 20 m x 20 m (zero overlap!)
    let step = 20.0f32;
    let mut gx = -490.0f32;
    while gx < 490.0 {
        let x1 = (gx + step).min(490.0);
        let mut gz = -490.0f32;
        while gz < 490.0 {
            let z1 = (gz + step).min(490.0);
            if !overlaps_special_zone(gx, x1, gz, z1) {
                let checker = (((gx / step) as i32 + (gz / step) as i32) & 1) == 0;
                let col = if checker {
                    [58, 62, 68, 255]
                } else {
                    [52, 56, 62, 255]
                };
                push_ground_quad(
                    &mut quads,
                    [gx, 0.0, gz],
                    [x1, 0.0, gz],
                    [x1, 0.0, z1],
                    [gx, 0.0, z1],
                    col,
                    Some(17), // road asphalt
                    1,
                );
            }
            gz = z1;
        }
        gx = x1;
    }

    // 2. Perimeter 320-station track loop (hosting all 11 M2 scenarios)
    // Station rings stay outside |x|,|z| >= 490 on straights except hw overlap cleanly raised 0.02 m
    // above apron where flat, with dedicated Split-Mu / Pavé / Kerb / Drop-off / Water surfaces.
    for i in 0..TRACK_N {
        let j = (i + 1) % TRACK_N;
        let (x0, z0, a0) = loop_station_pose(i);
        let (x1, z1, a1) = loop_station_pose(j);
        let y0 = perimeter_elevation_m(i) as f32;
        let y1 = perimeter_elevation_m(j) as f32;

        // Apply -6 degree off-camber banking on West straight chicane (i in 260..280)
        let bank_0 = if (260..=280).contains(&i) { -0.105f32 } else { 0.0 };
        let bank_1 = if (260..=280).contains(&j) { -0.105f32 } else { 0.0 };

        let r0 = [(-a0.sin()) as f32, 0.0, a0.cos() as f32];
        let r1 = [(-a1.sin()) as f32, 0.0, a1.cos() as f32];
        let hw = TRACK_HALF_W_M as f32;
        let y_lift = if y0 == 0.0 && y1 == 0.0 { 0.02f32 } else { 0.0 };

        // Left & Right halves split cleanly so Split-Mu (s=66..76) and 76mm Drop-off (s=188..198) work!
        let (l_surf, l_col, l_dy) = if (66..=76).contains(&i) {
            (10u32, [175, 222, 245, 255], 0.0f32) // ice/wet basalt left half
        } else if (188..=198).contains(&i) {
            (17u32, [60, 64, 70, 255], 0.076f32) // +76 mm elevated road left half
        } else if (46..=51).contains(&i) {
            (1u32, [108, 102, 95, 255], 0.0f32) // Belgian pave
        } else if (58..=63).contains(&i) {
            (18u32, [82, 80, 74, 255], 0.015 * ((i as f32) * 1.9).sin()) // Washboard
        } else if (211..=223).contains(&i) {
            (26u32, [28, 138, 198, 255], 0.0f32) // 8 mm standing water trough
        } else if (125..=145).contains(&i) || (224..=236).contains(&i) {
            (7u32, [50, 54, 60, 255], 0.0f32) // high-grip freeway
        } else {
            (17u32, [58, 61, 66, 255], 0.0f32)
        };

        let (r_surf, r_col, r_dy) = if (66..=76).contains(&i) {
            (17u32, [54, 57, 62, 255], 0.0f32) // dry asphalt right half
        } else if (188..=198).contains(&i) {
            (9u32, [132, 122, 102, 255], 0.0f32) // gravel shoulder 76 mm lower
        } else if (46..=51).contains(&i) {
            (1u32, [108, 102, 95, 255], 0.0f32)
        } else if (58..=63).contains(&i) {
            (18u32, [82, 80, 74, 255], 0.015 * ((i as f32) * 1.9).sin())
        } else if (211..=223).contains(&i) {
            (26u32, [28, 138, 198, 255], 0.0f32)
        } else if (125..=145).contains(&i) || (224..=236).contains(&i) {
            (7u32, [50, 54, 60, 255], 0.0f32)
        } else {
            (17u32, [58, 61, 66, 255], 0.0f32)
        };

        let c0 = [x0 as f32, y0 + y_lift, z0 as f32];
        let c1 = [x1 as f32, y1 + y_lift, z1 as f32];
        let edge_l0 = [
            c0[0] - r0[0] * hw,
            c0[1] + l_dy - bank_0 * hw,
            c0[2] - r0[2] * hw,
        ];
        let mid_l0 = [c0[0], c0[1] + l_dy, c0[2]];
        let mid_r0 = [c0[0], c0[1] + r_dy, c0[2]];
        let edge_r0 = [
            c0[0] + r0[0] * hw,
            c0[1] + r_dy + bank_0 * hw,
            c0[2] + r0[2] * hw,
        ];

        let edge_l1 = [
            c1[0] - r1[0] * hw,
            c1[1] + l_dy - bank_1 * hw,
            c1[2] - r1[2] * hw,
        ];
        let mid_l1 = [c1[0], c1[1] + l_dy, c1[2]];
        let mid_r1 = [c1[0], c1[1] + r_dy, c1[2]];
        let edge_r1 = [
            c1[0] + r1[0] * hw,
            c1[1] + r_dy + bank_1 * hw,
            c1[2] + r1[2] * hw,
        ];

        push_ground_quad(&mut quads, edge_l0, mid_l0, mid_l1, edge_l1, l_col, Some(l_surf), 1);
        push_ground_quad(&mut quads, mid_r0, edge_r0, edge_r1, mid_r1, r_col, Some(r_surf), 1);

        // White lane stripes (visual)
        for sgn in [-1.0f32, 1.0f32] {
            let off = sgn * (hw - 0.5);
            let st0 = [c0[0] + r0[0] * off, c0[1] + 0.02 + sgn * bank_0 * hw, c0[2] + r0[2] * off];
            let st1 = [c1[0] + r1[0] * off, c1[1] + 0.02 + sgn * bank_1 * hw, c1[2] + r1[2] * off];
            let st0_in = [st0[0] - sgn * r0[0] * 0.35, st0[1], st0[2] - sgn * r0[2] * 0.35];
            let st1_in = [st1[0] - sgn * r1[0] * 0.35, st1[1], st1[2] - sgn * r1[2] * 0.35];
            push_ground_quad(&mut quads, st0_in, st0, st1, st1_in, [225, 228, 232, 255], None, 1);
        }

        // ISO 3888-2 & Slalom Cones
        if (31..=35).contains(&i) {
            let lat_off = if i % 2 == 0 { 3.5f32 } else { -3.5f32 };
            push_cone(
                &mut quads,
                c0[0] + r0[0] * lat_off,
                c0[1],
                c0[2] + r0[2] * lat_off,
            );
        }
        if (111..=120).contains(&i) {
            let lat_off = if i % 2 == 0 { 2.8f32 } else { -2.8f32 };
            push_cone(
                &mut quads,
                c0[0] + r0[0] * lat_off,
                c0[1],
                c0[2] + r0[2] * lat_off,
            );
        }

        if i % 20 == 0 {
            lamps.push([c0[0] + r0[0] * (hw + 2.0), c0[1] + 6.5, c0[2] + r0[2] * (hw + 2.0)]);
        }
    }

    // 3. 30-deg Barrier Impact Wall at station 94 (East straight heading +Z)
    {
        let (bx, bz, bang) = loop_station_pose(94);
        let dir = bang + std::f64::consts::FRAC_PI_6; // 30 deg oblique wall relative to travel direction
        let (dx, dz) = (dir.cos() as f32, dir.sin() as f32);
        let a = [bx as f32 - dx * 9.0, 0.0, bz as f32 - dz * 9.0];
        let b = [bx as f32 + dx * 9.0, 0.0, bz as f32 + dz * 9.0];
        push_wall_quad(&mut quads, a, b, 1.5, [225, 48, 52, 255], true);
    }

    // 4. Low-speed 120 mm beveled kerb strip at station 171 (North straight heading -X)
    {
        let (kx, kz, _) = loop_station_pose(171);
        let kx = kx as f32;
        let kz = kz as f32;
        // Gentle 35-deg rise approach bevel + flat top (120 mm = 0.12 m) + descent bevel
        push_ground_quad(
            &mut quads,
            [kx + 0.45, 0.02, kz - 14.0],
            [kx + 0.25, 0.14, kz - 14.0],
            [kx + 0.25, 0.14, kz + 14.0],
            [kx + 0.45, 0.02, kz + 14.0],
            [230, 180, 48, 255],
            Some(21), // sidewalk/kerb
            0,
        );
        push_ground_quad(
            &mut quads,
            [kx + 0.25, 0.14, kz - 14.0],
            [kx - 0.25, 0.14, kz - 14.0],
            [kx - 0.25, 0.14, kz + 14.0],
            [kx + 0.25, 0.14, kz + 14.0],
            [230, 180, 48, 255],
            Some(21),
            0,
        );
        push_ground_quad(
            &mut quads,
            [kx - 0.25, 0.14, kz - 14.0],
            [kx - 0.45, 0.02, kz - 14.0],
            [kx - 0.45, 0.02, kz + 14.0],
            [kx - 0.25, 0.14, kz + 14.0],
            [230, 180, 48, 255],
            Some(21),
            0,
        );
    }

    // 5. Interior Zone: Skidpad R=25/40/60 m painted visual rings at (-280, -280)
    for r in [25.0f32, 40.0, 60.0] {
        let segs = 36usize;
        for s in 0..segs {
            let t0 = (s as f32 / segs as f32) * (TAU as f32);
            let t1 = ((s + 1) as f32 / segs as f32) * (TAU as f32);
            let p0 = [-280.0 + r * t0.cos(), 0.025, -280.0 + r * t0.sin()];
            let p1 = [-280.0 + (r + 0.45) * t0.cos(), 0.025, -280.0 + (r + 0.45) * t0.sin()];
            let p2 = [-280.0 + (r + 0.45) * t1.cos(), 0.025, -280.0 + (r + 0.45) * t1.sin()];
            let p3 = [-280.0 + r * t1.cos(), 0.025, -280.0 + r * t1.sin()];
            push_ground_quad(&mut quads, p0, p1, p2, p3, [235, 240, 248, 255], None, 1);
        }
    }

    // 6. Interior Zone: 4-Lane Parabolic Banked Bowl at (-180, +180) (8/15/24/33 deg rings)
    {
        let (bx, bz) = (-180.0f32, 180.0f32);
        let radii = [55.0f32, 77.0, 99.0, 121.0, 145.0];
        let heights = [0.0f32, 3.1, 9.0, 18.8, 34.4];
        let segs = 40usize;
        for band in 0..4 {
            let r_in = radii[band];
            let r_out = radii[band + 1];
            let h_in = heights[band];
            let h_out = heights[band + 1];
            let col = if band % 2 == 0 {
                [64, 68, 74, 255]
            } else {
                [54, 58, 64, 255]
            };
            for s in 0..segs {
                let t0 = (s as f32 / segs as f32) * (TAU as f32);
                let t1 = ((s + 1) as f32 / segs as f32) * (TAU as f32);
                let p0 = [bx + r_in * t0.cos(), h_in, bz + r_in * t0.sin()];
                let p1 = [bx + r_out * t0.cos(), h_out, bz + r_out * t0.sin()];
                let p2 = [bx + r_out * t1.cos(), h_out, bz + r_out * t1.sin()];
                let p3 = [bx + r_in * t1.cos(), h_in, bz + r_in * t1.sin()];
                push_ground_quad(&mut quads, p0, p1, p2, p3, col, Some(7), 1);
            }
        }
        // Exterior vertical skirt wall closing the outer rim down to y = 0.0 m
        let r_out = radii[4];
        let h_out = heights[4];
        for s in 0..segs {
            let t0 = (s as f32 / segs as f32) * (TAU as f32);
            let t1 = ((s + 1) as f32 / segs as f32) * (TAU as f32);
            let a = [bx + r_out * t0.cos(), 0.0, bz + r_out * t0.sin()];
            let b = [bx + r_out * t1.cos(), 0.0, bz + r_out * t1.sin()];
            push_wall_quad(&mut quads, a, b, h_out, [48, 52, 58, 255], true);
        }
    }

    // 7. Interior Zone: 5-Surface Friction Matrix X in [-30, +30], Z in [-290, -190]
    {
        let mats = [
            (17u32, [58, 61, 66, 255]),    // road dry
            (1u32,  [112, 104, 94, 255]),  // cobblestone
            (9u32,  [136, 126, 102, 255]), // gravel
            (8u32,  [64, 118, 58, 255]),   // grass
            (10u32, [175, 222, 245, 255]), // ice
        ];
        for (lane, &(surf_id, col)) in mats.iter().enumerate() {
            let x0 = -32.0 + (lane as f32) * 12.8;
            let x1 = x0 + 12.8;
            for step_z in 0..6 {
                let z0 = -292.0 + (step_z as f32) * 17.333;
                let z1 = z0 + 17.333;
                push_ground_quad(
                    &mut quads,
                    [x0, 0.0, z0],
                    [x1, 0.0, z0],
                    [x1, 0.0, z1],
                    [x0, 0.0, z1],
                    col,
                    Some(surf_id),
                    1,
                );
            }
        }
    }

    // 8. Interior Zone: Wet Basalt / Ceramic Low-Mu Pad (X in [112, 208], Z in [-308, -212])
    {
        let mut x = 112.0f32;
        while x < 208.0 {
            let x1 = (x + 16.0).min(208.0);
            let mut z = -308.0f32;
            while z < -212.0 {
                let z1 = (z + 16.0).min(-212.0);
                push_ground_quad(
                    &mut quads,
                    [x, 0.0, z],
                    [x1, 0.0, z],
                    [x1, 0.0, z1],
                    [x, 0.0, z1],
                    [92, 124, 146, 255],
                    Some(10), // ice/wet ceramic low-mu
                    1,
                );
                z = z1;
            }
            x = x1;
        }
    }

    // 9. Interior Zone: 8 mm Aquaplaning Curve Trough (X in [100, 220], Z in [-190, -110])
    {
        let mut x = 100.0f32;
        while x < 220.0 {
            let x1 = (x + 20.0).min(220.0);
            let mut z = -190.0f32;
            while z < -110.0 {
                let z1 = (z + 20.0).min(-110.0);
                let in_arc = (0.5 * (x + x1) - 160.0).hypot(0.5 * (z + z1) + 150.0) <= 36.0;
                let (surf, col) = if in_arc {
                    (26u32, [28, 138, 198, 255])
                } else {
                    (17u32, [58, 62, 68, 255])
                };
                push_ground_quad(
                    &mut quads,
                    [x, 0.0, z],
                    [x1, 0.0, z],
                    [x1, 0.0, z1],
                    [x, 0.0, z1],
                    col,
                    Some(surf),
                    1,
                );
                z = z1;
            }
            x = x1;
        }
    }

    // 10. Interior Suspension Obstacle Courses (Courses A, B, C — exact 20 m non-overlapping grid zones)
    push_course_a_ride_straight(&mut quads);
    push_course_b_articulation_loop(&mut quads);
    push_course_c_rough_handling(&mut quads);
    push_calibration_bay_and_straight(&mut quads);

    // 11. Interior Zone: 10% and 30% Parallel Gradient Test Hills (X in [370, 480], Z in [-110, +90])
    for (x0, x1, grade) in [(370.0f32, 420.0f32, 0.30f32), (430.0f32, 480.0f32, 0.10f32)] {
        let len_z = 200.0f32;
        let step_z = 20.0f32;
        let mut z = -110.0f32;
        while z < 90.0 {
            let z1 = (z + step_z).min(90.0);
            let u0 = ((z + 110.0) / len_z).clamp(0.0, 1.0);
            let u1 = ((z1 + 110.0) / len_z).clamp(0.0, 1.0);
            let tri = |u: f32| if u <= 0.5 { u * len_z * grade } else { (1.0 - u) * len_z * grade };
            let y0 = tri(u0);
            let y1 = tri(u1);
            push_ground_quad(
                &mut quads,
                [x0, y0, z],
                [x1, y0, z],
                [x1, y1, z1],
                [x0, y1, z1],
                [76, 80, 88, 255],
                Some(17),
                1,
            );
            z = z1;
        }
    }

    // 12. Interior Zone: Bollard / Jersey Barrier Alley at (0, +60..+160)
    for k in 0..5 {
        let z0 = 60.0 + (k as f32) * 20.0;
        let lat = if k % 2 == 0 { -5.0f32 } else { 5.0f32 };
        push_box_prop(
            &mut quads,
            lat,
            0.0,
            z0 + 4.0,
            0.8,
            0.9,
            4.5,
            [204, 206, 210, 255],
            true,
        );
    }

    // 13. Interior Zone: 3-Level Spiral Garage Helix at (+220, +180), R in [22, 34], 3 turns
    {
        let (gx, gz) = (220.0f32, 180.0f32);
        let segs_per_turn = 24usize;
        let total_segs = segs_per_turn * 3;
        let rise_per_seg = 10.5f32 / (total_segs as f32);
        for s in 0..total_segs {
            let t0 = (s as f32 / segs_per_turn as f32) * (TAU as f32);
            let t1 = ((s + 1) as f32 / segs_per_turn as f32) * (TAU as f32);
            let y0 = (s as f32) * rise_per_seg;
            let y1 = ((s + 1) as f32) * rise_per_seg;
            let p0 = [gx + 22.0 * t0.cos(), y0, gz + 22.0 * t0.sin()];
            let p1 = [gx + 34.0 * t0.cos(), y0, gz + 34.0 * t0.sin()];
            let p2 = [gx + 34.0 * t1.cos(), y1, gz + 34.0 * t1.sin()];
            let p3 = [gx + 22.0 * t1.cos(), y1, gz + 22.0 * t1.sin()];
            push_ground_quad(&mut quads, p0, p1, p2, p3, [142, 146, 152, 255], Some(13), 0);
            push_wall_quad(&mut quads, p1, p2, 1.0, [214, 218, 224, 255], true);
        }
    }

    // 14. Outer perimeter walls around +/-560 m
    let wall_seg = 40.0f32;
    let bound = 560.0f32;
    let mut w = -bound;
    while w < bound {
        let w1 = (w + wall_seg).min(bound);
        push_wall_quad(&mut quads, [w, 0.0, -bound], [w1, 0.0, -bound], 2.0, [196, 200, 206, 255], true);
        push_wall_quad(&mut quads, [w1, 0.0, bound], [w, 0.0, bound], 2.0, [196, 200, 206, 255], true);
        push_wall_quad(&mut quads, [-bound, 0.0, w1], [-bound, 0.0, w], 2.0, [196, 200, 206, 255], true);
        push_wall_quad(&mut quads, [bound, 0.0, w], [bound, 0.0, w1], 2.0, [196, 200, 206, 255], true);
        w = w1;
    }

    ProvingGroundGeometry { quads, lamps }
}

pub fn build_proving_ground_collider() -> WorldCollider {
    let geom = build_proving_ground_geometry();
    let mut tris = Vec::with_capacity(geom.quads.len() * 2);
    for q in &geom.quads {
        let Some(surface_id) = q.surface_id else {
            continue;
        };
        let [p0, p1, p2, p3] = q.p;
        for (a, b, c) in [(p0, p1, p2), (p0, p2, p3)] {
            let ux = b[0] - a[0];
            let uy = b[1] - a[1];
            let uz = b[2] - a[2];
            let vx = c[0] - a[0];
            let vy = c[1] - a[1];
            let vz = c[2] - a[2];
            let nx = uy * vz - uz * vy;
            let ny = uz * vx - ux * vz;
            let nz = ux * vy - uy * vx;
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            if len < 1e-6 {
                continue;
            }
            let min_y = a[1].min(b[1]).min(c[1]);
            let max_y = a[1].max(b[1]).max(c[1]);
            tris.push(ColliderTri {
                v0: a,
                v1: b,
                v2: c,
                normal: [nx / len, ny / len, nz / len],
                surface_id,
                min_y,
                max_y,
            });
        }
    }
    WorldCollider::from_triangles("proving-ground".to_string(), tris)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suspension_obstacle_courses_sample_expected_profiles_without_holes() {
        let col = build_proving_ground_collider();

        // Course A: Watts speed hump peak at x = -195 + 1.85 = -193.15, z = -447.25 (~0.075 m)
        let watts = col.sample_ground(-193.15, -447.25, 0.1).expect("watts hump");
        assert!((watts.height_m - 0.075).abs() < 0.008, "watts={}", watts.height_m);

        // Course A: Speed table flat plateau at x = -131.65, z = -447.25 (~0.090 m)
        let table = col.sample_ground(-131.65, -447.25, 0.1).expect("speed table");
        assert!((table.height_m - 0.090).abs() < 0.006, "table={}", table.height_m);

        // Course A: Symmetric washboard peak (~0.030 m at x = -210 + 0.375)
        let wb = col.sample_ground(-209.625, -454.75, 0.1).expect("washboard");
        assert!((wb.height_m - 0.030).abs() < 0.005, "washboard={}", wb.height_m);

        // Course B: Twist ditch half-lanes have opposite height (~0.160 m vs ~0.000 m)
        let td_l = col.sample_ground(-227.5, -43.75, 0.1).expect("twist left");
        let td_r = col.sample_ground(-227.5, -41.25, 0.1).expect("twist right");
        assert!(
            (td_l.height_m - td_r.height_m).abs() > 0.12,
            "twist diff too small: L={} R={}",
            td_l.height_m,
            td_r.height_m
        );

        // Course B: 100 mm deep square-edge pothole floor
        let ph = col.sample_ground(-264.6, -131.25, 0.0).expect("pothole");
        assert!((ph.height_m + 0.100).abs() < 0.006, "pothole={}", ph.height_m);

        // Course B: 125 mm raised kerb slab top
        let kerb = col.sample_ground(-230.0, -132.25, 0.15).expect("kerb");
        assert!((kerb.height_m - 0.125).abs() < 0.006, "kerb={}", kerb.height_m);

        // Course C: S-bend crest & West braking washboard
        let sbend = col.sample_ground(109.0, 427.5, 0.15).expect("sbend");
        assert!(sbend.height_m > 0.05, "sbend={}", sbend.height_m);
        let cwb = col.sample_ground(15.0, 350.0, 0.1).expect("course c washboard");
        assert!(cwb.height_m >= 0.0 && cwb.height_m <= 0.030);

        // Watertight ground check across all 3 zone grids (no gaps)
        for z in (-469..=-431).step_by(5) {
            for x in (-289..=289).step_by(10) {
                assert!(
                    col.sample_ground(x as f32, z as f32, 0.2).is_some(),
                    "Course A hole at ({x}, {z})"
                );
            }
        }
        for z in (-149..=-31).step_by(5) {
            for x in (-349..=-171).step_by(10) {
                assert!(
                    col.sample_ground(x as f32, z as f32, 0.2).is_some(),
                    "Course B hole at ({x}, {z})"
                );
            }
        }
        for z in (251..=449).step_by(10) {
            for x in (-9..=389).step_by(10) {
                assert!(
                    col.sample_ground(x as f32, z as f32, 0.5).is_some(),
                    "Course C hole at ({x}, {z})"
                );
            }
        }
        // Perimeter station 171: 120 mm yellow kerb strip sits atop base 0.02 m road
        let (kx, kz, _) = loop_station_pose(171);
        let kerb120 = col
            .sample_ground(kx as f32, kz as f32, 0.02)
            .expect("station 171 120mm kerb");
        assert_eq!(kerb120.surface.id, 21, "station 171 kerb surface_id={}", kerb120.surface.id);
        assert!(
            (kerb120.height_m - 0.14).abs() < 0.005,
            "station 171 kerb height_m={}",
            kerb120.height_m
        );

        // Calibration Bay & 450 m straight (`[-210, +290] x [-410, -370]`)
        assert!(col.sample_ground(-175.0, -390.0, 0.1).is_some());
        for z in (-409..=-371).step_by(5) {
            for x in (-209..=289).step_by(10) {
                assert!(
                    col.sample_ground(x as f32, z as f32, 0.2).is_some(),
                    "Calibration Bay hole at ({x}, {z})"
                );
            }
        }
    }
}

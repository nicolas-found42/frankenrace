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
    // Twist ditch: X in [-265, -175], Z in [-85, +5]
    if (-265.0..=-175.0).contains(&cx) && (-85.0..=5.0).contains(&cz) {
        return true;
    }
    // 10% and 30% auxiliary hills: X in [370, 480], Z in [-110, +90]
    if (370.0..=480.0).contains(&cx) && (-110.0..=90.0).contains(&cz) {
        return true;
    }
    false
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
        let dir = bang + 0.5236; // ~30 deg oblique wall relative to travel direction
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

    // 10. Interior Zone: Twist-Ditch Articulation Moguls (X in [-265, -175], Z in [-85, +5])
    {
        let mut z = -85.0f32;
        let mut row = 0usize;
        while z < 5.0 {
            let z1 = (z + 15.0).min(5.0);
            let h_l = if row % 2 == 0 { 0.22f32 } else { 0.0 };
            let h_r = if row % 2 == 1 { 0.22f32 } else { 0.0 };
            push_ground_quad(
                &mut quads,
                [-265.0, 0.0, z],
                [-220.0, h_l, z],
                [-220.0, h_l, z1],
                [-265.0, 0.0, z1],
                [88, 84, 78, 255],
                Some(18),
                1,
            );
            push_ground_quad(
                &mut quads,
                [-220.0, h_l, z],
                [-175.0, h_r, z],
                [-175.0, h_r, z1],
                [-220.0, h_l, z1],
                [88, 84, 78, 255],
                Some(18),
                1,
            );
            z = z1;
            row += 1;
        }
    }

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

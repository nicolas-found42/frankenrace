//! Procedural 3D circuit environment builder (Dijon-Prenois primary 3D circuit + fallback
//! ribbon for any route whose baked MC3/GT4 `.fr3d` world isn't on disk yet).

use frankenrace_runtimes::ffi::{TrackData, c_build_track};
use frankenrace_sim::{RouteSpec, TRACK_N, WORLD_UNITS_PER_METER};
use glam::Vec3;

use crate::asset_format::{
    BakedWorld3d, CollisionTriangle, StreetlampPoint, WorldDrawGroup, WorldVertex,
};

const BUCKET_OPAQUE: u32 = 0;
const BUCKET_ROAD: u32 = 1;
const BUCKET_NEON: u32 = 3;

struct WorldBuilder {
    verts: Vec<WorldVertex>,
    indices: Vec<u32>,
    groups: Vec<WorldDrawGroup>,
    lamps: Vec<StreetlampPoint>,
    collision: Vec<CollisionTriangle>,
}

impl WorldBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::with_capacity(32_768),
            indices: Vec::with_capacity(65_536),
            groups: Vec::new(),
            lamps: Vec::new(),
            collision: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_quad(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        uv0: [f32; 2],
        uv1: [f32; 2],
        uv2: [f32; 2],
        uv3: [f32; 2],
        color: [u8; 4],
        flags: u32,
        record_collision_surface: Option<u32>,
    ) {
        let n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
        let base = self.verts.len() as u32;
        for (p, uv) in [(p0, uv0), (p1, uv1), (p2, uv2), (p3, uv3)] {
            self.verts.push(WorldVertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv,
                color,
                tex_idx: u32::MAX,
                flags,
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);

        if let Some(surface_id) = record_collision_surface {
            self.collision.push(CollisionTriangle {
                v0: p0.to_array(),
                v1: p1.to_array(),
                v2: p2.to_array(),
                normal: n.to_array(),
                surface_id,
            });
            self.collision.push(CollisionTriangle {
                v0: p0.to_array(),
                v1: p2.to_array(),
                v2: p3.to_array(),
                normal: n.to_array(),
                surface_id,
            });
        }
    }

    fn push_box(&mut self, min: Vec3, max: Vec3, color: [u8; 4], flags: u32) {
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        self.push_quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y0, z1),
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            color,
            flags,
            None,
        );
        self.push_quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x0, y1, z1),
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z0),
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            color,
            flags,
            None,
        );
        self.push_quad(
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y1, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y1, z0),
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            color,
            flags,
            None,
        );
        self.push_quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            color,
            flags,
            None,
        );
        self.push_quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x1, y1, z0),
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            color,
            flags,
            None,
        );
    }

    fn finish_group(&mut self, bucket: u32, start_index: u32) {
        let count = self.indices.len() as u32 - start_index;
        if count > 0 {
            self.groups.push(WorldDrawGroup {
                bucket,
                first_index: start_index,
                index_count: count,
                tex_idx: u32::MAX,
                sphere: [0.0, 0.0, 0.0, 10000.0],
            });
        }
    }
}

fn build_proving_ground_3d() -> BakedWorld3d {
    let geom = frankenrace_sim::proving_ground::build_proving_ground_geometry();
    let mut wb = WorldBuilder::new();

    // Group 1: Roadbed & surface zone quads
    let road_start = wb.indices.len() as u32;
    for q in &geom.quads {
        if q.bucket == BUCKET_ROAD {
            wb.push_quad(
                Vec3::from_array(q.p[0]),
                Vec3::from_array(q.p[1]),
                Vec3::from_array(q.p[2]),
                Vec3::from_array(q.p[3]),
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 1.0],
                [0.0, 1.0],
                q.color,
                BUCKET_ROAD,
                q.surface_id,
            );
        }
    }
    wb.finish_group(BUCKET_ROAD, road_start);

    // Group 2: Cones, Jersey barriers, kerbs, spiral garage & walls
    let env_start = wb.indices.len() as u32;
    for q in &geom.quads {
        if q.bucket != BUCKET_ROAD {
            wb.push_quad(
                Vec3::from_array(q.p[0]),
                Vec3::from_array(q.p[1]),
                Vec3::from_array(q.p[2]),
                Vec3::from_array(q.p[3]),
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 1.0],
                [0.0, 1.0],
                q.color,
                BUCKET_OPAQUE,
                q.surface_id,
            );
        }
    }
    wb.finish_group(BUCKET_OPAQUE, env_start);

    // Group 3: Perimeter floodlights
    let neon_start = wb.indices.len() as u32;
    for &[lx, ly, lz] in &geom.lamps {
        let lp = Vec3::new(lx, ly, lz);
        wb.lamps.push(StreetlampPoint {
            pos: lp.to_array(),
            radius_m: 40.0,
            color: [1.0, 0.90, 0.72],
            intensity: 1.5,
        });
        wb.push_box(
            lp + Vec3::new(-0.24, -0.05, -0.24),
            lp + Vec3::new(0.24, 0.04, 0.24),
            [255, 232, 184, 255],
            BUCKET_NEON,
        );
    }
    wb.finish_group(BUCKET_NEON, neon_start);

    BakedWorld3d {
        vertices: wb.verts,
        indices: wb.indices,
        groups: wb.groups,
        textures: Vec::new(),
        streetlamps: wb.lamps,
        collision_tris: wb.collision,
        lighting_anchors: [
            [0.955, 0.756, 0.416],
            [0.930, 0.381, 0.242],
            [0.480, 0.522, 0.650],
        ],
    }
}

/// Generates a full 3D circuit mesh (roadbed, white track edges, red/white kerbs, gravel traps,
/// rolling grass hills, Armco barriers, pit buildings, start gantry, and trackside floodlights)
/// directly from `RouteSpec` (and C-built Dijon `TrackData` when on Dijon-Prenois).
pub fn build_procedural_track(route: &RouteSpec, is_dijon: bool) -> BakedWorld3d {
    if route.id == frankenrace_sim::PROVING_GROUND_ROUTE_ID {
        return build_proving_ground_3d();
    }
    let mut wb = WorldBuilder::new();
    let scale = WORLD_UNITS_PER_METER as f32;
    let n = TRACK_N;

    let dijon_track: Option<TrackData> = is_dijon.then(c_build_track);

    // Precompute centerline samples in meters `(x_m, elev_m, z_m)` + right vector + heading.
    let mut centers = Vec::with_capacity(n);
    let mut rights = Vec::with_capacity(n);
    let mut angles = Vec::with_capacity(n);
    let mut half_widths = Vec::with_capacity(n);
    let mut cum_dist = vec![0.0f32; n + 1];

    for i in 0..n {
        let (x_m, z_m, hw) = if let Some(t) = &dijon_track {
            (
                t.pts_x[i] as f32 / scale,
                t.pts_y[i] as f32 / scale,
                (frankenrace_sim::ROAD_HALF_W as f32 / scale).max(5.5),
            )
        } else {
            (
                route.pts_x_m[i] as f32,
                route.pts_z_m[i] as f32,
                (route.half_w_m[i] as f32).max(5.5),
            )
        };
        let (elev, _) = route.elevation_and_grade_at(i as f64).unwrap_or((0.0, 0.0));
        centers.push(Vec3::new(x_m, elev as f32, z_m));
        half_widths.push(hw);
    }

    for i in 0..n {
        let prev = (i + n - 1) % n;
        let next = (i + 1) % n;
        let dx = centers[next].x - centers[prev].x;
        let dz = centers[next].z - centers[prev].z;
        let a = dz.atan2(dx);
        angles.push(a);
        rights.push(Vec3::new(-a.sin(), 0.0, a.cos()));
        if i > 0 {
            cum_dist[i] = cum_dist[i - 1] + (centers[i] - centers[i - 1]).length();
        }
    }
    cum_dist[n] = cum_dist[n - 1] + (centers[0] - centers[n - 1]).length();

    // ---- Group 1: Main asphalt roadbed (BUCKET_ROAD = 1 -> wet.frag + micro-grain asphalt!) ----
    let road_start = wb.indices.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        let c0 = centers[i];
        let c1 = centers[j];
        let r0 = rights[i];
        let r1 = rights[j];
        let hw0 = half_widths[i];
        let hw1 = half_widths[j];
        let v0 = cum_dist[i] * 0.12;
        let v1 = cum_dist[i + 1] * 0.12;

        // Main asphalt ribbon (overlaps 0.14m under kerb inner edge to eliminate any white road/shoulder seam)
        let l0 = c0 - r0 * (hw0 + 0.14);
        let r_0 = c0 + r0 * (hw0 + 0.14);
        let l1 = c1 - r1 * (hw1 + 0.14);
        let r_1 = c1 + r1 * (hw1 + 0.14);
        // Upward normal (+Y): l0 -> r_0 -> r_1 -> l1
        wb.push_quad(
            l0,
            r_0,
            r_1,
            l1,
            [0.0, v0],
            [1.0, v0],
            [1.0, v1],
            [0.0, v1],
            [56, 59, 64, 255],
            BUCKET_ROAD,
            Some(1), // road asphalt surface
        );

        // Crisp painted white track edge lines
        for side in [-1.0f32, 1.0f32] {
            let e_in0 = c0 + r0 * (side * (hw0 - 0.36)) + Vec3::Y * 0.008;
            let e_out0 = c0 + r0 * (side * (hw0 - 0.10)) + Vec3::Y * 0.008;
            let e_in1 = c1 + r1 * (side * (hw1 - 0.36)) + Vec3::Y * 0.008;
            let e_out1 = c1 + r1 * (side * (hw1 - 0.10)) + Vec3::Y * 0.008;
            if side > 0.0 {
                wb.push_quad(
                    e_in0,
                    e_out0,
                    e_out1,
                    e_in1,
                    [0.0, v0],
                    [1.0, v0],
                    [1.0, v1],
                    [0.0, v1],
                    [196, 200, 204, 255],
                    BUCKET_ROAD,
                    None,
                );
            } else {
                wb.push_quad(
                    e_out0,
                    e_in0,
                    e_in1,
                    e_out1,
                    [0.0, v0],
                    [1.0, v0],
                    [1.0, v1],
                    [0.0, v1],
                    [196, 200, 204, 255],
                    BUCKET_ROAD,
                    None,
                );
            }
        }
    }
    // Checkered start/finish line across S=0 (3 rows of crisp 1:1 FIA square tiles)
    {
        let c = centers[0];
        let r = rights[0];
        let a = angles[0];
        let fwd = Vec3::new(a.cos(), 0.0, a.sin());
        let hw = half_widths[0] - 0.4;
        let span_w = 2.0 * hw;
        let squares = (span_w / 0.95).round().max(12.0) as usize;
        let tile_sz = span_w / squares as f32;
        for row in 0..3 {
            let x0 = (row as f32 - 1.5) * tile_sz;
            let x1 = x0 + tile_sz;
            for sq in 0..squares {
                let t0 = -1.0 + 2.0 * (sq as f32 / squares as f32);
                let t1 = -1.0 + 2.0 * ((sq + 1) as f32 / squares as f32);
                let col = if (row + sq) % 2 == 0 {
                    [236, 238, 240, 255]
                } else {
                    [26, 28, 32, 255]
                };
                wb.push_quad(
                    c + fwd * x0 + r * (hw * t0) + Vec3::Y * 0.012,
                    c + fwd * x0 + r * (hw * t1) + Vec3::Y * 0.012,
                    c + fwd * x1 + r * (hw * t1) + Vec3::Y * 0.012,
                    c + fwd * x1 + r * (hw * t0) + Vec3::Y * 0.012,
                    [0.0, 0.0],
                    [0.0, 1.0],
                    [1.0, 1.0],
                    [1.0, 0.0],
                    col,
                    BUCKET_ROAD,
                    None,
                );
            }
        }
    }
    wb.finish_group(BUCKET_ROAD, road_start);

    // ---- Group 2: Kerbs, gravel runoff, rolling grass hills, Armco barriers, grandstand & gantry ----
    let env_start = wb.indices.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        let c0 = centers[i];
        let c1 = centers[j];
        let r0 = rights[i];
        let r1 = rights[j];
        let hw0 = half_widths[i];
        let hw1 = half_widths[j];

        // Corner curvature check for FIA red/white kerbs
        let da = (angles[j] - angles[i])
            .sin()
            .atan2((angles[j] - angles[i]).cos())
            .abs();
        let has_kerb = is_dijon && (da > 0.015 || i % 7 == 0);
        let kerb_col = if i % 2 == 0 {
            [218, 34, 38, 255]
        } else {
            [242, 242, 244, 255]
        };

        for side in [-1.0f32, 1.0f32] {
            let k_w = 1.45;
            let k_h = 0.035;
            let k_col = if has_kerb {
                kerb_col
            } else {
                [86, 90, 82, 255]
            };
            let k_in0 = c0 + r0 * (side * hw0);
            let k_out0 = c0 + r0 * (side * (hw0 + k_w)) + Vec3::Y * k_h;
            let k_in1 = c1 + r1 * (side * hw1);
            let k_out1 = c1 + r1 * (side * (hw1 + k_w)) + Vec3::Y * k_h;

            // Kerb / shoulder (upward +Y normal)
            if side > 0.0 {
                wb.push_quad(
                    k_in0,
                    k_out0,
                    k_out1,
                    k_in1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    k_col,
                    BUCKET_OPAQUE,
                    Some(2), // curb/shoulder
                );
            } else {
                wb.push_quad(
                    k_out0,
                    k_in0,
                    k_in1,
                    k_out1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    k_col,
                    BUCKET_OPAQUE,
                    Some(2),
                );
            }

            // Grass/gravel runoff verge -> barrier wall -> outer hillside
            let verge_w = if is_dijon { 9.5 } else { 6.5 };
            let hill_w = 48.0;
            let hill_y0 = if is_dijon {
                ((i as f32 * 0.11).sin() * 2.4 + 2.8) * if side > 0.0 { 1.0 } else { 0.65 }
            } else {
                0.0
            };
            let hill_y1 = if is_dijon {
                ((j as f32 * 0.11).sin() * 2.4 + 2.8) * if side > 0.0 { 1.0 } else { 0.65 }
            } else {
                0.0
            };
            let v_out0 = c0 + r0 * (side * (hw0 + k_w + verge_w)) - Vec3::Y * 0.04;
            let v_out1 = c1 + r1 * (side * (hw1 + k_w + verge_w)) - Vec3::Y * 0.04;
            let h_out0 = c0 + r0 * (side * (hw0 + k_w + verge_w + hill_w)) + Vec3::Y * hill_y0;
            let h_out1 = c1 + r1 * (side * (hw1 + k_w + verge_w + hill_w)) + Vec3::Y * hill_y1;

            let verge_col = if is_dijon && da > 0.032 {
                [172, 158, 134, 255] // gravel trap outside sharp bends
            } else if is_dijon {
                [56, 98, 46, 255] // Burgundy grass
            } else {
                [76, 80, 86, 255] // urban sidewalk concrete
            };
            let hill_col = if is_dijon {
                [46, 86, 39, 255]
            } else {
                [48, 52, 58, 255]
            };

            if side > 0.0 {
                wb.push_quad(
                    k_out0,
                    v_out0,
                    v_out1,
                    k_out1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    verge_col,
                    BUCKET_OPAQUE,
                    Some(3),
                );
                wb.push_quad(
                    v_out0,
                    h_out0,
                    h_out1,
                    v_out1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    hill_col,
                    BUCKET_OPAQUE,
                    None,
                );
            } else {
                wb.push_quad(
                    v_out0,
                    k_out0,
                    k_out1,
                    v_out1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    verge_col,
                    BUCKET_OPAQUE,
                    Some(3),
                );
                wb.push_quad(
                    h_out0,
                    v_out0,
                    v_out1,
                    h_out1,
                    [0.0, 0.0],
                    [1.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 1.0],
                    hill_col,
                    BUCKET_OPAQUE,
                    None,
                );
            }

            // Armco / FIA barrier wall along the outside of the verge
            let b_h = 1.05;
            let b_col = if i % 4 == 0 {
                [196, 202, 210, 255]
            } else {
                [168, 174, 182, 255]
            };
            let b0_bot = v_out0;
            let b1_bot = v_out1;
            let b0_top = v_out0 + Vec3::Y * b_h;
            let b1_top = v_out1 + Vec3::Y * b_h;
            if side > 0.0 {
                wb.push_quad(
                    b0_bot,
                    b0_top,
                    b1_top,
                    b1_bot,
                    [0.0, 0.0],
                    [0.0, 1.0],
                    [1.0, 1.0],
                    [1.0, 0.0],
                    b_col,
                    BUCKET_OPAQUE,
                    Some(10),
                );
            } else {
                wb.push_quad(
                    b1_bot,
                    b1_top,
                    b0_top,
                    b0_bot,
                    [0.0, 0.0],
                    [0.0, 1.0],
                    [1.0, 1.0],
                    [1.0, 0.0],
                    b_col,
                    BUCKET_OPAQUE,
                    Some(10),
                );
            }
        }

        // Trackside stadium floodlight poles with steel cantilever mounting arms + fixture hoods
        if i % 10 == 0 {
            let side = if (i / 10) % 2 == 0 { 1.0 } else { -1.0 };
            let base_p = c0 + r0 * (side * (hw0 + 11.2));
            let fwd_p = Vec3::new(angles[i].cos(), 0.0, angles[i].sin());
            let inward = -r0 * side;
            // Concrete plinth base + tapered steel mast
            wb.push_box(
                base_p + Vec3::new(-0.34, 0.0, -0.34),
                base_p + Vec3::new(0.34, 0.45, 0.34),
                [142, 146, 152, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                base_p + Vec3::new(-0.15, 0.45, -0.15),
                base_p + Vec3::new(0.15, 9.45, 0.15),
                [98, 105, 116, 255],
                BUCKET_OPAQUE,
            );
            // Cantilever mounting arm physically connecting pole mast to luminaire head (oriented along track normal)
            let arm_p0 = base_p + Vec3::Y * 9.05;
            let arm_p1 = base_p + Vec3::Y * 9.32 + inward * 2.25;
            let arm_w = fwd_p * 0.09;
            let arm_h = Vec3::Y * 0.14;
            // Top, bottom, and both side faces of cantilever boom
            wb.push_quad(arm_p0 - arm_w + arm_h, arm_p1 - arm_w + arm_h, arm_p1 + arm_w + arm_h, arm_p0 + arm_w + arm_h, [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [92, 98, 108, 255], BUCKET_OPAQUE, None);
            wb.push_quad(arm_p0 + arm_w, arm_p1 + arm_w, arm_p1 - arm_w, arm_p0 - arm_w, [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [72, 78, 86, 255], BUCKET_OPAQUE, None);
            wb.push_quad(arm_p0 + arm_w, arm_p0 + arm_w + arm_h, arm_p1 + arm_w + arm_h, arm_p1 + arm_w, [0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [84, 90, 100, 255], BUCKET_OPAQUE, None);
            wb.push_quad(arm_p1 - arm_w, arm_p1 - arm_w + arm_h, arm_p0 - arm_w + arm_h, arm_p0 - arm_w, [0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [84, 90, 100, 255], BUCKET_OPAQUE, None);
            // Dark anodized metal luminaire hood sitting cleanly at end of cantilever arm
            let lamp_pos = arm_p1 - Vec3::Y * 0.08;
            wb.push_box(
                lamp_pos + Vec3::new(-0.36, 0.02, -0.36),
                lamp_pos + Vec3::new(0.36, 0.18, 0.36),
                [46, 52, 62, 255],
                BUCKET_OPAQUE,
            );
            wb.lamps.push(StreetlampPoint {
                pos: lamp_pos.to_array(),
                radius_m: 34.0,
                color: [1.0, 0.86, 0.66],
                intensity: 1.5,
            });
        }
    }

    // Start/Finish overhead race gantry + pit complex near S=0
    {
        let c = centers[0];
        let r = rights[0];
        let a = angles[0];
        let fwd = Vec3::new(a.cos(), 0.0, a.sin());
        let span = half_widths[0] + 3.2;

        // Left & right gantry towers with concrete plinth footings + steel collar trim
        for side in [-1.0f32, 1.0f32] {
            let p = c + r * (side * span);
            wb.push_box(
                p + Vec3::new(-1.05, 0.0, -1.05),
                p + Vec3::new(1.05, 0.75, 1.05),
                [122, 128, 136, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p + Vec3::new(-0.72, 0.75, -0.72),
                p + Vec3::new(0.72, 7.65, 0.72),
                [198, 204, 212, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p + Vec3::new(-0.84, 5.95, -0.84),
                p + Vec3::new(0.84, 6.22, 0.84),
                [52, 58, 68, 255],
                BUCKET_OPAQUE,
            );
        }
        // Overhead bridge beam spanning left to right + crisp red FIA motorsport trim fascia
        let g_l = c - r * span + Vec3::Y * 6.2;
        let g_r = c + r * span + Vec3::Y * 6.2;
        let thick = fwd * 1.1;
        let h_vec = Vec3::Y * 1.4;
        let trim_h = Vec3::Y * 0.22;
        wb.push_quad(
            g_l - thick,
            g_l - thick + h_vec,
            g_r - thick + h_vec,
            g_r - thick,
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [28, 34, 46, 255],
            BUCKET_OPAQUE,
            None,
        );
        wb.push_quad(
            g_l - thick - fwd * 0.04 + h_vec - trim_h,
            g_l - thick - fwd * 0.04 + h_vec,
            g_r - thick - fwd * 0.04 + h_vec,
            g_r - thick - fwd * 0.04 + h_vec - trim_h,
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [208, 36, 44, 255],
            BUCKET_OPAQUE,
            None,
        );
        wb.push_quad(
            g_r + thick,
            g_r + thick + h_vec,
            g_l + thick + h_vec,
            g_l + thick,
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [28, 34, 46, 255],
            BUCKET_OPAQUE,
            None,
        );
        wb.push_quad(
            g_l - thick + h_vec,
            g_l + thick + h_vec,
            g_r + thick + h_vec,
            g_r - thick + h_vec,
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [208, 36, 44, 255],
            BUCKET_OPAQUE,
            None,
        );

        // Architectural pit complex (plinth + garage bays + glazed race-control band + overhanging roof fascia)
        // and stepped main grandstand with canopy roof along the front straight
        for k in -2..=3 {
            let p_pit = c + fwd * (k as f32 * 22.0) + r * (half_widths[0] + 22.0);
            wb.push_box(
                p_pit + Vec3::new(-9.4, 0.0, -7.2),
                p_pit + Vec3::new(9.4, 0.5, 7.2),
                [128, 134, 142, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p_pit + Vec3::new(-9.0, 0.5, -6.8),
                p_pit + Vec3::new(9.0, 6.4, 6.8),
                [196, 202, 210, 255],
                BUCKET_OPAQUE,
            );
            // Dark glazed upper control-room band + dark pit-bay doors
            wb.push_box(
                p_pit + Vec3::new(-8.6, 3.8, -7.0),
                p_pit + Vec3::new(8.6, 5.2, 7.0),
                [36, 48, 64, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p_pit + Vec3::new(-9.6, 6.35, -7.6),
                p_pit + Vec3::new(9.6, 6.95, 7.6),
                [54, 62, 74, 255],
                BUCKET_OPAQUE,
            );
            let p_stand = c + fwd * (k as f32 * 24.0) - r * (half_widths[0] + 24.0);
            wb.push_box(
                p_stand + Vec3::new(-10.2, 0.0, -8.2),
                p_stand + Vec3::new(10.2, 3.2, 8.2),
                [66, 74, 88, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p_stand + Vec3::new(-9.8, 3.2, -6.4),
                p_stand + Vec3::new(9.8, 6.6, 6.4),
                [52, 60, 74, 255],
                BUCKET_OPAQUE,
            );
            wb.push_box(
                p_stand + Vec3::new(-10.6, 9.2, -8.6),
                p_stand + Vec3::new(10.6, 9.8, 8.6),
                [188, 194, 202, 255],
                BUCKET_OPAQUE,
            );
            for post_x in [-9.4f32, 0.0, 9.4] {
                wb.push_box(
                    p_stand + Vec3::new(post_x - 0.25, 6.4, -7.8),
                    p_stand + Vec3::new(post_x + 0.25, 9.3, -7.3),
                    [110, 118, 128, 255],
                    BUCKET_OPAQUE,
                );
            }
        }
    }
    wb.finish_group(BUCKET_OPAQUE, env_start);

    // ---- Group 3: Floodlight glowing lenses (sleek recessed downward lens; soft radial FX halo added in renderer) ----
    let neon_start = wb.indices.len() as u32;
    for lamp in &wb.lamps.clone() {
        let p = Vec3::from_array(lamp.pos);
        wb.push_box(
            p + Vec3::new(-0.22, -0.04, -0.22),
            p + Vec3::new(0.22, 0.03, 0.22),
            [255, 232, 184, 255],
            BUCKET_NEON,
        );
    }
    wb.finish_group(BUCKET_NEON, neon_start);

    BakedWorld3d {
        vertices: wb.verts,
        indices: wb.indices,
        groups: wb.groups,
        textures: Vec::new(),
        streetlamps: wb.lamps,
        collision_tris: wb.collision,
        lighting_anchors: [
            [0.955, 0.756, 0.416],
            [0.930, 0.381, 0.242],
            [0.480, 0.522, 0.650],
        ],
    }
}

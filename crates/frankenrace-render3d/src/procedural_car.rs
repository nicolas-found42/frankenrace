//! Sculpted 5-node procedural 3D vehicle builder (fallback when a baked `.fr3d` car is not yet on disk).
//!
//! Uses exact physical dimensions from `CarSnapshot3d` (length, width, height, wheelbase, wheel radii,
//! motorcycle vs 4-wheel, vehicle class) and produces the exact same `BakedCar3d` 5-node + calipers +
//! active-wing format used by baked GT4/MC3/MCLA/GT1/FR2 models.

use glam::{Vec2, Vec3};

use crate::asset_format::{BakedCar3d, CarNodeRange, CarVertex};
use crate::snapshot::CarSnapshot3d;

// Material kinds matching `CarVertex::material_kind` in `asset_format.rs`
const MAT_PAINT: u32 = 0;
const MAT_GLASS: u32 = 1;
const MAT_RUBBER: u32 = 2;
const MAT_TRIM: u32 = 3;
const MAT_CHROME: u32 = 4;
const MAT_ALLOY: u32 = 5;
const MAT_ROTOR: u32 = 6;
const MAT_CALIPER: u32 = 7;
const MAT_HEADLAMP: u32 = 8;
const MAT_TAILLAMP: u32 = 9;
const MAT_REVERSE: u32 = 10;

struct MeshBuilder {
    verts: Vec<CarVertex>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::with_capacity(2048),
            indices: Vec::with_capacity(4096),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_quad(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        color: [u8; 4],
        mat: u32,
        clearcoat: f32,
    ) {
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let n = e1.cross(e2).normalize_or_zero();
        let base = self.verts.len() as u32;
        for (p, uv) in [
            (p0, [0.0, 0.0]),
            (p1, [1.0, 0.0]),
            (p2, [1.0, 1.0]),
            (p3, [0.0, 1.0]),
        ] {
            self.verts.push(CarVertex {
                pos: p.to_array(),
                normal: n.to_array(),
                uv,
                color,
                material_kind: mat,
                tex_idx: u32::MAX,
                clearcoat,
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn push_box(
        &mut self,
        min: Vec3,
        max: Vec3,
        color: [u8; 4],
        mat: u32,
        clearcoat: f32,
    ) {
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        // +X (front)
        self.push_quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y0, z1),
            color,
            mat,
            clearcoat,
        );
        // -X (rear)
        self.push_quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x0, y1, z1),
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z0),
            color,
            mat,
            clearcoat,
        );
        // +Y (top)
        self.push_quad(
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y1, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y1, z0),
            color,
            mat,
            clearcoat,
        );
        // -Y (bottom)
        self.push_quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x0, y0, z0),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y0, z1),
            color,
            mat,
            clearcoat,
        );
        // +Z (right)
        self.push_quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
            color,
            mat,
            clearcoat,
        );
        // -Z (left)
        self.push_quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x1, y1, z0),
            color,
            mat,
            clearcoat,
        );
    }

    /// Push a cylinder along the Z axis (wheel axle direction in chassis-local X=fwd, Y=up, Z=right).
    #[allow(clippy::too_many_arguments)]
    fn push_z_cylinder(
        &mut self,
        center: Vec3,
        radius: f32,
        half_w: f32,
        segs: usize,
        color: [u8; 4],
        mat: u32,
        clearcoat: f32,
    ) {
        let base_ring = self.verts.len() as u32;
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let n = Vec3::new(ca, sa, 0.0);
            let p_l = center + Vec3::new(ca * radius, sa * radius, -half_w);
            let p_r = center + Vec3::new(ca * radius, sa * radius, half_w);
            self.verts.push(CarVertex {
                pos: p_l.to_array(),
                normal: n.to_array(),
                uv: [i as f32 / segs as f32, 0.0],
                color,
                material_kind: mat,
                tex_idx: u32::MAX,
                clearcoat,
            });
            self.verts.push(CarVertex {
                pos: p_r.to_array(),
                normal: n.to_array(),
                uv: [i as f32 / segs as f32, 1.0],
                color,
                material_kind: mat,
                tex_idx: u32::MAX,
                clearcoat,
            });
        }
        for i in 0..segs as u32 {
            let i0 = base_ring + i * 2;
            self.indices
                .extend_from_slice(&[i0, i0 + 2, i0 + 3, i0, i0 + 3, i0 + 1]);
        }

        // End caps (+Z and -Z)
        for (side, nz) in [(-1.0f32, -1.0f32), (1.0f32, 1.0f32)] {
            let z = center.z + side * half_w;
            let c_idx = self.verts.len() as u32;
            self.verts.push(CarVertex {
                pos: [center.x, center.y, z],
                normal: [0.0, 0.0, nz],
                uv: [0.5, 0.5],
                color,
                material_kind: mat,
                tex_idx: u32::MAX,
                clearcoat,
            });
            let ring_start = self.verts.len() as u32;
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                self.verts.push(CarVertex {
                    pos: [center.x + a.cos() * radius, center.y + a.sin() * radius, z],
                    normal: [0.0, 0.0, nz],
                    uv: [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()],
                    color,
                    material_kind: mat,
                    tex_idx: u32::MAX,
                    clearcoat,
                });
            }
            for i in 0..segs as u32 {
                if side > 0.0 {
                    self.indices
                        .extend_from_slice(&[c_idx, ring_start + i, ring_start + i + 1]);
                } else {
                    self.indices
                        .extend_from_slice(&[c_idx, ring_start + i + 1, ring_start + i]);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_smooth_quad(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        n0: Vec3,
        n1: Vec3,
        n2: Vec3,
        n3: Vec3,
        color: [u8; 4],
        mat: u32,
        clearcoat: f32,
    ) {
        let base = self.verts.len() as u32;
        for (p, n, uv) in [
            (p0, n0, [0.0, 0.0]),
            (p1, n1, [1.0, 0.0]),
            (p2, n2, [1.0, 1.0]),
            (p3, n3, [0.0, 1.0]),
        ] {
            self.verts.push(CarVertex {
                pos: p.to_array(),
                normal: n.normalize_or_zero().to_array(),
                uv,
                color,
                material_kind: mat,
                tex_idx: u32::MAX,
                clearcoat,
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Push a lofted symmetric car body from longitudinal stations `[x_norm, y_bot, y_belt, y_top, half_w_bot, half_w_belt, half_w_top]`.
    fn push_lofted_shell(
        &mut self,
        stations: &[[f32; 7]],
        body_color: [u8; 4],
        glass_stations: (usize, usize),
    ) {
        let n_st = stations.len();
        if n_st < 2 {
            return;
        }
        let rings: Vec<[Vec3; 6]> = stations
            .iter()
            .map(|st| {
                [
                    Vec3::new(st[0], st[1], -st[4]),
                    Vec3::new(st[0], st[2], -st[5]),
                    Vec3::new(st[0], st[3], -st[6]),
                    Vec3::new(st[0], st[3], st[6]),
                    Vec3::new(st[0], st[2], st[5]),
                    Vec3::new(st[0], st[1], st[4]),
                ]
            })
            .collect();
        // Accumulate smooth vertex normals per (station, ring_pt) for sleek continuous bodywork & unified tinted glass
        let mut smooth_n = vec![[Vec3::ZERO; 6]; n_st];
        for s in 0..(n_st - 1) {
            for k in 0..5 {
                let p0 = rings[s][k];
                let p1 = rings[s + 1][k];
                let p2 = rings[s + 1][k + 1];
                let p3 = rings[s][k + 1];
                let fn_v = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                let w = ((p1 - p0).length() * (p3 - p0).length()).max(0.01);
                smooth_n[s][k] += fn_v * w;
                smooth_n[s + 1][k] += fn_v * w;
                smooth_n[s + 1][k + 1] += fn_v * w;
                smooth_n[s][k + 1] += fn_v * w;
            }
        }
        for row in &mut smooth_n {
            for n in row.iter_mut() {
                *n = n.normalize_or_zero();
            }
        }

        for s in 0..(n_st - 1) {
            let ra = rings[s];
            let rb = rings[s + 1];
            let na = smooth_n[s];
            let nb = smooth_n[s + 1];
            let is_greenhouse = s >= glass_stations.0 && s < glass_stations.1;
            let is_rear_glass = s + 1 == glass_stations.0;
            let is_windshield = s == glass_stations.1;

            for k in 0..5 {
                let is_side_glass = (is_greenhouse || is_rear_glass || is_windshield) && (k == 1 || k == 3);
                let is_roof = k == 2;
                let (col, mat, cc) = if is_side_glass
                    || (is_roof && (is_windshield || is_rear_glass))
                {
                    ([20, 26, 36, 255], MAT_GLASS, 1.0)
                } else if k == 0 || k == 4 {
                    (body_color, MAT_PAINT, 0.92)
                } else {
                    (body_color, MAT_PAINT, 1.0)
                };
                // Outward-facing winding: a[k] -> b[k] -> b[k+1] -> a[k+1]
                self.push_smooth_quad(
                    ra[k],
                    rb[k],
                    rb[k + 1],
                    ra[k + 1],
                    na[k],
                    nb[k],
                    nb[k + 1],
                    na[k + 1],
                    col,
                    mat,
                    cc,
                );
            }
            // Floor panel closing bottom
            self.push_quad(
                ra[5],
                rb[5],
                rb[0],
                ra[0],
                [16, 18, 22, 255],
                MAT_TRIM,
                0.0,
            );
        }

        // Close front and rear faces
        if let Some(&rear) = stations.first() {
            let p0 = Vec3::new(rear[0], rear[1], -rear[4]);
            let p1 = Vec3::new(rear[0], rear[2], -rear[5]);
            let p2 = Vec3::new(rear[0], rear[2], rear[5]);
            let p3 = Vec3::new(rear[0], rear[1], rear[4]);
            self.push_quad(p3, p2, p1, p0, [26, 28, 32, 255], MAT_TRIM, 0.2);
            let t0 = Vec3::new(rear[0], rear[2], -rear[5]);
            let t1 = Vec3::new(rear[0], rear[3], -rear[6]);
            let t2 = Vec3::new(rear[0], rear[3], rear[6]);
            let t3 = Vec3::new(rear[0], rear[2], rear[5]);
            self.push_quad(t3, t2, t1, t0, body_color, MAT_PAINT, 0.95);
        }
        if let Some(&front) = stations.last() {
            let p0 = Vec3::new(front[0], front[1], -front[4]);
            let p1 = Vec3::new(front[0], front[2], -front[5]);
            let p2 = Vec3::new(front[0], front[2], front[5]);
            let p3 = Vec3::new(front[0], front[1], front[4]);
            self.push_quad(p0, p1, p2, p3, [24, 26, 30, 255], MAT_TRIM, 0.2);
            let t0 = Vec3::new(front[0], front[2], -front[5]);
            let t1 = Vec3::new(front[0], front[3], -front[6]);
            let t2 = Vec3::new(front[0], front[3], front[6]);
            let t3 = Vec3::new(front[0], front[2], front[5]);
            self.push_quad(t0, t1, t2, t3, body_color, MAT_PAINT, 0.95);
        }
    }
}

fn srgb_u8(linear: [f32; 3]) -> [u8; 4] {
    [
        (linear[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (linear[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        (linear[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8,
        255,
    ]
}

fn build_wheel_node(mb: &mut MeshBuilder, radius: f32, width: f32, is_right_side: bool) {
    let hw = (width * 0.5).clamp(0.06, 0.22);
    // Rubber tire outer tread & sidewall
    mb.push_z_cylinder(
        Vec3::ZERO,
        radius,
        hw,
        22,
        [24, 25, 28, 255],
        MAT_RUBBER,
        0.05,
    );
    // Inner alloy rim barrel
    let rim_r = radius * 0.68;
    mb.push_z_cylinder(
        Vec3::ZERO,
        rim_r,
        hw * 1.03,
        18,
        [196, 202, 212, 255],
        MAT_ALLOY,
        0.85,
    );
    // Brake disc rotor (slightly recessed inboard, glows red-orange under hard braking!)
    let rotor_z = if is_right_side { -hw * 0.35 } else { hw * 0.35 };
    mb.push_z_cylinder(
        Vec3::new(0.0, 0.0, rotor_z),
        radius * 0.54,
        0.022,
        16,
        [130, 134, 142, 255],
        MAT_ROTOR,
        0.4,
    );
    // 5 sculpted alloy spokes on the outboard face so wheel spin is unmistakably visible!
    let face_z = if is_right_side { hw * 1.04 } else { -hw * 1.04 };
    let spoke_thick = rim_r * 0.14;
    for s in 0..5 {
        let a = (s as f32 / 5.0) * std::f32::consts::TAU;
        let dir = Vec2::new(a.cos(), a.sin());
        let perp = Vec2::new(-dir.y, dir.x) * spoke_thick;
        let r0 = rim_r * 0.18;
        let r1 = rim_r * 0.96;
        let p0 = Vec3::new(dir.x * r0 - perp.x, dir.y * r0 - perp.y, face_z);
        let p1 = Vec3::new(dir.x * r1 - perp.x * 0.7, dir.y * r1 - perp.y * 0.7, face_z);
        let p2 = Vec3::new(dir.x * r1 + perp.x * 0.7, dir.y * r1 + perp.y * 0.7, face_z);
        let p3 = Vec3::new(dir.x * r0 + perp.x, dir.y * r0 + perp.y, face_z);
        if is_right_side {
            mb.push_quad(p0, p1, p2, p3, [230, 234, 240, 255], MAT_ALLOY, 0.9);
        } else {
            mb.push_quad(p3, p2, p1, p0, [230, 234, 240, 255], MAT_ALLOY, 0.9);
        }
    }
    // Center lug cap
    mb.push_z_cylinder(
        Vec3::new(0.0, 0.0, face_z),
        rim_r * 0.20,
        0.02,
        10,
        [45, 48, 55, 255],
        MAT_CHROME,
        0.9,
    );
}

fn build_caliper_node(mb: &mut MeshBuilder, radius: f32, width: f32, is_right_side: bool) {
    let hw = (width * 0.5).clamp(0.06, 0.22);
    let cz = if is_right_side { -hw * 0.28 } else { hw * 0.28 };
    let r = radius * 0.44;
    mb.push_box(
        Vec3::new(-r * 0.95, -r * 0.38, cz - 0.045),
        Vec3::new(-r * 0.48, r * 0.38, cz + 0.045),
        [220, 32, 32, 255],
        MAT_CALIPER,
        0.65,
    );
}

/// Builds a detailed 5-node + calipers + active rear wing procedural 3D vehicle matching `car`.
pub fn build_procedural_car(car: &CarSnapshot3d) -> BakedCar3d {
    let mut mb = MeshBuilder::new();
    let mut nodes = Vec::new();
    let body_col = srgb_u8(car.accent_rgb);

    let len = car.length_m.clamp(2.0, 5.8);
    let wid = car.width_m.clamp(0.75, 2.25);
    let hgt = car.height_m.clamp(0.95, 1.85);
    let hw = wid * 0.5;
    let cx = car.body_center_offset_m;
    let x_rear = cx - len * 0.5;
    let x_front = cx + len * 0.5;
    let clearance = (car.wheels[0].radius_m * 0.42).clamp(0.11, 0.22);

    // ---- Node 0: Sculpted Body ----
    let body_first = mb.indices.len() as u32;
    if car.is_motorcycle {
        // Superbike silhouette: fairing, fuel tank, seat, tail cowl, twin exhaust, rider visor
        let stations = [
            [x_rear, clearance + 0.42, clearance + 0.62, clearance + 0.66, hw * 0.25, hw * 0.34, hw * 0.16],
            [x_rear + len * 0.28, clearance + 0.26, clearance + 0.56, clearance + 0.62, hw * 0.42, hw * 0.48, hw * 0.30],
            [x_rear + len * 0.52, clearance + 0.20, clearance + 0.64, clearance + 0.78, hw * 0.55, hw * 0.68, hw * 0.42],
            [x_rear + len * 0.78, clearance + 0.18, clearance + 0.68, hgt * 0.96, hw * 0.58, hw * 0.78, hw * 0.40],
            [x_front, clearance + 0.32, clearance + 0.54, clearance + 0.62, hw * 0.22, hw * 0.44, hw * 0.18],
        ];
        mb.push_lofted_shell(&stations, body_col, (3, 4));
    } else {
        // 8-station sculpted GT / sports coupe silhouette (clean wheel clearance & visible 5-spoke alloys)
        let wheel_top = (car.wheels[0].radius_m * 2.0).clamp(0.56, 0.82);
        let belt = (hgt * 0.66).max(wheel_top + 0.14);
        let roof = hgt.max(belt + 0.36);
        let hood = (belt * 0.92).max(wheel_top + 0.08);
        let nose = (clearance + 0.44).min(hood - 0.04);
        let body_hw = hw * 0.88; // slight tuck so wide racing tires sit flush & visible!
        let stations = [
            // Rear bumper & diffuser
            [x_rear, clearance + 0.05, belt * 0.94, belt * 1.00, body_hw * 0.90, body_hw * 0.98, body_hw * 0.84],
            // Rear deck / trunk
            [x_rear + len * 0.12, clearance + 0.04, belt * 1.00, belt * 1.06, body_hw * 0.94, body_hw * 1.02, body_hw * 0.86],
            // Rear window base -> C-pillar
            [x_rear + len * 0.26, clearance + 0.02, belt * 1.02, roof * 0.97, body_hw * 0.94, body_hw * 1.02, body_hw * 0.74],
            // Roof mid
            [x_rear + len * 0.44, clearance + 0.02, belt * 1.00, roof, body_hw * 0.92, body_hw * 1.00, body_hw * 0.72],
            // Windshield top (A-pillar)
            [x_rear + len * 0.58, clearance + 0.02, belt * 0.98, roof * 0.97, body_hw * 0.92, body_hw * 1.00, body_hw * 0.73],
            // Cowl / base of windshield
            [x_rear + len * 0.70, clearance + 0.04, hood * 1.02, hood * 1.05, body_hw * 0.94, body_hw * 1.02, body_hw * 0.84],
            // Front fenders (clear of front tire arc)
            [x_rear + len * 0.90, clearance + 0.04, hood * 0.92, hood * 0.96, body_hw * 0.92, body_hw * 0.98, body_hw * 0.82],
            // Nose / front bumper
            [x_front, clearance + 0.04, nose, nose + 0.06, body_hw * 0.82, body_hw * 0.88, body_hw * 0.74],
        ];
        mb.push_lofted_shell(&stations, body_col, (2, 4));

        // Recessed dark wheel-well arch liners around all 4 wheels so hubs sit inside clean fender cavities
        for w in &car.wheels {
            let wx = w.body_offset_m[0];
            let wz = w.body_offset_m[1];
            let wr = w.radius_m.clamp(0.24, 0.45);
            let arch_r = wr + 0.06;
            let z_in = wz * 0.56;
            let z_out = wz * 0.92;
            mb.push_box(
                Vec3::new(wx - arch_r, clearance + 0.02, z_in.min(z_out)),
                Vec3::new(wx + arch_r, (wr * 2.0 + 0.05).min(belt * 0.94), z_in.max(z_out)),
                [14, 16, 20, 255],
                MAT_TRIM,
                0.05,
            );
        }

        // Tucked front carbon splitter (flush with tapered nose width)
        mb.push_box(
            Vec3::new(x_front - 0.14, clearance - 0.01, -body_hw * 0.86),
            Vec3::new(x_front + 0.03, clearance + 0.035, body_hw * 0.86),
            [20, 22, 26, 255],
            MAT_TRIM,
            0.25,
        );
        // Rear carbon diffuser + twin chrome exhaust tips
        mb.push_box(
            Vec3::new(x_rear - 0.03, clearance, -body_hw * 0.84),
            Vec3::new(x_rear + 0.16, clearance + 0.14, body_hw * 0.84),
            [18, 20, 24, 255],
            MAT_TRIM,
            0.2,
        );
        for ez in [-body_hw * 0.44, body_hw * 0.44] {
            mb.push_box(
                Vec3::new(x_rear - 0.07, clearance + 0.04, ez - 0.05),
                Vec3::new(x_rear + 0.05, clearance + 0.12, ez + 0.05),
                [215, 220, 228, 255],
                MAT_CHROME,
                0.95,
            );
        }
        // Side mirrors with dark mounting stalks physically anchored to A-pillar/door shoulder
        for side in [-1.0f32, 1.0f32] {
            let z_door = side * (body_hw * 0.90);
            let z_stalk_end = side * (hw * 0.96);
            let z_cap_end = side * (hw * 1.08);
            mb.push_box(
                Vec3::new(x_rear + len * 0.59, belt * 0.95, z_door.min(z_stalk_end)),
                Vec3::new(x_rear + len * 0.63, belt * 1.01, z_door.max(z_stalk_end)),
                [22, 24, 28, 255],
                MAT_TRIM,
                0.2,
            );
            mb.push_box(
                Vec3::new(x_rear + len * 0.58, belt * 0.98, z_stalk_end.min(z_cap_end)),
                Vec3::new(x_rear + len * 0.65, belt * 1.07, z_stalk_end.max(z_cap_end)),
                body_col,
                MAT_PAINT,
                0.95,
            );
        }
        // Twin front headlamps (bright HDR emissive at night)
        for side in [-1.0f32, 1.0f32] {
            let z0 = side * body_hw * 0.46;
            let z1 = side * body_hw * 0.82;
            mb.push_box(
                Vec3::new(x_front - 0.09, nose - 0.04, z0.min(z1)),
                Vec3::new(x_front + 0.01, nose + 0.06, z0.max(z1)),
                [255, 248, 232, 255],
                MAT_HEADLAMP,
                1.0,
            );
        }
        // Twin rear brake/tail lamps (glow bright crimson HDR when braking!)
        for side in [-1.0f32, 1.0f32] {
            let z0 = side * body_hw * 0.40;
            let z1 = side * body_hw * 0.86;
            mb.push_box(
                Vec3::new(x_rear - 0.02, belt * 0.78, z0.min(z1)),
                Vec3::new(x_rear + 0.05, belt * 0.93, z0.max(z1)),
                [255, 28, 36, 255],
                MAT_TAILLAMP,
                0.9,
            );
        }
        // Subtle twin inboard reverse lamps (zero wide center plate hotspot)
        for side in [-1.0f32, 1.0f32] {
            let z0 = side * body_hw * 0.24;
            let z1 = side * body_hw * 0.36;
            mb.push_box(
                Vec3::new(x_rear - 0.015, belt * 0.81, z0.min(z1)),
                Vec3::new(x_rear + 0.04, belt * 0.89, z0.max(z1)),
                [240, 246, 255, 255],
                MAT_REVERSE,
                0.8,
            );
        }
    }
    nodes.push(CarNodeRange {
        node_id: 0,
        first_index: body_first,
        index_count: mb.indices.len() as u32 - body_first,
        pivot: [0.0, 0.0, 0.0],
    });

    // ---- Nodes 1..=4: 4 Wheel Hubs (centered at [0,0,0] for spin/steer/camber!) ----
    let wheel_count = if car.is_motorcycle { 2 } else { 4 };
    for w_i in 0..4 {
        let w = car.wheels[w_i];
        let first = mb.indices.len() as u32;
        let active_wheel = !car.is_motorcycle || w_i == 0 || w_i == 2;
        if active_wheel {
            let is_right = w_i == 1 || w_i == 3;
            let r = w.radius_m.clamp(0.24, 0.45);
            let width = if car.is_motorcycle {
                w.width_m.clamp(0.11, 0.21)
            } else {
                w.width_m.clamp(0.18, 0.38)
            };
            build_wheel_node(&mut mb, r, width, is_right);
        }
        let pivot_z = if car.is_motorcycle {
            0.0
        } else {
            w.body_offset_m[1]
        };
        nodes.push(CarNodeRange {
            node_id: 1 + w_i as u32,
            first_index: first,
            index_count: mb.indices.len() as u32 - first,
            pivot: [w.body_offset_m[0], w.radius_m.clamp(0.24, 0.45), pivot_z],
        });
    }

    // ---- Nodes 5..=8: Stationary Calipers ----
    for w_i in 0..4 {
        let w = car.wheels[w_i];
        let first = mb.indices.len() as u32;
        if w_i < wheel_count || !car.is_motorcycle {
            let is_right = w_i == 1 || w_i == 3;
            build_caliper_node(
                &mut mb,
                w.radius_m.clamp(0.24, 0.45),
                w.width_m.clamp(0.14, 0.38),
                is_right,
            );
        }
        let pivot_z = if car.is_motorcycle {
            0.0
        } else {
            w.body_offset_m[1]
        };
        nodes.push(CarNodeRange {
            node_id: 5 + w_i as u32,
            first_index: first,
            index_count: mb.indices.len() as u32 - first,
            pivot: [w.body_offset_m[0], w.radius_m.clamp(0.24, 0.45), pivot_z],
        });
    }

    // ---- Node 9: Rear GT Wing / Active Aero ----
    let wing_first = mb.indices.len() as u32;
    let wing_y = (hgt * 0.64).max(clearance + 0.56);
    if !car.is_motorcycle {
        // Wing struts
        for side in [-1.0f32, 1.0f32] {
            mb.push_box(
                Vec3::new(-0.08, 0.0, side * hw * 0.52 - 0.02),
                Vec3::new(0.08, 0.18, side * hw * 0.52 + 0.02),
                [24, 26, 30, 255],
                MAT_TRIM,
                0.3,
            );
        }
        // Carbon wing blade + endplates
        mb.push_box(
            Vec3::new(-0.14, 0.16, -hw * 0.92),
            Vec3::new(0.12, 0.21, hw * 0.92),
            [26, 28, 34, 255],
            MAT_TRIM,
            0.55,
        );
        for side in [-1.0f32, 1.0f32] {
            mb.push_box(
                Vec3::new(-0.18, 0.10, side * hw * 0.92 - 0.015),
                Vec3::new(0.16, 0.28, side * hw * 0.92 + 0.015),
                body_col,
                MAT_PAINT,
                0.9,
            );
        }
    }
    nodes.push(CarNodeRange {
        node_id: 9,
        first_index: wing_first,
        index_count: mb.indices.len() as u32 - wing_first,
        pivot: [x_rear + 0.22, wing_y, 0.0],
    });

    BakedCar3d {
        vertices: mb.verts,
        indices: mb.indices,
        nodes,
        textures: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::WheelSnapshot3d;

    #[test]
    fn procedural_sedan_has_smooth_glass_wheel_arches_and_finite_vertices() {
        let wheel = WheelSnapshot3d {
            body_offset_m: [1.35, -0.78],
            radius_m: 0.33,
            width_m: 0.24,
            ..Default::default()
        };
        let car = CarSnapshot3d {
            name: "Test Sedan",
            model_id: "test/sedan".to_string(),
            vehicle_class: "gt".to_string(),
            is_player: true,
            is_motorcycle: false,
            accent_rgb: [0.1, 0.35, 0.78],
            pos_m: Vec3::ZERO,
            heading_rad: 0.0,
            road_pitch_rad: 0.0,
            road_roll_rad: 0.0,
            roll_rad: 0.0,
            pitch_rad: 0.0,
            heave_m: 0.0,
            bike_lean_rad: 0.0,
            speed_mps: 0.0,
            rpm_norm: 0.2,
            throttle: 0.0,
            brake: 0.0,
            braking_visual: false,
            reverse: false,
            turbo_boost: 0.0,
            active_wing_deploy: 0.0,
            backfire_intensity: 0.0,
            length_m: 4.5,
            width_m: 1.85,
            height_m: 1.32,
            wheelbase_m: 2.7,
            front_weight: 0.52,
            front_overhang_fraction: 0.5,
            front_track_m: 1.56,
            rear_track_m: 1.56,
            cg_height_m: 0.45,
            body_center_offset_m: 0.0,
            wheels: [
                wheel,
                WheelSnapshot3d { body_offset_m: [1.35, 0.78], ..wheel },
                WheelSnapshot3d { body_offset_m: [-1.35, -0.78], ..wheel },
                WheelSnapshot3d { body_offset_m: [-1.35, 0.78], ..wheel },
            ],
            paint_index: 0,
            custom_rim_id: None,
            custom_wing_id: None,
            open_top: false,
        };
        let baked = build_procedural_car(&car);
        assert!(baked.vertices.len() > 300);
        assert!(baked.nodes.len() == 10);
        let glass_count = baked
            .vertices
            .iter()
            .filter(|v| v.material_kind == MAT_GLASS)
            .count();
        assert!(glass_count >= 24, "windshield, side windows, and rear glass must all use MAT_GLASS");
        assert!(baked.vertices.iter().all(|v| {
            v.pos.iter().all(|c| c.is_finite()) && v.normal.iter().all(|c| c.is_finite())
        }));
    }
}

//! 3D spatial grid collider over MC3 `*_bnd.pck` (and GT4 `RNW4`) collision meshes
//! plus MC3's 29 `physicslib/*.physicst` surface material table.
//!
//! Streams ONLY the collision triangle chunk out of `assets3d/cities/<city>.fr3d`
//! (< 4 ms load time, zero texture memory overhead in `frankenrace-sim`).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const WORLD_MAGIC: &[u8; 8] = b"FR3DWLD1";
const WORLD_VERTEX_BYTES: u64 = 44;
const WORLD_GROUP_BYTES: u64 = 32;
const STREETLAMP_BYTES: u64 = 32;
const COLLISION_TRI_BYTES: usize = 52;
const CELL_SIZE_M: f32 = 16.0;

/// Physics parameters calibrated directly from MC3 `physicslib/*.physicst` (29 surfaces).
#[derive(Debug, Clone, Copy)]
pub struct SurfaceMaterial {
    pub id: u32,
    pub name: &'static str,
    /// Tire grip multiplier relative to dry asphalt (`1.0`).
    pub grip_mul: f64,
    /// Extra rolling drag (`N/N` weight fraction).
    pub rolling_drag: f64,
    /// Surface roughness / bump amplitude (meters).
    pub bump_amp_m: f64,
    pub is_wall: bool,
    pub is_water: bool,
    pub is_offroad: bool,
    pub is_curb: bool,
}

/// Canonical 29 MC3 `physicslib/*.physicst` surface table (sorted 0..28).
pub const SURFACE_MATERIALS: [SurfaceMaterial; 29] = [
    SurfaceMaterial { id: 0,  name: "alley",          grip_mul: 0.94, rolling_drag: 0.008, bump_amp_m: 0.012, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 1,  name: "cobblestone",    grip_mul: 0.88, rolling_drag: 0.014, bump_amp_m: 0.024, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 2,  name: "death",          grip_mul: 0.15, rolling_drag: 0.250, bump_amp_m: 0.000, is_wall: false, is_water: true,  is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 3,  name: "default",        grip_mul: 0.98, rolling_drag: 0.004, bump_amp_m: 0.004, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 4,  name: "dirt",           grip_mul: 0.70, rolling_drag: 0.045, bump_amp_m: 0.055, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 5,  name: "exterior",       grip_mul: 0.96, rolling_drag: 0.006, bump_amp_m: 0.006, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 6,  name: "exterior_small", grip_mul: 0.96, rolling_drag: 0.006, bump_amp_m: 0.006, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 7,  name: "fwy",            grip_mul: 1.02, rolling_drag: 0.002, bump_amp_m: 0.002, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 8,  name: "grass",          grip_mul: 0.58, rolling_drag: 0.065, bump_amp_m: 0.048, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 9,  name: "gravel",         grip_mul: 0.62, rolling_drag: 0.080, bump_amp_m: 0.065, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 10, name: "ice",            grip_mul: 0.24, rolling_drag: 0.002, bump_amp_m: 0.005, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 11, name: "interior",       grip_mul: 0.96, rolling_drag: 0.005, bump_amp_m: 0.004, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 12, name: "interior_small", grip_mul: 0.96, rolling_drag: 0.005, bump_amp_m: 0.004, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 13, name: "metal",          grip_mul: 0.84, rolling_drag: 0.003, bump_amp_m: 0.008, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 14, name: "prop",           grip_mul: 0.85, rolling_drag: 0.010, bump_amp_m: 0.015, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 15, name: "ragdoll",        grip_mul: 0.90, rolling_drag: 0.010, bump_amp_m: 0.010, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 16, name: "railroad",       grip_mul: 0.78, rolling_drag: 0.025, bump_amp_m: 0.075, is_wall: false, is_water: false, is_offroad: true,  is_curb: true  },
    SurfaceMaterial { id: 17, name: "road",           grip_mul: 1.00, rolling_drag: 0.000, bump_amp_m: 0.003, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 18, name: "road_bumpy",     grip_mul: 0.92, rolling_drag: 0.012, bump_amp_m: 0.036, is_wall: false, is_water: false, is_offroad: false, is_curb: true  },
    SurfaceMaterial { id: 19, name: "sand",           grip_mul: 0.52, rolling_drag: 0.095, bump_amp_m: 0.050, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 20, name: "sewer",          grip_mul: 0.82, rolling_drag: 0.015, bump_amp_m: 0.020, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 21, name: "sidewalk",       grip_mul: 0.93, rolling_drag: 0.008, bump_amp_m: 0.014, is_wall: false, is_water: false, is_offroad: false, is_curb: true  },
    SurfaceMaterial { id: 22, name: "snow",           grip_mul: 0.44, rolling_drag: 0.055, bump_amp_m: 0.030, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 23, name: "snow_reverb",    grip_mul: 0.44, rolling_drag: 0.055, bump_amp_m: 0.030, is_wall: false, is_water: false, is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 24, name: "vertex",         grip_mul: 0.98, rolling_drag: 0.004, bump_amp_m: 0.004, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 25, name: "wall",           grip_mul: 0.35, rolling_drag: 0.000, bump_amp_m: 0.000, is_wall: true,  is_water: false, is_offroad: false, is_curb: false },
    SurfaceMaterial { id: 26, name: "water",          grip_mul: 0.38, rolling_drag: 0.140, bump_amp_m: 0.020, is_wall: false, is_water: true,  is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 27, name: "water_deep",     grip_mul: 0.18, rolling_drag: 0.280, bump_amp_m: 0.020, is_wall: false, is_water: true,  is_offroad: true,  is_curb: false },
    SurfaceMaterial { id: 28, name: "wood",           grip_mul: 0.86, rolling_drag: 0.009, bump_amp_m: 0.016, is_wall: false, is_water: false, is_offroad: false, is_curb: false },
];

pub fn surface_material(surface_id: u32) -> SurfaceMaterial {
    SURFACE_MATERIALS
        .get(surface_id as usize)
        .copied()
        .unwrap_or(SURFACE_MATERIALS[17])
}

#[derive(Debug, Clone, Copy)]
pub struct ColliderTri {
    pub v0: [f32; 3],
    pub v1: [f32; 3],
    pub v2: [f32; 3],
    pub normal: [f32; 3],
    pub surface_id: u32,
    pub min_y: f32,
    pub max_y: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct GroundSample {
    pub height_m: f32,
    pub normal: [f32; 3],
    pub surface: SurfaceMaterial,
}

#[derive(Debug, Clone, Copy)]
pub struct WallHit3d {
    /// Horizontal push-out vector in meters `(dx_m, dz_m)`.
    pub push_xz: [f32; 2],
    /// Outward wall normal in XZ plane `(nx, nz)`.
    pub normal_xz: [f32; 2],
}

/// Fast 2D-hashed 3D triangle collider supporting multi-level bridges/overpasses/tunnels and walls.
#[derive(Debug, Clone)]
pub struct WorldCollider {
    pub city_id: String,
    ground_tris: Vec<ColliderTri>,
    wall_tris: Vec<ColliderTri>,
    ground_grid: HashMap<(i32, i32), Vec<u32>>,
    wall_grid: HashMap<(i32, i32), Vec<u32>>,
}

fn find_assets3d_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("FRANKENRACE_ASSETS3D_DIR") {
        let p = PathBuf::from(env_dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    [
        PathBuf::from("assets3d"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets3d"),
    ]
    .into_iter()
    .find(|p| p.is_dir())
}

fn read_u32_le(r: &mut impl Read) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| format!("read u32: {e}"))?;
    Ok(u32::from_le_bytes(b))
}

impl WorldCollider {
    pub fn load_for_city(city_id: &str) -> Option<Self> {
        let root = find_assets3d_dir()?;
        let path = root.join("cities").join(format!("{city_id}.fr3d"));
        if !path.is_file() {
            return None;
        }
        Self::load_from_fr3d(city_id, &path).ok()
    }

    pub fn load_for_gt4_course(route_id: &str) -> Option<Self> {
        let root = find_assets3d_dir()?;
        let path = root.join("gt4_courses").join(format!("{route_id}.fr3d"));
        if !path.is_file() {
            return None;
        }
        Self::load_from_fr3d(route_id, &path).ok()
    }

    pub fn load_from_fr3d(city_id: &str, path: &Path) -> Result<Self, String> {
        let mut f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let mut magic = [0u8; 8];
        f.read_exact(&mut magic)
            .map_err(|e| format!("read magic: {e}"))?;
        if &magic != WORLD_MAGIC {
            return Err("invalid FR3DWLD1 magic".into());
        }
        let v_count = u64::from(read_u32_le(&mut f)?);
        let i_count = u64::from(read_u32_le(&mut f)?);
        let g_count = u64::from(read_u32_le(&mut f)?);
        let _t_count = u64::from(read_u32_le(&mut f)?);
        let l_count = u64::from(read_u32_le(&mut f)?);
        let c_count = read_u32_le(&mut f)? as usize;

        // Skip lighting anchors (36 bytes), vertices, indices, groups, and streetlamps directly!
        let skip = 36
            + v_count * WORLD_VERTEX_BYTES
            + i_count * 4
            + g_count * WORLD_GROUP_BYTES
            + l_count * STREETLAMP_BYTES;
        f.seek(SeekFrom::Current(skip as i64))
            .map_err(|e| format!("seek collision chunk: {e}"))?;

        let mut raw = vec![0u8; c_count * COLLISION_TRI_BYTES];
        f.read_exact(&mut raw)
            .map_err(|e| format!("read collision tris: {e}"))?;

        let mut tris = Vec::with_capacity(c_count);
        for chunk in raw.as_chunks::<COLLISION_TRI_BYTES>().0 {
            let f32_at = |o: usize| f32::from_le_bytes(chunk[o..o + 4].try_into().unwrap());
            let v0 = [f32_at(0), f32_at(4), f32_at(8)];
            let v1 = [f32_at(12), f32_at(16), f32_at(20)];
            let v2 = [f32_at(24), f32_at(28), f32_at(32)];
            let normal = [f32_at(36), f32_at(40), f32_at(44)];
            let surface_id = u32::from_le_bytes(chunk[48..52].try_into().unwrap());
            tris.push(ColliderTri {
                v0,
                v1,
                v2,
                normal,
                surface_id,
                min_y: v0[1].min(v1[1]).min(v2[1]),
                max_y: v0[1].max(v1[1]).max(v2[1]),
            });
        }
        Ok(Self::from_triangles(city_id.to_string(), tris))
    }

    pub fn from_triangles(city_id: String, tris: Vec<ColliderTri>) -> Self {
        let mut ground_tris = Vec::new();
        let mut wall_tris = Vec::new();
        let mut ground_grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        let mut wall_grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();

        for tri in tris {
            let min_x = tri.v0[0].min(tri.v1[0]).min(tri.v2[0]);
            let max_x = tri.v0[0].max(tri.v1[0]).max(tri.v2[0]);
            let min_z = tri.v0[2].min(tri.v1[2]).min(tri.v2[2]);
            let max_z = tri.v0[2].max(tri.v1[2]).max(tri.v2[2]);
            let gx0 = (min_x / CELL_SIZE_M).floor() as i32;
            let gx1 = (max_x / CELL_SIZE_M).floor() as i32;
            let gz0 = (min_z / CELL_SIZE_M).floor() as i32;
            let gz1 = (max_z / CELL_SIZE_M).floor() as i32;

            // Skip absurdly huge degenerate tris spanning > 40 cells
            if (gx1 - gx0) > 40 || (gz1 - gz0) > 40 {
                continue;
            }

            let is_wall = tri.normal[1].abs() < 0.42 || surface_material(tri.surface_id).is_wall;
            if is_wall {
                let idx = wall_tris.len() as u32;
                wall_tris.push(tri);
                for gx in gx0..=gx1 {
                    for gz in gz0..=gz1 {
                        wall_grid.entry((gx, gz)).or_default().push(idx);
                    }
                }
            } else if tri.normal[1] > 0.35 {
                let idx = ground_tris.len() as u32;
                ground_tris.push(tri);
                for gx in gx0..=gx1 {
                    for gz in gz0..=gz1 {
                        ground_grid.entry((gx, gz)).or_default().push(idx);
                    }
                }
            }
        }

        Self {
            city_id,
            ground_tris,
            wall_tris,
            ground_grid,
            wall_grid,
        }
    }

    pub fn ground_triangle_count(&self) -> usize {
        self.ground_tris.len()
    }

    pub fn wall_triangle_count(&self) -> usize {
        self.wall_tris.len()
    }

    /// Queries the ground triangle directly beneath `(x_m, z_m)` closest to `ref_y_m`
    /// (handling multi-level bridges, overpasses, and tunnels cleanly).
    pub fn sample_ground(&self, x_m: f32, z_m: f32, ref_y_m: f32) -> Option<GroundSample> {
        let gx = (x_m / CELL_SIZE_M).floor() as i32;
        let gz = (z_m / CELL_SIZE_M).floor() as i32;
        let list = self.ground_grid.get(&(gx, gz))?;

        let mut best: Option<(f32, GroundSample)> = None;
        for &idx in list {
            let t = &self.ground_tris[idx as usize];
            if ref_y_m < t.min_y - 3.0 || ref_y_m > t.max_y + 3.5 {
                continue;
            }
            if let Some(y_hit) = point_in_tri_xz_height(x_m, z_m, t.v0, t.v1, t.v2) {
                let dy = (y_hit - ref_y_m).abs();
                if dy <= 3.2 && best.is_none_or(|(bd, _)| dy < bd) {
                    best = Some((
                        dy,
                        GroundSample {
                            height_m: y_hit,
                            normal: t.normal,
                            surface: surface_material(t.surface_id),
                        },
                    ));
                }
            }
        }
        best.map(|(_, s)| s)
    }

    /// Resolves horizontal penetration of a car bounding circle `(x_m, y_m, z_m, radius_m)`
    /// against vertical `*_bnd.pck` building/bridge/tunnel walls at the car's current elevation.
    pub fn resolve_wall_circle(
        &self,
        x_m: f32,
        y_m: f32,
        z_m: f32,
        radius_m: f32,
    ) -> Option<WallHit3d> {
        let gx = (x_m / CELL_SIZE_M).floor() as i32;
        let gz = (z_m / CELL_SIZE_M).floor() as i32;
        let mut total_push = [0.0f32; 2];
        let mut best_pen = 0.0f32;
        let mut best_n = [0.0f32; 2];

        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(list) = self.wall_grid.get(&(gx + dx, gz + dz)) else {
                    continue;
                };
                for &idx in list {
                    let t = &self.wall_tris[idx as usize];
                    // Only collide with walls overlapping the car's vertical band `[y_m + 0.18, y_m + 1.5]`
                    // (leaves 15 cm sidewalk curbs drivable while blocking real walls & railings!)
                    if t.max_y < y_m + 0.22 || t.min_y > y_m + 1.55 {
                        continue;
                    }
                    // Project wall triangle's horizontal span as segment(s) in XZ
                    let edges = [(t.v0, t.v1), (t.v1, t.v2), (t.v2, t.v0)];
                    for (a, b) in edges {
                        let ex = b[0] - a[0];
                        let ez = b[2] - a[2];
                        let len2 = ex * ex + ez * ez;
                        if len2 < 0.04 {
                            continue;
                        }
                        let t_proj = (((x_m - a[0]) * ex + (z_m - a[2]) * ez) / len2).clamp(0.0, 1.0);
                        let cx = a[0] + ex * t_proj;
                        let cz = a[2] + ez * t_proj;
                        let ddx = x_m - cx;
                        let ddz = z_m - cz;
                        let dist2 = ddx * ddx + ddz * ddz;
                        if dist2 < radius_m * radius_m && dist2 > 1e-6 {
                            let dist = dist2.sqrt();
                            let pen = radius_m - dist;
                            let nx = ddx / dist;
                            let nz = ddz / dist;
                            if pen > best_pen {
                                best_pen = pen;
                                best_n = [nx, nz];
                            }
                            total_push[0] += nx * pen * 0.5;
                            total_push[1] += nz * pen * 0.5;
                        }
                    }
                }
            }
        }

        if best_pen > 0.0 {
            let mag = (total_push[0] * total_push[0] + total_push[1] * total_push[1]).sqrt();
            let push = if mag > best_pen {
                [total_push[0] / mag * best_pen, total_push[1] / mag * best_pen]
            } else {
                [best_n[0] * best_pen, best_n[1] * best_pen]
            };
            Some(WallHit3d {
                push_xz: push,
                normal_xz: best_n,
            })
        } else {
            None
        }
    }
}

fn point_in_tri_xz_height(
    px: f32,
    pz: f32,
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
) -> Option<f32> {
    let e0x = v1[0] - v0[0];
    let e0z = v1[2] - v0[2];
    let e1x = v2[0] - v0[0];
    let e1z = v2[2] - v0[2];
    let det = e0x * e1z - e0z * e1x;
    if det.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / det;
    let dx = px - v0[0];
    let dz = pz - v0[2];
    let u = (dx * e1z - dz * e1x) * inv;
    let v = (e0x * dz - e0z * dx) * inv;
    if u >= -0.002 && v >= -0.002 && (u + v) <= 1.002 {
        let w = 1.0 - u - v;
        Some(w * v0[1] + u * v1[1] + v * v2[1])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_level_overpass_resolves_to_nearest_deck_and_blocks_vertical_wall() {
        let lower_road = ColliderTri {
            v0: [-10.0, 0.0, -10.0],
            v1: [10.0, 0.0, -10.0],
            v2: [10.0, 0.0, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 17,
            min_y: 0.0,
            max_y: 0.0,
        };
        let upper_bridge = ColliderTri {
            v0: [-10.0, 6.0, -10.0],
            v1: [10.0, 6.0, -10.0],
            v2: [10.0, 6.0, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 7,
            min_y: 6.0,
            max_y: 6.0,
        };
        let building_wall = ColliderTri {
            v0: [4.0, 0.0, -5.0],
            v1: [4.0, 0.0, 5.0],
            v2: [4.0, 12.0, 5.0],
            normal: [-1.0, 0.0, 0.0],
            surface_id: 25,
            min_y: 0.0,
            max_y: 12.0,
        };

        let col = WorldCollider::from_triangles(
            "test-city".into(),
            vec![lower_road, upper_bridge, building_wall],
        );
        let low = col.sample_ground(2.0, -2.0, 0.2).expect("lower deck");
        assert!((low.height_m - 0.0).abs() < 1e-4);
        assert_eq!(low.surface.name, "road");

        let high = col.sample_ground(2.0, -2.0, 5.8).expect("upper bridge");
        assert!((high.height_m - 6.0).abs() < 1e-4);
        assert_eq!(high.surface.name, "fwy");

        let hit = col.resolve_wall_circle(3.4, 0.0, 0.0, 1.0).expect("wall hit");
        assert!(hit.push_xz[0] < -0.3, "should push car away from wall at x=4: {:?}", hit.push_xz);
    }

    #[test]
    fn loads_real_baked_mc3_tokyo_collider_when_present() {
        if let Some(col) = WorldCollider::load_for_city("tokyo") {
            assert!(
                col.ground_triangle_count() > 5_000,
                "expected thousands of Tokyo ground tris, got {}",
                col.ground_triangle_count()
            );
            assert!(
                col.wall_triangle_count() > 3_000,
                "expected thousands of Tokyo wall tris, got {}",
                col.wall_triangle_count()
            );
        }
    }
}

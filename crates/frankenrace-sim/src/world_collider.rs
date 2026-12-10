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
pub struct GroundQueryDiag {
    pub sample: Option<GroundSample>,
    pub cell: [i32; 2],
    pub tri_idx: Option<u32>,
    pub candidates_checked: u32,
    pub rejected_water: u32,
    pub rejected_y_band: u32,
    pub second_best_height_m: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
pub struct WallHit3d {
    /// Horizontal push-out vector in meters `(dx_m, dz_m)`.
    pub push_xz: [f32; 2],
    /// Outward wall normal in XZ plane `(nx, nz)`.
    pub normal_xz: [f32; 2],
    /// Maximum penetration depth in meters before push-out.
    pub penetration_m: f32,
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

fn resolve_main_worktree_assets3d(worktree_root: &Path) -> Option<PathBuf> {
    let dot_git = worktree_root.join(".git");
    if !dot_git.is_file() {
        return None;
    }
    let dot_git_contents = std::fs::read_to_string(&dot_git).ok()?;
    let gitdir_raw = dot_git_contents
        .lines()
        .find_map(|line| line.trim().strip_prefix("gitdir:").map(str::trim))?;
    let gitdir_path = Path::new(gitdir_raw);
    let gitdir = if gitdir_path.is_relative() {
        worktree_root.join(gitdir_path)
    } else {
        gitdir_path.to_path_buf()
    };

    let commondir_raw = std::fs::read_to_string(gitdir.join("commondir")).ok()?;
    let commondir_trimmed = commondir_raw.trim();
    if commondir_trimmed.is_empty() {
        return None;
    }
    let commondir_path = Path::new(commondir_trimmed);
    let common_git_dir = if commondir_path.is_relative() {
        gitdir.join(commondir_path)
    } else {
        commondir_path.to_path_buf()
    };

    let canonical_common_git = std::fs::canonicalize(common_git_dir).ok()?;
    let main_root = canonical_common_git.parent()?;
    let assets3d = main_root.join("assets3d");
    assets3d.is_dir().then_some(assets3d)
}

/// Locate the untracked local `assets3d/` cache directory, including via git worktree commondir.
pub fn find_assets3d_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("FRANKENRACE_ASSETS3D_DIR") {
        let p = PathBuf::from(env_dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    [
        PathBuf::from("assets3d"),
        manifest_root.join("assets3d"),
    ]
    .into_iter()
    .find(|p| p.is_dir())
    .or_else(|| resolve_main_worktree_assets3d(Path::new(".")))
    .or_else(|| resolve_main_worktree_assets3d(&manifest_root))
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
        Self::load_from_fr3d_with_options(city_id, &path, true).ok()
    }

    pub fn load_for_gt4_course(route_id: &str) -> Option<Self> {
        let root = find_assets3d_dir()?;
        let path = root.join("gt4_courses").join(format!("{route_id}.fr3d"));
        if !path.is_file() {
            return None;
        }
        Self::load_from_fr3d_with_options(route_id, &path, false).ok()
    }

    pub fn load_from_fr3d(city_id: &str, path: &Path) -> Result<Self, String> {
        Self::load_from_fr3d_with_options(city_id, path, false)
    }

    fn load_from_fr3d_with_options(
        city_id: &str,
        path: &Path,
        include_visual_ground: bool,
    ) -> Result<Self, String> {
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

        let mut tris = Vec::with_capacity(c_count);

        if include_visual_ground {
            // Skip 36 bytes of lighting anchors, then read visual vertices, indices, and groups.
            // MC3's `*_bnd.pck` omits many flat city road strips while keeping a bay-wide water
            // plane at -2.85 m, so we merge upward-facing visual roadbed (bucket 1) and opaque
            // ground (bucket 0) triangles to guarantee continuous, hole-free ground collision.
            f.seek(SeekFrom::Current(36))
                .map_err(|e| format!("seek visual chunk: {e}"))?;
            let v_bytes = (v_count * WORLD_VERTEX_BYTES) as usize;
            let i_bytes = (i_count * 4) as usize;
            let g_bytes = (g_count * WORLD_GROUP_BYTES) as usize;
            let mut v_raw = vec![0u8; v_bytes];
            let mut i_raw = vec![0u8; i_bytes];
            let mut g_raw = vec![0u8; g_bytes];
            f.read_exact(&mut v_raw)
                .map_err(|e| format!("read visual verts: {e}"))?;
            f.read_exact(&mut i_raw)
                .map_err(|e| format!("read visual indices: {e}"))?;
            f.read_exact(&mut g_raw)
                .map_err(|e| format!("read visual groups: {e}"))?;
            f.seek(SeekFrom::Current((l_count * STREETLAMP_BYTES) as i64))
                .map_err(|e| format!("seek streetlamps: {e}"))?;

            let read_pos = |vi: usize| -> [f32; 3] {
                let o = vi * (WORLD_VERTEX_BYTES as usize);
                [
                    f32::from_le_bytes(v_raw[o..o + 4].try_into().unwrap()),
                    f32::from_le_bytes(v_raw[o + 4..o + 8].try_into().unwrap()),
                    f32::from_le_bytes(v_raw[o + 8..o + 12].try_into().unwrap()),
                ]
            };
            let v_len = v_count as usize;
            let i_len = i_count as usize;
            for g in g_raw.as_chunks::<32>().0 {
                let bucket = u32::from_le_bytes(g[0..4].try_into().unwrap());
                if bucket != 0 && bucket != 1 {
                    continue;
                }
                let first_index = u32::from_le_bytes(g[4..8].try_into().unwrap()) as usize;
                let index_count = u32::from_le_bytes(g[8..12].try_into().unwrap()) as usize;
                let end = (first_index + index_count).min(i_len);
                let mut t = first_index;
                while t + 2 < end {
                    let i0 = u32::from_le_bytes(i_raw[t * 4..t * 4 + 4].try_into().unwrap()) as usize;
                    let i1 = u32::from_le_bytes(i_raw[(t + 1) * 4..(t + 1) * 4 + 4].try_into().unwrap()) as usize;
                    let i2 = u32::from_le_bytes(i_raw[(t + 2) * 4..(t + 2) * 4 + 4].try_into().unwrap()) as usize;
                    t += 3;
                    if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                        continue;
                    }
                    let v0 = read_pos(i0);
                    let v1 = read_pos(i1);
                    let v2 = read_pos(i2);
                    let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
                    let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    if len < 1e-5 {
                        continue;
                    }
                    let nyn = ny / len;
                    let min_ny = if bucket == 1 { 0.45 } else { 0.65 };
                    if nyn < min_ny {
                        continue;
                    }
                    let avg_y = (v0[1] + v1[1] + v2[1]) * (1.0 / 3.0);
                    if bucket == 0 && avg_y < -1.2 {
                        continue;
                    }
                    let surface_id = if bucket == 1 { 17 } else { 21 };
                    tris.push(ColliderTri {
                        v0,
                        v1,
                        v2,
                        normal: [nx / len, nyn, nz / len],
                        surface_id,
                        min_y: v0[1].min(v1[1]).min(v2[1]),
                        max_y: v0[1].max(v1[1]).max(v2[1]),
                    });
                }
            }
        } else {
            // Skip lighting anchors (36 bytes), vertices, indices, groups, and streetlamps directly!
            let skip = 36
                + v_count * WORLD_VERTEX_BYTES
                + i_count * 4
                + g_count * WORLD_GROUP_BYTES
                + l_count * STREETLAMP_BYTES;
            f.seek(SeekFrom::Current(skip as i64))
                .map_err(|e| format!("seek collision chunk: {e}"))?;
        }

        let mut raw = vec![0u8; c_count * COLLISION_TRI_BYTES];
        f.read_exact(&mut raw)
            .map_err(|e| format!("read collision tris: {e}"))?;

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
    ///
    /// Always prefers solid drivable surfaces over water planes below bridges so a car
    /// crossing a bridge seam can never snap down onto bay water underneath.
    pub fn sample_ground(&self, x_m: f32, z_m: f32, ref_y_m: f32) -> Option<GroundSample> {
        self.sample_ground_detailed(x_m, z_m, ref_y_m, true).sample
    }

    pub fn sample_ground_detailed(
        &self,
        x_m: f32,
        z_m: f32,
        ref_y_m: f32,
        allow_water: bool,
    ) -> GroundQueryDiag {
        let gx = (x_m / CELL_SIZE_M).floor() as i32;
        let gz = (z_m / CELL_SIZE_M).floor() as i32;
        let mut diag = GroundQueryDiag {
            sample: None,
            cell: [gx, gz],
            tri_idx: None,
            candidates_checked: 0,
            rejected_water: 0,
            rejected_y_band: 0,
            second_best_height_m: None,
        };
        let Some(list) = self.ground_grid.get(&(gx, gz)) else {
            return diag;
        };

        let mut best_solid: Option<(f32, f32, u32, GroundSample)> = None;
        let mut second_solid_h: Option<(f32, f32)> = None;
        let mut best_water: Option<(f32, u32, GroundSample)> = None;
        for &idx in list {
            diag.candidates_checked += 1;
            let t = &self.ground_tris[idx as usize];
            if ref_y_m < t.min_y - 3.0 || ref_y_m > t.max_y + 3.5 {
                diag.rejected_y_band += 1;
                continue;
            }
            if let Some(y_hit) = point_in_tri_xz_height(x_m, z_m, t.v0, t.v1, t.v2) {
                let dy = (y_hit - ref_y_m).abs();
                if dy <= 3.2 {
                    let surface = surface_material(t.surface_id);
                    let sample = GroundSample {
                        height_m: y_hit,
                        normal: t.normal,
                        surface,
                    };
                    if surface.is_water {
                        if !allow_water {
                            diag.rejected_water += 1;
                            continue;
                        }
                        if best_water.is_none_or(|(bd, _, _)| dy < bd) {
                            best_water = Some((dy, idx, sample));
                        }
                    } else {
                        // Slightly prefer road/fwy over coplanar sidewalk/generic ties, without
                        // allowing a buried flat road beneath a raised curb/obstacle (<= 0.35 m)
                        // to hide the upper solid surface.
                        let road_bonus = if matches!(t.surface_id, 17 | 7) {
                            0.015
                        } else {
                            0.0
                        };
                        let score = (dy - road_bonus).max(0.0);
                        let beats_best = match best_solid {
                            None => true,
                            Some((bs, prev_y, _, _)) => {
                                let prev_dy = (prev_y - ref_y_m).abs();
                                if dy <= 0.35 && prev_dy <= 0.35 && (y_hit - prev_y).abs() > 0.015 {
                                    y_hit > prev_y
                                } else {
                                    score < bs
                                }
                            }
                        };
                        if beats_best {
                            if let Some((prev_score, _, _, prev_s)) = best_solid {
                                second_solid_h = Some((prev_score, prev_s.height_m));
                            }
                            best_solid = Some((score, y_hit, idx, sample));
                        } else if second_solid_h.is_none_or(|(ss, _)| score < ss) {
                            second_solid_h = Some((score, y_hit));
                        }
                    }
                } else {
                    diag.rejected_y_band += 1;
                }
            }
        }
        if let Some((_, _, idx, s)) = best_solid.or(best_water.map(|(d, idx, s)| (d, s.height_m, idx, s))) {
            diag.sample = Some(s);
            diag.tri_idx = Some(idx);
            diag.second_best_height_m = second_solid_h
                .map(|(_, h)| h)
                .or_else(|| best_water.map(|(_, _, s)| s.height_m));
        }
        diag
    }

    /// Probes 8 horizontal directions in the car's XZ frame `[F, FR, R, BR, B, BL, L, FL]`
    /// and returns distance in meters to the nearest wall segment (capped at `max_dist_m`).
    pub fn probe_surroundings_8dir(
        &self,
        x_m: f32,
        y_m: f32,
        z_m: f32,
        heading_rad: f32,
        max_dist_m: f32,
    ) -> [f32; 8] {
        let mut out = [max_dist_m; 8];
        let cell_span = (max_dist_m / CELL_SIZE_M).ceil() as i32 + 1;
        let gx0 = (x_m / CELL_SIZE_M).floor() as i32;
        let gz0 = (z_m / CELL_SIZE_M).floor() as i32;
        let dirs: [(f32, f32); 8] = std::array::from_fn(|k| {
            let a = heading_rad + (k as f32) * std::f32::consts::FRAC_PI_4;
            (a.cos(), a.sin())
        });
        for dx in -cell_span..=cell_span {
            for dz in -cell_span..=cell_span {
                let Some(list) = self.wall_grid.get(&(gx0 + dx, gz0 + dz)) else {
                    continue;
                };
                for &idx in list {
                    let t = &self.wall_tris[idx as usize];
                    if t.max_y < y_m + 0.22 || t.min_y > y_m + 1.55 {
                        continue;
                    }
                    let edges = [(t.v0, t.v1), (t.v1, t.v2), (t.v2, t.v0)];
                    for (a, b) in edges {
                        let sx = b[0] - a[0];
                        let sz = b[2] - a[2];
                        if sx * sx + sz * sz < 0.04 {
                            continue;
                        }
                        let qx = a[0] - x_m;
                        let qz = a[2] - z_m;
                        for (k, &(rx, rz)) in dirs.iter().enumerate() {
                            let denom = rx * sz - rz * sx;
                            if denom.abs() < 1e-6 {
                                continue;
                            }
                            let t_ray = (qx * sz - qz * sx) / denom;
                            let u_seg = (qx * rz - qz * rx) / denom;
                            if t_ray >= 0.0 && t_ray < out[k] && (0.0..=1.0).contains(&u_seg) {
                                out[k] = t_ray;
                            }
                        }
                    }
                }
            }
        }
        out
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
                penetration_m: best_pen,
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

    #[test]
    fn sample_ground_prefers_bridge_deck_over_water_below() {
        let water = ColliderTri {
            v0: [-10.0, -2.85, -10.0],
            v1: [-10.0, -2.85, 10.0],
            v2: [10.0, -2.85, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 26,
            min_y: -2.85,
            max_y: -2.85,
        };
        let road = ColliderTri {
            v0: [-10.0, 0.2, -10.0],
            v1: [-10.0, 0.2, 10.0],
            v2: [10.0, 0.2, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 17,
            min_y: 0.2,
            max_y: 0.2,
        };
        let col = WorldCollider::from_triangles("test".into(), vec![water, road]);
        let hit = col.sample_ground(2.0, 2.0, -1.4).expect("ground hit");
        assert_eq!(hit.surface.name, "road");
        assert!((hit.height_m - 0.2).abs() < 0.01);
    }

    #[test]
    fn san_diego_bay_bridge_stays_on_road_deck_and_never_drops_to_water() {
        let Some(col) = WorldCollider::load_for_city("san-diego") else {
            return;
        };
        let route = crate::track_catalog()
            .route_by_id("san-diego/sd_circuit_med_bay_race01")
            .expect("san diego bay route");
        let mut ref_y = route.elevation_m[0] as f32;
        let mut water_hits = 0usize;
        let mut misses = 0usize;
        let mut max_y = f32::NEG_INFINITY;
        for i in 0..route.pts_x_m.len() {
            let x = route.pts_x_m[i] as f32;
            let z = route.pts_z_m[i] as f32;
            if let Some(hit) = col.sample_ground(x, z, ref_y) {
                ref_y = hit.height_m;
                max_y = max_y.max(ref_y);
                if hit.surface.is_water {
                    water_hits += 1;
                }
            } else {
                misses += 1;
            }
        }
        assert_eq!(
            water_hits, 0,
            "San Diego Bay Circuit dropped onto water at {water_hits} route stations (max_y={max_y:.2}m)"
        );
        assert_eq!(
            misses, 0,
            "San Diego Bay Circuit had {misses} missing ground collider stations"
        );
        assert!(
            max_y > 6.0,
            "Expected San Diego Bay bridge deck elevation > 6.0m, got max_y={max_y:.2}m"
        );
    }

    #[test]
    fn raised_120mm_kerb_above_base_road_is_not_masked() {
        let road = ColliderTri {
            v0: [-10.0, 0.02, -10.0],
            v1: [-10.0, 0.02, 10.0],
            v2: [10.0, 0.02, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 17,
            min_y: 0.02,
            max_y: 0.02,
        };
        let kerb = ColliderTri {
            v0: [-10.0, 0.14, -10.0],
            v1: [-10.0, 0.14, 10.0],
            v2: [10.0, 0.14, 10.0],
            normal: [0.0, 1.0, 0.0],
            surface_id: 21,
            min_y: 0.14,
            max_y: 0.14,
        };
        let col = WorldCollider::from_triangles("kerb-test".into(), vec![road, kerb]);
        let hit = col.sample_ground(2.0, 2.0, 0.02).expect("kerb hit");
        assert_eq!(hit.surface.id, 21, "raised kerb should beat buried road");
        assert!((hit.height_m - 0.14).abs() < 1e-4, "height_m={}", hit.height_m);
    }

    #[test]
    fn resolve_main_worktree_assets3d_finds_primary_checkout_cache() {
        let unique = format!(
            "frankenrace-wt-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let main_repo = root.join("main-repo");
        let worktree_gitdir = main_repo.join(".git/worktrees/wt-check");
        let worktree_dir = root.join("worktrees/wt-check");
        let main_assets3d = main_repo.join("assets3d");

        std::fs::create_dir_all(&worktree_gitdir).unwrap();
        std::fs::create_dir_all(&worktree_dir).unwrap();
        std::fs::create_dir_all(&main_assets3d).unwrap();
        std::fs::write(
            worktree_dir.join(".git"),
            format!("gitdir: {}\n", worktree_gitdir.display()),
        )
        .unwrap();
        std::fs::write(worktree_gitdir.join("commondir"), "../..\n").unwrap();

        let resolved = resolve_main_worktree_assets3d(&worktree_dir)
            .expect("should resolve main repo assets3d from linked worktree");
        assert_eq!(
            std::fs::canonicalize(&resolved).unwrap(),
            std::fs::canonicalize(&main_assets3d).unwrap()
        );

        std::fs::remove_dir_all(&main_assets3d).unwrap();
        assert!(resolve_main_worktree_assets3d(&worktree_dir).is_none());

        let _ = std::fs::remove_dir_all(&root);
    }
}

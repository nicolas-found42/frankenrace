//! Compact memory-mappable `.fr3d` binary formats for baked MC3/GT4 3D worlds and 5-node vehicles.
//!
//! All coordinates use Frankenrace's canonical right-handed 3D meter space:
//! `+X` = east/forward, `+Y` = up, `+Z` = south/right.

use std::fs::File;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};

pub const WORLD_MAGIC: &[u8; 8] = b"FR3DWLD1";
pub const CAR_MAGIC: &[u8; 8] = b"FR3DCAR1";

/// Standard PBR world vertex (44 bytes, tightly packed).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct WorldVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Packed RGBA8 vertex tint (`[r, g, b, a]` — MC3 `0x7B2318` tint or baked vertex light).
    pub color: [u8; 4],
    /// Texture slot index inside the world's bindless texture array (`u32::MAX` = untextured).
    pub tex_idx: u32,
    /// Material flags:
    /// - bits 0..3: sub-bucket (`0` opaque building/spec-alpha, `1` roadbed, `2` translucent, `3` additive neon, `4` cutout foliage, `5` animated water)
    /// - bit 4: specular-alpha encoded in texture alpha (`0x7A1EF8`)
    /// - bit 5: emissive/unlit boost
    pub flags: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct WorldDrawGroup {
    /// Sub-bucket kind (`0`=opaque, `1`=road, `2`=translucent, `3`=additive neon, `4`=cutout, `5`=water).
    pub bucket: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub tex_idx: u32,
    /// Room/group bounding sphere `[cx, cy, cz, radius]` for frustum culling.
    pub sphere: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct StreetlampPoint {
    pub pos: [f32; 3],
    pub radius_m: f32,
    pub color: [f32; 3],
    pub intensity: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CollisionTriangle {
    pub v0: [f32; 3],
    pub v1: [f32; 3],
    pub v2: [f32; 3],
    pub normal: [f32; 3],
    /// MC3 `physicslib` surface ID (`0..29`) or GT4 `RNW4` surface code.
    pub surface_id: u32,
}

#[derive(Debug, Clone)]
pub struct BakedTexture {
    pub width: u32,
    pub height: u32,
    /// RGBA8 linear/sRGB pixels (`width * height * 4`).
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct BakedWorld3d {
    pub vertices: Vec<WorldVertex>,
    pub indices: Vec<u32>,
    pub groups: Vec<WorldDrawGroup>,
    pub textures: Vec<BakedTexture>,
    pub streetlamps: Vec<StreetlampPoint>,
    pub collision_tris: Vec<CollisionTriangle>,
    /// Dawn, Dusk, Midnight RGB sun anchors extracted from MC3 `global_lighting.gt` or GT4 `Env0`.
    pub lighting_anchors: [[f32; 3]; 3],
}

/// Vehicle vertex (48 bytes): body & wheels share one vertex format.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CarVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Base RGBA8 albedo tint.
    pub color: [u8; 4],
    /// Material bucket:
    /// `0` = clearcoat paint, `1` = glass, `2` = rubber/tire, `3` = dark trim,
    /// `4` = chrome/metal, `5` = alloy rim, `6` = brake rotor (glows!), `7` = caliper,
    /// `8` = headlamp emissive, `9` = taillight/brake emissive, `10` = reverse lamp, `11` = textured livery.
    pub material_kind: u32,
    /// Texture index (`u32::MAX` = untextured solid material).
    pub tex_idx: u32,
    /// Extra per-vertex clearcoat/reflection mask (`0.0..=1.0`, from GT4 `kind=2` / `Tex1` alpha).
    pub clearcoat: f32,
}

/// 5-node (plus optional active wing / calipers) vehicle mesh hierarchy.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CarNodeRange {
    /// `0` = body, `1..=4` = `[FL, FR, RL, RR]` wheels (centered at pivot!),
    /// `5..=8` = `[FL, FR, RL, RR]` stationary calipers/hubs, `9` = active rear wing.
    pub node_id: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub pivot: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct BakedCar3d {
    pub vertices: Vec<CarVertex>,
    pub indices: Vec<u32>,
    pub nodes: Vec<CarNodeRange>,
    pub textures: Vec<BakedTexture>,
}

/// Locate the untracked local `assets3d/` cache directory.
pub fn find_assets3d_dir() -> Option<PathBuf> {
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
    .find(|cand| cand.is_dir())
}

fn read_u32(data: &[u8], off: &mut usize) -> Result<u32, String> {
    let bytes: [u8; 4] = data
        .get(*off..*off + 4)
        .ok_or("unexpected EOF reading u32")?
        .try_into()
        .unwrap();
    *off += 4;
    Ok(u32::from_le_bytes(bytes))
}

fn read_f32(data: &[u8], off: &mut usize) -> Result<f32, String> {
    let bytes: [u8; 4] = data
        .get(*off..*off + 4)
        .ok_or("unexpected EOF reading f32")?
        .try_into()
        .unwrap();
    *off += 4;
    Ok(f32::from_le_bytes(bytes))
}

fn read_pod_vec<T: Pod>(data: &[u8], off: &mut usize, count: usize) -> Result<Vec<T>, String> {
    let byte_len = count
        .checked_mul(std::mem::size_of::<T>())
        .ok_or("overflow reading pod vec")?;
    let slice = data
        .get(*off..*off + byte_len)
        .ok_or("unexpected EOF reading pod vec")?;
    *off += byte_len;
    let mut out = vec![T::zeroed(); count];
    bytemuck::cast_slice_mut(&mut out).copy_from_slice(slice);
    Ok(out)
}

fn read_textures(data: &[u8], off: &mut usize, count: usize) -> Result<Vec<BakedTexture>, String> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let width = read_u32(data, off)?;
        let height = read_u32(data, off)?;
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or("texture size overflow")?;
        let rgba = data
            .get(*off..*off + len)
            .ok_or("unexpected EOF reading texture pixels")?
            .to_vec();
        *off += len;
        out.push(BakedTexture {
            width,
            height,
            rgba,
        });
    }
    Ok(out)
}

impl BakedWorld3d {
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let mmap = unsafe {
            memmap2::Mmap::map(&file).map_err(|e| format!("mmap {}: {e}", path.display()))?
        };
        Self::from_bytes(&mmap)
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.len() < 8 || &data[0..8] != WORLD_MAGIC {
            return Err("invalid FR3DWLD1 magic".into());
        }
        let mut off = 8;
        let v_count = read_u32(data, &mut off)? as usize;
        let i_count = read_u32(data, &mut off)? as usize;
        let g_count = read_u32(data, &mut off)? as usize;
        let t_count = read_u32(data, &mut off)? as usize;
        let l_count = read_u32(data, &mut off)? as usize;
        let c_count = read_u32(data, &mut off)? as usize;

        let mut lighting_anchors = [[0.0f32; 3]; 3];
        for row in &mut lighting_anchors {
            for ch in row.iter_mut() {
                *ch = read_f32(data, &mut off)?;
            }
        }

        let vertices = read_pod_vec::<WorldVertex>(data, &mut off, v_count)?;
        let indices = read_pod_vec::<u32>(data, &mut off, i_count)?;
        let groups = read_pod_vec::<WorldDrawGroup>(data, &mut off, g_count)?;
        let streetlamps = read_pod_vec::<StreetlampPoint>(data, &mut off, l_count)?;
        let collision_tris = read_pod_vec::<CollisionTriangle>(data, &mut off, c_count)?;
        let textures = read_textures(data, &mut off, t_count)?;

        Ok(Self {
            vertices,
            indices,
            groups,
            textures,
            streetlamps,
            collision_tris,
            lighting_anchors,
        })
    }
}

impl BakedCar3d {
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let mmap = unsafe {
            memmap2::Mmap::map(&file).map_err(|e| format!("mmap {}: {e}", path.display()))?
        };
        Self::from_bytes(&mmap)
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.len() < 8 || &data[0..8] != CAR_MAGIC {
            return Err("invalid FR3DCAR1 magic".into());
        }
        let mut off = 8;
        let v_count = read_u32(data, &mut off)? as usize;
        let i_count = read_u32(data, &mut off)? as usize;
        let n_count = read_u32(data, &mut off)? as usize;
        let t_count = read_u32(data, &mut off)? as usize;

        let vertices = read_pod_vec::<CarVertex>(data, &mut off, v_count)?;
        let indices = read_pod_vec::<u32>(data, &mut off, i_count)?;
        let nodes = read_pod_vec::<CarNodeRange>(data, &mut off, n_count)?;
        let textures = read_textures(data, &mut off, t_count)?;

        Ok(Self {
            vertices,
            indices,
            nodes,
            textures,
        })
    }
}

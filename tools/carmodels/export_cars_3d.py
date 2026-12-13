#!/usr/bin/env python3
"""Export all 1,262 Frankenrace vehicles from carmodels GLBs (read-only) into memory-mappable
FR3DCAR2 `.fr3d` files in `assets3d/cars/<game>/<slug>.fr3d`.

Features:
  - Python + Pillow + multiprocessing with optional headless Blender refinement
  - Exact right-handed coordinate alignment (+X forward, +Y up, +Z right, tires grounded at Y=0)
  - True physical scale matching `assets/cars/catalog.json` `length_m`
  - Articulated node hierarchy (`0`=body, `1..=4`=re-centered `[FL, FR, RL, RR]` wheel pivots, optional calipers 5..8 and glazing 10)
  - Skips flat `drop_shadow` planes so native 4-cascade shadows + contact AO shine cleanly
  - Material classification into clearcoat paint, tinted glass, rubber, trim, chrome, alloy,
    brake rotors, calipers, emissive headlamps/taillamps, and textured racing liveries
  - Packs referenced textures into a padded albedo atlas with matching normal and ORM maps.

Usage:
  python3 tools/carmodels/export_cars_3d.py --hero           # Export default grid + hero icons
  python3 tools/carmodels/export_cars_3d.py --all --workers 8 # Export all 1,262 vehicles!
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import io
import json
import math
import pathlib
import re
import struct
import sys
import time
from functools import cache
from typing import Any, Callable

from PIL import Image

import gt4_axles
import gt4_doors
from parametric_wheels import (
    align_gt4_wheel_normals,
    fit_wheel,
    inset_brakes,
    profile_palette_wheel,
    wheel_bounds,
)
from pbr_maps import (
    BUCKET_DETAIL,
    BUCKET_FLAT,
    BUCKET_PAINT,
    synthesize_normal_and_orm,
    palette_face_tile,
    upscale_tile_2x,
)
from refine_geometry_blender import BLENDER_BIN, refine_bodies_batch

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
CARMODELS_ROOT = pathlib.Path("/Users/nicolas/Documents/github/carmodels")
DEALERSHIP_DIR = CARMODELS_ROOT / "dealership"
DEALERSHIP_CARS_JSON = DEALERSHIP_DIR / "public" / "dealership" / "cars.json"
FRANKENRACE_CATALOG = REPO_ROOT / "assets" / "cars" / "catalog.json"
OUT_CARS_DIR = REPO_ROOT / "assets3d" / "cars"

# Material kinds matching `CarVertex::material_kind` in `asset_format.rs`
MAT_PAINT = 0
MAT_GLASS = 1
MAT_RUBBER = 2
MAT_TRIM = 3
MAT_CHROME = 4
MAT_ALLOY = 5
MAT_ROTOR = 6
MAT_CALIPER = 7
MAT_HEADLAMP = 8
MAT_TAILLAMP = 9
MAT_REVERSE = 10
MAT_LIVERY = 11
MAT_HEADLAMP_REFLECTOR = 12
# Body-space textured frame and two-sided transparent glazing, rendered in two passes.
WINDSCREEN_NODE = 10

# Component type byte sizes and struct format chars for glTF 2.0 accessors
COMP_FMT = {
    5120: ("b", 1),
    5121: ("B", 1),
    5122: ("h", 2),
    5123: ("H", 2),
    5125: ("I", 4),
    5126: ("f", 4),
}
TYPE_COUNTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def slugify(code: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", code.lower()).strip("_")


def mat4_identity() -> list[float]:
    return [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]


def mat4_mul(a: list[float], b: list[float]) -> list[float]:
    """Column-major 4x4 matrix multiply A * B (glTF convention)."""
    out = [0.0] * 16
    for col in range(4):
        for row in range(4):
            out[col * 4 + row] = (
                a[0 * 4 + row] * b[col * 4 + 0]
                + a[1 * 4 + row] * b[col * 4 + 1]
                + a[2 * 4 + row] * b[col * 4 + 2]
                + a[3 * 4 + row] * b[col * 4 + 3]
            )
    return out


def mat4_from_trs(t, r, s) -> list[float]:
    tx, ty, tz = t if t else (0.0, 0.0, 0.0)
    qx, qy, qz, qw = r if r else (0.0, 0.0, 0.0, 1.0)
    sx, sy, sz = s if s else (1.0, 1.0, 1.0)
    xx, yy, zz = qx * qx, qy * qy, qz * qz
    xy, xz, yz = qx * qy, qx * qz, qy * qz
    wx, wy, wz = qw * qx, qw * qy, qw * qz
    return [
        (1.0 - 2.0 * (yy + zz)) * sx,
        (2.0 * (xy + wz)) * sx,
        (2.0 * (xz - wy)) * sx,
        0.0,
        (2.0 * (xy - wz)) * sy,
        (1.0 - 2.0 * (xx + zz)) * sy,
        (2.0 * (yz + wx)) * sy,
        0.0,
        (2.0 * (xz + wy)) * sz,
        (2.0 * (yz - wx)) * sz,
        (1.0 - 2.0 * (xx + yy)) * sz,
        0.0,
        tx,
        ty,
        tz,
        1.0,
    ]


def transform_point(m: list[float], p: tuple[float, float, float]) -> tuple[float, float, float]:
    x, y, z = p
    return (
        m[0] * x + m[4] * y + m[8] * z + m[12],
        m[1] * x + m[5] * y + m[9] * z + m[13],
        m[2] * x + m[6] * y + m[10] * z + m[14],
    )


def transform_normal(m: list[float], n: tuple[float, float, float]) -> tuple[float, float, float]:
    x, y, z = n
    nx = m[0] * x + m[4] * y + m[8] * z
    ny = m[1] * x + m[5] * y + m[9] * z
    nz = m[2] * x + m[6] * y + m[10] * z
    l = math.sqrt(nx * nx + ny * ny + nz * nz)
    if l > 1e-8:
        return (nx / l, ny / l, nz / l)
    return (0.0, 1.0, 0.0)


def read_accessor(gltf: dict, bin_buf: bytes, acc_idx: int) -> list[tuple]:
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    count = acc["count"]
    comp_ch, comp_sz = COMP_FMT[acc["componentType"]]
    n_comp = TYPE_COUNTS[acc["type"]]
    norm = acc.get("normalized", False)
    byte_off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride") or (comp_sz * n_comp)
    unpack_one = struct.Struct(f"<{n_comp}{comp_ch}").unpack_from
    out = []
    if norm and acc["componentType"] == 5121:
        for i in range(count):
            vals = unpack_one(bin_buf, byte_off + i * stride)
            out.append(tuple(v / 255.0 for v in vals))
    elif norm and acc["componentType"] == 5123:
        for i in range(count):
            vals = unpack_one(bin_buf, byte_off + i * stride)
            out.append(tuple(v / 65535.0 for v in vals))
    else:
        for i in range(count):
            out.append(unpack_one(bin_buf, byte_off + i * stride))
    return out


def read_glb(path: pathlib.Path) -> tuple[dict, bytes]:
    return _decode_glb(path, path.read_bytes())


def _decode_glb(path: pathlib.Path, raw: bytes) -> tuple[dict, bytes]:
    if len(raw) < 20 or raw[:4] != b"glTF":
        raise ValueError(f"Not a GLB: {path}")
    total_len = struct.unpack_from("<I", raw, 8)[0]
    off = 12
    gltf = None
    bin_buf = b""
    while off + 8 <= total_len:
        clen, ctype = struct.unpack_from("<II", raw, off)
        chunk = raw[off + 8 : off + 8 + clen]
        if ctype == 0x4E4F534A:
            gltf = json.loads(chunk.decode("utf-8"))
        elif ctype == 0x004E4942:
            bin_buf = chunk
        off += 8 + clen
    if gltf is None:
        raise ValueError(f"No JSON chunk in {path}")
    return gltf, bin_buf


def classify_node(name: str) -> int | None:
    """Returns `None` to skip (drop_shadow), `1..=4` for `[FL, FR, RL, RR]` wheels, else `0` (body)."""
    lo = name.lower()
    if "drop_shadow" in lo or "dropshadow" in lo or lo == "shadow" or "_shadow" in lo:
        return None
    tokens = re.findall(r"[a-z0-9]+", lo)
    tok_set = set(tokens)
    # Exclude non-wheel body/exhaust/brake parts whose names can contain wheel-adjacent
    # substrings (e.g. "exst_primary" contains "rim", "steer_whl", "wheel_well", "wheel_family").
    if (tok_set & {"steer", "well", "spare", "family", "exhaust"}) or any(
        t.startswith(("exh", "exst", "steer", "calip", "brake")) for t in tokens
    ):
        return 0
    is_wheel = any(
        t in {"wheel", "wheels", "tire", "tires", "tyre", "tyres", "rim", "rims", "whl"}
        or t.startswith(("wheel", "tire", "tyre", "whl"))
        for t in tokens
    )
    if is_wheel:
        # MCLA shared axle nodes (`@axl_0..3`) carry their exact 3D placement in node transforms;
        # always assign them via geometric quadrant so vehicle slugs (`frd`, `r8`, etc.) never collide.
        if "axl" in tok_set or "@axl_" in lo:
            return -1
        is_front = bool(tok_set & {"front", "fl", "fr"})
        is_rear = bool(tok_set & {"rear", "back", "rl", "rr"})
        is_left = bool(tok_set & {"left", "fl", "rl"})
        is_right = bool(tok_set & {"right", "fr", "rr"})
        if is_front and not is_rear and is_left and not is_right:
            return 1
        if is_front and not is_rear and is_right and not is_left:
            return 2
        if is_rear and not is_front and is_left and not is_right:
            return 3
        if is_rear and not is_front and is_right and not is_left:
            return 4
        # Fallback: classify by geometric quadrant after transform!
        return -1
    return 0


def classify_material(
    mat_name: str,
    node_name: str,
    node_id: int,
    has_tex: bool,
    base_rgba: tuple[float, float, float, float],
    metallic: float,
    roughness: float,
    alpha_mode: str,
    emissive: tuple[float, float, float],
    game: str,
    source_shader: str = "",
    shader_category: str = "",
    tex_avg_rgba: tuple[int, int, int, int] | None = None,
    body_texture: bool = False,
) -> tuple[int, float] | None:
    """Returns `(material_kind, clearcoat)` or `None` to skip (`drop_shadow`, transparent lamp covers, zero-alpha placeholders)."""
    lo = mat_name.lower()
    nlo = node_name.lower()
    ss = source_shader.lower()
    sc = shader_category.lower()
    base_rgb = (base_rgba[0], base_rgba[1], base_rgba[2])
    base_alpha = base_rgba[3]

    # Skip zero-alpha invisible decal/placeholder overlays (e.g. MC3 `wheel_floating_poly`, `car_decal`)
    if alpha_mode == "BLEND" and base_alpha < 0.05:
        return None
    if any(k in lo for k in ("drop_shadow", "dropshadow", "ground_shadow", "shadowplane", "under_shadow", "flame_anim")):
        return None

    # Midnight Club: Los Angeles embeds authoritative Rockstar shader names in `extras.sourceShader`
    if game == "midnight-club-los-angeles" and ss:
        # `bumpedglass` is exclusively used for clear outer headlamp/taillamp/foglight lenses;
        # skipping it reveals the detailed 3D chrome reflectors, black bezels, and `CarLight` bulbs underneath.
        if ss == "bumpedglass":
            return None
        if ss in ("carglass", "ambientcarglass", "blackopaqueglass"):
            return (MAT_GLASS, 1.0)
        if ss in ("carpaintcustomizable", "ambientcarpaint", "carpaintnormalmapped"):
            return (MAT_PAINT, 0.96)
        if ss in ("chrome", "bumpedalphachrome", "anisotropicbilletmetal"):
            return (MAT_CHROME, 0.6)
        if ss in ("brushedmetal", "bumpedbrushedmetal", "rimmain"):
            return (MAT_ALLOY, 0.6)
        if ss == "wheelrubber":
            return (MAT_RUBBER, 0.0)
        if ss == "ambienttire":
            return (MAT_LIVERY if has_tex else MAT_RUBBER, 0.0)
        if ss in ("blackmatte", "ambientblackmatte", "underbody", "bumpersubframe", "carbonfiber", "licenseplate"):
            return (MAT_TRIM, 0.15)
        if ss == "wheelbrakerotor":
            return (MAT_ROTOR, 0.35)
        if ss == "brakecaliper":
            return (MAT_CALIPER, 0.7)
        if ss in ("carlight", "ambientcarlight"):
            combined = f"{lo} {nlo}"
            if "headlight" in combined or "bumper_f" in combined or "bike_cowl" in combined or "@hl/" in combined:
                return (MAT_HEADLAMP, 1.0)
            if "reverse" in combined:
                return (MAT_REVERSE, 0.8)
            return (MAT_TAILLAMP, 0.9)
        # Textured interior, trim, grill, engine bay, rim badges, bump-spec details
        return (MAT_LIVERY if has_tex else MAT_TRIM, 0.18 if node_id == 0 else 0.35)

    # Midnight Club 3: honor `extras.shader_category` from native PS2 materials
    if game == "midnight-club-3-remix" and sc:
        if sc == "drop_shadow":
            return None
        if (
            sc == "colored_glass"
            and alpha_mode == "BLEND"
            and base_alpha < 0.60
            and any(k in nlo for k in ("hl_glass", "tl_glass", "lense", "lens", "hlight", "tlight"))
        ):
            return None
        if sc == "carpaint":
            return (MAT_LIVERY, 0.96) if has_tex else (MAT_PAINT, 0.96)
        if sc in ("car_window", "colored_glass"):
            return (MAT_GLASS, 1.0)
        if sc == "rubber":
            return (MAT_LIVERY, 0.0) if has_tex else (MAT_RUBBER, 0.0)
        if sc in ("black_matte", "carbon_fiber", "aa_trim"):
            return (MAT_LIVERY, 0.18) if has_tex else (MAT_TRIM, 0.22)
        if sc in ("chrome", "aa_chrome", "masked_chrome"):
            if node_id in (1, 2, 3, 4):
                return (MAT_LIVERY, 0.60) if has_tex else (MAT_ALLOY, 0.65)
            return (MAT_LIVERY, 0.65) if has_tex else (MAT_CHROME, 0.60)
        if sc == "emissive_headlight":
            return (MAT_LIVERY, 0.85) if has_tex else (MAT_HEADLAMP, 1.0)
        if sc in ("emissive_taillight", "emissive_brakelight", "emissive_thirdbrakelight"):
            # Textured bumper/fender markers reuse emissive_taillight on UV decals; preserve their texture
            # unless the mesh node itself is a tail/brake lamp cluster or untextured.
            is_marker_on_body = has_tex and (
                alpha_mode == "MASK"
                or any(k in nlo for k in ("bumf", "shell", "fender", "door", "hood"))
            )
            if is_marker_on_body and not any(k in nlo for k in ("_tl_", "taillight", "brakelight", "_tk_")):
                return (MAT_LIVERY, 0.65)
            return (MAT_TAILLAMP, 0.9)
        if sc == "emissive_reverselight":
            if has_tex and alpha_mode == "MASK":
                return (MAT_LIVERY, 0.65)
            return (MAT_REVERSE, 0.8)
        if sc in ("lit_textured", "default_shiny", "licenseplate", "composite_material_wrapper", "material_wrapper"):
            if "carpaint" in lo and not has_tex:
                return (MAT_PAINT, 0.96)
            if has_tex:
                cc = 0.0 if (node_id in (1, 2, 3, 4) and ("tire" in lo or "tyre" in lo)) else (0.86 if node_id == 0 else 0.48)
                return (MAT_LIVERY, cc)
            if node_id in (1, 2, 3, 4):
                lum = 0.3 * base_rgb[0] + 0.59 * base_rgb[1] + 0.11 * base_rgb[2]
                return (MAT_RUBBER, 0.0) if lum < 0.22 else (MAT_ALLOY, 0.6)
            return (MAT_PAINT, 0.92) if sc == "default_shiny" else (MAT_TRIM, 0.22)

    # Midnight Club 3 fallback: skip semi-transparent `colored_glass` outer lamp lens covers that otherwise black out emissive lamps
    if (
        game == "midnight-club-3-remix"
        and alpha_mode == "BLEND"
        and base_alpha < 0.60
        and "glass" in lo
        and any(k in nlo for k in ("hl_glass", "tl_glass", "lense", "lens", "hlight", "tlight"))
    ):
        return None

    # Gran Turismo 4: `mat-1` + `BLEND` (and `mat1/MASK` sharing cyan glass textures) draws windows;
    # non-glass `mat-1+vc/BLEND` overlays are coplanar PS2 glow passes that Z-fight opaque headlights.
    if game == "gran-turismo-4" and node_id == 0 and tex_avg_rgba is not None:
        ar, ag, ab, _aa = tex_avg_rgba
        # Teal bodywork uses the same palette. Keep its wheel-arch alpha mask.
        window_pass = alpha_mode == "BLEND" or ("/mat1/mask/" in lo and not body_texture)
        is_cyan_glass = window_pass and ab >= ar + 22 and ag >= ar + 16 and ar < 65
        is_dark_glass = (alpha_mode == "BLEND" and "mat-1" in lo and max(ar, ag, ab) < 70)
        if is_cyan_glass or is_dark_glass:
            return (MAT_GLASS, 1.0)
        if alpha_mode == "BLEND" and "mat-1+vc" in lo:
            return None
    elif game == "gran-turismo-4" and node_id == 0 and alpha_mode == "BLEND" and "mat-1" in lo:
        return (MAT_GLASS, 1.0)

    # Ford Racing 2: untextured `Header untextured 0x...` materials encode tinted windows, clear lamp covers, and trim
    if game == "ford-racing-2" and not has_tex:
        if alpha_mode == "BLEND":
            if base_alpha < 0.35:
                return None
            return (MAT_GLASS, 1.0)
        return (MAT_TRIM, 0.22)

    if "brakes/" in lo or "brk_" in lo or "rotor" in lo or "disc" in lo:
        return (MAT_ROTOR, 0.35)
    if "caliper" in lo:
        return (MAT_CALIPER, 0.7)
    if "reverselight" in lo or "reverse_light" in lo:
        return (MAT_REVERSE, 0.8)
    if max(emissive) > 0.25 or "brakelight" in lo or "brake_light" in lo or "taillight" in lo or "tail_light" in lo:
        if "head" in lo or "front" in lo:
            return (MAT_HEADLAMP, 1.0)
        if "reverse" in lo:
            return (MAT_REVERSE, 0.8)
        return (MAT_TAILLAMP, 0.9)
    if "headlight" in lo or "head_light" in lo:
        return (MAT_HEADLAMP, 1.0)
    if "glass" in lo or "window" in lo or "windshield" in lo or (alpha_mode == "BLEND" and not has_tex and roughness < 0.25):
        return (MAT_GLASS, 1.0)
    if "chrome" in lo or (metallic > 0.85 and roughness < 0.22 and not has_tex):
        return (MAT_CHROME, 0.6)
    if any(k in lo for k in ("rubber", "tire", "tyre")) or any(k in nlo for k in ("tire", "tyre")):
        return (MAT_LIVERY if has_tex else MAT_RUBBER, 0.0)
    if "carpaint" in lo or "body_paint" in lo or ("paint" in lo and not has_tex and game in ("midnight-club-3-remix", "midnight-club-los-angeles")):
        return (MAT_PAINT, 0.96)
    if has_tex:
        # Textured livery/panel/wheel: clearcoat high on body, zero on tires, satin on wheel rims
        if game == "gran-turismo-4" and node_id == 0 and tex_avg_rgba is not None:
            # GT4 Tex1 alpha (0..128) encodes reflection intensity on body panels
            ref_a = min(1.0, max(0.28, tex_avg_rgba[3] / 128.0))
            return (MAT_LIVERY, ref_a * 0.92)
        cc = 0.0 if (node_id in (1, 2, 3, 4) and ("tire" in lo or "tyre" in lo)) else (0.86 if node_id == 0 else 0.45)
        return (MAT_LIVERY, cc)
    if node_id in (1, 2, 3, 4):
        lum = 0.3 * base_rgb[0] + 0.59 * base_rgb[1] + 0.11 * base_rgb[2]
        return (MAT_RUBBER, 0.0) if lum < 0.22 else (MAT_ALLOY, 0.6)
    if not has_tex and max(base_rgb) < 0.08:
        return (MAT_TRIM, 0.15)
    if "carbon" in lo or "matte" in lo or "interior" in lo or "black" in lo or "trim" in lo:
        return (MAT_TRIM, 0.22)
    return (MAT_PAINT, 0.92)


def _resize_rgba_safe(im: Image.Image, size: tuple[int, int]) -> Image.Image:
    """Resizes RGBA images without Lanczos dark/white ringing around transparent alpha cutouts."""
    im = im.convert("RGBA")
    extrema = im.getextrema()
    has_trans = extrema[3][0] < 255
    if not has_trans:
        return im.resize(size, Image.Resampling.LANCZOS)
    # Premultiply RGB by alpha, resize with BILINEAR (non-negative kernel), then un-premultiply cleanly
    px = bytearray(im.tobytes())
    for i in range(0, len(px), 4):
        a = px[i + 3]
        if a == 0:
            px[i] = px[i + 1] = px[i + 2] = 0
        elif a < 255:
            px[i] = (px[i] * a + 127) // 255
            px[i + 1] = (px[i + 1] * a + 127) // 255
            px[i + 2] = (px[i + 2] * a + 127) // 255
    premul = Image.frombytes("RGBA", im.size, bytes(px)).resize(size, Image.Resampling.BILINEAR)
    out = bytearray(premul.tobytes())
    for i in range(0, len(out), 4):
        a = out[i + 3]
        if a == 0:
            out[i] = out[i + 1] = out[i + 2] = 0
        elif a < 255:
            out[i] = min(255, (out[i] * 255 + a // 2) // a)
            out[i + 1] = min(255, (out[i + 1] * 255 + a // 2) // a)
            out[i + 2] = min(255, (out[i + 2] * 255 + a // 2) // a)
    return Image.frombytes("RGBA", size, bytes(out))


def _paste_with_edge_bleed(atlas: Image.Image, im: Image.Image, x: int, y: int, pad: int) -> None:
    """Pastes `im` at `(x, y)` and extrudes its 1px border outward by `pad` pixels on all 4 sides + corners.
    Prevents white/black gutter bleeding across mipmap levels 0..2."""
    w, h = im.size
    atlas.paste(im, (x, y))
    if pad <= 0 or w <= 0 or h <= 0:
        return
    top_row = im.crop((0, 0, w, 1))
    bot_row = im.crop((0, h - 1, w, h))
    left_col = im.crop((0, 0, 1, h))
    right_col = im.crop((w - 1, 0, w, h))
    for k in range(1, pad + 1):
        atlas.paste(top_row, (x, y - k))
        atlas.paste(bot_row, (x, y + h - 1 + k))
        atlas.paste(left_col, (x - k, y))
        atlas.paste(right_col, (x + w - 1 + k, y))
    tl = im.getpixel((0, 0))
    tr = im.getpixel((w - 1, 0))
    bl = im.getpixel((0, h - 1))
    br = im.getpixel((w - 1, h - 1))
    atlas.paste(Image.new("RGBA", (pad, pad), tl), (x - pad, y - pad))
    atlas.paste(Image.new("RGBA", (pad, pad), tr), (x + w, y - pad))
    atlas.paste(Image.new("RGBA", (pad, pad), bl), (x - pad, y + h))
    atlas.paste(Image.new("RGBA", (pad, pad), br), (x + w, y + h))


def pack_texture_atlas(images: dict[int, Image.Image], max_dim: int = 2048) -> tuple[Image.Image | None, dict[int, tuple[float, float, float, float]]]:
    """Packs per-car textures into one clean RGBA8 atlas with 8px edge-extruded gutter and returns UV rects `(u0, v0, du, dv)`."""
    if not images:
        return None, {}
    pad = 8
    # Plan with dimensions only. Lower the largest tiles first and resample
    # once from the original so badges never shrink just because a car has many tiles.
    def try_pack(atlas_sz: int, cap: int):
        sizes = []
        for img_idx, im in images.items():
            scale = min(1.0, cap / max(im.size))
            sizes.append((max(1, round(im.height * scale)), max(1, round(im.width * scale)), img_idx))
        x, y, row_h = pad, pad, 0
        rects = {}
        for h, w, img_idx in sorted(sizes, key=lambda item: item[:2], reverse=True):
            if w + 2 * pad > atlas_sz:
                return None
            if x + w + pad > atlas_sz:
                x = pad
                y += row_h + 2 * pad
                row_h = 0
            if y + h + pad > atlas_sz:
                return None
            rects[img_idx] = (x, y, w, h)
            x += w + 2 * pad
            row_h = max(row_h, h)
        return rects

    cap = min(1024, max_dim - 2 * pad)
    atlas_sz = min(256, max_dim)
    while cap >= 4:
        placed = try_pack(atlas_sz, cap)
        if placed is not None:
            break
        if atlas_sz < max_dim:
            atlas_sz = min(atlas_sz * 2, max_dim)
        else:
            cap = int(cap * 0.75)
    else:
        return None, {}

    atlas = Image.new("RGBA", (atlas_sz, atlas_sz), (0, 0, 0, 0))
    uv_rects = {}
    for img_idx, (x, y, w, h) in placed.items():
        im = images[img_idx]
        if im.size != (w, h):
            im = _resize_rgba_safe(im, (w, h))
        _paste_with_edge_bleed(atlas, im, x, y, pad)
        # Half-texel inset avoids bilinear sampling across edge discontinuity
        u0 = (x + 0.5) / atlas_sz
        v0 = (y + 0.5) / atlas_sz
        du = max(0.0, (w - 1.0) / atlas_sz)
        dv = max(0.0, (h - 1.0) / atlas_sz)
        uv_rects[img_idx] = (u0, v0, du, dv)
    return atlas, uv_rects


def _normalize_tri_uv_axis(vals: tuple[float, float, float]) -> tuple[float, float, float]:
    """Shifts a triangle's 3 UV coordinates coherently by a shared integer offset into [0, 1]
    so triangles touching u=1.0, v=1.0, v=0.0, or u=2.0 never snap backwards across the atlas tile."""
    vmin = min(vals)
    vmax = max(vals)
    if vmin >= -1e-4 and vmax <= 1.0 + 1e-4:
        return (
            min(1.0, max(0.0, vals[0])),
            min(1.0, max(0.0, vals[1])),
            min(1.0, max(0.0, vals[2])),
        )
    s = math.floor(vmin)
    if vmax - s <= 1.0 + 1e-4:
        return (
            min(1.0, max(0.0, vals[0] - s)),
            min(1.0, max(0.0, vals[1] - s)),
            min(1.0, max(0.0, vals[2] - s)),
        )
    s2 = math.floor(vmax)
    if vmin - s2 >= -1e-4:
        return (
            min(1.0, max(0.0, vals[0] - s2)),
            min(1.0, max(0.0, vals[1] - s2)),
            min(1.0, max(0.0, vals[2] - s2)),
        )
    sm = math.floor(0.5 * (vmin + vmax))
    return (
        min(1.0, max(0.0, vals[0] - sm)),
        min(1.0, max(0.0, vals[1] - sm)),
        min(1.0, max(0.0, vals[2] - sm)),
    )


def _lin_to_srgb_u8(c: float) -> int:
    c = min(1.0, max(0.0, c))
    return int(round((c ** (1.0 / 2.2)) * 255.0))


def _fallback_tangent(nx: float, ny: float, nz: float) -> tuple[float, float, float, float]:
    """Returns a unit tangent orthogonal to `(nx, ny, nz)` when UVs are degenerate."""
    rx, ry, rz = (0.0, 1.0, 0.0) if abs(nx) > 0.9 else (1.0, 0.0, 0.0)
    dot_nr = nx * rx + ny * ry + nz * rz
    tx, ty, tz = rx - nx * dot_nr, ry - ny * dot_nr, rz - nz * dot_nr
    t_len = math.sqrt(tx * tx + ty * ty + tz * tz)
    if t_len > 1e-6:
        return (tx / t_len, ty / t_len, tz / t_len, 1.0)
    return (0.0, 0.0, 1.0, 1.0)


def compute_tangents(
    pos: list[tuple[float, float, float]],
    nrm: list[tuple[float, float, float]],
    uv: list[tuple[float, float]],
    idx: list[int],
) -> list[tuple[float, float, float, float]]:
    """Computes Gram-Schmidt orthonormalized Lengyel tangents (`tx, ty, tz, sign`)."""
    nv = len(pos)
    if nv == 0:
        return []
    t1x = [0.0] * nv
    t1y = [0.0] * nv
    t1z = [0.0] * nv
    t2x = [0.0] * nv
    t2y = [0.0] * nv
    t2z = [0.0] * nv

    for ti in range(0, len(idx) - 2, 3):
        i0, i1, i2 = idx[ti], idx[ti + 1], idx[ti + 2]
        p0, p1, p2 = pos[i0], pos[i1], pos[i2]
        w0, w1, w2 = uv[i0], uv[i1], uv[i2]
        du1 = w1[0] - w0[0]
        dv1 = w1[1] - w0[1]
        du2 = w2[0] - w0[0]
        dv2 = w2[1] - w0[1]
        det = du1 * dv2 - du2 * dv1
        if abs(det) <= 1e-10:
            continue
        inv = max(-1e6, min(1e6, 1.0 / det))
        dx1, dy1, dz1 = p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]
        dx2, dy2, dz2 = p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]
        sx = (dv2 * dx1 - dv1 * dx2) * inv
        sy = (dv2 * dy1 - dv1 * dy2) * inv
        sz = (dv2 * dz1 - dv1 * dz2) * inv
        bx = (du1 * dx2 - du2 * dx1) * inv
        by = (du1 * dy2 - du2 * dy1) * inv
        bz = (du1 * dz2 - du2 * dz1) * inv
        for vi in (i0, i1, i2):
            t1x[vi] += sx
            t1y[vi] += sy
            t1z[vi] += sz
            t2x[vi] += bx
            t2y[vi] += by
            t2z[vi] += bz

    out: list[tuple[float, float, float, float]] = []
    for i in range(nv):
        nx, ny, nz = nrm[i]
        ax, ay, az = t1x[i], t1y[i], t1z[i]
        dot_nt = nx * ax + ny * ay + nz * az
        px, py, pz = ax - nx * dot_nt, ay - ny * dot_nt, az - nz * dot_nt
        ln = math.sqrt(px * px + py * py + pz * pz)
        if ln <= 1e-6:
            out.append(_fallback_tangent(nx, ny, nz))
            continue
        tx, ty, tz = px / ln, py / ln, pz / ln
        cx = ny * tz - nz * ty
        cy = nz * tx - nx * tz
        cz = nx * ty - ny * tx
        sign = -1.0 if (cx * t2x[i] + cy * t2y[i] + cz * t2z[i]) < 0.0 else 1.0
        out.append((tx, ty, tz, sign))
    return out


def _recompute_welded_body_normals(prims: list, crease_deg: float = 48.0) -> list:
    """Recomputes smooth area-weighted geometric normals welded across split primitives
    and across the Z=0 centerline within `crease_deg`, deduplicating matching vertices so
    indexed meshes stay compact instead of expanding into 3x triangle soup."""
    cos_crease = math.cos(math.radians(crease_deg))
    # Map (quantized 3D position, material_kind) -> list of (area_weighted_nx, ny, nz, unit_nx, ny, nz)
    pos_faces: dict[tuple[int, int, int, int], list[tuple[float, float, float, float, float, float]]] = {}
    prim_tri_normals: list[list[tuple[float, float, float]]] = []

    for s_pos, _w_nrm, _w_uv, idx_raw, _rgba8, mk, _img, _cc in prims:
        tri_ns: list[tuple[float, float, float]] = []
        for t in range(0, len(idx_raw) - 2, 3):
            a = s_pos[idx_raw[t]]
            b = s_pos[idx_raw[t + 1]]
            c = s_pos[idx_raw[t + 2]]
            e1x, e1y, e1z = b[0] - a[0], b[1] - a[1], b[2] - a[2]
            e2x, e2y, e2z = c[0] - a[0], c[1] - a[1], c[2] - a[2]
            fx = e1y * e2z - e1z * e2y
            fy = e1z * e2x - e1x * e2z
            fz = e1x * e2y - e1y * e2x
            ln = math.sqrt(fx * fx + fy * fy + fz * fz)
            if ln > 1e-10:
                ux, uy, uz = fx / ln, fy / ln, fz / ln
                tri_ns.append((ux, uy, uz))
                entry = (fx, fy, fz, ux, uy, uz)
                for p in (a, b, c):
                    key = (round(p[0] * 2000.0), round(p[1] * 2000.0), round(p[2] * 2000.0), mk)
                    pos_faces.setdefault(key, []).append(entry)
            else:
                tri_ns.append((0.0, 1.0, 0.0))
        prim_tri_normals.append(tri_ns)

    out_prims = []
    for p_i, (s_pos, _w_nrm, w_uv, idx_raw, rgba8, mk, img, cc) in enumerate(prims):
        tri_ns = prim_tri_normals[p_i]
        new_pos = []
        new_nrm = []
        new_uv = []
        new_idx = []
        v_dedup: dict[tuple[int, int, int, int, int, int, int, int], int] = {}
        for t_i in range(0, len(idx_raw) - 2, 3):
            ux, uy, uz = tri_ns[t_i // 3]
            for corner in range(3):
                vi = idx_raw[t_i + corner]
                p = s_pos[vi]
                uv = w_uv[vi]
                key = (round(p[0] * 2000.0), round(p[1] * 2000.0), round(p[2] * 2000.0), mk)
                ax, ay, az = 0.0, 0.0, 0.0
                for fx, fy, fz, oux, ouy, ouz in pos_faces.get(key, ()):
                    if ux * oux + uy * ouy + uz * ouz >= cos_crease:
                        ax += fx
                        ay += fy
                        az += fz
                ln = math.sqrt(ax * ax + ay * ay + az * az)
                wn = (ax / ln, ay / ln, az / ln) if ln > 1e-10 else (ux, uy, uz)
                dkey = (
                    round(p[0] * 10000.0),
                    round(p[1] * 10000.0),
                    round(p[2] * 10000.0),
                    round(wn[0] * 1024.0),
                    round(wn[1] * 1024.0),
                    round(wn[2] * 1024.0),
                    round(uv[0] * 65536.0),
                    round(uv[1] * 65536.0),
                )
                out_vi = v_dedup.get(dkey)
                if out_vi is None:
                    out_vi = len(new_pos)
                    v_dedup[dkey] = out_vi
                    new_pos.append(p)
                    new_nrm.append(wn)
                    new_uv.append(uv)
                new_idx.append(out_vi)
        out_prims.append((new_pos, new_nrm, new_uv, new_idx, rgba8, mk, img, cc))
    return out_prims


def _viper_front_panels(paint: tuple[int, int, int, int]) -> list[tuple]:
    """Fit the open MC3 nose in car space, after centering and before subdivision."""
    parts = []

    def loft(rows: list[list[tuple[float, float, float]]], kind: int = MAT_PAINT) -> None:
        width = len(rows[0])
        points = [p for row in rows for p in row]
        indices = []
        for row in range(len(rows) - 1):
            for col in range(width - 1):
                i = row * width + col
                indices.extend((i, i + 1, i + width, i + 1, i + width + 1, i + width))
        parts.append((points, [(0, 1, 0)] * len(points), [(0, 0)] * len(points), indices,
                      paint, kind, None, 0.96 if kind == MAT_PAINT else 0.15))

    # (longitudinal station, fender height, half-width, center rise) in meters.
    # The rear edge bows around the windshield. Two shallow power bulges
    # blend into the leading edge between the existing lamp housings.
    hood = []
    for x, y, half, rise in (
        (0.34, 0.898, 0.737, 0.026), (0.55, 0.863, 0.74, 0.04),
        (0.767, 0.853, 0.725, 0.05), (1.204, 0.843, 0.668, 0.056),
        (1.851, 0.803, 0.552, 0.032), (1.952, 0.774, 0.529, 0.023),
        (2.106, 0.687, 0.488, 0.017), (2.19, 0.614, 0.465, 0.0),
    ):
        row = []
        for t in (-1, -0.94, -0.72, -0.58, -0.48, 0, 0.48, 0.58, 0.72, 0.94, 1):
            bow = 0.86 * max(0, 0.68 - x) + 0.035
            crown = (1 - t * t) + (0.20 if abs(t) == 0.58 else 0)
            row.append((x + bow * (1 - t * t), y + rise * crown, t * half))
        hood.append(row)
    loft(hood)

    # Follow the lower edge of each headlight back to the wheel opening.
    rim = [(2.225, 0), (2.19, 0.46), (2.176, 0.541), (2.157, 0.665),
           (2.076, 0.797), (2.013, 0.88), (1.971, 0.934), (1.875, 0.978), (1.852, 0.98)]
    rim = [(x, -z) for x, z in reversed(rim[1:])] + rim

    def band(h: float, offset: float) -> list[tuple[float, float, float]]:
        return [(x + offset * (1 - abs(z) ** 6), h, z) for x, z in rim]

    loft([band(0.617, -0.012), band(0.601, 0.008), band(0.53, 0.03),
          band(0.478, 0.032), band(0.456, 0.01)])
    loft([band(0.47, -0.012), band(0.44, -0.04), band(0.19, -0.04), band(0.17, 0)], MAT_TRIM)
    loft([band(0.2, 0.012), band(0.18, 0.044), band(0.132, 0.048), band(0.115, 0.0)])
    loft([band(0.133, 0.048), band(0.12, 0.067), band(0.101, 0.064), band(0.1, -0.08)], MAT_TRIM)
    for side in (-1, 1):
        for start, end in ((2, 4), (6, 8)):
            span = slice(8 + start, 9 + end) if side > 0 else slice(8 - end, 9 - start)
            loft([band(h, offset)[span] for h, offset in
                  ((0.48, 0.02), (0.41, 0.025), (0.21, 0.038), (0.16, 0.03))])
    loft([[(x, y, z) for z in (-width, 0, width)]
          for x, y, width in ((2.24, 0.49, 0.08), (2.26, 0.43, 0.052),
                              (2.27, 0.23, 0.035), (2.26, 0.17, 0.085))])
    for h in (0.24, 0.30, 0.36, 0.42):
        loft([band(h, -0.008)[5:-5], band(h - 0.012, -0.002)[5:-5]], MAT_ALLOY)
    return _recompute_welded_body_normals(parts)


def _fr2_livery_material(
    prim: dict, materials: list[dict], texture_size: Callable[[int], tuple[int, int] | None]
) -> int | None:
    """Some stock bodies default to an 8px paint chip before their full race liveries."""
    default = prim.get("material")
    mappings = prim.get("extensions", {}).get("KHR_materials_variants", {}).get("mappings", [])
    if not mappings or default is None or not 0 <= default < len(materials):
        return default

    def size(index: int) -> tuple[int, int] | None:
        pbr = materials[index].get("pbrMetallicRoughness", {})
        tex = pbr.get("baseColorTexture", {}).get("index")
        return texture_size(tex) if tex is not None else None

    name = materials[default].get("name")
    if name and size(default) == (8, 8):
        for mapping in mappings:
            variant = mapping.get("material")
            if variant is None or not 0 <= variant < len(materials) or materials[variant].get("name") != name:
                continue
            dimensions = size(variant)
            if dimensions and min(dimensions) >= 64:
                return variant
    return default


def _clamp_projected_uvs(
    image: Image.Image, uv: list[tuple[float, float]]
) -> tuple[Image.Image, list[tuple[float, float]]]:
    """Bake CLAMP_TO_EDGE into an atlas tile without folding or stretching triangles."""
    if not uv:
        return image, uv
    w, h = image.size
    us, vs = zip(*uv)
    left, right = max(0, math.ceil(-min(us) * (w - 1))), max(0, math.ceil((max(us) - 1) * (w - 1)))
    top, bottom = max(0, math.ceil(-min(vs) * (h - 1))), max(0, math.ceil((max(vs) - 1) * (h - 1)))
    width, height = w + left + right, h + top + bottom
    if max(left, right, top, bottom) == 0:
        return image, uv
    if max(width, height) > 1024 or max(left, right, top, bottom) <= 1:
        return image, [(min(1, max(0, u)), min(1, max(0, v))) for u, v in uv]
    tile = Image.new("RGBA", (width, height))
    tile.paste(image, (left, top))
    # Extend rows first so the new columns also include the four corners.
    for y, start, count in ((0, 0, top), (h - 1, top + h, bottom)):
        if count:
            row = image.crop((0, y, w, y + 1))
            tile.paste(row.resize((w, count), Image.Resampling.NEAREST), (left, start))
    for x, start, count in ((left, 0, left), (left + w - 1, left + w, right)):
        if count:
            column = tile.crop((x, 0, x + 1, height))
            tile.paste(column.resize((count, height), Image.Resampling.NEAREST), (start, 0))
    return tile, [((u * (w - 1) + left) / max(1, width - 1),
                   (v * (h - 1) + top) / max(1, height - 1)) for u, v in uv]


def _gt4_reflection_passes(gltf: dict, mesh: dict) -> set[int]:
    """The paired BLEND pass carries environment masks, not visible window colors."""
    opaque = set()
    overlays = {}
    for index, prim in enumerate(mesh.get("primitives", [])):
        pos = prim.get("attributes", {}).get("POSITION")
        mat = prim.get("material")
        if prim.get("mode", 4) != 4 or pos is None or mat is None or mat >= len(gltf.get("materials", [])):
            continue
        accessor = gltf["accessors"][pos]
        if "min" not in accessor or "max" not in accessor:
            continue
        bounds = tuple(accessor["min"] + accessor["max"])
        material = gltf["materials"][mat]
        name = material.get("name", "")
        if name.endswith("/mat-1/BLEND/paint0") and material.get("alphaMode") == "BLEND":
            overlays[index] = bounds
        elif name.endswith("/OPAQUE/paint0") and material.get("alphaMode", "OPAQUE") == "OPAQUE":
            opaque.add(bounds)
    return {index for index, bounds in overlays.items() if bounds in opaque}


@cache
def _gt4_materials() -> dict:
    return json.loads(pathlib.Path(__file__).with_name("gt4_materials.json").read_text())


def _gt4_passes(path: pathlib.Path, raw: bytes) -> dict[str, str]:
    """Use the reviewed donor GLB. Material numbers change across body revisions."""
    entry = _gt4_materials().get(path.stem)
    if entry is None or hashlib.sha256(raw).hexdigest() != entry["sha256"]:
        return {}
    return entry["materials"]


def _read_primitives(
    glb_path: pathlib.Path, game: str, accent_rgba: tuple[int, int, int, int],
    is_viper: bool = False, wheels_only: bool = False,
) -> tuple[list[tuple], dict[int, Image.Image]]:
    """Decode one GLB into car-local coordinates before body placement."""
    raw = glb_path.read_bytes()
    gltf, bin_buf = _decode_glb(glb_path, raw)
    passes = _gt4_passes(glb_path, raw) if game == "gran-turismo-4" else {}
    gt4_body = game == "gran-turismo-4" and not wheels_only
    axle = gt4_axles.reviewed_mesh(glb_path.stem, raw) if gt4_body else None
    door = gt4_doors.reviewed_pose(glb_path.stem, raw) if gt4_body else None
    del raw
    nodes = gltf.get("nodes", [])
    meshes = gltf.get("meshes", [])
    materials = gltf.get("materials", [])
    textures = gltf.get("textures", [])
    images_meta = gltf.get("images", [])

    # Build parent -> world matrix for every node in default scene
    scene_idx = gltf.get("scene", 0)
    scenes = gltf.get("scenes", [])
    roots = scenes[scene_idx].get("nodes", []) if scenes else list(range(len(nodes)))

    world_mats: dict[int, list[float]] = {}
    node_ancestors: dict[int, str] = {}

    def walk(ni: int, parent_m: list[float], path_name: str):
        n = nodes[ni]
        if "matrix" in n:
            lm = list(n["matrix"])
        else:
            lm = mat4_from_trs(n.get("translation"), n.get("rotation"), n.get("scale"))
        wm = mat4_mul(parent_m, lm)
        world_mats[ni] = wm
        nm = f"{path_name}/{n.get('name', '')}"
        node_ancestors[ni] = nm
        for ch in n.get("children", []):
            walk(ch, wm, nm)

    for r in roots:
        walk(r, mat4_identity(), "")

    # Decode referenced images lazily + cache mean RGBA color for glass/Tex1 clearcoat heuristics
    decoded_imgs: dict[int, Image.Image] = {}
    img_avg_rgba: dict[int, tuple[int, int, int, int]] = {}

    def load_image_idx(tex_idx: int) -> int | None:
        if tex_idx is None or tex_idx >= len(textures):
            return None
        img_idx = textures[tex_idx].get("source")
        if img_idx is None or img_idx >= len(images_meta):
            return None
        if img_idx in decoded_imgs:
            return img_idx
        im_info = images_meta[img_idx]
        bv_idx = im_info.get("bufferView")
        if bv_idx is None:
            return None
        bv = gltf["bufferViews"][bv_idx]
        off = bv.get("byteOffset", 0)
        ln = bv["byteLength"]
        raw_img = bin_buf[off : off + ln]
        try:
            rgba_im = Image.open(io.BytesIO(raw_img)).convert("RGBA")
            decoded_imgs[img_idx] = rgba_im
            tiny = rgba_im.resize((1, 1), Image.Resampling.BOX).getpixel((0, 0))
            img_avg_rgba[img_idx] = (int(tiny[0]), int(tiny[1]), int(tiny[2]), int(tiny[3]))
            return img_idx
        except Exception:
            return None

    def texture_size(tex_idx: int) -> tuple[int, int] | None:
        image = load_image_idx(tex_idx)
        return decoded_imgs[image].size if image is not None else None

    # Coordinate conversion: glTF -> Frankenrace (+X forward, +Y up, +Z right)
    # Note: Ford Racing 2 GLBs are left-handed (+Z forward, +Y up, +X right), so mapping
    # `(gx, gy, gz) -> (gz, gy, gx)` preserves true left/right orientation (fixing mirrored
    # plates/badges) and we flip triangle index winding below to restore right-handed outward faces.
    fr2 = game == "ford-racing-2"

    def to_fr(p: tuple[float, float, float]) -> tuple[float, float, float]:
        gx, gy, gz = p
        return (gz, gy, gx) if fr2 else (-gz, gy, gx)

    # First pass: gather raw transformed primitives into node buckets (0=body, 1..4=wheels)
    # Each entry: (node_id, pos_list, nrm_list, uv_list, idx_list, rgba8, mat_kind, img_idx_or_none, clearcoat)
    raw_prims = []
    # Deduplicate multi-paint GT4 duplicates (keep only paint0 / untagged so we don't draw 2 overlapping bodies!)
    for ni, wm in world_mats.items():
        n = nodes[ni]
        mi = n.get("mesh")
        if mi is None or mi >= len(meshes):
            continue
        full_name = node_ancestors.get(ni, n.get("name", ""))
        if game == "forza-4":
            # The archive encodes LF/RF/LR/RR in the group, including rotors.
            # Cockpit steering wheels must stay attached to the cabin.
            group = n.get("name", "").split("/")[0]
            part, _, corner = group.partition("_")
            node_bucket = 0
            if part in ("tire", "rim", "rotor", "caliper"):
                node_bucket = 1 + ("lf", "rf", "lr", "rr").index(corner)
                if part == "caliper":
                    node_bucket += 4
        else:
            node_bucket = classify_node(full_name)
        if node_bucket is None or (wheels_only and node_bucket == 0):
            continue

        mesh = meshes[mi]
        overlays = _gt4_reflection_passes(gltf, mesh) if game == "gran-turismo-4" and node_bucket == 0 else set()
        for prim_index, prim in enumerate(mesh.get("primitives", [])):
            if prim.get("mode", 4) != 4:
                continue
            attrs = prim.get("attributes", {})
            if "POSITION" not in attrs:
                continue
            mat_idx = (
                _fr2_livery_material(prim, materials, texture_size)
                if fr2 else prim.get("material")
            )
            mat = materials[mat_idx] if (mat_idx is not None and mat_idx < len(materials)) else {}
            mat_name = mat.get("name", "")
            # GT4 GLBs embed alternate paint swatches as `.../paint1`, `.../paint2`, etc.
            # Keep only `paint0` (or materials without `/paintN`) so geometry doesn't Z-fight!
            pm = re.search(r"/paint(\d+)$", mat_name)
            if pm and int(pm.group(1)) != 0:
                continue

            pbr = mat.get("pbrMetallicRoughness", {})
            base_f = pbr.get("baseColorFactor", [1.0, 1.0, 1.0, 1.0])
            base_rgba = (
                float(base_f[0]),
                float(base_f[1]),
                float(base_f[2]),
                float(base_f[3]) if len(base_f) >= 4 else 1.0,
            )
            metallic = float(pbr.get("metallicFactor", 0.2))
            roughness = float(pbr.get("roughnessFactor", 0.4))
            alpha_mode = mat.get("alphaMode", "OPAQUE")
            emissive = tuple(mat.get("emissiveFactor", [0.0, 0.0, 0.0]))
            source_shader = str(mat.get("extras", {}).get("sourceShader", ""))
            shader_category = str(mat.get("extras", {}).get("shader_category", ""))
            tex_ref = pbr.get("baseColorTexture", {}).get("index")
            img_idx = load_image_idx(tex_ref) if tex_ref is not None else None
            # Opaque FM4 materials store useful RGB even under zero alpha.
            # Keep a separate tile if a cutout also samples the same image.
            if game == "forza-4" and img_idx is not None and alpha_mode == "OPAQUE":
                opaque = len(images_meta) + img_idx
                if opaque not in decoded_imgs:
                    decoded_imgs[opaque] = decoded_imgs[img_idx].copy()
                    decoded_imgs[opaque].putalpha(255)
                img_idx = opaque
            tex_avg = img_avg_rgba.get(img_idx) if img_idx is not None else None

            mat_res = classify_material(
                mat_name,
                full_name,
                node_bucket if node_bucket >= 0 else 1,
                img_idx is not None,
                base_rgba,
                metallic,
                roughness,
                alpha_mode,
                emissive,
                game,
                source_shader,
                shader_category,
                tex_avg,
                body_texture=node_bucket == 0 and passes.get(mat_name) == "body_texture",
            )
            if mat_res is None:
                continue
            mat_kind, clearcoat = mat_res
            if node_bucket != 0 and tex_ref is not None and img_idx is None:
                raise ValueError(f"unreadable wheel texture {tex_ref} on {full_name}")
            # Preserve the normal glass path for clear lenses. Only suppress
            # masks that would otherwise be painted over their opaque backing.
            if prim_index in overlays and mat_kind == MAT_LIVERY:
                continue

            # Look up the original material before the cabin-height fallback
            # can turn a tall TVR reflection layer into a solid pane of glass.
            layer = passes.get(mat_name) if mat_kind == MAT_LIVERY else None
            pos_raw = read_accessor(gltf, bin_buf, attrs["POSITION"])
            nrm_raw = read_accessor(gltf, bin_buf, attrs["NORMAL"]) if "NORMAL" in attrs else None
            uv_raw = read_accessor(gltf, bin_buf, attrs["TEXCOORD_0"]) if "TEXCOORD_0" in attrs else None
            if "indices" in prim:
                idx_raw = [x[0] for x in read_accessor(gltf, bin_buf, prim["indices"])]
            else:
                idx_raw = list(range(len(pos_raw)))
            if len(idx_raw) < 3:
                continue
            if fr2:
                # Restore right-handed outward winding after `(gx, gy, gz) -> (gz, gy, gx)` reflection
                for ti in range(0, len(idx_raw) - 2, 3):
                    idx_raw[ti + 1], idx_raw[ti + 2] = idx_raw[ti + 2], idx_raw[ti + 1]

            w_pos = [to_fr(transform_point(wm, p)) for p in pos_raw]
            if nrm_raw:
                w_nrm = [to_fr(transform_normal(wm, nm)) for nm in nrm_raw]
            else:
                w_nrm = [(0.0, 1.0, 0.0)] * len(w_pos)
            w_uv = [(float(u[0]), float(u[1])) for u in uv_raw] if uv_raw else [(0.0, 0.0)] * len(w_pos)

            if game == "gran-turismo-4" and node_bucket == 0 and img_idx is not None and w_pos:
                # A second environment pass can cover multiple cabin panes
                # and pillars, so its bounds need not match a single base mesh.
                low = min(p[1] for p in w_pos)
                high = max(p[1] for p in w_pos)
                if (low > 0.5 and high - low > 0.24 and alpha_mode == "BLEND"
                        and mat_name.endswith("/mat-1/BLEND/paint0")):
                    mat_kind, clearcoat = MAT_GLASS, 1.0
                if mat_kind == MAT_LIVERY and alpha_mode != "BLEND":
                    sampler_idx = textures[tex_ref].get("sampler")
                    samplers = gltf.get("samplers", [])
                    valid = sampler_idx is not None and 0 <= sampler_idx < len(samplers)
                    sampler = samplers[sampler_idx] if valid else {}
                    if sampler.get("wrapT") == 33071 and sampler.get("wrapS") == 33071:
                        image, w_uv = _clamp_projected_uvs(decoded_imgs[img_idx], w_uv)
                        if image is not decoded_imgs[img_idx]:
                            img_idx = len(images_meta) + len(decoded_imgs)
                            decoded_imgs[img_idx] = image

            if is_viper and shader_category == "colored_glass" and "shell_h.mesh" in full_name:
                # The donor's tinted lens covers obscure both detailed lamp clusters.
                continue

            # Skip flat ground shadow quads even if unnamed (all Y near 0 & huge flat area)
            ys = [p[1] for p in w_pos]
            if len(w_pos) <= 12 and (max(ys) - min(ys)) < 0.02 and max(ys) < 0.05 and alpha_mode == "BLEND":
                continue

            # Determine quadrant for unnamed wheel nodes (`node_bucket == -1`)
            nb = node_bucket
            if nb == -1:
                cx = sum(p[0] for p in w_pos) / len(w_pos)
                cz = sum(p[2] for p in w_pos) / len(w_pos)
                if cx >= 0.0:
                    nb = 1 if cz < 0.0 else 2
                else:
                    nb = 3 if cz < 0.0 else 4

            # Decals and grilles can share the same alpha as a covered lamp.
            # Only open verified lenses with original optics underneath.
            # Shader cutouts use 0.48 for strict masks and 0.02 for general masks.
            if (game == "gran-turismo" and alpha_mode == "MASK") or (node_bucket == 0 and layer == "lens"):
                v_alpha = 64
            elif alpha_mode in ("MASK", "BLEND"):
                v_alpha = 128
            else:
                v_alpha = 255
            if gt4_body and nb == 0:
                # Keep the textured reflector behind the transparent cover. It
                # must stay in the opaque body draw so it can write depth.
                if layer == "headlamp_reflector" and img_idx is not None:
                    mat_kind = MAT_HEADLAMP_REFLECTOR
                elif layer in ("windscreen", "lamp_cover") and img_idx is not None:
                    nb = WINDSCREEN_NODE
                    v_alpha = 64
                elif passes.get(mat_name) == "windscreen_reflection":
                    # The Tank Car also has an opaque copy over the clear pane.
                    # Retain bounds and texture packing but suppress this draw.
                    idx_raw = []
            if game == "forza-4" and nb == 0 and mat_kind == MAT_GLASS and alpha_mode == "BLEND":
                nb = WINDSCREEN_NODE
            if mat_kind == MAT_PAINT and game != "forza-4":
                rgba8 = (accent_rgba[0], accent_rgba[1], accent_rgba[2], v_alpha)
            else:
                rgba8 = (
                    _lin_to_srgb_u8(base_rgba[0]),
                    _lin_to_srgb_u8(base_rgba[1]),
                    _lin_to_srgb_u8(base_rgba[2]),
                    v_alpha,
                )
            # Keep mask positions and texture slots for body centering, wheel
            # bounds, brake offsets and UV packing. Omit only the draw indices.
            # On the two reviewed rims the mask obscures the shaded spoke mesh.
            if (nb == 0 and layer == "reflection") or (nb != 0 and layer == "rim_mask"):
                idx_raw = []
            if door and nb == 0:
                gt4_doors.close_door(door, prim_index, w_pos, w_nrm, idx_raw)
            if axle:
                nb = gt4_axles.place_axle(
                    axle, prim_index, nb, mat_name.startswith("tire_"), w_pos, w_nrm, w_uv, idx_raw,
                )
            raw_prims.append((nb, w_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, img_idx, clearcoat))

    return raw_prims, decoded_imgs


def _mount_original_wheels(
    raw_prims: list[tuple], decoded_imgs: dict[int, Image.Image],
    original: list[tuple], images: dict[int, Image.Image],
) -> list[tuple]:
    """Keep donor body coordinates, replacing each wheel and its image dependencies."""
    body = [pr for pr in raw_prims if pr[0] in (0, WINDSCREEN_NODE)]
    new_ids = {}
    for node in range(1, 5):
        target = [pr[1:] for pr in raw_prims if pr[0] == node]
        source = [pr[1:] for pr in original if pr[0] == node]
        if not source or not target:
            raise ValueError(f"missing wheel {node} on source or body donor")
        for pr in fit_wheel(source, target):
            image = pr[6]
            if image is not None:
                if image not in new_ids:
                    new_ids[image] = max(decoded_imgs, default=-1) + 1
                    decoded_imgs[new_ids[image]] = images[image]
                image = new_ids[image]
            body.append((node, *pr[:6], image, pr[7]))
    return body


def _order_palette_layers(prims: list, images: dict[int, Image.Image]) -> list:
    """Order coincident GT1 passes by coverage, leaving unrelated faces alone.

    GLB primitive order groups palettes, so an opaque base can follow its
    lamp or lettering mask. Use a 36-point interior grid on the source UV
    triangle. A sparse pass belongs above the paint. On two opaque passes,
    favor detail over a flat backing color, retaining source order on ties.
    """
    groups = {}
    for i, (pos, _, uv, idx, _, kind, image, _) in enumerate(prims):
        if image not in images or kind == MAT_TRIM:
            continue
        for start in range(0, len(idx), 3):
            key = tuple(sorted(pos[j] for j in idx[start:start + 3]))
            groups.setdefault(key, []).append((i, start))

    def mask_detail(entry: tuple[int, int]) -> tuple[int, int]:
        i, start = entry
        _, _, uv, idx, _, _, image, _ = prims[i]
        a, b, c = (uv[j] for j in idx[start:start + 3])
        tile = images[image]
        w, h = tile.size
        count = 0
        brightness = []
        for x in range(1, 9):
            for y in range(1, 10 - x):
                z = 10 - x - y
                u = (a[0] * x + b[0] * y + c[0] * z) * 0.1
                v = (a[1] * x + b[1] * y + c[1] * z) * 0.1
                pixel = min(w - 1, max(0, int(u * w))), min(h - 1, max(0, int(v * h)))
                red, green, blue, alpha = tile.getpixel(pixel)
                count += alpha < 128
                brightness.append(red + green + blue)
        return count, max(brightness) - min(brightness)

    def priority(column: tuple) -> tuple[int, float]:
        mask, detail = zip(*(mask_detail(entry) for entry in column))
        holes = sum(mask)
        return holes, sum(detail) / len(detail)

    pairs = {}
    for stack in groups.values():
        if len(stack) > 1:
            pairs.setdefault(tuple(i for i, _ in stack), []).append(stack)
    if not pairs:
        return prims

    depths = {}
    for materials, faces in pairs.items():
        # Keep one order across a palette combination even when a particular
        # triangle is entirely inside a solid letter.
        counts = [priority(column) for column in zip(*faces)]
        # Both opaque passes can have meaningful detail. Only put the first
        # one above the second if its contrast is substantial and at least
        # 80% higher. Otherwise keep the native order.
        use_detail = (len(counts) == 2 and materials[0] != materials[1]
                      and counts[0][0] == counts[1][0] == 0
                      and counts[0][1] >= max(0.2 * 3 * 255, 1.8 * counts[1][1]))
        for stack in faces:
            if len(set(materials)) != len(materials):
                order = [mask_detail(entry)[0] for entry in stack]
            elif use_detail:
                order = [1, 0]
            else:
                order = [holes for holes, _ in counts]
            for depth, index in enumerate(sorted(range(len(stack)), key=order.__getitem__)):
                depths[stack[index]] = depth

    batches = {}
    for i, pr in enumerate(prims):
        for start in range(0, len(pr[3]), 3):
            depth = depths.get((i, start), 0)
            batches.setdefault((depth, i), []).extend(pr[3][start:start + 3])
    result = []
    for (_, i), indices in sorted(batches.items()):
        pr = prims[i]
        result.append((*pr[:3], indices, *pr[4:]))
    return result


def prepare_car_data(job: dict[str, Any]) -> dict[str, Any]:
    car_id = job["id"]
    game = job.get("glb_game", job["game"])
    is_viper = job.get("visual_donor_id", car_id) == "midnight-club-3-remix/mc3_vp_viper_03"
    glb_path = pathlib.Path(job["glb"])
    out_path = pathlib.Path(job["out"])
    target_length_m = float(job["length_m"])
    accent_hex = job["accent_hex"].lstrip("#")
    accent_rgba = (
        int(accent_hex[0:2], 16),
        int(accent_hex[2:4], 16),
        int(accent_hex[4:6], 16),
        255,
    ) if len(accent_hex) == 6 else (200, 36, 42, 255)

    try:
        raw_prims, decoded_imgs = _read_primitives(glb_path, game, accent_rgba, is_viper)
        wheel_path = pathlib.Path(job.get("wheel_glb", glb_path))
        if wheel_path != glb_path:
            original, images = _read_primitives(wheel_path, job["game"], accent_rgba, wheels_only=True)
            raw_prims = _mount_original_wheels(raw_prims, decoded_imgs, original, images)
    except Exception as e:
        return {"id": car_id, "ok": False, "msg": f"load body and original wheels: {e}"}

    if not raw_prims:
        return {"id": car_id, "ok": False, "msg": "no geometry primitives found"}

    # Compute overall bounding box & uniform scale:
    # 1) When scaling to a canonical twin wheelbase (`target_wheelbase_m`), compute raw 3D
    #    wheel-pivot wheelbase and apply strictly uniform X=Y=Z scaling.
    # 2) Otherwise all 5 donor GLBs are already 1:1 meters after FX stripping (`scale = 1.0`),
    #    preventing exhaust-flame or shadow AABB inflation from stretching the mesh.
    all_x = [p[0] for pr in raw_prims for p in pr[1]]
    all_y = [p[1] for pr in raw_prims for p in pr[1]]
    all_z = [p[2] for pr in raw_prims for p in pr[1]]
    min_x, max_x = min(all_x), max(all_x)
    min_y = min(all_y)
    min_z, max_z = min(all_z), max(all_z)
    raw_len = max(max_x - min_x, 0.1)

    target_wb = job.get("target_wheelbase_m")
    scale = 1.0
    if target_wb is not None:
        wheel_x_mid = {}
        for wb_nid in (1, 2, 3, 4):
            w_xs = [p[0] for pr in raw_prims if pr[0] == wb_nid for p in pr[1]]
            if w_xs:
                wheel_x_mid[wb_nid] = 0.5 * (min(w_xs) + max(w_xs))
        if len(wheel_x_mid) == 4:
            raw_wb = 0.5 * (wheel_x_mid[1] + wheel_x_mid[2]) - 0.5 * (wheel_x_mid[3] + wheel_x_mid[4])
            if raw_wb > 0.3 and 0.75 <= (float(target_wb) / raw_wb) <= 1.35:
                scale = float(target_wb) / raw_wb
    elif not (0.2 < raw_len < 9.0) and (0.2 < target_length_m < 9.0):
        scale = target_length_m / raw_len

    mid_x = 0.5 * (min_x + max_x)
    mid_z = 0.5 * (min_z + max_z)

    # Upscale small legacy tiles (`<=512px`) with replicate-padded Lanczos, pack atlas,
    # and synthesize material-gated Normal & ORM maps (`FR3DCAR2`).
    # A GT1 wheel shares a palette page with body decals. Isolate its small
    # UV footprint before filtering so its normals and mips stay independent.
    face_tiles = {}
    if job["game"] == "gran-turismo" and job.get("parametric_wheels", True):
        for i, pr in enumerate(raw_prims):
            if pr[0] not in (1, 2, 3, 4) or pr[7] is None:
                continue
            tile, uv = palette_face_tile(decoded_imgs[pr[7]], pr[3], face_tiles, pr[7])
            if tile is not None:
                raw_prims[i] = (*pr[:3], uv, *pr[4:7], tile, pr[8])
    used_img_ids = {pr[7] for pr in raw_prims if pr[7] is not None and pr[7] >= 0}
    wheel_images = {pr[7] for pr in raw_prims if pr[0] in (1, 2, 3, 4) and pr[7] is not None}
    used_imgs = {index: im for index, im in face_tiles.values()}
    for k in sorted(used_img_ids):
        if k not in decoded_imgs:
            continue
        im = decoded_imgs[k]
        if game != "midnight-club-los-angeles" or k in wheel_images:
            im = upscale_tile_2x(im, max_src_dim=512)
        used_imgs[k] = im
    atlas_img, uv_rects = pack_texture_atlas(used_imgs)

    tile_buckets: dict[int, int] = {}
    for _nb, _wp, _wn, _wu, _ir, _rgba, mk, img_idx, cc in raw_prims:
        if img_idx is None:
            continue
        # Preserve the original livery tile treatment for reflector textures.
        if mk in (MAT_GLASS, MAT_CHROME, MAT_HEADLAMP, MAT_TAILLAMP, MAT_REVERSE):
            tb = BUCKET_FLAT
        elif mk in (MAT_PAINT, MAT_LIVERY, MAT_HEADLAMP_REFLECTOR) and cc >= 0.65:
            tb = BUCKET_PAINT
        else:
            tb = BUCKET_DETAIL
        # Preserve glossy panel protection when a tile mixes paint & trim (e.g. GT1 body sheet)
        prev = tile_buckets.get(img_idx)
        if prev is None or tb == BUCKET_PAINT or (prev == BUCKET_FLAT and tb == BUCKET_DETAIL):
            tile_buckets[img_idx] = tb

    normal_img, orm_img = (None, None)
    if atlas_img is None and used_imgs:
        return {"id": car_id, "ok": False, "msg": "texture atlas cannot fit original wheel and body tiles"}
    if atlas_img is not None:
        normal_img, orm_img = synthesize_normal_and_orm(atlas_img, tile_buckets, uv_rects)

    # Group transformed vertices by node, including optional body-space glass.
    node_buckets: dict[int, list] = {n: [] for n in (0, 1, 2, 3, 4, WINDSCREEN_NODE)}
    for nb, w_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, img_idx, clearcoat in raw_prims:
        if nb == 0 and not idx_raw:
            continue
        s_pos = [((p[0] - mid_x) * scale, (p[1] - min_y) * scale, (p[2] - mid_z) * scale) for p in w_pos]
        node_buckets.setdefault(nb, []).append((s_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, img_idx, clearcoat))

    layered_body = None
    if game == "gran-turismo" and job.get("refine_geometry"):
        layered_body = _order_palette_layers(node_buckets[0], decoded_imgs)

    if is_viper:
        # This preview omits both detachable front panels. Do not cover
        # restored geometry if the upstream model gains a nose later.
        if not any(x > 2.0 and y < 0.5 and abs(z) < 0.8
                   for prim in node_buckets[0] if prim[5] == MAT_PAINT for x, y, z in prim[0]):
            node_buckets[0].extend(_viper_front_panels(accent_rgba))

    return {
        "id": car_id,
        "ok": True,
        "job": job,
        "out_path": str(out_path),
        "atlas_img": atlas_img,
        "normal_img": normal_img,
        "orm_img": orm_img,
        "uv_rects": uv_rects,
        "node_buckets": node_buckets,
        "layered_body": layered_body,
    }


def finalize_car_data(prep: dict[str, Any], refined_body: list[tuple] | None = None) -> tuple[str, bool, str]:
    if not prep.get("ok"):
        return (prep["id"], False, prep.get("msg", "prepare failed"))

    job = prep["job"]
    car_id = job["id"]
    game = job.get("glb_game", job["game"])
    out_path = pathlib.Path(prep["out_path"])
    atlas_img = prep["atlas_img"]
    normal_img = prep.get("normal_img")
    orm_img = prep.get("orm_img")
    uv_rects = prep["uv_rects"]
    node_buckets = prep["node_buckets"]

    if refined_body is not None and node_buckets[0]:
        # Re-integrate refined exterior primitives (`mat_kind != MAT_TRIM`) while keeping
        # untextured inner wheel-well liners untouched so they never poke through doors.
        body = prep.get("layered_body") or node_buckets[0]
        ext_indices = [i for i, pr in enumerate(body) if pr[5] != MAT_TRIM]
        if len(ext_indices) == len(refined_body):
            body_out = list(body)
            for orig_i, (r_pos, r_nrm, r_uv, r_idx) in zip(ext_indices, refined_body):
                orig_prim = body_out[orig_i]
                if r_pos and r_idx:
                    body_out[orig_i] = (r_pos, r_nrm, r_uv, r_idx, orig_prim[4], orig_prim[5], orig_prim[6], orig_prim[7])
            if game == "gran-turismo":
                for i, pr in enumerate(body_out):
                    if pr[5] == MAT_TRIM:
                        inset_pos = [(p[0] * 0.992, max(0.0, p[1] * 0.972), p[2] * 0.955) for p in pr[0]]
                        body_out[i] = (inset_pos, *pr[1:])
            node_buckets[0] = body_out
    elif node_buckets[0]:
        # Fallback: recompute smooth welded geometric normals across split primitives
        if game == "gran-turismo":
            node_buckets[0] = _recompute_welded_body_normals(node_buckets[0], crease_deg=55.0)
        elif game in ("gran-turismo-4", "midnight-club-3-remix", "ford-racing-2"):
            node_buckets[0] = _recompute_welded_body_normals(node_buckets[0], crease_deg=42.0)

    # The catalog car owns the wheel design even when its body comes from a twin.
    wheel_game = job["game"]
    refine_wheels = (
        job.get("parametric_wheels", True)
        and wheel_game in ("gran-turismo", "gran-turismo-4", "midnight-club-3-remix")
        and all(node_buckets[k] for k in range(1, 5))
    )

    final_verts = bytearray()
    final_indices: list[int] = []
    final_nodes: list[tuple[int, int, int, float, float, float]] = []
    pack_v = struct.Struct("<3f3f2f4B2If4f").pack
    vertex_stride = 64
    caliper_nodes: list[tuple[int, list, tuple[float, float, float]]] = []

    def append_primitive(
        s_pos: list,
        w_nrm: list,
        w_uv: list,
        idx_raw: list[int],
        rgba8: tuple[int, int, int, int],
        mk: int,
        tex_slot: int,
        clearcoat: float,
        rect: tuple[float, float, float, float] | None,
        piv: tuple[float, float, float],
        already_centered: bool,
    ) -> None:
        if rect is not None:
            vert_cache: dict[tuple[int, int, int], int] = {}
            r_u0, r_v0, r_du, r_dv = rect
            p_pos: list[tuple[float, float, float]] = []
            p_nrm: list[tuple[float, float, float]] = []
            p_uv: list[tuple[float, float]] = []
            p_idx: list[int] = []
            for ti in range(0, len(idx_raw) - 2, 3):
                i0, i1, i2 = idx_raw[ti], idx_raw[ti + 1], idx_raw[ti + 2]
                nu = _normalize_tri_uv_axis((w_uv[i0][0], w_uv[i1][0], w_uv[i2][0]))
                nv = _normalize_tri_uv_axis((w_uv[i0][1], w_uv[i1][1], w_uv[i2][1]))
                for k, vi in enumerate((i0, i1, i2)):
                    u = r_u0 + nu[k] * r_du
                    v = r_v0 + nv[k] * r_dv
                    ckey = (vi, round(u * 65536.0), round(v * 65536.0))
                    out_local = vert_cache.get(ckey)
                    if out_local is None:
                        out_local = len(p_pos)
                        vert_cache[ckey] = out_local
                        if already_centered:
                            p_pos.append(s_pos[vi])
                        else:
                            p_pos.append((s_pos[vi][0] - piv[0], s_pos[vi][1] - piv[1], s_pos[vi][2] - piv[2]))
                        p_nrm.append(w_nrm[vi])
                        p_uv.append((u, v))
                    p_idx.append(out_local)
        else:
            if already_centered:
                p_pos = list(s_pos)
            else:
                p_pos = [(p[0] - piv[0], p[1] - piv[1], p[2] - piv[2]) for p in s_pos]
            p_nrm = list(w_nrm)
            p_uv = list(w_uv)
            p_idx = list(idx_raw)

        p_tan = compute_tangents(p_pos, p_nrm, p_uv, p_idx)
        v_base = len(final_verts) // vertex_stride
        for j in range(len(p_pos)):
            px, py, pz = p_pos[j]
            nx, ny, nz = p_nrm[j]
            u, v = p_uv[j]
            tx, ty, tz, tw = p_tan[j]
            final_verts.extend(
                pack_v(
                    px, py, pz,
                    nx, ny, nz,
                    u, v,
                    rgba8[0], rgba8[1], rgba8[2], rgba8[3],
                    mk,
                    tex_slot,
                    clearcoat,
                    tx, ty, tz, tw,
                )
            )
        for ix in p_idx:
            final_indices.append(v_base + ix)

    for node_id in (0, 1, 2, 3, 4, WINDSCREEN_NODE):
        prims = node_buckets.get(node_id)
        if not prims:
            continue
        already_centered = False
        if node_id in (1, 2, 3, 4):
            piv, raw_r, raw_w = wheel_bounds(prims)
            if game == "forza-4" and node_buckets.get(node_id + 4):
                fixed = node_buckets[node_id + 4]
                centered = [
                    ([(x - piv[0], y - piv[1], z - piv[2]) for x, y, z in pr[0]], *pr[1:])
                    for pr in fixed
                ]
                caliper_nodes.append((node_id + 4, centered, piv))
            if refine_wheels:
                # Source wheels already have an axle and fitted diameter. Sampling
                # arbitrary nearby body vertices also hits liners and brake parts.
                prims = [
                    ([(x - piv[0], y - piv[1], z - piv[2]) for x, y, z in pr[0]], *pr[1:])
                    for pr in prims
                ]
                if wheel_game == "gran-turismo" and len(prims) == 1:
                    prims = profile_palette_wheel(node_id, prims[0], raw_r, raw_w)
                elif wheel_game in ("gran-turismo-4", "midnight-club-3-remix"):
                    if wheel_game == "gran-turismo-4":
                        prims = align_gt4_wheel_normals(prims)
                    brakes, fixed = inset_brakes(node_id, prims, raw_r, raw_w)
                    prims.extend(brakes)
                    if fixed:
                        caliper_nodes.append((node_id + 4, fixed, piv))
                already_centered = True
        else:
            piv = (0.0, 0.0, 0.0)

        first_idx = len(final_indices)
        for s_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, img_idx, clearcoat in prims:
            if not idx_raw:
                continue
            rect = uv_rects.get(img_idx) if img_idx is not None else None
            tex_slot = 0 if rect is not None else 0xFFFFFFFF
            mk = MAT_LIVERY if (rect is not None and mat_kind == MAT_LIVERY) else (MAT_PAINT if (rect is None and mat_kind == MAT_LIVERY) else mat_kind)
            append_primitive(s_pos, w_nrm, w_uv, idx_raw, rgba8, mk, tex_slot, clearcoat, rect, piv, already_centered)

        final_nodes.append((node_id, first_idx, len(final_indices) - first_idx, piv[0], piv[1], piv[2]))

    # Emit stationary brake caliper nodes (`5..=8`) sharing each wheel's exact axle pivot
    for cal_nid, cal_prims, piv in caliper_nodes:
        first_idx = len(final_indices)
        for s_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, _img_idx, clearcoat in cal_prims:
            append_primitive(s_pos, w_nrm, w_uv, idx_raw, rgba8, mat_kind, 0xFFFFFFFF, clearcoat, None, piv, True)
        final_nodes.append((cal_nid, first_idx, len(final_indices) - first_idx, piv[0], piv[1], piv[2]))

    textures = [t for t in (atlas_img, normal_img, orm_img) if t is not None]
    v_count = len(final_verts) // vertex_stride
    i_count = len(final_indices)
    t_count = len(textures)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = out_path.with_suffix(".fr3d.tmp")
    with open(tmp_path, "wb") as f:
        f.write(b"FR3DCAR2")
        f.write(struct.pack("<4I", v_count, i_count, len(final_nodes), t_count))
        f.write(final_verts)
        f.write(struct.pack(f"<{i_count}I", *final_indices))
        for nid, fi, ic, px, py, pz in final_nodes:
            f.write(struct.pack("<3I3f", nid, fi, ic, px, py, pz))
        for tex in textures:
            aw, ah = tex.size
            f.write(struct.pack("<2I", aw, ah))
            f.write(tex.tobytes())
    tmp_path.replace(out_path)
    return (car_id, True, f"{v_count}v/{i_count // 3}t/{len(final_nodes)}n")


def _finalize_pair(pair: tuple[dict[str, Any], list[tuple] | None]) -> tuple[str, bool, str]:
    return finalize_car_data(pair[0], pair[1])


def _refine_body(game: str) -> bool:
    # Subdivision welds coplanar decals to the shell on layered GT4 models.
    # Preserve their original topology and smooth the split normals instead.
    return game not in ("midnight-club-los-angeles", "gran-turismo-4")


def _exterior_primitives(prep: dict[str, Any]) -> list[tuple]:
    body = prep.get("layered_body") or prep["node_buckets"][0]
    return [pr for pr in body if pr[5] != MAT_TRIM]


def export_one_car(job: dict[str, Any]) -> tuple[str, bool, str]:
    prep = prepare_car_data(job)
    refined = None
    glb_game = job.get("glb_game", job["game"])
    if prep.get("ok") and job.get("refine_geometry", False) and _refine_body(glb_game):
        ext_prims = _exterior_primitives(prep)
        if ext_prims:
            res = refine_bodies_batch([(glb_game, ext_prims)], workers=1)
            refined = res[0]
    return finalize_car_data(prep, refined)


def build_jobs(
    only_ids: set[str] | None,
    hero_only: bool,
    force: bool,
    twins_path: pathlib.Path | None = None,
    parametric_wheels: bool = True,
) -> list[dict[str, Any]]:
    fr_cat = json.loads(FRANKENRACE_CATALOG.read_text())
    twin_wb_by_id: dict[str, float] = {}
    visual_donor_by_id: dict[str, str] = {}
    if twins_path is not None and twins_path.is_file():
        twins_data = json.loads(twins_path.read_text())
        for fam in twins_data.get("families", []):
            wb = fam.get("canonical_wheelbase_m")
            cid_canon = fam.get("canonical_id")
            for m in fam.get("members", []):
                mid = m.get("car_id")
                if not mid:
                    continue
                donor_id = m.get("visual_donor_id")
                uses_donor = bool(donor_id and donor_id != mid and m.get("livery_compatible", True))
                if uses_donor:
                    visual_donor_by_id[mid] = donor_id
                if wb is not None and (mid != cid_canon or uses_donor):
                    twin_wb_by_id[mid] = float(wb)
    cm_models = json.loads(DEALERSHIP_CARS_JSON.read_text())
    cm_by_id = {}
    for m in (cm_models if isinstance(cm_models, list) else cm_models.get("cars", [])):
        cid = f"{m['game']}/{slugify(m['code'])}"
        cm_by_id[cid] = m

    hero_ids = set(fr_cat.get("default_grid", [])) | {
        "gran-turismo-4/gt4_mazd0013",
        "gran-turismo-4/gt4_mazd0050",
        "gran-turismo-4/gt4_bm__0014",
        "gran-turismo-4/gt4_niss0091",
        "gran-turismo-4/gt4_hond0042",
        "gran-turismo-4/gt4_toyo0092",
        "midnight-club-3-remix/mc3_vp_350z_04",
        "midnight-club-3-remix/mc3_vp_ducati_999r_04",
        "midnight-club-los-angeles/mcla_vp_am_vantage_07",
        "midnight-club-los-angeles/mcla_vp_duc_999r_06",
        "gran-turismo/gt_simulation_a_a7r",
        "ford-racing-2/thunderbird",
    }

    jobs = []
    for c in fr_cat["cars"]:
        cid = c["id"]
        if only_ids is not None and cid not in only_ids:
            continue
        if hero_only and cid not in hero_ids:
            continue
        cm = cm_by_id.get(cid)
        if not cm:
            continue
        donor_id = visual_donor_by_id.get(cid, cid)
        original_glb = DEALERSHIP_DIR / cm["model"]["source"]["glb"]
        if donor_id not in cm_by_id:
            donor_id = cid
        cm_donor = cm_by_id[donor_id]
        donor_glb = DEALERSHIP_DIR / cm_donor["model"]["source"]["glb"]
        if donor_glb.is_file():
            glb = donor_glb
            glb_game = cm_donor["game"]
        else:
            glb = original_glb
            glb_game = c["game"]
        if not glb.is_file():
            continue
        out_p = OUT_CARS_DIR / f"{cid}.fr3d"
        if out_p.is_file() and not force:
            continue
        jobs.append({
            "id": cid,
            "game": c["game"],
            "glb_game": glb_game,
            "visual_donor_id": donor_id if glb == donor_glb else cid,
            "name": c.get("name", ""),
            "year": c.get("year"),
            "glb": str(glb),
            "wheel_glb": str(original_glb),
            "out": str(out_p),
            "length_m": c.get("length_m", 4.4),
            "target_wheelbase_m": twin_wb_by_id.get(cid),
            "accent_hex": c.get("accent_hex", "#cc242a"),
            "parametric_wheels": parametric_wheels,
        })
    return jobs


def main() -> None:
    ap = argparse.ArgumentParser(description="Export carmodels GLBs to FR3DCAR2 .fr3d")
    ap.add_argument("--hero", action="store_true", help="Export default grid & hero cars only")
    ap.add_argument("--all", action="store_true", help="Export all 1,262 vehicles")
    ap.add_argument("--only", nargs="*", help="Specific car IDs to export")
    ap.add_argument("--twins", type=pathlib.Path, help="Optional canonical_twins.json for uniform wheelbase scaling")
    ap.add_argument("--no-parametric-wheels", action="store_true", help="Keep stock wheel geometry without tire profiling or added brakes")
    ap.add_argument("--no-refine-geometry", action="store_true", help="Skip Blender crease-weighted subdivision/bevel pass")
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    only_ids = set(args.only) if args.only else None
    hero_only = args.hero or (not args.all and only_ids is None)
    jobs = build_jobs(only_ids, hero_only, args.force, args.twins, parametric_wheels=not args.no_parametric_wheels)
    if not jobs:
        print("Nothing to export (all requested .fr3d cars already up to date).")
        return

    do_refine = (not args.no_refine_geometry) and BLENDER_BIN.is_file()
    for job in jobs:
        job["refine_geometry"] = do_refine
    t0 = time.time()
    ok, fail = 0, 0
    batch_sz = 64
    for start in range(0, len(jobs), batch_sz):
        chunk = jobs[start : start + batch_sz]
        n_w = max(1, min(args.workers, len(chunk)))
        with concurrent.futures.ProcessPoolExecutor(max_workers=n_w) as ex:
            preps = list(ex.map(prepare_car_data, chunk))

        refined_map: dict[int, list[tuple] | None] = {}
        if do_refine:
            refine_indices: list[int] = []
            refine_items: list[tuple[str, list[tuple]]] = []
            for idx, prep in enumerate(preps):
                glb_game = prep["job"].get("glb_game", prep["job"]["game"]) if prep.get("ok") else ""
                if prep.get("ok") and _refine_body(glb_game) and prep["node_buckets"][0]:
                    ext_prims = _exterior_primitives(prep)
                    if ext_prims:
                        refine_indices.append(idx)
                        refine_items.append((glb_game, ext_prims))
            if refine_items:
                ref_out = refine_bodies_batch(refine_items, workers=n_w)
                for r_i, orig_i in enumerate(refine_indices):
                    refined_map[orig_i] = ref_out[r_i]

        with concurrent.futures.ProcessPoolExecutor(max_workers=n_w) as ex:
            fin_args = [(preps[i], refined_map.get(i)) for i in range(len(preps))]
            for cid, success, msg in ex.map(_finalize_pair, fin_args):
                if success:
                    ok += 1
                else:
                    fail += 1
                    print(f"  [FAIL] {cid}: {msg}", file=sys.stderr)
                if (ok + fail) <= 16 or (ok + fail) % 200 == 0 or (ok + fail) == len(jobs):
                    print(f"  [{ok + fail:4d}/{len(jobs)}] {cid}: {msg}", flush=True)
    print(f"Exported {ok}/{len(jobs)} 3D cars ({fail} failed) in {time.time() - t0:.1f}s!")
    if fail:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

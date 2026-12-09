#!/usr/bin/env python3
"""Export all 4 Midnight Club 3: DUB Edition Remix open-world 3D cities + *_bnd.pck 3D collision
meshes directly from reference/mc3.iso (read-only) into memory-mappable FR3DWLD1 `.fr3d` files.

Preserves:
  - Native MC3 1:1 3D meter coordinates (+X east, +Y up, +Z south)
  - All 5 PS2 sub-buckets (`sb=0` opaque w/ specular-alpha `0x7A1EF8`, `sb=1` roadbed,
    `sb=2` translucent, `sb=3` additive neon billboards, `sb=4` cutout foliage) + `0x7A1F58` water
  - All inline & PPF-paged PSMT8 / PSMT4 city textures (RGBA8, top-left wgpu convention)
  - Authentic `global_lighting.gt` dawn / dusk / midnight sun anchors
  - Full 3D streetlamp coordinates from `*_dawn_clear_props.pck`
  - Full 3D `resources/city/*_bnd.pck` `phBoundPolyhedron` collision triangles (splitting quads)
    tagged with MC3 `physicslib/*.physicst` surface IDs (road, sidewalk, curb, grass, water, wall)

Usage:
  python3 tools/mc3maps/export_mc3_3d.py                # Bake all 4 cities
  python3 tools/mc3maps/export_mc3_3d.py --city tokyo   # Bake one city
"""

from __future__ import annotations

import argparse
import math
import pathlib
import re
import struct
import sys
import time
from collections import defaultdict

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
CARMODELS_TOOLS = pathlib.Path("/Users/nicolas/Documents/github/carmodels/tools")
DEFAULT_ISO = REPO_ROOT / "reference" / "mc3.iso"
OUT_DIR = REPO_ROOT / "assets3d" / "cities"

CITIES = [
    {"id": "san-diego", "iso_code": "sd", "name": "San Diego", "coastal": True},
    {"id": "atlanta", "iso_code": "atlanta", "name": "Atlanta", "coastal": False},
    {"id": "detroit", "iso_code": "detroit", "name": "Detroit", "coastal": True},
    {"id": "tokyo", "iso_code": "tokyo", "name": "Tokyo", "coastal": True},
]

# Surface IDs matching MC3 physicslib/*.physicst (sorted alphabetically 0..28)
SURF_ALLEY = 0
SURF_COBBLESTONE = 1
SURF_DEATH = 2
SURF_DEFAULT = 3
SURF_DIRT = 4
SURF_FWY = 7
SURF_GRASS = 8
SURF_GRAVEL = 9
SURF_ROAD = 17
SURF_ROAD_BUMPY = 18
SURF_SIDEWALK = 21
SURF_WALL = 25
SURF_WATER = 26


def ensure_tools_path() -> None:
    for p in (str(CARMODELS_TOOLS), str(pathlib.Path(__file__).resolve().parent)):
        if p not in sys.path:
            sys.path.insert(0, p)


_PSMT4_CT32_CACHE: dict[tuple[int, int], tuple[tuple[int, ...], tuple[int, ...]]] = {}


def _psmt4_ct32_order(width: int, height: int) -> tuple[tuple[int, ...], tuple[int, ...]]:
    """Cached exact PCSX2 GS PSMCT32-upload -> PSMT4-sample nibble permutation table."""
    key = (width, height)
    cached = _PSMT4_CT32_CACHE.get(key)
    if cached is not None:
        return cached
    from ps2_texture_indices import _xor_basis

    block32 = (
        0, 1, 4, 5, 16, 17, 20, 21,
        2, 3, 6, 7, 18, 19, 22, 23,
        8, 9, 12, 13, 24, 25, 28, 29,
        10, 11, 14, 15, 26, 27, 30, 31,
    )
    col32 = (
        0, 1, 4, 5, 8, 9, 12, 13,
        2, 3, 6, 7, 10, 11, 14, 15,
    )
    block4 = (
        0, 2, 8, 10,
        1, 3, 9, 11,
        4, 6, 12, 14,
        5, 7, 13, 15,
        16, 18, 24, 26,
        17, 19, 25, 27,
        20, 22, 28, 30,
        21, 23, 29, 31,
    )
    uw, uh = width // 2, height // 4
    dbw = max(1, uw // 64)
    vram_map: dict[int, int] = {}
    for y in range(uh):
        for x in range(uw):
            page = (y // 32) * dbw + (x // 64)
            blk = block32[((y % 32) // 8) * 8 + ((x % 64) // 8)]
            col = (y % 8) // 2
            cw = col32[((y % 8) % 2) * 8 + (x % 8)]
            word_addr = page * 2048 + blk * 64 + col * 16 + cw
            src_byte = (y * uw + x) * 4
            for k in range(4):
                vram_map[word_addr * 4 + k] = src_byte + k

    tbw = max(2, width // 64)
    pages_wide = (tbw * 64) // 128
    byte_idx = []
    shift_bits = []
    for y in range(height):
        for x in range(width):
            page = (y // 128) * pages_wide + (x // 128)
            blk = block4[((y % 128) // 16) * 4 + ((x % 128) // 32)]
            col_nib = _xor_basis((x % 32) | ((y % 16) << 5), (8, 32, 64, 2, 4, 16, 65, 192, 256))
            nib_addr = page * 16384 + blk * 512 + col_nib
            byte_idx.append(vram_map.get(nib_addr >> 1, 0))
            shift_bits.append((nib_addr & 1) * 4)
    res = (tuple(byte_idx), tuple(shift_bits))
    _PSMT4_CT32_CACHE[key] = res
    return res


def unswizzle4_ps2(src: bytes, w: int, h: int) -> bytes:
    """Unswizzle MC3 PS2 PSMT4 uploaded as packed PSMCT32 (w/2 x h/4) -> 1 byte/pixel (0..15)."""
    ensure_tools_path()
    if w >= 16 and h >= 16 and (w % 16) == 0 and (h % 16) == 0:
        b_idx, shifts = _psmt4_ct32_order(w, h)
        n_src = len(src)
        return bytes((src[bi] >> sh) & 15 if bi < n_src else 0 for bi, sh in zip(b_idx, shifts))
    return bytes(n for b in src for n in (b & 15, b >> 4))[: w * h]


def parse_global_lighting(arc, iso_code: str) -> list[tuple[float, float, float]]:
    """Parse authentic dawn/dusk/midnight directional sun RGB from city/*/global_lighting.gt."""
    defaults = [
        (0.955, 0.756, 0.416),
        (0.930, 0.381, 0.242),
        (0.480, 0.522, 0.650),
    ]
    out = []
    for idx, tod in enumerate(("dawn_clear", "dusk_clear", "midnight_clear")):
        target = f"city/{iso_code}/{tod}/global_lighting.gt"
        rec = next((r for r in arc.records if r["name"] == target), None)
        if rec is None:
            out.append(defaults[idx])
            continue
        text = arc.payload(rec).decode("latin1", "replace")
        m = re.search(
            r"directional\s*\{[^}]*color:\s*([0-9.eE+-]+)\s+([0-9.eE+-]+)\s+([0-9.eE+-]+)",
            text,
            re.S,
        )
        if m:
            out.append((float(m.group(1)), float(m.group(2)), float(m.group(3))))
        else:
            out.append(defaults[idx])
    return out


def extract_streetlamps_3d(arc, iso_code: str) -> list[tuple[float, float, float, float, float, float, float, float]]:
    """Extract 3D streetlamp points `(x, y, z, radius, r, g, b, intensity)` from `resources/prop/*_props.pck`."""
    from mc3_pck import Pck

    rec = next(
        (r for r in arc.records if r["name"] == f"resources/prop/{iso_code}_dawn_clear_props.pck"),
        None,
    ) or next(
        (r for r in arc.records if r["name"] == f"resources/prop/{iso_code}_midnight_clear_props.pck"),
        None,
    )
    if rec is None:
        return []
    d = arc.payload(rec)
    p = Pck(d, rec["name"])
    c0 = p.u32(128 + 0x10)
    if not c0:
        return []
    lst = p.pointer(p.u32(128 + 0x84), c0 * 4)

    seen_cells: set[tuple[int, int]] = set()
    lamps = []
    is_tokyo = iso_code == "tokyo"
    for i in range(min(c0, 6000)):
        off = p.pointer(p.u32(lst + i * 4), 0x40)
        loc_ptr = p.u32(off + 0x14)
        if not (p.base <= loc_ptr < p.base + len(d) - 128):
            continue
        lo = p.pointer(loc_ptr, 12)
        tx, ty, tz = struct.unpack_from("<3f", d, lo)
        if not all(math.isfinite(v) for v in (tx, ty, tz)):
            continue
        if not (-4000.0 < tx < 4000.0 and -20.0 < ty < 48.0 and -4000.0 < tz < 4000.0):
            continue
        cell = (int(round(tx / 16.0)), int(round(tz / 16.0)))
        if cell in seen_cells:
            continue
        seen_cells.add(cell)
        if is_tokyo and (len(lamps) % 3 == 0):
            col = (0.68, 0.88, 1.0)
        else:
            col = (1.0, 0.78, 0.48)
        lamps.append((tx, ty + 6.5, tz, 30.0, col[0], col[1], col[2], 1.45))
    return lamps


def extract_collision_bnd(arc, iso_code: str, road_cells: set[tuple[int, int]]) -> list[tuple]:
    """Decode `resources/city/{iso_code}_bnd.pck` phBoundPolyhedron triangles + quads."""
    from mc3_pck import Pck

    name = f"resources/city/{iso_code}_bnd.pck"
    rec = next((r for r in arc.records if r["name"] == name), None)
    if rec is None:
        return []
    data = arc.payload(rec)
    pck = Pck(data, name)

    # Main city phBoundPolyhedron is pointed to by root header + 32 (p8), offset +64
    p8 = pck.pointer(pck.u32(128 + 32))
    base = p8 + 64
    nv = pck.u32(base + 76)
    np_ = pck.u32(base + 80)
    voff = pck.pointer(pck.u32(base + 104))
    poff = pck.pointer(pck.u32(base + 108))

    verts = [struct.unpack_from("<3f", data, voff + i * 12) for i in range(nv)]
    tris = []

    def classify_surface(p0, p1, p2, n) -> int:
        ny = n[1]
        if abs(ny) < 0.42:
            return SURF_WALL
        cx = (p0[0] + p1[0] + p2[0]) / 3.0
        cy = (p0[1] + p1[1] + p2[1]) / 3.0
        cz = (p0[2] + p1[2] + p2[2]) / 3.0
        if cy < -1.2:
            return SURF_WATER
        cell = (int(math.floor(cx / 4.0)), int(math.floor(cz / 4.0)))
        if cell in road_cells:
            return SURF_ROAD
        # Check immediate 4m neighbors for road edge / sidewalk
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                if (cell[0] + dx, cell[1] + dz) in road_cells:
                    return SURF_SIDEWALK
        if ny < 0.85:
            return SURF_ROAD_BUMPY
        return SURF_GRASS if iso_code == "atlanta" else SURF_SIDEWALK

    for k in range(np_):
        o = poff + k * 32
        nx, ny, nz = struct.unpack_from("<3f", data, o)
        v0, v1, v2, v3 = struct.unpack_from("<4H", data, o + 16)
        if v0 >= nv or v1 >= nv or v2 >= nv:
            continue
        p0, p1, p2 = verts[v0], verts[v1], verts[v2]
        if not (all(math.isfinite(x) for x in p0) and all(math.isfinite(x) for x in p1) and all(math.isfinite(x) for x in p2)):
            continue
        n = (nx, ny, nz)
        surf = classify_surface(p0, p1, p2, n)
        tris.append((p0, p1, p2, n, surf))
        if v3 != 0 and v3 < nv and v3 != v2 and v3 != v0:
            p3 = verts[v3]
            if all(math.isfinite(x) for x in p3):
                tris.append((p0, p2, p3, n, surf))

    return tris


def export_city(iso_path: pathlib.Path, city: dict, force: bool) -> None:
    ensure_tools_path()
    from mc3_archive import CookedDisc, DaveArchive
    from mc3_pck import Pck, vif_planes
    from mc3_textures import indexed_to_rgba, palette_csm1
    from ps2_container import unswizzle8

    iso_code = city["iso_code"]
    city_id = city["id"]
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / f"{city_id}.fr3d"
    if out_path.is_file() and not force:
        print(f"[{city_id}] Already baked at {out_path} ({out_path.stat().st_size / 1e6:.1f} MB); use --force to rebuild.")
        return

    t0 = time.time()
    print(f"[{city_id}] Reading {iso_path.name} ({city['name']})...", flush=True)
    disc = CookedDisc(str(iso_path))
    assets_e = next(e for e in disc.entries if e["path"] == "ASSETS.DAT;1")
    tex_e = next(e for e in disc.entries if e["path"] == "TEXTURE.DAT;1")
    arc = DaveArchive(disc.region(assets_e), assets_e["size"])
    tarc = DaveArchive(disc.region(tex_e), tex_e["size"])

    pck_rec = next(r for r in arc.records if r["name"] == f"resources/city/{iso_code}_dawn_clear.pck")
    pck_data = arc.payload(pck_rec)
    pck = Pck(pck_data, pck_rec["name"])
    delta = pck.u32(128) - 0x7A0138

    prec = next(r for r in tarc.records if r["name"] == f"resources/city/{iso_code}_midnight_clear.ppf")
    ppf_head = tarc.read(prec["offset"], 16384)
    _, num_pages, page_size = struct.unpack_from("<4sII", ppf_head, 0)
    page_table = [struct.unpack_from("<HH", ppf_head, 12 + i * 4) for i in range(num_pages)]
    page_cache: dict[int, bytes] = {}

    def get_page(idx: int) -> bytes:
        if idx not in page_cache:
            sec, _ = page_table[idx]
            page_cache[idx] = tarc.read(prec["offset"] + sec * 2048, page_size)
        return page_cache[idx]

    # 1. Material table across all city texture collections (handling Tokyo +0x488 delta)
    n_colls = pck.u32(128 + 0x08)
    coll_base = pck.pointer(pck.u32(128 + 0x0C), n_colls * 16)
    mat_info: dict[int, tuple[int, int, tuple[int, int, int, int]]] = {}
    for ci in range(n_colls):
        co = coll_base + ci * 16
        arr = pck.pointer(pck.u32(co + 4))
        cnt, _ = struct.unpack_from("<HH", pck_data, co + 8)
        for ti in range(cnt):
            if ti in mat_info:
                continue
            hp = pck.u32(arr + ti * 4)
            if not hp:
                continue
            ho = pck.pointer(hp, 32)
            hv = pck.u32(ho) - delta
            tint = (255, 255, 255, 255)
            if hv == 0x7B2318:
                r, g, b, a = struct.unpack_from("<4f", pck_data, ho + 16)
                if all(math.isfinite(v) and 0.0 <= v <= 260.0 for v in (r, g, b, a)):
                    tint = (
                        int(min(255, max(0, r))),
                        int(min(255, max(0, g))),
                        int(min(255, max(0, b))),
                        int(min(255, max(0, a))),
                    )
            sp = pck.u32(ho + (16 if hv == 0x7A1F58 else 8))
            if not (pck.base <= sp < pck.base + len(pck_data) - 128):
                continue
            so = pck.pointer(sp)
            if pck.u32(so) - delta == 0x7A20E0:
                sp = pck.u32(so + 12)
                if not (pck.base <= sp < pck.base + len(pck_data) - 128):
                    continue
                so = pck.pointer(sp)
            if pck.u32(so) - delta == 0x7A2320:
                mat_info[ti] = (hv, so, tint)

    # Lazy texture decoder -> packs unique RGBA8 textures into `textures` list
    textures: list[tuple[int, int, bytes]] = []
    tex_has_alpha: list[bool] = []
    mat_to_tex: dict[int, tuple[int, int, tuple[int, int, int, int]]] = {}

    def resolve_material(ti: int) -> tuple[int, int, tuple[int, int, int, int]]:
        """Returns `(tex_idx_or_u32max, hv, tint_rgba8)`."""
        if ti in mat_to_tex:
            return mat_to_tex[ti]
        info = mat_info.get(ti)
        if not info:
            res = (0xFFFFFFFF, 0, (165, 165, 165, 255))
            mat_to_tex[ti] = res
            return res
        hv, so, tint = info
        tex0 = struct.unpack_from("<Q", pck_data, so + 0x10)[0]
        psm = (tex0 >> 20) & 63
        w = 1 << ((tex0 >> 26) & 15)
        h = 1 << ((tex0 >> 30) & 15)
        pal_off_rel = pck.u16(so + 0x80) * 16

        inline_mips = []
        ppf_mips = []
        for k in range(4):
            dptr = pck.u32(so + 0x48 + k * 12)
            if pck.base <= dptr < pck.base + len(pck_data) - 128:
                inline_mips.append(pck.pointer(dptr, 0x90))
            off = pck.u32(so + 0x4C + k * 12)
            pgw = pck.u32(so + 0x50 + k * 12)
            if (pgw >> 24) == 0x3D and (pgw & 0x7FFFFF) < num_pages:
                ppf_mips.append((off, pgw & 0x7FFFFF))

        rgba = None
        if inline_mips:
            start0 = inline_mips[0] + 0x90
            start_last = inline_mips[-1] + 0x90
            if psm == 19 and start0 + w * h <= len(pck_data) and start_last + pal_off_rel + 1024 <= len(pck_data):
                pix = unswizzle8(pck_data[start0 : start0 + w * h], w, h)
                pal = pck_data[start_last + pal_off_rel : start_last + pal_off_rel + 1024]
                rgba = indexed_to_rgba(pix, palette_csm1(pal), 2)
            elif psm == 20 and start0 + max(1, w * h // 2) <= len(pck_data) and start_last + pal_off_rel + 64 <= len(pck_data):
                raw_p = pck_data[start0 : start0 + max(1, w * h // 2)]
                idxs = unswizzle4_ps2(raw_p, w, h)
                pal = pck_data[start_last + pal_off_rel : start_last + pal_off_rel + 64]
                entries = [bytes((pal[i * 4], pal[i * 4 + 1], pal[i * 4 + 2], min(255, pal[i * 4 + 3] * 2))) for i in range(16)]
                rgba = b"".join(entries[i] for i in idxs)
        elif ppf_mips:
            off0, pg0 = ppf_mips[0]
            p0 = get_page(pg0)
            last_off, last_pg = ppf_mips[-1]
            pl = get_page(last_pg)
            if psm == 19:
                pix_raw = p0[off0 + 0x90 : off0 + 0x90 + w * h]
                pal = pl[last_off + 0x90 + pal_off_rel : last_off + 0x90 + pal_off_rel + 1024]
                if len(pix_raw) == w * h and len(pal) == 1024:
                    rgba = indexed_to_rgba(unswizzle8(pix_raw, w, h), palette_csm1(pal), 2)
            elif psm == 20:
                sz4 = max(1, w * h // 2)
                pix_raw = p0[off0 + 0x90 : off0 + 0x90 + sz4]
                pal = pl[last_off + 0x90 + pal_off_rel : last_off + 0x90 + pal_off_rel + 64]
                if len(pix_raw) == sz4 and len(pal) == 64:
                    idxs = unswizzle4_ps2(pix_raw, w, h)
                    entries = [bytes((pal[i * 4], pal[i * 4 + 1], pal[i * 4 + 2], min(255, pal[i * 4 + 3] * 2))) for i in range(16)]
                    rgba = b"".join(entries[i] for i in idxs)

        if rgba is None or len(rgba) != w * h * 4:
            res = (0xFFFFFFFF, hv, tint)
        else:
            tex_idx = len(textures)
            textures.append((w, h, rgba))
            has_cut = any(rgba[k] < 120 for k in range(3, len(rgba), 16))
            tex_has_alpha.append(has_cut)
            res = (tex_idx, hv, tint)
        mat_to_tex[ti] = res
        return res

    # 2. Decode PS2 VIF strips cleanly (exact same decoder as bake_maps.py, native +Y up, no flip!)
    def decode_mesh_tris(mo: int):
        if pck.u32(mo) - delta != 0x7A1E18:
            return []
        dcnt = pck.u16(mo + 8)
        mat_arr = pck.pointer(pck.u32(mo + 12))
        draw_arr = pck.pointer(pck.u32(mo + 16))
        out_draws = []
        for di in range(dcnt):
            mat_idx = pck.u16(mat_arr + di * 2)
            pkt_list = pck.pointer(pck.u32(draw_arr + di * 8))
            pkt_cnt = pck.u16(draw_arr + di * 8 + 4)
            verts = []
            uvs_all = []
            tris = []
            for pi in range(pkt_cnt):
                pkt_ptr = pck.u32(pkt_list + pi * 8)
                qw = pck.u16(pkt_list + pi * 8 + 4)
                try:
                    planes = vif_planes(pck, pck.pointer(pkt_ptr, qw * 16), qw * 16)
                except Exception:
                    continue
                if not planes:
                    continue
                hdr_idxs = [
                    idx
                    for idx, pl in enumerate(planes)
                    if pl["components"] in (1, 4)
                    and pl["bits"] == 32
                    and pl["address"] in (0x9E, 0x1C5, 0x98, 0x1BF)
                ]
                for hi, first in enumerate(hdr_idxs):
                    hpl = planes[first]
                    words = [v for row in hpl["values"] for v in row]
                    sc = struct.unpack("<f", struct.pack("<I", words[0]))[0]
                    vcnt = words[1] if hpl["components"] == 1 else words[4]
                    if not (1 <= vcnt <= 256) or not math.isfinite(sc) or sc <= 0.0:
                        continue
                    origin = hpl["address"]
                    world = origin in (0x9E, 0x1C5)
                    pos_addr = origin + (0x62 if world else 0x56)
                    uv_addr = origin + (0x32 if world else 0x2C)
                    nrm_addr = origin + 2
                    pos = [None] * vcnt
                    uv_raw = [None] * vcnt
                    nrm_raw = [None] * vcnt
                    last = hdr_idxs[hi + 1] if hi + 1 < len(hdr_idxs) else len(planes)
                    for pl in planes[first + 1 : last]:
                        a = pl["address"]
                        if pl["components"] == 3 and pos_addr <= a < pos_addr + vcnt:
                            st = a - pos_addr
                            for j, val in enumerate(pl["values"]):
                                if st + j < vcnt:
                                    if pl["bits"] == 32:
                                        val = tuple(x - 0x100000000 if x >= 0x80000000 else x for x in val)
                                    pos[st + j] = (val[0] * sc, val[1] * sc, val[2] * sc)
                        elif pl["components"] in (2, 4) and uv_addr <= a < uv_addr + vcnt:
                            st = a - uv_addr
                            for j, val in enumerate(pl["values"]):
                                if st + j < vcnt:
                                    uv_raw[st + j] = val
                        elif pl["components"] in (3, 4) and nrm_addr <= a < nrm_addr + vcnt:
                            st = a - nrm_addr
                            for j, val in enumerate(pl["values"]):
                                if st + j < vcnt:
                                    nrm_raw[st + j] = val
                    if any(p is None for p in pos):
                        continue
                    base_v = len(verts)
                    has_nrm = all(n is not None for n in nrm_raw)
                    for j in range(vcnt):
                        verts.append(pos[j])
                        ur = uv_raw[j]
                        # Native PS2 top-left UV == wgpu top-left UV (zero flip needed!)
                        uvs_all.append((ur[0] / 4096.0, ur[1] / 4096.0) if ur is not None else (0.0, 0.0))
                    for j in range(2, vcnt):
                        if has_nrm:
                            adc = nrm_raw[j][0] & 1
                        elif uv_raw[j] is not None:
                            adc = uv_raw[j][0] & 1
                        else:
                            adc = 0
                        if adc:
                            continue
                        a, b, c = base_v + j - 2, base_v + j - 1, base_v + j
                        tris.append((a, c, b) if (j & 1) else (a, b, c))
            if tris:
                out_draws.append((mat_idx, verts, uvs_all, tris))
        return out_draws

    # 3. Accumulate all rooms + static instances grouped by (bucket, tex_idx)
    p1c = pck.pointer(pck.u32(128 + 0x1C), 64)
    n_rooms, n_inst, rooms_ptr, inst_ptr, _, _ = struct.unpack_from("<6I", pck_data, p1c)
    rooms_arr = pck.pointer(rooms_ptr, n_rooms * 4)
    inst_arr = pck.pointer(inst_ptr, n_inst * 4)

    # Group -> list of packed 44-byte WorldVertex tuples (unindexed per-tri for crisp flat/face normals,
    # or shared per-vertex with accumulated smooth normals — we compute face normals per triangle
    # and accumulate smooth normals on shared vertices within each draw batch!).
    # Key: (bucket, tex_idx, flags) -> [verts_list, norms_list, uvs_list, cols_list, flags_val, indices_list]
    grouped: dict[tuple[int, int, int], list] = {}
    road_cells_4m: set[tuple[int, int]] = set()
    sb_tri_counts = defaultdict(int)

    def add_draws(draws, sb: int, tx: float, ty: float, tz: float, rot3=None):
        for mat_idx, verts, uvs, tris in draws:
            tex_idx, hv, tint = resolve_material(mat_idx)
            # Determine canonical render bucket:
            # 0=opaque, 1=roadbed, 2=translucent, 3=additive neon, 4=cutout foliage, 5=water
            if hv == 0x7A1F58:
                bucket = 5
            else:
                bucket = sb
            has_cut = tex_idx < len(tex_has_alpha) and tex_has_alpha[tex_idx]
            flags = bucket & 7
            # Only opaque/road meshes use MC3 0x7A1EF8 alpha as specular mask;
            # sb=4 cutout foliage/trees/weeds/fences use alpha for transparency cutout!
            if hv == 0x7A1EF8 and bucket != 4:
                flags |= 16  # native MC3 specular-alpha
            if bucket == 3:
                flags |= 32  # emissive neon boost
            if (hv == 0x7A1FC8 and has_cut) or (bucket == 4 and has_cut):
                flags |= 64  # explicit alpha-cutout decal/wire/foliage

            g = grouped.get((bucket, tex_idx, flags))
            if g is None:
                # [pos_list, nrm_acc_list, uv_list, col_list, flags, idx_list]
                g = [[], [], [], [], flags, []]
                grouped[(bucket, tex_idx, flags)] = g
            gp, gn, guv, gcol, _, gidx = g
            off = len(gp)

            # Transform vertices directly into native MC3 +Y-up meters (1:1!)
            wverts = []
            if rot3 is None:
                for vx, vy, vz in verts:
                    wx, wy, wz = vx + tx, vy + ty, vz + tz
                    wverts.append((wx, wy, wz))
            else:
                r00, r01, r02, r10, r11, r12, r20, r21, r22 = rot3
                for vx, vy, vz in verts:
                    wx = vx * r00 + vy * r10 + vz * r20 + tx
                    wy = vx * r01 + vy * r11 + vz * r21 + ty
                    wz = vx * r02 + vy * r12 + vz * r22 + tz
                    wverts.append((wx, wy, wz))

            n_local = [[0.0, 0.0, 0.0] for _ in range(len(wverts))]
            for a, b, c in tris:
                pa, pb, pc = wverts[a], wverts[b], wverts[c]
                ex1, ey1, ez1 = pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]
                ex2, ey2, ez2 = pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]
                nx = ey1 * ez2 - ez1 * ey2
                ny = ez1 * ex2 - ex1 * ez2
                nz = ex1 * ey2 - ey1 * ex2
                # Ensure upward normal on roadbed/water strips
                if bucket in (1, 5) and ny < 0.0:
                    nx, ny, nz = -nx, -ny, -nz
                    b, c = c, b
                for idx_v in (a, b, c):
                    n_local[idx_v][0] += nx
                    n_local[idx_v][1] += ny
                    n_local[idx_v][2] += nz
                gidx.append(off + a)
                gidx.append(off + b)
                gidx.append(off + c)
                if bucket == 1:
                    cx = (pa[0] + pb[0] + pc[0]) / 3.0
                    cz = (pa[2] + pb[2] + pc[2]) / 3.0
                    road_cells_4m.add((int(math.floor(cx / 4.0)), int(math.floor(cz / 4.0))))

            sb_tri_counts[bucket] += len(tris)
            for j, p in enumerate(wverts):
                gp.append(p)
                nl = n_local[j]
                l = math.sqrt(nl[0] * nl[0] + nl[1] * nl[1] + nl[2] * nl[2])
                if l > 1e-8:
                    gn.append((nl[0] / l, nl[1] / l, nl[2] / l))
                else:
                    gn.append((0.0, 1.0, 0.0))
                guv.append(uvs[j])
                gcol.append(tint)

    for ri in range(n_rooms):
        ro = pck.pointer(pck.u32(rooms_arr + ri * 4), 28)
        sub = pck.pointer(pck.u32(ro + 12), 0x50)
        cx, cy, cz, _rad = struct.unpack_from("<4f", pck_data, sub + 0x2C)
        for si in range(5):
            mp = pck.u32(sub + 0x3C + si * 4)
            if mp:
                add_draws(decode_mesh_tris(pck.pointer(mp)), si, cx, cy, cz)

    inst_mesh_cache = {}
    for ii in range(n_inst):
        ioff = pck.pointer(pck.u32(inst_arr + ii * 4), 96)
        flts = struct.unpack_from("<24f", pck_data, ioff)
        rot3 = flts[8:17]
        tx, ty, tz = flts[17:20]
        sub_ptr = pck.u32(ioff + 12)
        if sub_ptr not in inst_mesh_cache:
            sub = pck.pointer(sub_ptr, 0x50)
            s_draws = []
            for si in range(5):
                mp = pck.u32(sub + 0x3C + si * 4)
                if mp:
                    s_draws.append((si, decode_mesh_tris(pck.pointer(mp))))
            inst_mesh_cache[sub_ptr] = s_draws
        for si, draws in inst_mesh_cache[sub_ptr]:
            add_draws(draws, si, tx, ty, tz, rot3)

    # 4. Extract global_lighting.gt anchors, 3D streetlamps, and *_bnd.pck 3D collision mesh!
    lighting_anchors = parse_global_lighting(arc, iso_code)
    lamps = extract_streetlamps_3d(arc, iso_code)
    collision_tris = extract_collision_bnd(arc, iso_code, road_cells_4m)

    # 5. Flatten into FR3DWLD1 binary buffers
    vert_chunks = []
    idx_chunks = []
    group_chunks = []
    total_verts = 0
    total_indices = 0

    for (bucket, tex_idx, _flags_k), (gp, gn, guv, gcol, flags, gidx) in sorted(grouped.items()):
        if not gidx:
            continue
        v_base = total_verts
        first_idx = total_indices
        # Bounding sphere for group frustum culling
        min_x = min(p[0] for p in gp)
        max_x = max(p[0] for p in gp)
        min_y = min(p[1] for p in gp)
        max_y = max(p[1] for p in gp)
        min_z = min(p[2] for p in gp)
        max_z = max(p[2] for p in gp)
        scx = 0.5 * (min_x + max_x)
        scy = 0.5 * (min_y + max_y)
        scz = 0.5 * (min_z + max_z)
        srad = 0.5 * math.sqrt((max_x - min_x) ** 2 + (max_y - min_y) ** 2 + (max_z - min_z) ** 2)

        vbuf = bytearray(len(gp) * 44)
        pack_v = struct.Struct("<3f3f2f4B2I").pack_into
        for j in range(len(gp)):
            p = gp[j]
            n = gn[j]
            uv = guv[j]
            c = gcol[j]
            pack_v(
                vbuf,
                j * 44,
                p[0], p[1], p[2],
                n[0], n[1], n[2],
                uv[0], uv[1],
                c[0], c[1], c[2], c[3],
                tex_idx,
                flags,
            )
        vert_chunks.append(bytes(vbuf))

        ibuf = struct.pack(f"<{len(gidx)}I", *(idx + v_base for idx in gidx))
        idx_chunks.append(ibuf)

        group_chunks.append(
            struct.pack("<4I4f", bucket, first_idx, len(gidx), tex_idx, scx, scy, scz, srad)
        )
        total_verts += len(gp)
        total_indices += len(gidx)

    # Write atomically via .tmp -> rename
    tmp_path = out_path.with_suffix(".fr3d.tmp")
    with open(tmp_path, "wb") as f:
        f.write(b"FR3DWLD1")
        f.write(
            struct.pack(
                "<6I",
                total_verts,
                total_indices,
                len(group_chunks),
                len(textures),
                len(lamps),
                len(collision_tris),
            )
        )
        for rgb in lighting_anchors:
            f.write(struct.pack("<3f", *rgb))
        for vc in vert_chunks:
            f.write(vc)
        for ic in idx_chunks:
            f.write(ic)
        for gc in group_chunks:
            f.write(gc)
        for lp in lamps:
            f.write(struct.pack("<8f", *lp))
        pack_c = struct.Struct("<3f3f3f3fI").pack
        for p0, p1, p2, n, surf in collision_tris:
            f.write(pack_c(*p0, *p1, *p2, *n, surf))
        for w, h, rgba in textures:
            f.write(struct.pack("<2I", w, h))
            f.write(rgba)
    tmp_path.replace(out_path)

    mb = out_path.stat().st_size / 1e6
    print(
        f"[{city_id}] Exported {out_path.name} ({mb:.1f} MB) in {time.time() - t0:.1f}s: "
        f"{total_verts:,} verts, {total_indices // 3:,} tris (buckets={dict(sb_tri_counts)}), "
        f"{len(group_chunks)} draw groups, {len(textures)} textures, {len(lamps)} streetlamps, "
        f"{len(collision_tris):,} *_bnd.pck collision tris!",
        flush=True,
    )


def main() -> None:
    ap = argparse.ArgumentParser(description="Export MC3 3D open-world cities to FR3DWLD1 .fr3d")
    ap.add_argument("--iso", type=pathlib.Path, default=DEFAULT_ISO)
    ap.add_argument("--city", choices=["sd", "san-diego", "atlanta", "detroit", "tokyo", "all"], default="all")
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    if not args.iso.is_file():
        sys.exit(f"MC3 ISO not found: {args.iso}")

    targets = CITIES if args.city == "all" else [c for c in CITIES if c["id"] == args.city or c["iso_code"] == args.city]
    for city in targets:
        export_city(args.iso, city, args.force)


if __name__ == "__main__":
    main()

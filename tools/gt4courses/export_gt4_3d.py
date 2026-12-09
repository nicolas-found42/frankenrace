#!/usr/bin/env python3
"""Export Gran Turismo 4 3D circuits (MDLS + Tex1 + RNW4 road spline/collision) and
GT4 Photo Travel 3D showrooms directly from reference/gt4.iso (read-only) into
memory-mappable FR3DWLD1 `.fr3d` worlds + `assets/maps/gt4_routes.json`.

Usage:
  python3 tools/gt4courses/export_gt4_3d.py
"""

from __future__ import annotations

import argparse
import json
import math
import pathlib
import struct
import sys
import time

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
CARMODELS_TOOLS = pathlib.Path("/Users/nicolas/Documents/github/carmodels/tools")
DEFAULT_ISO = REPO_ROOT / "reference" / "gt4.iso"
OUT_COURSES_DIR = REPO_ROOT / "assets3d" / "gt4_courses"
OUT_SHOWROOMS_DIR = REPO_ROOT / "assets3d" / "showrooms"
OUT_ROUTES_JSON = REPO_ROOT / "assets" / "maps" / "gt4_routes.json"

TRACK_N = 320
EXTERNAL_TEXTURE = 511

SHOWROOMS = [
    {"id": "ss_shibuya", "iso": "crs/ss_shibuya", "name": "Tokyo · Shibuya Crossing"},
    {"id": "ss_times", "iso": "crs/ss_times", "name": "New York · Times Square"},
    {"id": "ss_sanmarco", "iso": "crs/ss_sanmarco", "name": "Venice · Piazza San Marco"},
    {"id": "ss_gion", "iso": "crs/ss_gion", "name": "Kyoto · Gion District"},
]

COURSES = [
    {"id": "gt4/tsukuba", "slug": "tsukuba", "iso": "crs/tsukuba", "name": "Tsukuba Circuit", "light": "day"},
    {"id": "gt4/laguna", "slug": "laguna", "iso": "crs/laguna", "name": "Laguna Seca Raceway", "light": "day"},
    {"id": "gt4/nurburgring", "slug": "nurburgring", "iso": "crs/nurburgring", "name": "Nürburgring Nordschleife", "light": "dusk"},
    {"id": "gt4/route5", "slug": "route5", "iso": "crs/route5", "name": "Special Stage Route 5", "light": "night"},
    {"id": "gt4/akasaka", "slug": "akasaka", "iso": "crs/akasaka", "name": "Tokyo R246", "light": "day"},
    {"id": "gt4/montecarlo", "slug": "montecarlo", "iso": "crs/montecarlo", "name": "Côte d'Azur (Monaco)", "light": "day"},
]


def ensure_paths() -> None:
    for p in (str(CARMODELS_TOOLS), str(REPO_ROOT / "tools" / "carmodels")):
        if p not in sys.path:
            sys.path.insert(0, p)


def vif_commands_full(data: bytes, pos: int, qwords: int):
    """PS2 VIFcode stream decoder honoring STMOD (0x05: 0=normal, 1=offset, 2=diff) and STROW (0x30)."""
    end = pos + 16 * qwords
    if end > len(data):
        raise ValueError("VIF packet outside file")
    out = []
    stmod = 0
    strow = [0, 0, 0, 0]
    while pos < end:
        addr, num, cmd = struct.unpack_from("<HBB", data, pos)
        pos += 4
        op = cmd & 0x7F
        if op & 0x60 == 0x60:
            fmt = op & 0x0F
            width = (fmt >> 2) + 1
            size = (4, 2, 1)[fmt & 3] if fmt & 3 != 3 else None
            if size is None or fmt == 0x0F:
                raise ValueError("unsupported VIF unpack format")
            count = num or 256
            total = count * width * size
            if pos + total > end:
                raise ValueError("VIF unpack outside packet")
            code = {4: "i", 2: "h", 1: "b"}[size]
            if addr & 0x4000:
                code = code.upper()
            values = struct.unpack_from(f"<{count * width}{code}", data, pos)
            rows = []
            if stmod == 0 or (addr & 0x4000):
                for i in range(count):
                    rows.append(values[i * width : (i + 1) * width])
            elif stmod == 1:
                for i in range(count):
                    base = i * width
                    rows.append(tuple(values[base + k] + strow[k] for k in range(width)))
            else:  # stmod == 2: cumulative difference mode
                for i in range(count):
                    base = i * width
                    for k in range(width):
                        strow[k] += values[base + k]
                    rows.append(tuple(strow[k] for k in range(width)))
            out.append((addr, fmt, rows))
            pos += total
        elif op == 0x30:  # STROW
            strow = list(struct.unpack_from("<4i", data, pos))
            pos += 16
        elif op == 0x31:  # STCOL
            pos += 16
        elif op == 0x20:  # STMASK
            pos += 4
        elif op == 0x05:  # STMOD
            stmod = addr & 3
        elif op in (0x00, 0x01, 0x10, 0x11, 0x13, 0x14, 0x15, 0x17):
            pass
        else:
            raise ValueError(f"unsupported VIF command 0x{op:02x}")
        pos = (pos + 3) & ~3
    return out


def packet_geometry_course(commands, pos_scale: float | None):
    """Decode VIF attributes with optional quantized course position scale (shape bits & 0x80)."""
    import gt4_model

    slots = {"position": [], "uv": [], "normal": [], "colour": []}
    strips = None
    for addr, fmt, rows in commands:
        if (addr & 0x3FF) == 0xC0:
            continue
        if fmt == 0x02:
            strips = [v[0] for v in rows]
            continue
        slot_base = addr & 0x3C0
        offset = (addr & 0x3FF) - slot_base
        width = (fmt >> 2) + 1
        floats = (fmt & 3) == 0 and bool(addr & 0x4000)
        if slot_base == 0x00 and width == 3:
            name = "position"
        elif width == 2:
            name = "uv"
        elif width == 3:
            name = "normal"
        elif width == 4 and fmt == 0x0E:
            name = "colour"
        else:
            raise ValueError("unexpected VIF attribute layout")
        target = slots[name]
        if offset != len(target):
            continue
        for row in rows:
            if name == "colour":
                target.append(tuple(min(v, 0x80) / 0x80 for v in row))
            elif name == "position" and pos_scale is not None and not floats:
                target.append((row[0] * pos_scale, row[1] * pos_scale, row[2] * pos_scale))
            elif floats:
                target.append(gt4_model.as_float(row))
            elif name == "normal" and fmt == 0x0A:
                target.append(tuple(v / 127.0 for v in row))
            else:
                target.append(tuple(v * gt4_model.SCALE for v in row))
    positions = slots["position"]
    if strips is None or not strips or strips[0] != len(strips) - 1:
        raise ValueError("VIF packet lacks strip lengths")
    lengths = [(b + 6) // 3 for b in strips[1:]]
    if sum(lengths) != len(positions) or any(n < 3 for n in lengths):
        raise ValueError("strip lengths differ from vertex count")
    triangles, start = [], 0
    for n in lengths:
        for k in range(n - 2):
            a, b, c = start + k, start + k + 1, start + k + 2
            triangles.append((a, b, c) if k % 2 == 0 else (c, b, a))
        start += n
    for name in ("uv", "normal", "colour"):
        if slots[name] and len(slots[name]) != len(positions):
            slots[name] = []
    if any(not all(math.isfinite(v) and abs(v) < 20000.0 for v in p) for p in positions):
        raise ValueError("invalid vertex position")
    return {
        "positions": positions,
        "uvs": slots["uv"],
        "normals": slots["normal"],
        "colours": slots["colour"],
        "triangles": triangles,
    }


def make_course_modelset_class():
    import gt4_model

    class CourseModelSet(gt4_model.ModelSet):
        """ModelSet lifting the 64-model car cap and decoding PS2 STMOD/STROW quantized course shapes."""

        def __init__(self, data, base):
            self.r, self.base, self.data = gt4_model.Reader(data), base, data
            fields = self.r.unpack(self.HEADER.format, base)
            (
                magic,
                _,
                _,
                _,
                size,
                _,
                _,
                self.model_count,
                self.shape_count,
                self.material_count,
                self.lod_count,
                self.colour_count,
                *_rest,
            ) = fields
            offsets = fields[-11:]
            if magic != gt4_model.MDLS or not 0 < size <= len(data) - base:
                raise ValueError("invalid MDLS header")
            self.size = size
            self.models_at, self.shapes_at, self.materials_at, self.textures_at = offsets[:4]
            self.end = base + size

        def shape(self, index):
            if not 0 <= index < self.shape_count:
                raise ValueError("shape index outside MDLS")
            offset = self.r.u32(self.at(self.shapes_at + 4 * index, 4))
            p = self.at(offset, 16)
            _, scale_f, bits, _, chunks, strip_verts, triangles = self.r.unpack("<IfBBHHH", p)
            if chunks > 256:
                raise ValueError("shape packet count exceeds limit")
            pos_scale = scale_f if ((bits & 0x80) and math.isfinite(scale_f) and 1e-6 < scale_f < 10.0) else None
            packets = []
            for i in range(chunks):
                data_at, qwords, flags = self.r.unpack("<IHH", p + 16 + 8 * i)
                start = p + data_at
                if not (self.base <= start and start + 16 * qwords <= self.end):
                    raise ValueError("VIF packet outside model set")
                packets.append({
                    "texture": flags & 0x1FF,
                    "material": (flags >> 9) & 0x7F,
                    **packet_geometry_course(vif_commands_full(self.data, start, qwords), pos_scale),
                })
            verts = sum(len(pkt["positions"]) for pkt in packets)
            tris = sum(len(pkt["triangles"]) for pkt in packets)
            if verts != strip_verts or tris != triangles:
                raise ValueError("shape strip totals differ from header")
            return {
                "kind": bits & 0x1F,
                "packets": packets,
                "vertices": verts,
                "triangles": tris,
            }

    return CourseModelSet


def parse_rnw4_spline(raw: bytes, ro: int) -> tuple[list[tuple[float, float, float, float]], list[tuple]]:
    """Decode GT4 RNW4 road spline (@0x130) -> 320-station (x, y, z, half_w) + road collision tris."""
    if raw[ro : ro + 4] != b"RNW4":
        return [], []
    # @+60 = (num_nodes_u16, num_spline_u16)? Check section @0x130 .. @0x100 (offset +96 to +100)
    off_spline = struct.unpack_from("<I", raw, ro + 96)[0]
    off_next = struct.unpack_from("<I", raw, ro + 100)[0]
    if off_spline == 0 or off_next <= off_spline:
        return [], []
    n_entries = (off_next - off_spline) // 40
    if n_entries < 4:
        return [], []

    pts_raw = []
    for k in range(n_entries):
        o = ro + off_spline + k * 40
        lx, ly, lz, cx, cy, cz, rx, ry, rz, dist = struct.unpack_from("<10f", raw, o)
        if not all(math.isfinite(v) for v in (lx, ly, lz, cx, cy, cz, rx, ry, rz)):
            continue
        hw = 0.5 * math.sqrt((rx - lx) ** 2 + (rz - lz) ** 2)
        pts_raw.append((cx, cy, cz, max(5.5, min(hw, 18.0)), (lx, ly, lz), (rx, ry, rz)))

    if len(pts_raw) < 4:
        return [], []

    # Build road surface collision triangles directly from left/right curb spline ribbon
    coll_tris = []
    n = len(pts_raw)
    for i in range(n):
        j = (i + 1) % n
        l0, r0 = pts_raw[i][4], pts_raw[i][5]
        l1, r1 = pts_raw[j][4], pts_raw[j][5]
        coll_tris.append((l0, l1, r1, (0.0, 1.0, 0.0), 17))
        coll_tris.append((l0, r1, r0, (0.0, 1.0, 0.0), 17))

    # Resample closed loop uniformly by arc length to TRACK_N = 320 stations!
    cum = [0.0]
    for i in range(n):
        j = (i + 1) % n
        dx = pts_raw[j][0] - pts_raw[i][0]
        dy = pts_raw[j][1] - pts_raw[i][1]
        dz = pts_raw[j][2] - pts_raw[i][2]
        cum.append(cum[-1] + math.sqrt(dx * dx + dy * dy + dz * dz))
    total_len = cum[-1]
    if total_len < 50.0:
        return [], coll_tris

    out_320 = []
    seg = 0
    for s_i in range(TRACK_N):
        target_d = (s_i / TRACK_N) * total_len
        while seg + 1 < n and cum[seg + 1] < target_d:
            seg += 1
        d0, d1 = cum[seg], cum[seg + 1]
        t = (target_d - d0) / max(d1 - d0, 1e-6)
        a = pts_raw[seg]
        b = pts_raw[(seg + 1) % n]
        out_320.append((
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ))
    return out_320, coll_tris


def export_gt4_world(
    raw: bytes,
    out_path: pathlib.Path,
    name: str,
    is_showroom: bool,
    is_night: bool,
) -> tuple[list[tuple[float, float, float, float]], dict]:
    import gt4_model

    CourseModelSet = make_course_modelset_class()
    slots = [struct.unpack_from("<I", raw, i * 4)[0] for i in range(64)]

    # Decode RNW4 spline/collision first
    spline_320 = []
    coll_tris = []
    if slots[55] and slots[55] < len(raw) - 64 and raw[slots[55] : slots[55] + 4] == b"RNW4":
        spline_320, coll_tris = parse_rnw4_spline(raw, slots[55])

    # Collect world/road/building/prop MDLS slots.
    # On race courses, skip slot 5 (low-res 32x16 mirror/reflection duplicate that Z-fights with slot 1 bridges/signs)
    # and skip sky/sun/marker domes 21..24 since we render physical Nishita sky!
    mdls_slots = []
    seen_offs = set()
    slot_candidates = (1, 5, 9, 13, 17, 27) if is_showroom else (1, 9, 13, 17, 27)
    for si in slot_candidates:
        off = slots[si]
        if off and off not in seen_offs and off + 128 < len(raw) and raw[off : off + 4] == b"MDLS":
            seen_offs.add(off)
            mdls_slots.append((si, off))

    # For Photo Travel showrooms, use Polyphony Digital's exact CRPM hero car parking spot (slot 51 @+56)
    origin_offset = (0.0, 0.0, 0.0)
    if is_showroom and mdls_slots:
        cx, cz = 0.0, 0.0
        has_crpm = False
        if slots[51] and slots[51] + 80 <= len(raw) and raw[slots[51] : slots[51] + 4] == b"CRPM":
            car_x, car_z = struct.unpack_from("<2f", raw, slots[51] + 56)
            if math.isfinite(car_x) and math.isfinite(car_z):
                cx, cz = car_x, car_z
                has_crpm = True
        try:
            ms0 = CourseModelSet(raw, mdls_slots[0][1])
            sxs, sys_, szs = [], [], []
            for mi in range(ms0.model_count):
                try:
                    calls0 = gt4_model.walk_model(ms0, mi, 0)
                except Exception:
                    continue
                for shape_i, _, mat0, _ in calls0:
                    try:
                        sh0 = ms0.shape(shape_i)
                    except Exception:
                        continue
                    if sh0["kind"] in (2, 5):
                        continue
                    for pkt0 in sh0["packets"]:
                        for p0 in pkt0["positions"][::4]:
                            wp0 = gt4_model.transform(mat0, p0)
                            sxs.append(wp0[0])
                            sys_.append(wp0[1])
                            szs.append(wp0[2])
            if sxs:
                if not has_crpm:
                    cx = 0.5 * (min(sxs) + max(sxs))
                    cz = 0.5 * (min(szs) + max(szs))
                # Snap floor Y cleanly to walkable road/plaza surface right under (cx, cz)
                near_y = sorted(
                    y for x, y, z in zip(sxs, sys_, szs)
                    if abs(x - cx) < 8.0 and abs(z - cz) < 8.0 and -5.0 <= y <= 5.0
                )
                if not near_y:
                    near_y = sorted(y for x, y, z in zip(sxs, sys_, szs) if abs(x - cx) < 16.0 and abs(z - cz) < 16.0)
                fy = near_y[len(near_y) // 10] if near_y else 0.0
                origin_offset = (cx, fy, cz)
        except Exception:
            if has_crpm:
                origin_offset = (cx, 0.0, cz)

    textures: list[tuple[int, int, bytes]] = []
    tex_has_alpha: list[bool] = []
    tex_cache: dict[tuple[int, int, int], int] = {}
    # grouped[(bucket, tex_idx)] -> [pos, nrm, uv, col, flags, idx]
    grouped: dict[tuple[int, int], list] = {}
    lamps = []
    ox, oy, oz = origin_offset
    # Rotate narrow Z-aligned Kyoto Gion alley 90 deg around Y so the street runs along +X (matching car heading!)
    rotate_90_y = is_showroom and ("Gion" in name)

    for si, mo in mdls_slots:
        try:
            ms = CourseModelSet(raw, mo)
        except Exception:
            continue
        mats = ms.materials() if ms.material_count else []

        def get_tex(table: int, tex_num: int) -> int:
            key = (mo, table, tex_num)
            if key in tex_cache:
                return tex_cache[key]
            try:
                ts = ms.texture_set(0, table)
                img = ts.image(tex_num, 0)
                w, h, rgba = img["width"], img["height"], img["rgba"]
                if len(rgba) == w * h * 4:
                    tid = len(textures)
                    textures.append((w, h, rgba))
                    # Check if texture actually has cutout transparency (since GT4 walk_model defaults alpha_test=True)
                    has_cutout = any(rgba[k] < 160 for k in range(3, len(rgba), 16))
                    tex_has_alpha.append(has_cutout)
                    tex_cache[key] = tid
                    return tid
            except Exception:
                pass
            tex_cache[key] = 0xFFFFFFFF
            return 0xFFFFFFFF

        for mi in range(ms.model_count):
            try:
                calls = gt4_model.walk_model(ms, mi, 0)
            except Exception:
                continue
            for shape_index, table, matrix, state in calls:
                try:
                    shape = ms.shape(shape_index)
                except Exception:
                    continue
                if shape["kind"] in (2, 5):
                    continue
                is_blend = not state.get("depth_mask", True)
                is_mask = state.get("alpha_test", False)

                for pkt in shape["packets"]:
                    positions = [gt4_model.transform(matrix, p) for p in pkt["positions"]]
                    tris = pkt.get("triangles")
                    if not tris:
                        continue
                    tex_id_raw = pkt["texture"]
                    tex_idx = 0xFFFFFFFF
                    if tex_id_raw and tex_id_raw != EXTERNAL_TEXTURE and pkt["uvs"]:
                        tex_idx = get_tex(table, tex_id_raw - 1)

                    mat_i = pkt["material"] - 1
                    diffuse = (1.0, 1.0, 1.0, 1.0)
                    if 0 <= mat_i < len(mats):
                        diffuse = mats[mat_i]["diffuse"]

                    # Classify into opaque building/terrain (0), flat road (1), translucent blend (2), or real alpha-cutout (4)
                    real_mask = is_mask and (tex_idx < len(tex_has_alpha) and tex_has_alpha[tex_idx])
                    ys = [p[1] for p in positions]
                    is_flat_ground = (max(ys) - min(ys)) < 1.8 and len(tris) >= 2
                    if is_blend:
                        bucket = 2
                    elif real_mask:
                        bucket = 4
                    elif is_flat_ground and si in (1, 13, 27):
                        bucket = 1
                    else:
                        bucket = 0
                    flags = (bucket & 7) | (64 if real_mask else 0)

                    g = grouped.get((bucket, tex_idx))
                    if g is None:
                        g = [[], [], [], [], flags, []]
                        grouped[(bucket, tex_idx)] = g
                    gp, gn, guv, gcol, _, gidx = g
                    base_v = len(gp)

                    if rotate_90_y:
                        wpos = [(p[2] - oz, p[1] - oy, -(p[0] - ox)) for p in positions]
                    else:
                        wpos = [(p[0] - ox, p[1] - oy, p[2] - oz) for p in positions]
                    n_acc = [[0.0, 0.0, 0.0] for _ in range(len(wpos))]
                    for a, b, c in tris:
                        if a >= len(wpos) or b >= len(wpos) or c >= len(wpos):
                            continue
                        pa, pb, pc = wpos[a], wpos[b], wpos[c]
                        e1 = (pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2])
                        e2 = (pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2])
                        nx = e1[1] * e2[2] - e1[2] * e2[1]
                        ny = e1[2] * e2[0] - e1[0] * e2[2]
                        nz = e1[0] * e2[1] - e1[1] * e2[0]
                        for iv in (a, b, c):
                            n_acc[iv][0] += nx
                            n_acc[iv][1] += ny
                            n_acc[iv][2] += nz
                        gidx.extend((base_v + a, base_v + b, base_v + c))

                    uvs_pkt = pkt["uvs"]
                    cols_pkt = pkt["colours"]
                    for j, wp in enumerate(wpos):
                        gp.append(wp)
                        nl = n_acc[j]
                        l = math.sqrt(nl[0] ** 2 + nl[1] ** 2 + nl[2] ** 2)
                        gn.append((nl[0] / l, nl[1] / l, nl[2] / l) if l > 1e-8 else (0.0, 1.0, 0.0))
                        guv.append((uvs_pkt[j][0], uvs_pkt[j][1]) if j < len(uvs_pkt) else (0.0, 0.0))
                        if j < len(cols_pkt):
                            vc = cols_pkt[j]
                            r = int(min(255, max(0, vc[0] * diffuse[0] * 255)))
                            gr_ = int(min(255, max(0, vc[1] * diffuse[1] * 255)))
                            bl = int(min(255, max(0, vc[2] * diffuse[2] * 255)))
                            al = int(min(255, max(0, vc[3] * 255)))
                            gcol.append((r, gr_, bl, al))
                        else:
                            gcol.append((
                                int(min(255, max(0, diffuse[0] * 255))),
                                int(min(255, max(0, diffuse[1] * 255))),
                                int(min(255, max(0, diffuse[2] * 255))),
                                255,
                            ))

    # Snap GT4 circuit RNW4 spline elevation directly to decoded MDLS road mesh height
    # (fixes courses like Tsukuba where RNW4 y differs from MDLS roadbed elevation by +8.5..+11.5 m!)
    y_shift = 0.0
    if not is_showroom and spline_320:
        road_pts = []
        for (bkt, _), (gp, gn, _, _, _, _) in grouped.items():
            if bkt in (0, 1, 4):
                for p, n in zip(gp[::2], gn[::2]):
                    if abs(n[1]) > 0.82:
                        road_pts.append(p)
        if road_pts:
            grid_y: dict[tuple[int, int], list[float]] = {}
            for px, py, pz in road_pts:
                grid_y.setdefault((int(px // 8), int(pz // 8)), []).append(py)
            deltas = []
            for sx, sy, sz, _ in spline_320[::4]:
                ys_c = grid_y.get((int(sx // 8), int(sz // 8)))
                if ys_c:
                    med_y = sorted(ys_c)[len(ys_c) // 2]
                    if abs(med_y - sy) < 25.0:
                        deltas.append(med_y - sy)
            if deltas:
                deltas.sort()
                y_shift = deltas[len(deltas) // 2]
                if abs(y_shift) > 0.35:
                    # Per-station exact local asphalt snap (avoids global-shift hover on varying grade)
                    def local_road_y(x: float, y_old: float, z: float) -> float:
                        cand = []
                        gx, gz = int(x // 8), int(z // 8)
                        for dx in (-1, 0, 1):
                            for dz in (-1, 0, 1):
                                cell = grid_y.get((gx + dx, gz + dz))
                                if cell:
                                    cand.extend(cell)
                        if not cand:
                            return y_old + y_shift
                        # Filter to points near expected road level (within 3m of global shift)
                        near = [v for v in cand if abs(v - (y_old + y_shift)) < 3.5]
                        use = sorted(near) if near else sorted(cand)
                        return use[len(use) // 2]

                    raw_ys = [local_road_y(x, y, z) for x, y, z, _ in spline_320]
                    n_sp = len(raw_ys)
                    smooth_ys = [
                        0.25 * raw_ys[(i - 1) % n_sp] + 0.50 * raw_ys[i] + 0.25 * raw_ys[(i + 1) % n_sp]
                        for i in range(n_sp)
                    ]
                    spline_320 = [(x, smooth_ys[i], z, hw) for i, (x, _, z, hw) in enumerate(spline_320)]
                    coll_tris = [
                        (
                            (p0[0], local_road_y(p0[0], p0[1], p0[2]), p0[2]),
                            (p1[0], local_road_y(p1[0], p1[1], p1[2]), p1[2]),
                            (p2[0], local_road_y(p2[0], p2[1], p2[2]), p2[2]),
                            n,
                            surf,
                        )
                        for p0, p1, p2, n, surf in coll_tris
                    ]

    # Add studio key lights in showrooms + trackside streetlamps on night circuits
    if is_showroom:
        for ang in (0.6, 2.2, 3.8, 5.4):
            lamps.append((math.cos(ang) * 9.0, 6.5, math.sin(ang) * 9.0, 28.0, 1.0, 0.92, 0.80, 1.5))
    if is_night and spline_320:
        for i in range(0, len(spline_320), 8):
            px, py, pz, hw = spline_320[i]
            lamps.append((px - ox, py - oy + 7.0, pz - oz, 32.0, 1.0, 0.86, 0.64, 1.5))

    # Shift collision tris by origin_offset if showroom
    if origin_offset != (0.0, 0.0, 0.0):
        coll_tris = [
            (
                (p0[0] - ox, p0[1] - oy, p0[2] - oz),
                (p1[0] - ox, p1[1] - oy, p1[2] - oz),
                (p2[0] - ox, p2[1] - oy, p2[2] - oz),
                n,
                surf,
            )
            for p0, p1, p2, n, surf in coll_tris
        ]

    # Flatten into FR3DWLD1 binary
    vert_chunks = []
    idx_chunks = []
    group_chunks = []
    total_verts = 0
    total_indices = 0
    pack_v = struct.Struct("<3f3f2f4B2I").pack_into

    for (bucket, tex_idx), (gp, gn, guv, gcol, flags, gidx) in sorted(grouped.items()):
        if not gidx:
            continue
        v_base = total_verts
        first_idx = total_indices
        min_x = min(p[0] for p in gp)
        max_x = max(p[0] for p in gp)
        min_y = min(p[1] for p in gp)
        max_y = max(p[1] for p in gp)
        min_z = min(p[2] for p in gp)
        max_z = max(p[2] for p in gp)
        scx, scy, scz = 0.5 * (min_x + max_x), 0.5 * (min_y + max_y), 0.5 * (min_z + max_z)
        srad = 0.5 * math.sqrt((max_x - min_x) ** 2 + (max_y - min_y) ** 2 + (max_z - min_z) ** 2)

        vbuf = bytearray(len(gp) * 44)
        for j in range(len(gp)):
            p, n, uv, c = gp[j], gn[j], guv[j], gcol[j]
            pack_v(vbuf, j * 44, p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1], c[0], c[1], c[2], c[3], tex_idx, flags)
        vert_chunks.append(bytes(vbuf))
        idx_chunks.append(struct.pack(f"<{len(gidx)}I", *(ix + v_base for ix in gidx)))
        group_chunks.append(struct.pack("<4I4f", bucket, first_idx, len(gidx), tex_idx, scx, scy, scz, srad))
        total_verts += len(gp)
        total_indices += len(gidx)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = out_path.with_suffix(".fr3d.tmp")
    with open(tmp_path, "wb") as f:
        f.write(b"FR3DWLD1")
        f.write(struct.pack("<6I", total_verts, total_indices, len(group_chunks), len(textures), len(lamps), len(coll_tris)))
        for rgb in ((0.96, 0.80, 0.52), (0.94, 0.44, 0.24), (0.45, 0.54, 0.72)):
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
        for p0, p1, p2, n, surf in coll_tris:
            f.write(pack_c(*p0, *p1, *p2, *n, surf))
        for w, h, rgba in textures:
            f.write(struct.pack("<2I", w, h))
            f.write(rgba)
    tmp_path.replace(out_path)
    stats = {
        "verts": total_verts,
        "tris": total_indices // 3,
        "groups": len(group_chunks),
        "textures": len(textures),
        "coll_tris": len(coll_tris),
        "mb": round(out_path.stat().st_size / 1e6, 1),
        "y_shift": round(y_shift, 2),
        "origin": tuple(round(v, 2) for v in origin_offset),
    }
    return spline_320, stats


def main() -> None:
    ap = argparse.ArgumentParser(description="Export GT4 3D courses & Photo Travel showrooms to FR3DWLD1 .fr3d")
    ap.add_argument("--iso", type=pathlib.Path, default=DEFAULT_ISO)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    ensure_paths()
    import gt4_iso

    t0 = time.time()
    with open(args.iso, "rb") as f:
        vol_off, _ = gt4_iso.find_gt4_vol_offset(f)
        f.seek(0, 2)
        vol = gt4_iso.Gt4Volume(lambda pos, ln: (f.seek(vol_off + pos), f.read(ln))[1], f.tell() - vol_off)

        # 1. Export 4 GT4 Photo Travel 3D Showrooms
        for sr in SHOWROOMS:
            out_p = OUT_SHOWROOMS_DIR / f"{sr['id']}.fr3d"
            if out_p.is_file() and not args.force:
                print(f"[showroom:{sr['id']}] Already baked ({out_p.stat().st_size / 1e6:.1f} MB)")
                continue
            raw = vol.payload(sr["iso"])
            _, st = export_gt4_world(raw, out_p, sr["name"], is_showroom=True, is_night=(sr["id"] in ("ss_shibuya", "ss_times")))
            print(f"[showroom:{sr['id']}] Exported {out_p.name} ({st['mb']} MB): {st['tris']:,} tris, {st['textures']} textures", flush=True)

        # 2. Export 6 flagship GT4 3D Circuits + route metadata JSON
        route_entries = []
        for crs in COURSES:
            out_p = OUT_COURSES_DIR / f"{crs['slug']}.fr3d"
            raw = vol.payload(crs["iso"])
            spline, st = export_gt4_world(raw, out_p, crs["name"], is_showroom=False, is_night=(crs["light"] == "night"))
            print(f"[course:{crs['slug']}] Exported {out_p.name} ({st['mb']} MB): {st['tris']:,} tris, {st['textures']} textures, {len(spline)} spline pts, {st['coll_tris']:,} coll tris", flush=True)
            if len(spline) == TRACK_N:
                total_len = 0.0
                for i in range(TRACK_N):
                    j = (i + 1) % TRACK_N
                    total_len += math.hypot(spline[j][0] - spline[i][0], spline[j][2] - spline[i][2])
                route_entries.append({
                    "id": crs["id"],
                    "city_id": "gt4",
                    "name": crs["name"],
                    "source": "gt4-iso",
                    "length_m": round(total_len, 1),
                    "sky_clear": 1.0,
                    "default_light": crs["light"],
                    "pts_x_m": [round(p[0], 3) for p in spline],
                    "pts_y_m": [round(p[1], 3) for p in spline],
                    "pts_z_m": [round(p[2], 3) for p in spline],
                    "half_w_m": [round(p[3], 3) for p in spline],
                })

        OUT_ROUTES_JSON.write_text(json.dumps({"routes": route_entries}, indent=2) + "\n")
        print(f"Wrote {len(route_entries)} GT4 3D circuit routes to {OUT_ROUTES_JSON.relative_to(REPO_ROOT)} in {time.time() - t0:.1f}s!")


if __name__ == "__main__":
    main()

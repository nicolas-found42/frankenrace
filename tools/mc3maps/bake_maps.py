#!/usr/bin/env python3
"""Bake all four Midnight Club 3: DUB Edition Remix open-world 3D cities into top-down 2D tiled
maps + official ISO & grid-system street circuits for Frankenrace.

Pipeline (reads reference/mc3.iso & carmodels/tools strictly read-only):
  1. Decodes all 4 PS2 open-world cities (San Diego, Atlanta, Detroit, Tokyo) from ASSETS.DAT +
     TEXTURE.DAT (including Tokyo's +0x488 vtable delta, 4-mip inline & PPF paged PSMT8/PSMT4
     textures, opaque specular-alpha vs 0x7a1fc8/cutout decals, and streetlight glow locators).
  2. Builds the complete 3D textured city inside Blender 5.2 Cycles Metal GPU with calibrated
     daylight lighting + N-NW architectural shadows matching Frankenrace's 1024x512 top-down cars.
  3. Renders per-city:
       - assets/maps/<city>/overview.webp           (2048x2048 full-city overview & Wide plate)
       - assets/maps/<city>/tiles/t_<gx>_<gz>.webp  (1024x1024 per 160m cell = 6.4 px/meter)
       - assets/maps/<city>/surface-map.png         (1024x1024 road asphalt mask for wet.frag GLSL)
  4. Extracts official ISO circuit races (tune/race/<city>/circuit/*.rac) AND grid-system loops
     traced through the city's .aib AI road network via turn-penalized Dijkstra, BVHTree sky
     clearance checks, bounded corner fillets, and exact per-station curb barrier widths.
  5. Writes assets/maps/catalog.json consumed by frankenrace-sim & frankenrace-render.

Usage:
  python3 tools/mc3maps/bake_maps.py --workers 4             # Bake all 4 cities in parallel
  python3 tools/mc3maps/bake_maps.py --city sd               # Bake one city
  python3 tools/mc3maps/bake_maps.py --routes-only           # Fast route & catalog rebuild
"""

from __future__ import annotations

import argparse
import collections
import heapq
import json
import math
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import time

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
CARMODELS_TOOLS = pathlib.Path("/Users/nicolas/Documents/github/carmodels/tools")
DEFAULT_ISO = REPO_ROOT / "reference" / "mc3.iso"
OUT_MAPS = REPO_ROOT / "assets" / "maps"
CACHE_DIR = REPO_ROOT / ".afk" / "map_bake_cache"
QA_DIR = REPO_ROOT / ".afk" / "map_qa"
BLENDER_BIN = "/Applications/Blender.app/Contents/MacOS/Blender"

BAKE_VERSION = "frankenrace-mc3maps-v1"
TILE_M = 160.0          # 160m x 160m per tile
TILE_PX = 1024          # 1024x1024 px -> 6.4 px/meter (sharper than Dijon-Prenois!)
OVERVIEW_PX = 2048      # 2048x2048 full-city overview plate
TRACK_N = 320           # Frankenrace TrackData station count
WORLD_UNITS_PER_METER = 10.11

CITIES = [
    {
        "id": "san-diego",
        "iso_code": "sd",
        "name": "San Diego",
        "short": "SD",
        "subtitle": "Gaslamp, Harbor & Mission Beach",
        "coastal": True,
        "water_rgb": (0.040, 0.105, 0.185),
        "ground_rgb": (0.085, 0.095, 0.105),
        "default_light": "day",
    },
    {
        "id": "atlanta",
        "iso_code": "atlanta",
        "name": "Atlanta",
        "short": "ATL",
        "subtitle": "Downtown, West End & Centennial Park",
        "coastal": False,
        "water_rgb": (0.045, 0.085, 0.125),
        "ground_rgb": (0.072, 0.092, 0.068),
        "default_light": "dusk",
    },
    {
        "id": "detroit",
        "iso_code": "detroit",
        "name": "Detroit",
        "short": "DET",
        "subtitle": "Motor City, Highland & Riverfront",
        "coastal": True,
        "water_rgb": (0.042, 0.085, 0.135),
        "ground_rgb": (0.080, 0.086, 0.094),
        "default_light": "dusk",
    },
    {
        "id": "tokyo",
        "iso_code": "tokyo",
        "name": "Tokyo",
        "short": "TKY",
        "subtitle": "Shibuya, Ginza & Tokyo Bay",
        "coastal": True,
        "water_rgb": (0.032, 0.082, 0.150),
        "ground_rgb": (0.078, 0.084, 0.096),
        "default_light": "night",
    },
]
CITY_BY_CODE = {c["iso_code"]: c for c in CITIES}
CITY_BY_ID = {c["id"]: c for c in CITIES}

# Friendly display names for official MC3 circuit files
PRETTY_ROUTE_OVERRIDES = {
    "sd_circuit_med_bay_race01": "San Diego Bay Circuit",
    "sd_circuit_easy_firstrace_race01": "Harbor & Gaslamp Opener",
    "sd_circuit_med_starofindia_race01": "Star of India Waterfront",
    "sd_circuit_easy_compound_race02": "Midway Compound Sprint",
    "sd_circuit_med_oceanseleven_race01": "Ocean's Eleven Circuit",
    "sd_circuit_easy_beachcross_race01": "Mission Beach Cross",
    "sd_circuit_easy_prado_race01": "Balboa Prado Circuit",
    "sd_circuit_easy_downtown_race01": "Downtown San Diego Loop",
    "sd_circuit_easy_cityloop_race03": "San Diego Grand Loop",
    "atl_circuit_easy_westend_race03": "West End Circuit",
    "atl_circuit_med_shortcircuit_race01": "Midtown Short Circuit",
    "atl_circuit_easy_uptown_race01": "Uptown Atlanta Sprint",
    "atl_circuit_easy_parketary_race01": "Centennial Park Circuit",
    "atl_circuit_easy_westend_race02": "West End Boulevard",
    "atl_circuit_hard_copout_race02": "Peachtree Cop Out",
    "atl_circuit_hard_downtown_race03": "Downtown Atlanta Express",
    "atl_circuit_med_cityloop_race06": "Atlanta City Loop",
    "dt_circuit_easy_downtown_race01": "Downtown Detroit Circuit",
    "dt_circuit_easy_citycircuit_race02": "Motor City Circuit",
    "dt_circuit_med_theprojects_race01": "Industrial District Loop",
    "dt_circuit_easy_highland_race01": "Highland Park Sprint",
    "dt_circuit_hard_toughturns_race01": "Renaissance Tough Turns",
    "dt_circuit_easy_railcircuit_race01": "Rail Yard Circuit",
    "dt_circuit_easy_citycircuit_race01": "Detroit Riverfront Loop",
    "circuit_easy02_ginzacircuit_race01": "Ginza Circuit",
    "circuit_easy06_ginza_race03": "Ginza Midnight Express",
    "circuit_easy02_towercircuit_race01": "Tokyo Tower Circuit",
    "circuit_easy02_templecircuit_race01": "Shiba Temple Circuit",
    "circuit_easy04_shibuya_race01": "Shibuya Crossing Circuit",
    "circuit_easy04_airborne_race01": "Bayshore Airborne Loop",
    "circuit_easy02_kinkoman_race01": "Wangan Highway Loop",
    "circuit_easy03_buyatribe_race03": "Shinjuku Midnight Circuit",
}


def ensure_carmodels_path() -> None:
    s = str(CARMODELS_TOOLS)
    if s not in sys.path:
        sys.path.insert(0, s)


def atomic_webp_from_png(
    png_path: pathlib.Path,
    webp_path: pathlib.Path,
    quality: int = 84,
    crop: tuple[int, int, int, int] | None = None,
) -> None:
    webp_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = webp_path.with_suffix(".webp.tmp")
    cwebp_bin = shutil.which("cwebp") or "/opt/homebrew/bin/cwebp"
    cmd = [
        cwebp_bin,
        "-quiet",
        "-q",
        str(quality),
        "-m",
        "4",
    ]
    if crop is not None:
        cx, cy, cw, ch = crop
        cmd.extend(["-crop", str(cx), str(cy), str(cw), str(ch)])
    cmd.extend([str(png_path), "-o", str(tmp_path)])
    subprocess.run(cmd, check=True)
    os.replace(tmp_path, webp_path)


def unswizzle4_ps2(src: bytes, w: int, h: int) -> bytes:
    """Unswizzle PS2 PSMT4 uploaded as packed PSMCT16 (w/2 x h/2) -> 1 byte/pixel (0..15)."""
    ensure_carmodels_path()
    from ps2_texture_indices import _packed4_order

    if w >= 32 and h >= 16 and (w % 32) == 0 and (h % 16) == 0:
        uw, uh = w // 2, h // 2
        tbw = max(2, w // 64)
        dbw = max(1, uw // 64)
        try:
            order = _packed4_order(w, h, uw, uh, dbw, tbw)
            return bytes((src[n // 2] >> ((n & 1) * 4)) & 15 for n in order)
        except Exception:
            pass
    return bytes(n for b in src for n in (b & 15, b >> 4))[: w * h]


# ---------------------------------------------------------------------------
# AI Road Network (.aib) + Official ISO Circuits (.rac) + Grid Route Tracer
# ---------------------------------------------------------------------------

def load_aib_road_network(arc, iso_code: str) -> tuple[list[tuple], list[tuple], list[dict]]:
    rec = next(r for r in arc.records if r["name"] == f"city/{iso_code}/{iso_code}_city.aib")
    aib = arc.payload(rec)
    pos = 4
    by_tag: dict[int, list[bytes]] = collections.defaultdict(list)
    while pos + 6 <= len(aib):
        tag, sz = struct.unpack_from("<HI", aib, pos)
        by_tag[tag].append(aib[pos + 6 : pos + 6 + sz])
        pos += 6 + sz
    p01 = by_tag[0x4101][0]
    nodes = [struct.unpack_from("<6fHH", p01, i * 28) for i in range(len(p01) // 28)]
    p09 = by_tag[0x4109][0]
    segs = [struct.unpack_from("<10H", p09, i * 20) for i in range(len(p09) // 20)]
    ints = []
    for b in by_tag[0x4107]:
        nlen = struct.unpack_from("<H", b, 0)[0]
        nm = b[2 : 2 + nlen].decode("ascii", errors="replace").rstrip("\0")
        rest = b[2 + nlen :]
        if len(rest) >= 16:
            fl, ix, iz, ir, nseg = struct.unpack_from("<HfffH", rest, 0)
            seg_ids = list(struct.unpack_from(f"<{nseg}H", rest, 16)) if 16 + nseg * 2 <= len(rest) else []
            ints.append({"name": nm, "x": ix, "z": iz, "r": ir, "segs": seg_ids})
    return nodes, segs, ints


def build_road_graph(nodes: list[tuple], segs: list[tuple]):
    """Build directed/undirected road graph with exact centerline shifts and street curb widths."""
    adj: dict[int, list[tuple[int, float, float]]] = collections.defaultdict(list)
    seg_meta: dict[tuple[int, int], tuple[float, float, float]] = {}  # (u,v) -> (road_w, shift_x, shift_z)
    node_width: dict[int, float] = {}
    node_shift: dict[int, tuple[float, float]] = {}

    for si, s in enumerate(segs):
        u, v = s[0], s[1]
        if u >= len(nodes) or v >= len(nodes) or u == v:
            continue
        ax, ay, az = nodes[u][0], nodes[u][1], nodes[u][2]
        bx, by, bz = nodes[v][0], nodes[v][1], nodes[v][2]
        dist = math.hypot(bx - ax, bz - az)
        if dist < 0.2:
            continue

        # Walk left_adj (s[6]) & right_adj (s[7]) to measure full multi-lane boulevard width + centerline!
        mids_x = [(ax + bx) * 0.5]
        mids_z = [(az + bz) * 0.5]
        lanes = 1
        for col in (6, 7):
            cur = s[col]
            vis = {si}
            while cur != 65535 and cur < len(segs) and cur not in vis and lanes < 10:
                vis.add(cur)
                lanes += 1
                su, sv = segs[cur][0], segs[cur][1]
                if su < len(nodes) and sv < len(nodes):
                    mids_x.append((nodes[su][0] + nodes[sv][0]) * 0.5)
                    mids_z.append((nodes[su][2] + nodes[sv][2]) * 0.5)
                cur = segs[cur][col]

        lane_w = max(3.5, min(5.5, s[5] / 10.0)) if s[5] > 10 else 4.0
        road_w = min(30.0, max(12.0, lanes * lane_w))
        sh_x = sum(mids_x) / len(mids_x) - (ax + bx) * 0.5
        sh_z = sum(mids_z) / len(mids_z) - (az + bz) * 0.5

        seg_meta[(u, v)] = (road_w, sh_x, sh_z)
        seg_meta[(v, u)] = (road_w, sh_x, sh_z)
        for nid in (u, v):
            if road_w > node_width.get(nid, 0.0):
                node_width[nid] = road_w
                node_shift[nid] = (sh_x, sh_z)

        # Forward lane cost = dist; reverse lane cost = dist * 1.15 (prefers legal flow)
        adj[u].append((v, dist, road_w))
        adj[v].append((u, dist * 1.15, road_w))

        # Parallel lane bridges at segment endpoints
        for col in (6, 7):
            nb = s[col]
            if nb != 65535 and nb < len(segs):
                nu, nv = segs[nb][0], segs[nb][1]
                for a_n, b_n in ((u, nu), (v, nv)):
                    if a_n < len(nodes) and b_n < len(nodes) and a_n != b_n:
                        d_lc = math.hypot(nodes[b_n][0] - nodes[a_n][0], nodes[b_n][2] - nodes[a_n][2])
                        if d_lc < 12.0:
                            adj[a_n].append((b_n, d_lc + 3.5, road_w))

    # Connect nearby intersection nodes (within 18m & same elevation level <= 3.5m)
    grid: dict[tuple[int, int], list[int]] = collections.defaultdict(list)
    for idx, n in enumerate(nodes):
        grid[(int(n[0] // 20), int(n[2] // 20))].append(idx)
    for idx, n in enumerate(nodes):
        gx, gz = int(n[0] // 20), int(n[2] // 20)
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                for j in grid.get((gx + dx, gz + dz), ()):
                    if j <= idx:
                        continue
                    if abs(n[1] - nodes[j][1]) > 3.5:
                        continue
                    d = math.hypot(n[0] - nodes[j][0], n[2] - nodes[j][2])
                    if d < 18.0:
                        w_ij = max(node_width.get(idx, 14.0), node_width.get(j, 14.0))
                        adj[idx].append((j, d + 5.0, w_ij))
                        adj[j].append((idx, d + 5.0, w_ij))

    return adj, seg_meta, node_width, node_shift


def turn_aware_dijkstra(
    nodes: list[tuple],
    adj: dict[int, list[tuple[int, float, float]]],
    src: int,
    dst: int,
    init_dir: tuple[float, float] | None = None,
) -> tuple[list[int] | None, float]:
    """Shortest road path with sharp U-turn penalty so routes never zigzag across medians."""
    # Quantize heading into 8 octants to keep state space tiny and super fast!
    def octant(dx: float, dz: float) -> int:
        if abs(dx) < 1e-4 and abs(dz) < 1e-4:
            return -1
        ang = math.atan2(dz, dx)
        return int(round(ang / (math.pi / 4.0))) & 7

    init_oct = octant(*init_dir) if init_dir is not None else -1
    start_state = (src, init_oct)
    pq: list[tuple[float, int, int]] = [(0.0, src, init_oct)]
    dist: dict[tuple[int, int], float] = {start_state: 0.0}
    prev: dict[tuple[int, int], tuple[int, int]] = {}

    while pq:
        d, u, u_oct = heapq.heappop(pq)
        if u == dst:
            path = []
            st = (u, u_oct)
            while st in prev:
                path.append(st[0])
                st = prev[st]
            path.append(src)
            return list(reversed(path)), d
        if d > dist.get((u, u_oct), 1e18):
            continue
        ux, uz = nodes[u][0], nodes[u][2]
        for v, w, _ in adj[u]:
            dx, dz = nodes[v][0] - ux, nodes[v][2] - uz
            seg_d = math.hypot(dx, dz)
            v_oct = octant(dx, dz) if seg_d > 3.0 else u_oct
            turn_pen = 0.0
            if u_oct >= 0 and v_oct >= 0:
                diff = abs(v_oct - u_oct)
                diff = min(diff, 8 - diff)
                if diff == 4:      # 180 deg U-turn
                    turn_pen = 140.0
                elif diff == 3:    # 135 deg hairpin
                    turn_pen = 55.0
                elif diff == 2:    # 90 deg street turn (small natural cost)
                    turn_pen = 6.0
            nd = d + w + turn_pen
            nst = (v, v_oct)
            if nd < dist.get(nst, 1e18):
                dist[nst] = nd
                prev[nst] = (u, u_oct)
                heapq.heappush(pq, (nd, v, v_oct))
    return None, 1e18


def segs_intersect_2d(p1, p2, p3, p4) -> bool:
    def ccw(a, b, c):
        return (c[1] - a[1]) * (b[0] - a[0]) > (b[1] - a[1]) * (c[0] - a[0])

    return ccw(p1, p3, p4) != ccw(p2, p3, p4) and ccw(p1, p2, p3) != ccw(p1, p2, p4)


def clean_and_smooth_loop(
    raw_pts: list[tuple[float, float, float, float]],  # (x, y_elev, z, half_w_m)
    target_n: int = TRACK_N,
) -> tuple[list[tuple[float, float, float, float]], float]:
    """Deduplicate, gently fillet corners within road curb bounds, and resample to 320 stations."""
    # 1. Deduplicate close consecutive points (< 6m) to eliminate intersection lane-hop jitter
    clean = []
    for p in raw_pts:
        if not clean or math.hypot(p[0] - clean[-1][0], p[2] - clean[-1][2]) >= 7.0:
            clean.append(p)
    while len(clean) > 3 and math.hypot(clean[0][0] - clean[-1][0], clean[0][2] - clean[-1][2]) < 7.0:
        clean.pop()
    if len(clean) < 6:
        return [], 0.0

    # 2. Remove tiny backtrack spikes (angle > 145 deg over short spans)
    for _ in range(3):
        filtered = []
        n = len(clean)
        for i in range(n):
            p0 = clean[(i - 1) % n]
            p1 = clean[i]
            p2 = clean[(i + 1) % n]
            v1x, v1z = p1[0] - p0[0], p1[2] - p0[2]
            v2x, v2z = p2[0] - p1[0], p2[2] - p1[2]
            l1 = math.hypot(v1x, v1z)
            l2 = math.hypot(v2x, v2z)
            if l1 > 0.1 and l2 > 0.1:
                cos_a = (v1x * v2x + v1z * v2z) / (l1 * l2)
                if cos_a < -0.78 and min(l1, l2) < 35.0:
                    continue
            filtered.append(p1)
        if len(filtered) >= 6:
            clean = filtered

    # 3. Uniform dense resample (~10m) before corner filleting
    def resample(pts, count):
        n = len(pts)
        cum = [0.0]
        for i in range(n):
            a, b = pts[i], pts[(i + 1) % n]
            cum.append(cum[-1] + math.hypot(b[0] - a[0], b[2] - a[2]))
        total = cum[-1]
        if total < 100.0:
            return [], 0.0
        out = []
        j = 0
        for k in range(count):
            tgt = (k / count) * total
            while j < n - 1 and cum[j + 1] < tgt:
                j += 1
            sl = cum[j + 1] - cum[j]
            t = (tgt - cum[j]) / sl if sl > 1e-6 else 0.0
            a, b = pts[j], pts[(j + 1) % n]
            out.append((
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
                a[3] + (b[3] - a[3]) * t,
            ))
        return out, total

    dense, total = resample(clean, target_n)
    if not dense:
        return [], 0.0

    # 4. Bounded Laplacian corner-fillet smoothing (max 4.2m shift from true road centerline
    #    so cars carve smooth apexes through 90-degree intersections without clipping curbs!)
    anchor = list(dense)
    cur = list(dense)
    for _ in range(10):
        nxt = []
        n = len(cur)
        for i in range(n):
            p0 = cur[(i - 1) % n]
            p1 = cur[i]
            p2 = cur[(i + 1) % n]
            sx = 0.25 * p0[0] + 0.50 * p1[0] + 0.25 * p2[0]
            sy = 0.25 * p0[1] + 0.50 * p1[1] + 0.25 * p2[1]
            sz = 0.25 * p0[2] + 0.50 * p1[2] + 0.25 * p2[2]
            sw = 0.25 * p0[3] + 0.50 * p1[3] + 0.25 * p2[3]
            ax, _, az, _ = anchor[i]
            dx, dz = sx - ax, sz - az
            disp = math.hypot(dx, dz)
            max_disp = min(4.5, anchor[i][3] * 0.42)
            if disp > max_disp and disp > 1e-6:
                scale = max_disp / disp
                sx = ax + dx * scale
                sz = az + dz * scale
            nxt.append((sx, sy, sz, sw))
        cur = nxt

    # Final exact uniform arc-length resample to 320 stations
    final_pts, final_len = resample(cur, target_n)
    return final_pts, final_len


def evaluate_loop_quality(pts320: list[tuple[float, float, float, float]]) -> tuple[int, float]:
    """Return (self_crossings_count, min_turn_cosine_over_20m_window)."""
    # Subsample 80 pts (~30-50m spacing) for crossing check
    sub = [pts320[i] for i in range(0, len(pts320), 4)]
    n = len(sub)
    crosses = 0
    for i in range(n):
        a = (sub[i][0], sub[i][2])
        b = (sub[(i + 1) % n][0], sub[(i + 1) % n][2])
        for j in range(i + 3, n):
            if i == 0 and j == n - 1:
                continue
            c = (sub[j][0], sub[j][2])
            d = (sub[(j + 1) % n][0], sub[(j + 1) % n][2])
            if segs_intersect_2d(a, b, c, d):
                crosses += 1

    min_cos = 1.0
    m = len(pts320)
    step = 4
    for i in range(0, m, 2):
        p0 = pts320[(i - step) % m]
        p1 = pts320[i]
        p2 = pts320[(i + step) % m]
        v1x, v1z = p1[0] - p0[0], p1[2] - p0[2]
        v2x, v2z = p2[0] - p1[0], p2[2] - p1[2]
        l1 = math.hypot(v1x, v1z) or 1.0
        l2 = math.hypot(v2x, v2z) or 1.0
        min_cos = min(min_cos, (v1x * v2x + v1z * v2z) / (l1 * l2))
    return crosses, min_cos


def pretty_route_name(stem: str, city_name: str) -> str:
    if stem in PRETTY_ROUTE_OVERRIDES:
        return PRETTY_ROUTE_OVERRIDES[stem]
    s = re.sub(r"^(sd|atl|dt)_circuit_(easy|med|hard)_", "", stem)
    s = re.sub(r"^circuit_(easy|med|hard)\d*_", "", s)
    s = re.sub(r"_race\d+$", "", s)
    s = s.replace("_", " ").strip().title()
    return f"{s} Circuit" if s else f"{city_name} Street Circuit"


def synthesize_grid_loop(
    city_meta: dict,
    nodes: list[tuple],
    adj: dict[int, list[tuple[int, float, float]]],
    seg_meta: dict,
    node_width: dict[int, float],
    node_shift: dict[int, tuple[float, float]],
    bvh_sky_fn=None,
) -> dict | None:
    """Create a clean compact street-grid loop directly from the .aib city grid."""
    # Find dense downtown/central cluster of wide roads (y near median ground elevation)
    ys = sorted(n[1] for n in nodes)
    med_y = ys[len(ys) // 2]
    # Try multiple center anchors around city grid quarters to build a crisp 1,300m..2,200m rectangular loop!
    xs = sorted(n[0] for n in nodes)
    zs = sorted(n[2] for n in nodes)
    cx_med = xs[len(xs) // 2]
    cz_med = zs[len(zs) // 2]
    best = None

    anchors = [
        (cx_med, cz_med),
        (cx_med + 220.0, cz_med + 220.0),
        (cx_med - 220.0, cz_med + 180.0),
        (cx_med + 180.0, cz_med - 180.0),
        (cx_med - 180.0, cz_med - 180.0),
    ]
    for ax, az in anchors:
        for rx, rz in ((210.0, 170.0), (260.0, 200.0), (170.0, 240.0)):
            corners = [
                (ax - rx, az - rz),
                (ax + rx, az - rz),
                (ax + rx, az + rz),
                (ax - rx, az + rz),
            ]
            c_nodes = [
                min(
                    range(len(nodes)),
                    key=lambda i: (nodes[i][0] - cx) ** 2 + (nodes[i][2] - cz) ** 2 + ((nodes[i][1] - med_y) * 6.0) ** 2,
                )
                for cx, cz in corners
            ]
            if len(set(c_nodes)) < 4:
                continue
            full_nodes = []
            ok = True
            for k in range(4):
                p, _ = turn_aware_dijkstra(nodes, adj, c_nodes[k], c_nodes[(k + 1) % 4])
                if not p or len(p) < 2:
                    ok = False
                    break
                full_nodes.extend(p[:-1])
            if not ok or len(full_nodes) < 10:
                continue
            raw = []
            for idx, u in enumerate(full_nodes):
                v = full_nodes[(idx + 1) % len(full_nodes)]
                info = seg_meta.get((u, v))
                rw = info[0] if info else node_width.get(u, 14.0)
                sx, sz = (info[1], info[2]) if info else node_shift.get(u, (0.0, 0.0))
                raw.append((nodes[u][0] + sx, nodes[u][1], nodes[u][2] + sz, rw * 0.5))
            pts320, length_m = clean_and_smooth_loop(raw, TRACK_N)
            if not pts320 or not (1200.0 <= length_m <= 2600.0):
                continue
            crosses, min_cos = evaluate_loop_quality(pts320)
            if crosses > 0 or min_cos < -0.15:
                continue
            sky = bvh_sky_fn(pts320) if bvh_sky_fn else 1.0
            if sky < 0.90:
                continue
            score = sky * 100.0 + min_cos * 25.0 - abs(length_m - 1750.0) * 0.015
            if best is None or score > best[0]:
                best = (score, pts320, length_m, sky, min_cos)

    if best is None:
        return None
    _, pts320, length_m, sky, min_cos = best
    return {
        "id": f"{city_meta['id']}/grid-circuit",
        "city_id": city_meta["id"],
        "name": f"{city_meta['name']} Street Grid",
        "source": "aib-grid",
        "difficulty": "Grid",
        "laps": 3,
        "length_m": round(length_m, 1),
        "sky_clear": round(sky, 3),
        "min_cos": round(min_cos, 3),
        "pts320": pts320,
    }


def extract_city_routes(arc, city_meta: dict, bvh_sky_fn=None, max_iso_routes: int = 5) -> tuple[list[dict], list[tuple], list[tuple]]:
    """Trace & rank official ISO circuits + 1 synthesized street-grid circuit for a city."""
    iso_code = city_meta["iso_code"]
    nodes, segs, _ints = load_aib_road_network(arc, iso_code)
    adj, seg_meta, node_width, node_shift = build_road_graph(nodes, segs)

    c_recs = [
        r
        for r in arc.records
        if not r["directory"]
        and r["name"].startswith(f"tune/race/{iso_code}/circuit/")
        and r["name"].endswith(".rac")
        and "backup" not in r["name"].lower()
        and "reverse" not in r["name"].lower()
    ]

    candidates = []
    seen_sigs = set()
    for r in c_recs:
        txt = arc.payload(r).decode("ascii", errors="replace")
        cps = [
            (float(x), float(y), float(z))
            for x, y, z in re.findall(r"Checkpoint\s+([-0-9.]+)\s+([-0-9.]+)\s+([-0-9.]+)", txt)
        ]
        if len(cps) < 4:
            continue
        pos_m = re.search(
            r"PlayerPosDir\s+([-0-9.]+)\s+([-0-9.]+)\s+([-0-9.]+)\s+([-0-9.]+)\s+([-0-9.]+)\s+([-0-9.]+)",
            txt,
        )
        laps_m = re.search(r"NumOfLaps\s+(\d+)", txt)
        laps = max(2, min(4, int(laps_m.group(1)))) if laps_m else 3

        # Snap start + checkpoints onto road nodes (matching elevation)
        cp_nodes = [
            min(
                range(len(nodes)),
                key=lambda i: (nodes[i][0] - cx) ** 2 + (nodes[i][2] - cz) ** 2 + ((nodes[i][1] - cy) * 5.0) ** 2,
            )
            for cx, cy, cz in cps
        ]
        full_nodes = []
        ok = True
        for k in range(len(cp_nodes)):
            prev_n = cp_nodes[k - 1]
            cur_n = cp_nodes[k]
            nxt_n = cp_nodes[(k + 1) % len(cp_nodes)]
            init_d = (nodes[cur_n][0] - nodes[prev_n][0], nodes[cur_n][2] - nodes[prev_n][2])
            p, _ = turn_aware_dijkstra(nodes, adj, cur_n, nxt_n, init_dir=init_d)
            if not p or len(p) < 2:
                ok = False
                break
            full_nodes.extend(p[:-1])
        if not ok or len(full_nodes) < 10:
            continue

        # Rotate loop so station 0 aligns closest to official PlayerPosDir!
        if pos_m:
            px, py, pz = float(pos_m.group(1)), float(pos_m.group(2)), float(pos_m.group(3))
            start_idx = min(
                range(len(full_nodes)),
                key=lambda k: (nodes[full_nodes[k]][0] - px) ** 2 + (nodes[full_nodes[k]][2] - pz) ** 2,
            )
            full_nodes = full_nodes[start_idx:] + full_nodes[:start_idx]

        raw = []
        for idx, u in enumerate(full_nodes):
            v = full_nodes[(idx + 1) % len(full_nodes)]
            info = seg_meta.get((u, v))
            rw = info[0] if info else node_width.get(u, 14.0)
            sx, sz = (info[1], info[2]) if info else node_shift.get(u, (0.0, 0.0))
            raw.append((nodes[u][0] + sx, nodes[u][1], nodes[u][2] + sz, rw * 0.5))

        pts320, length_m = clean_and_smooth_loop(raw, TRACK_N)
        if not pts320 or not (1000.0 <= length_m <= 6800.0):
            continue

        crosses, min_cos = evaluate_loop_quality(pts320)
        if crosses > 0:
            continue

        # Deduplicate near-identical duplicate race variants in the ISO
        sig = (
            round(length_m / 80.0),
            round(sum(p[0] for p in pts320) / len(pts320) / 40.0),
            round(sum(p[2] for p in pts320) / len(pts320) / 40.0),
        )
        if sig in seen_sigs:
            continue
        seen_sigs.add(sig)

        sky = bvh_sky_fn(pts320) if bvh_sky_fn else 1.0
        stem = pathlib.Path(r["name"]).stem
        parts = r["name"].split("/")
        diff = parts[4].title() if len(parts) > 4 else "Street"

        # Prefer high sky clearance, smooth corners, and fun 1.5km..3.8km street racing length!
        len_bonus = 25.0 - abs(length_m - 2300.0) * 0.006
        score = sky * 120.0 + min_cos * 40.0 + len_bonus
        candidates.append((
            score,
            {
                "id": f"{city_meta['id']}/{stem}",
                "city_id": city_meta["id"],
                "name": pretty_route_name(stem, city_meta["name"]),
                "source": r["name"],
                "difficulty": diff,
                "laps": laps,
                "length_m": round(length_m, 1),
                "sky_clear": round(sky, 3),
                "min_cos": round(min_cos, 3),
                "pts320": pts320,
            },
        ))

    candidates.sort(key=lambda kv: -kv[0])
    selected = [c for _, c in candidates[:max_iso_routes]]

    grid_route = synthesize_grid_loop(city_meta, nodes, adj, seg_meta, node_width, node_shift, bvh_sky_fn)
    if grid_route is not None:
        selected.append(grid_route)

    return selected, nodes, segs


def extract_streetlamps(arc, iso_code: str) -> list[list[float]]:
    """Extract street-level lamp (x_m, z_m) coordinates from *_dawn_clear_props.pck (cat 0)."""
    ensure_carmodels_path()
    from mc3_pck import Pck

    rec = next(
        (r for r in arc.records if r["name"] == f"resources/prop/{iso_code}_dawn_clear_props.pck"),
        None,
    ) or next(
        (r for r in arc.records if r["name"] == f"resources/prop/{iso_code}_midnight_clear_props.pck"),
        None,
    )
    if not rec:
        return []
    d = arc.payload(rec)
    p = Pck(d, rec["name"])
    c0 = p.u32(128 + 0x10)
    if not c0:
        return []
    lst = p.pointer(p.u32(128 + 0x84), c0 * 4)
    # Deduplicate to 14m spatial cells so we have crisp, non-overlapping streetlamp glow pools
    seen = set()
    lamps = []
    for i in range(min(c0, 6000)):
        off = p.pointer(p.u32(lst + i * 4), 0x40)
        loc_ptr = p.u32(off + 0x14)
        if not (p.base <= loc_ptr < p.base + len(d) - 128):
            continue
        lo = p.pointer(loc_ptr, 12)
        x, y, z = struct.unpack_from("<3f", d, lo)
        if not (-4000.0 < x < 4000.0 and -20.0 < y < 28.0 and -4000.0 < z < 4000.0):
            continue
        cell = (int(round(x / 14.0)), int(round(z / 14.0)))
        if cell in seen:
            continue
        seen.add(cell)
        lamps.append([round(x, 1), round(z, 1)])
    return lamps


def write_surface_map_png(
    out_path: pathlib.Path,
    nodes: list[tuple],
    segs: list[tuple],
    origin_x: float,
    origin_z: float,
    span_m: float,
    routes: list[dict],
    size_px: int = 1024,
) -> None:
    """Render 1024x1024 RGB surface-map.png matching languages/glsl/wet.frag (R=sector, G=center, B=asphalt)."""
    from PIL import Image, ImageDraw

    im = Image.new("RGB", (size_px, size_px), (0, 0, 0))
    draw = ImageDraw.Draw(im)
    px_per_m = size_px / span_m

    def to_px(x: float, z: float) -> tuple[float, float]:
        return (x - origin_x) * px_per_m, (z - origin_z) * px_per_m

    # Paint all city roads from .aib with road asphalt mask (B=255, G=165)
    for s in segs:
        u, v = s[0], s[1]
        if u >= len(nodes) or v >= len(nodes):
            continue
        ax, _, az = nodes[u][0], nodes[u][1], nodes[u][2]
        bx, _, bz = nodes[v][0], nodes[v][1], nodes[v][2]
        w_px = max(3, int(round(max(8.0, (s[5] / 10.0) * 2.2) * px_per_m)))
        # Sector R derived smoothly from angle around city center for varied shower patches
        ang = (math.atan2((az + bz) * 0.5 - (origin_z + span_m * 0.5), (ax + bx) * 0.5 - (origin_x + span_m * 0.5)) + math.pi) / (2.0 * math.pi)
        sec_r = min(250, int(ang * 250.0))
        draw.line([to_px(ax, az), to_px(bx, bz)], fill=(sec_r, 150, 255), width=w_px)

    # Reinforce primary route roadbeds with accurate per-station sector R & center puddle G
    if routes:
        pts = routes[0]["pts320"]
        for i in range(len(pts)):
            a = pts[i]
            b = pts[(i + 1) % len(pts)]
            sec = int((i / len(pts)) * 6) % 6
            sec_r = int(((sec + 0.5) / 6.0) * 255.0)
            w_px = max(5, int(round(a[3] * 2.0 * px_per_m)))
            draw.line([to_px(a[0], a[2]), to_px(b[0], b[2])], fill=(sec_r, 210, 255), width=w_px)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp = out_path.with_suffix(".png.tmp")
    im.save(tmp, format="PNG", optimize=True)
    os.replace(tmp, out_path)


def format_route_entry(route: dict) -> dict:
    """Convert 320-station (x, y, z, half_w_m) into a compact catalog entry in meters."""
    pts = route["pts320"]
    # Store meters rounded to 2 decimals (compact JSON; Rust scales by WORLD_UNITS_PER_METER = 10.11!)
    pts_x = [round(p[0], 2) for p in pts]
    pts_z = [round(p[2], 2) for p in pts]
    # AIB centerline height is smoothed and resampled with X/Z in pts320.
    elevation = [round(p[1], 3) for p in pts]
    # Curb barrier half-widths in meters (clamped to realistic street widths 7.2m .. 16.5m so 4 true-scale cars race cleanly)
    half_w = [round(max(7.2, min(16.5, p[3] * 1.05)), 2) for p in pts]
    return {
        "id": route["id"],
        "city_id": route["city_id"],
        "name": route["name"],
        "source": route["source"],
        "difficulty": route["difficulty"],
        "laps": route["laps"],
        "length_m": route["length_m"],
        "sky_clear": route["sky_clear"],
        "min_cos": route["min_cos"],
        "pts_x_m": pts_x,
        "pts_z_m": pts_z,
        "elevation_m": elevation,
        "half_w_m": half_w,
    }


# ---------------------------------------------------------------------------
# Blender 5.2 Cycles Metal GPU City Baker Worker
# ---------------------------------------------------------------------------

def run_blender_city_worker(iso_path: str, iso_code: str, samples: int, force: bool) -> None:
    import bpy
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    ensure_carmodels_path()
    from mc3_archive import CookedDisc, DaveArchive
    from mc3_pck import Pck, vif_planes
    from mc3_textures import encode_png, indexed_to_rgba, palette_csm1
    from ps2_container import unswizzle8

    t0 = time.time()
    city_meta = CITY_BY_CODE[iso_code]
    city_id = city_meta["id"]
    out_city_dir = OUT_MAPS / city_id
    out_tiles_dir = out_city_dir / "tiles"
    out_tiles_dir.mkdir(parents=True, exist_ok=True)
    work_tex_dir = CACHE_DIR / f"tex_{iso_code}"
    work_tex_dir.mkdir(parents=True, exist_ok=True)
    tmp_png_dir = CACHE_DIR / f"png_{iso_code}"
    tmp_png_dir.mkdir(parents=True, exist_ok=True)

    print(f"[{iso_code}] Loading ISO archives for {city_meta['name']}...", flush=True)
    disc = CookedDisc(iso_path)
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

    # Build canonical material table across all city texture collections (handling Tokyo +0x488 delta)
    n_colls = pck.u32(128 + 0x08)
    coll_base = pck.pointer(pck.u32(128 + 0x0C), n_colls * 16)
    mat_info: dict[int, tuple[int, int, tuple[float, float, float, float]]] = {}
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
            tint = (0.55, 0.55, 0.55, 1.0)
            if hv == 0x7B2318:
                r, g, b, a = struct.unpack_from("<4f", pck_data, ho + 16)
                if all(math.isfinite(v) and 0.0 <= v <= 260.0 for v in (r, g, b, a)):
                    tint = (min(1.0, r / 255.0), min(1.0, g / 255.0), min(1.0, b / 255.0), min(1.0, a / 255.0))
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

    decoded_png_cache: dict[int, tuple[pathlib.Path | None, bool, tuple[float, float, float, float]]] = {}

    def decode_slot_to_png(ti: int):
        if ti in decoded_png_cache:
            return decoded_png_cache[ti]
        info = mat_info.get(ti)
        if not info:
            res = (None, False, (0.45, 0.45, 0.45, 1.0))
            decoded_png_cache[ti] = res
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

        if rgba is None:
            res = (None, False, tint)
            decoded_png_cache[ti] = res
            return res

        stride = w * 4
        flipped = b"".join(rgba[y * stride : (y + 1) * stride] for y in range(h - 1, -1, -1))
        has_alpha = min(flipped[3::4]) < 230
        out_p = work_tex_dir / f"mat_{ti:04d}.png"
        if not out_p.is_file():
            out_p.write_bytes(encode_png(w, h, flipped))
        res = (out_p, has_alpha, tint)
        decoded_png_cache[ti] = res
        return res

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
                        uvs_all.append((ur[0] / 4096.0, 1.0 - ur[1] / 4096.0) if ur is not None else (0.0, 0.0))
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

    # Decode ALL rooms and ALL static instances of the full open-world city!
    p1c = pck.pointer(pck.u32(128 + 0x1C), 64)
    n_rooms, n_inst, rooms_ptr, inst_ptr, _, _ = struct.unpack_from("<6I", pck_data, p1c)
    rooms_arr = pck.pointer(rooms_ptr, n_rooms * 4)
    inst_arr = pck.pointer(inst_ptr, n_inst * 4)

    geo_buckets: dict[tuple[int, int], tuple[list, list, list]] = {}
    occ_cells_40m: set[tuple[int, int]] = set()
    bvh_verts: list[tuple[float, float, float]] = []
    bvh_tris: list[tuple[int, int, int]] = []
    min_x, max_x = 1e9, -1e9
    min_z, max_z = 1e9, -1e9

    def add_draws(draws, sb: int, tx: float, ty: float, tz: float, rot3=None, track_bvh: bool = False):
        nonlocal min_x, max_x, min_z, max_z
        if sb == 3:
            # Skip additive glow billboards in top-down daylight bake
            return
        for mat_idx, verts, uvs, tris in draws:
            b = geo_buckets.setdefault((mat_idx, sb), ([], [], []))
            bv, buv, bt = b
            off = len(bv)
            bvh_off = len(bvh_verts)
            if rot3 is None:
                for vx, vy, vz in verts:
                    wx, wy, wz = vx + tx, vy + ty, vz + tz
                    bv.append((wx, -wz, wy))
                    if track_bvh:
                        bvh_verts.append((wx, -wz, wy))
                    if wx < min_x: min_x = wx
                    if wx > max_x: max_x = wx
                    if wz < min_z: min_z = wz
                    if wz > max_z: max_z = wz
            else:
                r00, r01, r02, r10, r11, r12, r20, r21, r22 = rot3
                for vx, vy, vz in verts:
                    wx = vx * r00 + vy * r10 + vz * r20 + tx
                    wy = vx * r01 + vy * r11 + vz * r21 + ty
                    wz = vx * r02 + vy * r12 + vz * r22 + tz
                    bv.append((wx, -wz, wy))
                    if track_bvh:
                        bvh_verts.append((wx, -wz, wy))
                    if wx < min_x: min_x = wx
                    if wx > max_x: max_x = wx
                    if wz < min_z: min_z = wz
                    if wz > max_z: max_z = wz
            for a, c, d in tris:
                bt.append((off + a, off + c, off + d))
                buv.append(uvs[a])
                buv.append(uvs[c])
                buv.append(uvs[d])
                if track_bvh:
                    bvh_tris.append((bvh_off + a, bvh_off + c, bvh_off + d))

    room_spheres = []
    for ri in range(n_rooms):
        ro = pck.pointer(pck.u32(rooms_arr + ri * 4), 28)
        sub = pck.pointer(pck.u32(ro + 12), 0x50)
        cx, cy, cz, rad = struct.unpack_from("<4f", pck_data, sub + 0x2C)
        room_spheres.append((cx, cz, rad))
        # Mark 40m land cells inside room footprint for inland ground vs coastal water detection
        for gx40 in range(int(math.floor((cx - rad) / 40.0)), int(math.floor((cx + rad) / 40.0)) + 1):
            for gz40 in range(int(math.floor((cz - rad) / 40.0)), int(math.floor((cz + rad) / 40.0)) + 1):
                occ_cells_40m.add((gx40, gz40))
        for si in range(5):
            mp = pck.u32(sub + 0x3C + si * 4)
            if mp:
                add_draws(decode_mesh_tris(pck.pointer(mp)), si, cx, cy, cz, track_bvh=(si in (0, 1)))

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
            add_draws(draws, si, tx, ty, tz, rot3, track_bvh=(si == 0))

    # Build BVHTree for overhead sky-clearance raycasting on candidate ISO & grid routes!
    print(f"[{iso_code}] Decoded {n_rooms} rooms + {n_inst} insts ({len(bvh_tris):,d} BVH tris) in {time.time()-t0:.1f}s", flush=True)
    bvh = BVHTree.FromPolygons(bvh_verts, bvh_tris)

    def sky_clear_fraction(pts320) -> float:
        clear = 0
        for x, y_elev, z, _ in pts320:
            # Cast ray straight UP from 2.2m above road surface; if unobstructed to +250m, car is visible!
            hit, _nrm, _idx, _dist = bvh.ray_cast(Vector((x, -z, y_elev + 2.2)), Vector((0.0, 0.0, 1.0)), 250.0)
            if hit is None:
                clear += 1
        return clear / max(len(pts320), 1)

    routes, road_nodes, road_segs = extract_city_routes(arc, city_meta, bvh_sky_fn=sky_clear_fraction, max_iso_routes=5)
    lamps = extract_streetlamps(arc, iso_code)
    print(f"[{iso_code}] Selected {len(routes)} routes (sky_clear={[r['sky_clear'] for r in routes]}), {len(lamps)} streetlamps", flush=True)
    for r in routes:
        print(f"    route {r['id']:48s} len={r['length_m']:6.1f}m sky={r['sky_clear']*100:5.1f}% cos={r['min_cos']:+.2f}", flush=True)

    # Compute exact tile grid covering ALL road nodes + rooms (clamped to drivable city bounds + 120m pad)
    r_xs = [n[0] for n in road_nodes]
    r_zs = [n[2] for n in road_nodes]
    pad_m = 160.0
    dom_min_x = math.floor((min(r_xs) - pad_m) / TILE_M) * TILE_M
    dom_max_x = math.ceil((max(r_xs) + pad_m) / TILE_M) * TILE_M
    dom_min_z = math.floor((min(r_zs) - pad_m) / TILE_M) * TILE_M
    dom_max_z = math.ceil((max(r_zs) + pad_m) / TILE_M) * TILE_M
    grid_w = int(round((dom_max_x - dom_min_x) / TILE_M))
    grid_h = int(round((dom_max_z - dom_min_z) / TILE_M))
    span_m = max(grid_w, grid_h) * TILE_M

    # Determine active HD tiles covering every drivable street + 140m of surrounding architecture
    # (outer open ocean/forest beyond 140m of any road renders cleanly via overview.webp!)
    active_tiles: set[tuple[int, int]] = set()
    for nx, _ny, nz, *_ in road_nodes:
        for ox in (-140.0, 0.0, 140.0):
            for oz in (-140.0, 0.0, 140.0):
                gx = int(math.floor((nx + ox - dom_min_x) / TILE_M))
                gz = int(math.floor((nz + oz - dom_min_z) / TILE_M))
                if 0 <= gx < grid_w and 0 <= gz < grid_h:
                    active_tiles.add((gx, gz))
    sorted_tiles = sorted(active_tiles)
    print(f"[{iso_code}] Tile grid: {grid_w}x{grid_h} ({TILE_M:.0f}m/tile, origin=({dom_min_x:.0f},{dom_min_z:.0f})), active tiles={len(sorted_tiles)}", flush=True)

    # Free BVH memory before building Blender Cycles scene
    del bvh, bvh_verts, bvh_tris

    # Configure Blender Cycles Metal GPU scene (with persistent data so BVH + textures stay on GPU!)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.use_persistent_data = True
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = True
    scene.cycles.device = "GPU"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.025
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.max_bounces = 3
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 1
    scene.cycles.transparent_max_bounces = 6
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Base Contrast"
    scene.view_settings.exposure = 0.58

    world = bpy.data.worlds.new(f"World_{iso_code}")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.70, 0.80, 0.93, 1.0)
    bg.inputs["Strength"].default_value = 1.12

    sun_data = bpy.data.lights.new("Sun", type="SUN")
    sun_data.energy = 2.65
    sun_data.angle = math.radians(4.0)
    sun_data.color = (1.0, 0.97, 0.91)
    sun_obj = bpy.data.objects.new("Sun", sun_data)
    scene.collection.objects.link(sun_obj)
    # Crisp architectural shadows toward N-NW (matching Frankenrace car sun cast shadows!)
    sun_obj.rotation_euler = (math.radians(23.0), math.radians(-14.0), math.radians(15.0))

    # Clean ocean / river / parkland backdrop plane at Z = -5.5m (zero blocky coastal stair-stepping!)
    cx_all = dom_min_x + span_m * 0.5
    cz_all = dom_min_z + span_m * 0.5
    bpy.ops.mesh.primitive_plane_add(size=span_m + 2000.0, location=(cx_all, -cz_all, -5.5))
    water_obj = bpy.context.active_object
    water_mat = bpy.data.materials.new("CityWaterBackdrop")
    water_mat.use_nodes = True
    wb = water_mat.node_tree.nodes["Principled BSDF"]
    wr, wg, wb_c = city_meta["water_rgb"] if city_meta["coastal"] else city_meta["ground_rgb"]
    wb.inputs["Base Color"].default_value = (wr, wg, wb_c, 1.0)
    wb.inputs["Roughness"].default_value = 0.42 if city_meta["coastal"] else 0.92
    water_obj.data.materials.append(water_mat)

    # Build Blender materials & geometry buckets
    bl_mats = {}

    def get_bl_mat(mat_idx: int, sb: int):
        key = (mat_idx, sb)
        if key in bl_mats:
            return bl_mats[key]
        png_p, has_alpha, tint = decode_slot_to_png(mat_idx)
        hv = mat_info[mat_idx][0] if mat_idx in mat_info else 0
        m = bpy.data.materials.new(f"mc3_{iso_code}_m{mat_idx}_s{sb}")
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        out_n = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        if hv == 0x7A1F58:
            # Real city water surface
            wr_c, wg_c, wb_c2 = city_meta["water_rgb"]
            bsdf.inputs["Base Color"].default_value = (wr_c * 1.25, wg_c * 1.25, wb_c2 * 1.25, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.25
            if "Specular IOR Level" in bsdf.inputs:
                bsdf.inputs["Specular IOR Level"].default_value = 0.55
            nt.links.new(bsdf.outputs["BSDF"], out_n.inputs["Surface"])
            bl_mats[key] = m
            return m

        bsdf.inputs["Roughness"].default_value = 0.86
        if "Specular IOR Level" in bsdf.inputs:
            bsdf.inputs["Specular IOR Level"].default_value = 0.22
        nt.links.new(bsdf.outputs["BSDF"], out_n.inputs["Surface"])

        if png_p is not None and png_p.is_file():
            tex_n = nt.nodes.new("ShaderNodeTexImage")
            tex_n.image = bpy.data.images.load(str(png_p), check_existing=True)
            gam_n = nt.nodes.new("ShaderNodeGamma")
            gam_n.inputs["Gamma"].default_value = 0.65
            nt.links.new(tex_n.outputs["Color"], gam_n.inputs["Color"])
            nt.links.new(gam_n.outputs["Color"], bsdf.inputs["Base Color"])
            # PS2 opaque buckets encode specular in alpha; ONLY 0x7a1fc8 decals & buckets 2/4 use alpha!
            if (hv == 0x7A1FC8 or sb in (2, 4)) and has_alpha:
                nt.links.new(tex_n.outputs["Alpha"], bsdf.inputs["Alpha"])
        else:
            bsdf.inputs["Base Color"].default_value = (tint[0], tint[1], tint[2], 1.0)
        bl_mats[key] = m
        return m

    for (mat_idx, sb), (bv, buv, bt) in geo_buckets.items():
        if not bt:
            continue
        me = bpy.data.meshes.new(f"c_{mat_idx}_{sb}")
        me.from_pydata(bv, [], bt)
        uv_layer = me.uv_layers.new(name="UVMap")
        uv_layer.data.foreach_set("uv", [c for uv in buv for c in uv])
        me.materials.append(get_bl_mat(mat_idx, sb))
        scene.collection.objects.link(bpy.data.objects.new(me.name, me))

    # Release decoded raw buffers before Cycles GPU render
    geo_buckets.clear()
    page_cache.clear()
    disc.close()

    cam_data = bpy.data.cameras.new("TopDownCam")
    cam_data.type = "ORTHO"
    cam_data.clip_start = 1.0
    cam_data.clip_end = 1500.0
    cam_obj = bpy.data.objects.new("TopDownCam", cam_data)
    scene.collection.objects.link(cam_obj)
    scene.camera = cam_obj
    scene.render.image_settings.file_format = "PNG"
    cam_obj.rotation_euler = (0.0, 0.0, 0.0)

    # 1. Render full-city 2048x2048 overview.webp
    ov_webp = out_city_dir / "overview.webp"
    if force or not ov_webp.is_file():
        scene.render.resolution_x = OVERVIEW_PX
        scene.render.resolution_y = OVERVIEW_PX
        cam_obj.location = (dom_min_x + span_m * 0.5, -(dom_min_z + span_m * 0.5), 480.0)
        cam_data.ortho_scale = span_m
        ov_png = tmp_png_dir / "overview.png"
        scene.render.filepath = str(ov_png)
        t_ov = time.time()
        bpy.ops.render.render(write_still=True)
        atomic_webp_from_png(ov_png, ov_webp, quality=88)
        ov_png.unlink(missing_ok=True)
        print(f"[{iso_code}] Rendered {OVERVIEW_PX}x{OVERVIEW_PX} overview.webp ({ov_webp.stat().st_size/1024:.1f} KB) in {time.time()-t_ov:.1f}s", flush=True)

    # 2. Render active 160m x 160m tiles in seamless 2x2 super-tiles (2080x2080 = 2048px + 16px overscan)
    #    cropped directly via cwebp into four 1024x1024 tiles (4x fewer GPU passes + zero denoiser seams!)
    overscan = 16
    super_px = TILE_PX * 2 + overscan * 2  # 2080
    super_m = (TILE_M * 2.0) * (super_px / (TILE_PX * 2.0))  # 325.0m
    scene.render.resolution_x = super_px
    scene.render.resolution_y = super_px
    cam_data.ortho_scale = super_m

    blocks: dict[tuple[int, int], list[tuple[int, int]]] = collections.defaultdict(list)
    for gx, gz in sorted_tiles:
        blocks[(gx // 2, gz // 2)].append((gx, gz))
    sorted_blocks = sorted(blocks.keys())

    rendered_tiles = 0
    rendered_blocks = 0
    t_tiles = time.time()
    for bidx, (bx, bz) in enumerate(sorted_blocks, 1):
        children = blocks[(bx, bz)]
        needed = [
            (gx, gz)
            for (gx, gz) in children
            if force or not (out_tiles_dir / f"t_{gx:02d}_{gz:02d}.webp").is_file()
        ]
        if not needed:
            continue
        cx = dom_min_x + (bx * 2 + 1) * TILE_M
        cz = dom_min_z + (bz * 2 + 1) * TILE_M
        cam_obj.location = (cx, -cz, 480.0)
        super_png = tmp_png_dir / f"super_{bx:02d}_{bz:02d}.png"
        scene.render.filepath = str(super_png)
        bpy.ops.render.render(write_still=True)
        for gx, gz in needed:
            sx = overscan + (gx - bx * 2) * TILE_PX
            sy = overscan + (gz - bz * 2) * TILE_PX
            tile_webp = out_tiles_dir / f"t_{gx:02d}_{gz:02d}.webp"
            atomic_webp_from_png(super_png, tile_webp, quality=83, crop=(sx, sy, TILE_PX, TILE_PX))
            rendered_tiles += 1
        super_png.unlink(missing_ok=True)
        rendered_blocks += 1
        if rendered_blocks % 5 == 0 or bidx == len(sorted_blocks):
            el = time.time() - t_tiles
            rate = rendered_tiles / max(el, 0.1)
            rem_b = len(sorted_blocks) - bidx
            rem_s = rem_b * (el / max(rendered_blocks, 1))
            print(
                f"[{iso_code}] Block {bidx:2d}/{len(sorted_blocks)} "
                f"(tiles={rendered_tiles}/{len(sorted_tiles)}, {rate:.2f} tiles/s, ETA {rem_s:.0f}s)",
                flush=True,
            )

    # Save per-city metadata JSON (for parent process to assemble surface-map.png, QA overlays, and catalog.json)
    meta_out = {
        "bake_version": BAKE_VERSION,
        "id": city_id,
        "iso_code": iso_code,
        "name": city_meta["name"],
        "short": city_meta["short"],
        "subtitle": city_meta["subtitle"],
        "default_light": city_meta["default_light"],
        "origin_x_m": dom_min_x,
        "origin_z_m": dom_min_z,
        "span_m": span_m,
        "tile_m": TILE_M,
        "tile_px": TILE_PX,
        "overview_px": OVERVIEW_PX,
        "grid_w": grid_w,
        "grid_h": grid_h,
        "tiles": [[gx, gz] for gx, gz in sorted_tiles],
        "streetlamps_m": lamps,
        "routes": [format_route_entry(r) for r in routes],
    }
    meta_path = CACHE_DIR / f"city_meta_{iso_code}.json"
    meta_path.parent.mkdir(parents=True, exist_ok=True)
    meta_path.write_text(json.dumps(meta_out, indent=2))
    print(f"[{iso_code}] COMPLETE in {time.time()-t0:.1f}s -> {len(sorted_tiles)} tiles + {len(routes)} routes", flush=True)


# ---------------------------------------------------------------------------
# Coordinator: Launch Parallel Metal GPU City Workers + Surface Maps + QA + Catalog
# ---------------------------------------------------------------------------

def finalize_catalog_and_qa(iso_path: str, city_codes: list[str]) -> None:
    ensure_carmodels_path()
    from mc3_archive import CookedDisc, DaveArchive
    from PIL import Image, ImageDraw

    disc = CookedDisc(iso_path)
    assets_e = next(e for e in disc.entries if e["path"] == "ASSETS.DAT;1")
    arc = DaveArchive(disc.region(assets_e), assets_e["size"])

    QA_DIR.mkdir(parents=True, exist_ok=True)
    cities_out = []
    routes_out = []
    total_tile_bytes = 0
    total_tiles = 0

    for code in city_codes:
        meta_path = CACHE_DIR / f"city_meta_{code}.json"
        if not meta_path.is_file():
            continue
        meta = json.loads(meta_path.read_text())
        cid = meta["id"]
        city_dir = OUT_MAPS / cid

        # Build surface-map.png for GLSL ES wet.frag rain reflections on all city streets!
        road_nodes, road_segs, _ = load_aib_road_network(arc, code)
        # Reconstruct minimal pts320 tuple for route[0] sector weighting
        r_stub = []
        if meta["routes"]:
            r0 = meta["routes"][0]
            elevation = r0.get("elevation_m", [0.0] * len(r0["pts_x_m"]))
            r_stub = [{"pts320": [(r0["pts_x_m"][i], elevation[i], r0["pts_z_m"][i], r0["half_w_m"][i]) for i in range(len(r0["pts_x_m"]))]}]
        write_surface_map_png(
            city_dir / "surface-map.png",
            road_nodes,
            road_segs,
            meta["origin_x_m"],
            meta["origin_z_m"],
            meta["span_m"],
            r_stub,
            size_px=1024,
        )

        # Deterministic tile QA + route overlay verification PNG
        bad_tiles = []
        for gx, gz in meta["tiles"]:
            tp = city_dir / "tiles" / f"t_{gx:02d}_{gz:02d}.webp"
            if not tp.is_file():
                bad_tiles.append(f"missing:{gx},{gz}")
                continue
            total_tile_bytes += tp.stat().st_size
            total_tiles += 1
            with Image.open(tp) as tim:
                if tim.size != (TILE_PX, TILE_PX):
                    bad_tiles.append(f"dim:{gx},{gz}:{tim.size}")

        ov_path = city_dir / "overview.webp"
        if ov_path.is_file():
            with Image.open(ov_path) as ov:
                vis = ov.convert("RGB").resize((1024, 1024), Image.Resampling.LANCZOS)
            draw = ImageDraw.Draw(vis)
            px_per_m = 1024.0 / meta["span_m"]
            ox, oz = meta["origin_x_m"], meta["origin_z_m"]
            palette = [(0, 212, 255), (255, 209, 102), (56, 239, 125), (255, 77, 109), (192, 132, 252), (255, 145, 0)]
            for ri, rt in enumerate(meta["routes"]):
                col = palette[ri % len(palette)]
                pts = [((rt["pts_x_m"][k] - ox) * px_per_m, (rt["pts_z_m"][k] - oz) * px_per_m) for k in range(len(rt["pts_x_m"]))]
                draw.line(pts + [pts[0]], fill=col, width=3)
                sx, sy = pts[0]
                draw.ellipse([sx - 6, sy - 6, sx + 6, sy + 6], fill=(255, 255, 255), outline=col, width=2)
            vis.save(QA_DIR / f"{cid}_routes_overlay.png")

        print(f"QA [{cid:10s}]: tiles={len(meta['tiles']):3d} bad={len(bad_tiles)} routes={len(meta['routes'])} surface_map=OK overlay=OK")

        # Separate routes from city metadata for clean catalog.json
        city_routes = meta.pop("routes")
        cities_out.append(meta)
        routes_out.extend(city_routes)

    disc.close()

    # Default route: highest-scoring open-sky San Diego circuit (first route in San Diego!)
    default_route_id = routes_out[0]["id"] if routes_out else "dijon-prenois"
    catalog = {
        "schema": 1,
        "bake_version": BAKE_VERSION,
        "world_units_per_meter": WORLD_UNITS_PER_METER,
        "default_route_id": default_route_id,
        "cities": cities_out,
        "routes": routes_out,
    }
    OUT_MAPS.mkdir(parents=True, exist_ok=True)
    cat_path = OUT_MAPS / "catalog.json"
    tmp_cat = cat_path.with_suffix(".json.tmp")
    tmp_cat.write_text(json.dumps(catalog, separators=(",", ":")))
    os.replace(tmp_cat, cat_path)
    print(
        f"\nDONE! Catalog -> {cat_path} ({cat_path.stat().st_size/1024:.1f} KB): "
        f"{len(cities_out)} MC3 cities, {len(routes_out)} street circuits, "
        f"{total_tiles} HD tiles ({total_tile_bytes/1e6:.2f} MB)."
    )


def main() -> None:
    # Blender passes script args after "--"
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    parser = argparse.ArgumentParser(description="Bake MC3 3D open-world cities into top-down 2D tiled maps & routes")
    parser.add_argument("--iso", default=str(DEFAULT_ISO), help="Path to reference/mc3.iso")
    parser.add_argument("--city", default="all", choices=["all", "sd", "atlanta", "detroit", "tokyo"])
    parser.add_argument("--workers", type=int, default=4, help="Parallel Blender Metal GPU workers (1 per city)")
    parser.add_argument("--samples", type=int, default=48, help="Cycles samples per tile")
    parser.add_argument("--force", action="store_true", help="Re-render existing tiles")
    parser.add_argument("--blender-worker-city", default="", help=argparse.SUPPRESS)
    args = parser.parse_args(argv)

    if args.blender_worker_city:
        run_blender_city_worker(args.iso, args.blender_worker_city, args.samples, args.force)
        return

    codes = ["sd", "atlanta", "detroit", "tokyo"] if args.city == "all" else [args.city]
    CACHE_DIR.mkdir(parents=True, exist_ok=True)

    # Run up to --workers Blender city workers concurrently (1 city per Metal GPU process!)
    t_all = time.time()
    running: list[tuple[str, subprocess.Popen]] = []
    queue = list(codes)
    failed = []
    while queue or running:
        while queue and len(running) < max(1, args.workers):
            c = queue.pop(0)
            cmd = [
                BLENDER_BIN,
                "--background",
                "--python",
                str(pathlib.Path(__file__).resolve()),
                "--",
                "--iso",
                args.iso,
                "--samples",
                str(args.samples),
                "--blender-worker-city",
                c,
            ]
            if args.force:
                cmd.append("--force")
            print(f"Launching Blender Metal GPU worker for [{c}]...", flush=True)
            running.append((c, subprocess.Popen(cmd)))
        time.sleep(0.5)
        still = []
        for c, proc in running:
            rc = proc.poll()
            if rc is None:
                still.append((c, proc))
            elif rc != 0:
                failed.append((c, rc))
                print(f"ERROR: worker [{c}] exited with code {rc}", flush=True)
        running = still

    if failed:
        raise SystemExit(f"City workers failed: {failed}")

    print(f"\nAll Blender workers finished in {time.time()-t_all:.1f}s. Finalizing surface maps, QA overlays, and catalog...", flush=True)
    finalize_catalog_and_qa(args.iso, ["sd", "atlanta", "detroit", "tokyo"])


if __name__ == "__main__":
    main()

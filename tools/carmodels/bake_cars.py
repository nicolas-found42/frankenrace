#!/usr/bin/env python3
"""Offline Blender 5.2+ Cycles Metal GPU top-down car sprite baker for Frankenrace.

Reads all non-traffic vehicle GLBs from /Users/nicolas/Documents/github/carmodels,
applies per-game geometry/material repairs matching carmodels's primary loaders
(editable-glb.mjs, materials.mjs, gt4-materials.mjs, gt4-refinement.mjs),
renders studio-lit 512x256 RGBA sprites via Cycles Metal GPU + OIDN, extracts
exact physical bounds and 3D headlamp/taillamp anchors, compresses to WebP,
builds paginated 128x64 thumbnail contact sheets, and writes assets/cars/catalog.json.

Usage:
  python3 tools/carmodels/bake_cars.py --workers 4
  python3 tools/carmodels/bake_cars.py --only COBRA GT4_MAZD0013 --force
"""

from __future__ import annotations

import argparse
import hashlib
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
from concurrent.futures import ThreadPoolExecutor, as_completed

BAKE_VERSION = "frankenrace-cycles-v2-hd"
SPRITE_W = 1024
SPRITE_H = 512
THUMB_W = 128
THUMB_H = 64
THUMB_COLS = 8
THUMB_ROWS = 8
THUMBS_PER_SHEET = THUMB_COLS * THUMB_ROWS  # 64 thumbnails -> 1024x512 sheet

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_CARMODELS = pathlib.Path("/Users/nicolas/Documents/github/carmodels")
ASSETS_CARS_DIR = REPO_ROOT / "assets" / "cars"
CACHE_DIR = REPO_ROOT / ".afk" / "bake_cache"

# Non-car GT1 license-test medallions (visually verified flat red plaques, not vehicles).
EXCLUDED_GT1_CODES = frozenset({
    "GT_SIMULATION__LPLAN",
    "GT_SIMULATION__LPLBN",
    "GT_SIMULATION__LPLIN",
})

# GT4 cars with X-asymmetric body protrusions (butterfly door / side exhaust / vintage horn)
# whose wheel track is symmetric around X=0. Centering laterally on X=0 keeps them tracking straight.
GT4_CENTER_X_ZERO = frozenset({
    "GT4_JAY_0001",
    "GT4_SUZK0008",
    "GT4_FORD0013",
    "GT4_DMLR0001",
    "GT4_TOYT0043",
})

CURATED_METALLIC_PALETTE = [
    [0.60, 0.05, 0.07],  # Rosso Corsa
    [0.04, 0.16, 0.48],  # Le Mans Blue
    [0.03, 0.27, 0.13],  # British Racing Green
    [0.72, 0.44, 0.03],  # Solar Gold
    [0.56, 0.17, 0.02],  # Sunset Metallic Orange
    [0.38, 0.43, 0.49],  # Titanium Silver
    [0.16, 0.22, 0.30],  # Gunmetal Slate
    [0.24, 0.05, 0.34],  # Midnight Purple
    [0.04, 0.34, 0.44],  # Laguna Teal
    [0.74, 0.58, 0.04],  # Giallo Modena
    [0.44, 0.04, 0.14],  # Monza Burgundy
    [0.10, 0.34, 0.56],  # Sapphire Metallic
]

GAME_LABELS = {
    "ford-racing-2": "Ford Racing 2",
    "gran-turismo": "Gran Turismo",
    "gran-turismo-4": "Gran Turismo 4",
    "midnight-club-3-remix": "Midnight Club 3",
    "midnight-club-los-angeles": "Midnight Club LA",
}

GAME_SHORT = {
    "ford-racing-2": "FR2",
    "gran-turismo": "GT1",
    "gran-turismo-4": "GT4",
    "midnight-club-3-remix": "MC3",
    "midnight-club-los-angeles": "MCLA",
}

# Publisher-verified South Central vehicles whose recovered archive IDs lack display strings.
# https://ir.take2games.com/static-files/1fb58ed0-e18b-4ec1-9f81-a4bc4ac67317#page=1
MCLA_DISPLAY_NAMES = {
    "MCLA_VPD_LR_HSE_08": "Land Rover Range Rover Supercharged '08",
    "MCLA_VPD_LR_SPORT_08": "Land Rover Range Rover Sport Supercharged '08",
}

# Explicit iconic overrides so the flagship default cars match Frankenrace's grid palette cleanly.
PAINT_OVERRIDES = {
    "MC3_VP_350Z_04": [0.64, 0.22, 0.02],        # Sunset Gold-Orange (VOLT)
    "MCLA_VP_AM_VANTAGE_07": [0.05, 0.22, 0.54], # Le Mans Sapphire Blue (APEX)
    "MCLA_VP_AUD_R8_08": [0.05, 0.24, 0.56],     # Metallic Blue
}


def is_excluded_vehicle(car: dict) -> tuple[bool, str]:
    """Exclude MCLA/MC3 ambient traffic models and GT1 non-car license plaques."""
    game = car.get("game", "")
    sc = (car.get("sourceCode") or car.get("code") or "").lower()
    code = car.get("code", "")
    if game == "midnight-club-los-angeles":
        if sc.startswith("va_"):
            return True, "mcla-ambient-traffic"
        if sc == "vp_citybus_07":
            return True, "mcla-traffic-citybus"
    if game == "midnight-club-3-remix":
        if sc.startswith("va_"):
            return True, "mc3-ambient-traffic"
    if code in EXCLUDED_GT1_CODES:
        return True, "gt1-license-plaque"
    return False, ""


def slugify(code: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", code.lower()).strip("_")


def is_police_vehicle(car: dict) -> bool:
    code = (car.get("code") or "").lower()
    name = (car.get("name") or "").lower()
    return "_cop_" in code or "police" in code or "police" in name


def catalog_year(car: dict) -> str:
    if car.get("game") == "gran-turismo-4" and car["code"] in {"GT4_BENZ0001", "GT4_DMLR0001"}:
        return "1886"
    year = car.get("year")
    if year not in (None, "") and str(year).strip():
        return str(year).strip()
    short_year = re.search(r"'(\d{2})\b", clean_display_name(car))
    if short_year:
        year = int(short_year.group(1))
        return str((1900 if year >= 30 else 2000) + year)
    return ""


def clean_display_name(car: dict) -> str:
    """Produce a readable display name while preserving carmodels fidelity."""
    name = (car.get("name") or car.get("code") or "").strip()
    name = re.sub(r"\s+", " ", name)
    game = car.get("game", "")
    if game == "midnight-club-los-angeles" and car.get("code") in MCLA_DISPLAY_NAMES:
        return MCLA_DISPLAY_NAMES[car["code"]]
    if game == "midnight-club-3-remix" and name.lower().startswith("vp_"):
        raw = name[3:]
        if raw.lower().startswith("d_"):
            raw = raw[2:]
        parts = raw.split("_")
        year = ""
        if parts and re.fullmatch(r"\d{2}", parts[-1]):
            yy = int(parts.pop())
            year = f" '{yy:02d}"
        pretty = " ".join(p.upper() if len(p) <= 3 else p.title() for p in parts if p)
        return f"{pretty}{year}".strip() or name
    if game == "midnight-club-los-angeles" and name.lower().startswith(("vp_", "vpd_")):
        raw = re.sub(r"^vpd?_", "", name, flags=re.I)
        parts = raw.split("_")
        year = ""
        if parts and re.fullmatch(r"\d{2}", parts[-1]):
            yy = int(parts.pop())
            year = f" '{yy:02d}"
        make_map = {
            "am": "Aston Martin", "aud": "Audi", "buk": "Buick", "cad": "Cadillac",
            "chv": "Chevrolet", "cry": "Chrysler", "dge": "Dodge", "dsn": "Datsun",
            "duc": "Ducati", "frd": "Ford", "kaw": "Kawasaki", "lam": "Lamborghini",
            "lr": "Land Rover", "mbz": "Mercedes-Benz", "mit": "Mitsubishi",
            "mzd": "Mazda", "nsn": "Nissan", "pon": "Pontiac", "sln": "Saleen",
            "vw": "Volkswagen",
        }
        if parts and parts[0].lower() in make_map:
            parts[0] = make_map[parts[0].lower()]
        pretty = " ".join(
            p if p in make_map.values() else (p.upper() if len(p) <= 3 or any(ch.isdigit() for ch in p) else p.title())
            for p in parts if p
        )
        return f"{pretty}{year}".strip() or name
    return name


def pick_paint_rgb(car: dict, mc3_paints: dict, mcla_paints: dict, doc_colors: list[list[float]]) -> list[float] | None:
    game = car["game"]
    if game not in ("midnight-club-3-remix", "midnight-club-los-angeles"):
        return None
    if car["code"] in PAINT_OVERRIDES:
        return PAINT_OVERRIDES[car["code"]]
    if is_police_vehicle(car):
        return [0.80, 0.82, 0.85]

    sc = (car.get("sourceCode") or car["code"]).lower()
    cands = (mc3_paints if game == "midnight-club-3-remix" else mcla_paints).get(sc, [])
    if not cands:
        cands = doc_colors

    def score(rgb: list[float]) -> float:
        r, g, b = rgb
        mx, mn = max(r, g, b), min(r, g, b)
        sat = (mx - mn) / max(mx, 1e-4)
        lum = 0.2126 * r + 0.7152 * g + 0.0722 * b
        pen = (-1.0 if lum > 0.88 else 0.0) + (-0.65 if lum < 0.03 else 0.0)
        return sat * 1.5 + (0.4 - abs(lum - 0.34)) + pen

    if cands:
        best = sorted(cands, key=score, reverse=True)[0]
        # Avoid near-pure-black or pure-white untinted defaults when neutral
        lum = 0.2126 * best[0] + 0.7152 * best[1] + 0.0722 * best[2]
        sat = (max(best) - min(best)) / max(max(best), 1e-4)
        if lum >= 0.04 and (sat >= 0.08 or 0.14 <= lum <= 0.72):
            return [round(float(x), 4) for x in best]

    digest = hashlib.sha256(car["code"].encode("utf-8")).digest()
    idx = int.from_bytes(digest[:4], "little") % len(CURATED_METALLIC_PALETTE)
    return CURATED_METALLIC_PALETTE[idx]


def read_glb_doc(path: pathlib.Path) -> dict:
    data = path.read_bytes()
    if len(data) < 20 or data[:4] != b"glTF":
        raise ValueError(f"Invalid GLB: {path}")
    off = 12
    length = struct.unpack_from("<I", data, 8)[0]
    while off < length:
        clen, ctype = struct.unpack_from("<II", data, off)
        if ctype == 0x4E4F534A:
            return json.loads(data[off + 8 : off + 8 + clen].decode("utf-8"))
        off += 8 + clen
    raise ValueError(f"No JSON chunk in GLB: {path}")


# ---------------------------------------------------------------------------
# Blender Worker Mode (runs inside Blender 5.2+ embedded Python)
# ---------------------------------------------------------------------------

def run_blender_worker(manifest_path: str) -> None:
    import bmesh
    import bpy
    import numpy as np
    from mathutils import Vector

    jobs = json.loads(pathlib.Path(manifest_path).read_text())
    if not jobs:
        return

    bpy.ops.wm.read_factory_settings(use_empty=True)
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.refresh_devices()
    for dev in prefs.devices:
        dev.use = dev.type == "METAL"

    def setup_clean_studio():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        sc = bpy.context.scene
        sc.render.engine = "CYCLES"
        sc.cycles.device = "GPU"
        p_cyc = bpy.context.preferences.addons["cycles"].preferences
        p_cyc.compute_device_type = "METAL"
        p_cyc.refresh_devices()
        for dev in p_cyc.devices:
            dev.use = dev.type == "METAL"
        sc.cycles.samples = 96
        sc.cycles.use_adaptive_sampling = True
        sc.cycles.adaptive_threshold = 0.01
        sc.cycles.use_denoising = True
        sc.cycles.denoising_input_passes = "RGB_ALBEDO_NORMAL"
        if hasattr(sc.cycles, "denoising_prefilter"):
            sc.cycles.denoising_prefilter = "ACCURATE"
        sc.cycles.max_bounces = 8
        sc.cycles.diffuse_bounces = 3
        sc.cycles.glossy_bounces = 5
        sc.cycles.transmission_bounces = 6
        sc.cycles.transparent_max_bounces = 14

        sc.render.film_transparent = True
        sc.render.resolution_x = SPRITE_W
        sc.render.resolution_y = SPRITE_H
        sc.render.resolution_percentage = 100
        sc.render.image_settings.file_format = "PNG"
        sc.render.image_settings.color_mode = "RGBA"
        sc.render.image_settings.compression = 15
        sc.view_settings.view_transform = "Khronos PBR Neutral"
        sc.view_settings.exposure = 0.08

        wld = bpy.data.worlds.new("Studio")
        sc.world = wld
        bg_node = wld.node_tree.nodes.get("Background")
        bg_node.inputs["Color"].default_value = (0.34, 0.38, 0.44, 1.0)
        bg_node.inputs["Strength"].default_value = 0.62

        cd = bpy.data.cameras.new("TopCam")
        cd.type = "ORTHO"
        cd.clip_start = 0.01
        cd.clip_end = 100.0
        co = bpy.data.objects.new("TopCam", cd)
        sc.collection.objects.link(co)
        sc.camera = co

        def add_softbox(name, loc, rot, sx, sy, energy, color=(1.0, 0.99, 0.97)):
            ld = bpy.data.lights.new(name, type="AREA")
            ld.shape = "RECTANGLE"
            ld.size = sx
            ld.size_y = sy
            ld.energy = energy
            ld.color = color
            lo = bpy.data.objects.new(name, ld)
            sc.collection.objects.link(lo)
            lo.location = loc
            lo.rotation_euler = rot
            return lo

        # Sculpted automotive 3-point overhead studio rig for crisp fender/roof clearcoat lines
        l_objs = [
            add_softbox("TopKeyStrip", (-0.65, 0.15, 5.8), (0.0, -math.radians(8), 0.0), 0.95, 7.6, 145.0, (1.0, 0.99, 0.96)),
            add_softbox("TopFill", (0.55, -0.10, 6.2), (0.0, math.radians(6), 0.0), 2.4, 7.2, 72.0, (0.95, 0.98, 1.0)),
            add_softbox("RimCool", (4.8, -0.3, 3.3), (0.0, math.radians(54), 0.0), 2.0, 6.8, 118.0, (0.91, 0.96, 1.0)),
            add_softbox("RimWarm", (-4.8, 0.2, 3.3), (0.0, -math.radians(54), 0.0), 2.2, 6.8, 92.0, (1.0, 0.97, 0.92)),
            add_softbox("EndA", (0.0, 5.2, 3.6), (math.radians(54), 0.0, 0.0), 4.0, 2.0, 68.0, (0.98, 0.99, 1.0)),
            add_softbox("EndB", (0.0, -5.2, 3.6), (-math.radians(54), 0.0, 0.0), 4.0, 2.0, 68.0, (1.0, 0.98, 0.95)),
        ]
        return sc, co, cd, {o.name for o in [co, *l_objs]}

    def check_green_marker(bl_img):
        w, h = bl_img.size
        if w <= 0 or h <= 0 or w > 1024 or h > 1024:
            return None
        arr = np.empty(w * h * 4, dtype=np.float32)
        bl_img.pixels.foreach_get(arr)
        arr = arr.reshape((-1, 4))
        rgb = np.clip(arr[:, :3], 0.0, 1.0)
        srgb = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.power(rgb, 1.0 / 2.4) - 0.055)
        u = np.round(np.clip(srgb, 0.0, 1.0) * 255.0).astype(np.int32)
        a = np.round(np.clip(arr[:, 3], 0.0, 1.0) * 255.0).astype(np.int32)
        g_op = int(np.sum((np.abs(u[:, 0] - 8) <= 2) & (u[:, 1] >= 252) & ((np.abs(u[:, 2] - 16) <= 3) | (np.abs(u[:, 2] - 55) <= 3)) & (a >= 63)))
        g_tr = int(np.sum((np.abs(u[:, 0] - 8) <= 2) & (u[:, 1] >= 252) & (np.abs(u[:, 2] - 16) <= 3) & (a == 0)))
        vis_c = int(np.sum((a > 0) & ((u[:, 0] > 4) | (u[:, 1] > 4) | (u[:, 2] > 4))))
        return g_op, g_tr, vis_c, w * h

    def add_cycles_backface_cull(mat):
        nt = mat.node_tree
        out_node = next((n for n in nt.nodes if n.type == "OUTPUT_MATERIAL"), None)
        if not out_node or not out_node.inputs["Surface"].links:
            return
        orig_socket = out_node.inputs["Surface"].links[0].from_socket
        geom = nt.nodes.new("ShaderNodeNewGeometry")
        trans = nt.nodes.new("ShaderNodeBsdfTransparent")
        mix = nt.nodes.new("ShaderNodeMixShader")
        nt.links.new(geom.outputs["Backfacing"], mix.inputs["Fac"])
        nt.links.new(orig_socket, mix.inputs[1])
        nt.links.new(trans.outputs["BSDF"], mix.inputs[2])
        nt.links.new(mix.outputs["Shader"], out_node.inputs["Surface"])

    def make_invisible(mat):
        nt = mat.node_tree
        out_node = next((n for n in nt.nodes if n.type == "OUTPUT_MATERIAL"), None)
        if not out_node:
            return
        trans = nt.nodes.new("ShaderNodeBsdfTransparent")
        for lnk in list(out_node.inputs["Surface"].links):
            nt.links.remove(lnk)
        nt.links.new(trans.outputs["BSDF"], out_node.inputs["Surface"])

    def smooth_mesh_by_angle(mesh, angle_deg: float, weld_dist: float):
        if len(mesh.vertices) == 0 or len(mesh.polygons) == 0:
            return
        if weld_dist > 0.0:
            bm = bmesh.new()
            bm.from_mesh(mesh)
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=weld_dist)
            bm.to_mesh(mesh)
            bm.free()
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        bm = bmesh.new()
        bm.from_mesh(mesh)
        thresh = math.radians(angle_deg)
        for edge in bm.edges:
            edge.smooth = len(edge.link_faces) == 2 and edge.calc_face_angle(0.0) <= thresh
        bm.to_mesh(mesh)
        bm.free()
        mesh.update()

    def extract_lamps(meshes, g, nose_sign_y, canvas_m, is_bike):
        """Extract normalized headlamp & taillamp positions in sprite canvas space.

        In final sprite coords:
          nx in [-0.5, +0.5]: forward nose is +0.5, rear tail is -0.5.
          ny in [-0.25, +0.25]: car starboard (right) is +0.25, port (left) is -0.25.
        When nose_sign_y == +1 (FR2): Blender +Y -> sprite +X, Blender +X -> sprite +Y.
        When nose_sign_y == -1 (others): Blender -Y -> sprite +X, Blender -X -> sprite +Y.
        """
        # Gather world-space vertices from visible meshes
        all_pts = []
        head_pts = []
        tail_pts = []

        for obj in meshes:
            mw = obj.matrix_world
            verts = obj.data.vertices
            mats = obj.data.materials
            # Classify mesh polygons by material lamp tags when available
            has_lamp_mat = False
            mat_roles = []
            for m in mats:
                mname = (m.name if m else "").lower()
                role = None
                if "emissive_headlight" in mname:
                    role = "head"
                elif "emissive_taillight" in mname or "emissive_brakelight" in mname:
                    role = "tail"
                elif "brake_lights" in obj.name.lower():
                    role = "tail"
                mat_roles.append(role)
                if role:
                    has_lamp_mat = True

            # Sample vertices for overall silhouette bumper slices
            step = max(1, len(verts) // 2500)
            for vi in range(0, len(verts), step):
                p = mw @ verts[vi].co
                all_pts.append((p.x, p.y, p.z))

            if has_lamp_mat:
                for poly in obj.data.polygons:
                    role = mat_roles[poly.material_index] if poly.material_index < len(mat_roles) else None
                    if not role:
                        continue
                    c = mw @ poly.center
                    if role == "head":
                        head_pts.append((c.x, c.y))
                    else:
                        tail_pts.append((c.x, c.y))

        # Convert Blender (x, y) to sprite normalized (nx, ny)
        def to_norm(bx: float, by: float) -> tuple[float, float]:
            fwd = by * nose_sign_y
            stbd = bx * nose_sign_y
            return (fwd / canvas_m, stbd / canvas_m)

        norm_all = [to_norm(x, y) for x, y, _ in all_pts]
        xs = [p[0] for p in norm_all]
        ys = [p[1] for p in norm_all]
        min_x, max_x = min(xs), max(xs)
        span_x = max(max_x - min_x, 1e-4)
        half_w = max(abs(min(ys)), abs(max(ys)))

        # Measure front/rear bumper half-widths using vertices in front/rear 12% slice
        front_ys = [abs(ny) for nx, ny in norm_all if nx >= max_x - span_x * 0.14]
        rear_ys = [abs(ny) for nx, ny in norm_all if nx <= min_x + span_x * 0.14]
        front_hw = max(front_ys) if front_ys else half_w * 0.85
        rear_hw = max(rear_ys) if rear_ys else half_w * 0.85

        def cluster_lamps(pts_xy, default_x, default_hw, is_front):
            if is_bike:
                return [[round(default_x, 4), 0.0]]
            if pts_xy:
                npts = [to_norm(x, y) for x, y in pts_xy]
                # Keep points near expected end of vehicle
                if is_front:
                    npts = [p for p in npts if p[0] > 0.05]
                else:
                    npts = [p for p in npts if p[0] < -0.05]
                left = [p for p in npts if p[1] < -0.015]
                right = [p for p in npts if p[1] > 0.015]
                if left and right:
                    lx = sum(p[0] for p in left) / len(left)
                    ly = sum(p[1] for p in left) / len(left)
                    rx = sum(p[0] for p in right) / len(right)
                    ry = sum(p[1] for p in right) / len(right)
                    # Symmetrize slightly for clean twin beams/lamps
                    ax = (lx + rx) * 0.5
                    ay = min(max((abs(ly) + abs(ry)) * 0.5, 0.03), half_w * 0.92)
                    return [[round(ax, 4), round(-ay, 4)], [round(ax, 4), round(ay, 4)]]
            ly = max(0.025, default_hw * 0.72)
            return [[round(default_x, 4), round(-ly, 4)], [round(default_x, 4), round(ly, 4)]]

        headlamps = cluster_lamps(head_pts, max_x - span_x * 0.03, front_hw, True)
        taillamps = cluster_lamps(tail_pts, min_x + span_x * 0.025, rear_hw, False)
        return {
            "nose_x": round(max_x, 4),
            "tail_x": round(min_x, 4),
            "half_w": round(half_w, 4),
            "headlamps": headlamps,
            "taillamps": taillamps,
        }

    done = 0
    total = len(jobs)
    for job in jobs:
        t0 = time.time()
        code = job["code"]
        g = job["game"]
        glb_path = pathlib.Path(job["glb"])
        extra_glb_path = pathlib.Path(job["extra_glb"]) if job.get("extra_glb") else None
        out_webp = pathlib.Path(job["out_webp"])
        meta_path = pathlib.Path(job["meta_path"])
        tmp_png = pathlib.Path(job["tmp_png"])
        car_rgb = job["paint_rgb"]

        try:
            scene, cam_obj, cam_data, keep_names = setup_clean_studio()
            doc = read_glb_doc(glb_path)
            bpy.ops.import_scene.gltf(filepath=str(glb_path))

            mat_meta = {}
            for mi, m in enumerate(doc.get("materials", [])):
                mat_meta.setdefault(m.get("name", ""), []).append((mi, m))

            if extra_glb_path is not None and extra_glb_path.is_file():
                extra_doc = read_glb_doc(extra_glb_path)
                bpy.ops.import_scene.gltf(filepath=str(extra_glb_path))
                for mi, m in enumerate(extra_doc.get("materials", [])):
                    mat_meta.setdefault(m.get("name", ""), []).append((mi, m))

            # Build GT4 finish-bearing paintTargets set across all variants (matching gt4-materials.mjs:66-70)
            gt4_paint_targets = set()
            if g == "gran-turismo-4":
                for mesh_def in doc.get("meshes", []):
                    if mesh_def.get("name") == "body":
                        for prim in mesh_def.get("primitives", []):
                            mids = [prim.get("material")]
                            for mp in (prim.get("extensions", {}).get("KHR_materials_variants", {}).get("mappings") or []):
                                mids.append(mp.get("material"))
                            has_spec = False
                            for mid in mids:
                                if mid is not None and 0 <= mid < len(doc.get("materials", [])):
                                    sp = ((doc["materials"][mid].get("extras") or {}).get("gt4_material") or {}).get("specular") or []
                                    if len(sp) >= 3 and any(v > 0 for v in sp[:3]):
                                        has_spec = True
                                        break
                            if has_spec:
                                for mid in mids:
                                    if mid is not None and 0 <= mid < len(doc.get("materials", [])):
                                        if (doc["materials"][mid].get("extras") or {}).get("gt4_material"):
                                            gt4_paint_targets.add(doc["materials"][mid].get("name", ""))

            # Filter unwanted objects
            meshes = []
            for obj in [o for o in list(bpy.data.objects) if o.name not in keep_names]:
                if obj.type != "MESH":
                    continue
                oname = obj.name.upper()
                src_names = obj.get("sourceNames")
                has_helmet_extra = False
                if src_names is not None:
                    try:
                        has_helmet_extra = any("HELMET" in str(x).upper() for x in src_names)
                    except TypeError:
                        has_helmet_extra = "HELMET" in str(src_names).upper()
                if g == "ford-racing-2" and ("HELMET" in oname or has_helmet_extra or "UNDER_SHADOW" in oname or "EXHAUST" in oname):
                    bpy.data.objects.remove(obj, do_unlink=True)
                    continue
                if obj.data and obj.data.materials:
                    mnames = [m.name if m else "" for m in obj.data.materials]
                    if g == "ford-racing-2" and mnames and all(re.search(r"(^|_)(UNDER_SHADOW|FLAME_ANIM)", mn, re.I) for mn in mnames if mn):
                        bpy.data.objects.remove(obj, do_unlink=True)
                        continue
                    if g == "midnight-club-3-remix" and mnames and all("drop_shadow" in mn.lower() for mn in mnames if mn):
                        bpy.data.objects.remove(obj, do_unlink=True)
                        continue
                if len(obj.data.vertices) > 0:
                    meshes.append(obj)

            # Smooth normals on MC3 & GT1
            if g == "midnight-club-3-remix":
                for obj in meshes:
                    if obj.data.has_custom_normals:
                        with bpy.context.temp_override(object=obj, active_object=obj, selected_objects=[obj]):
                            bpy.ops.mesh.customdata_custom_splitnormals_clear()
                    smooth_mesh_by_angle(obj.data, angle_deg=40.0, weld_dist=0.0004)
                    mod = obj.modifiers.new("EdgeSplit", "EDGE_SPLIT")
                    mod.use_edge_angle = False
                    mod.use_edge_sharp = True
            elif g == "gran-turismo":
                for obj in meshes:
                    if obj.data.has_custom_normals:
                        with bpy.context.temp_override(object=obj, active_object=obj, selected_objects=[obj]):
                            bpy.ops.mesh.customdata_custom_splitnormals_clear()
                    smooth_mesh_by_angle(obj.data, angle_deg=36.0, weld_dist=0.0003)
                    mod = obj.modifiers.new("EdgeSplit", "EDGE_SPLIT")
                    mod.use_edge_angle = False
                    mod.use_edge_sharp = True

            # Cache green-marker check per Blender image name within this car
            gm_cache = {}
            for mat in bpy.data.materials:
                if not mat.use_nodes:
                    continue
                nt = mat.node_tree
                bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
                base_name = re.sub(r"\.\d{3}$", "", mat.name)
                meta_list = mat_meta.get(mat.name) or mat_meta.get(base_name) or []
                src = meta_list[0][1] if meta_list else {}
                extras = src.get("extras") or {}
                pbr = src.get("pbrMetallicRoughness") or {}
                has_tex = "baseColorTexture" in pbr
                alpha_mode = src.get("alphaMode", "OPAQUE")
                tex_node = next((n for n in nt.nodes if n.type == "TEX_IMAGE" and n.image), None)

                if g == "ford-racing-2":
                    if re.search(r"(^|_)UNDER_SHADOW", base_name, re.I):
                        make_invisible(mat)
                        continue
                    if bsdf and has_tex and alpha_mode != "BLEND":
                        bsdf.inputs["Roughness"].default_value = 0.32
                        bsdf.inputs["Metallic"].default_value = 0.04
                        bsdf.inputs["Coat Weight"].default_value = 0.90
                        bsdf.inputs["Coat Roughness"].default_value = 0.07

                elif g == "gran-turismo":
                    if bsdf and has_tex and alpha_mode != "BLEND":
                        bsdf.inputs["Roughness"].default_value = 0.48
                        bsdf.inputs["Metallic"].default_value = 0.0
                        bsdf.inputs["Coat Weight"].default_value = 0.32
                        bsdf.inputs["Coat Roughness"].default_value = 0.22

                elif g == "gran-turismo-4":
                    # 1. Strip GT4 overlay pass (/mat-1[+vc]/BLEND/) and PS2 solid-alpha greyscale specular passes (/mat4/BLEND/)
                    is_ps2_spec_overlay = False
                    if "/BLEND/" in base_name and re.search(r"/mat4/BLEND/", base_name) and tex_node:
                        bl_im = tex_node.image
                        w_i, h_i = bl_im.size
                        if 0 < w_i <= 1024 and 0 < h_i <= 1024:
                            arr_i = np.empty(w_i * h_i * 4, dtype=np.float32)
                            bl_im.pixels.foreach_get(arr_i)
                            arr_i = arr_i.reshape((-1, 4))
                            is_grey = float(np.max(np.abs(arr_i[:, 0] - arr_i[:, 1]) + np.abs(arr_i[:, 1] - arr_i[:, 2]))) < 0.02
                            if is_grey and float(arr_i[:, 3].mean()) > 0.90:
                                is_ps2_spec_overlay = True
                    if re.search(r"/mat-1(?:\+vc)?/BLEND/", base_name) or is_ps2_spec_overlay:
                        make_invisible(mat)
                        # Physically delete coplanar overlay polygons so Cycles never Z-fights or black-terminates underlying MASK panels
                        for obj in meshes:
                            if not obj.data or not obj.data.materials:
                                continue
                            bad_slots = {idx for idx, m_s in enumerate(obj.data.materials) if m_s == mat}
                            if not bad_slots:
                                continue
                            bm_del = bmesh.new()
                            bm_del.from_mesh(obj.data)
                            del_faces = [f for f in bm_del.faces if f.material_index in bad_slots]
                            if del_faces:
                                bmesh.ops.delete(bm_del, geom=del_faces, context="FACES")
                                bm_del.to_mesh(obj.data)
                                obj.data.update()
                            bm_del.free()
                        continue
                    if bsdf:
                        gt4m = extras.get("gt4_material") or {}
                        spec = gt4m.get("specular") or [0, 0, 0]
                        spec_str = max(spec[:3]) if len(spec) >= 3 else 0.0
                        is_tire = base_name.startswith("tire_")

                        # 2. GT4 green-marker glass & frame repairs
                        handled_marker = False
                        if tex_node and (alpha_mode == "BLEND" or (alpha_mode == "MASK" and not gt4m and "/mat-1/MASK/" in base_name)):
                            iname = tex_node.image.name
                            if iname not in gm_cache:
                                gm_cache[iname] = check_green_marker(tex_node.image)
                            gm = gm_cache[iname]
                            if gm:
                                g_op, g_tr, vis_c, tot = gm
                                if alpha_mode == "MASK" and g_tr >= tot // 4 and vis_c == 0:
                                    for lnk in list(bsdf.inputs["Base Color"].links):
                                        nt.links.remove(lnk)
                                    bsdf.inputs["Base Color"].default_value = (0.01, 0.01, 0.01, 1.0)
                                elif alpha_mode == "BLEND" and g_op >= tot // 4:
                                    for lnk in list(bsdf.inputs["Base Color"].links):
                                        nt.links.remove(lnk)
                                    bsdf.inputs["Base Color"].default_value = (0.015, 0.022, 0.032, 1.0)
                                    bsdf.inputs["Alpha"].default_value = 0.50
                                    bsdf.inputs["Roughness"].default_value = 0.05
                                    bsdf.inputs["Coat Weight"].default_value = 1.0
                                    bsdf.inputs["Coat Roughness"].default_value = 0.02
                                    handled_marker = True

                        # 3. GT4 finish-bearing MASK cutoff 63/255 -> 1/255
                        if not handled_marker and alpha_mode == "MASK" and (base_name in gt4_paint_targets or spec_str > 0) and tex_node:
                            for lnk in list(bsdf.inputs["Alpha"].links):
                                fn = lnk.from_node
                                if fn.type == "MATH" and fn.operation == "GREATER_THAN":
                                    fn.inputs[1].default_value = 1.0 / 255.0

                        # 4. GT4 selective clearcoat / matte tire / satin interior
                        if not handled_marker:
                            if is_tire:
                                bsdf.inputs["Roughness"].default_value = 0.88
                                bsdf.inputs["Metallic"].default_value = 0.0
                                bsdf.inputs["Coat Weight"].default_value = 0.0
                            elif alpha_mode != "BLEND":
                                if spec_str > 0.02:
                                    bsdf.inputs["Roughness"].default_value = 0.28
                                    bsdf.inputs["Metallic"].default_value = 0.06
                                    bsdf.inputs["Coat Weight"].default_value = min(1.0, max(0.75, spec_str))
                                    bsdf.inputs["Coat Roughness"].default_value = 0.06
                                else:
                                    bsdf.inputs["Roughness"].default_value = 0.65
                                    bsdf.inputs["Metallic"].default_value = 0.0
                                    bsdf.inputs["Coat Weight"].default_value = 0.0

                    # 5. Force FrontSide backface culling on all body/* materials in Cycles!
                    if base_name.startswith("body/"):
                        add_cycles_backface_cull(mat)

                elif g == "midnight-club-3-remix":
                    cat = extras.get("shader_category") or ""
                    rt_tex = extras.get("runtime_bound_textures") or []
                    if cat == "drop_shadow" or (cat == "composite_material_wrapper" and alpha_mode == "BLEND" and not has_tex):
                        make_invisible(mat)
                        continue
                    if not bsdf:
                        continue
                    is_paint = (
                        cat == "carpaint"
                        or (cat == "composite_material_wrapper" and alpha_mode != "BLEND")
                        or (cat == "aa_trim" and "__metalflake__" in rt_tex and not has_tex)
                    )
                    if is_paint:
                        if car_rgb is not None:
                            bsdf.inputs["Base Color"].default_value = (*car_rgb, 1.0)
                        bsdf.inputs["Metallic"].default_value = 0.24
                        bsdf.inputs["Roughness"].default_value = 0.20
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                        bsdf.inputs["Coat Roughness"].default_value = 0.04
                    elif cat in ("car_window", "colored_glass"):
                        bsdf.inputs["Base Color"].default_value = (0.015, 0.022, 0.032, 1.0)
                        bsdf.inputs["Metallic"].default_value = 0.12
                        bsdf.inputs["Roughness"].default_value = 0.04
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                        bsdf.inputs["Coat Roughness"].default_value = 0.02
                    elif cat == "black_matte":
                        bsdf.inputs["Base Color"].default_value = (0.025, 0.027, 0.030, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.78
                    elif cat in ("chrome", "masked_chrome", "aa_chrome"):
                        bsdf.inputs["Metallic"].default_value = 0.90
                        bsdf.inputs["Roughness"].default_value = 0.14
                    elif cat == "rubber" or extras.get("shader_template") == "tire":
                        if not has_tex:
                            bsdf.inputs["Base Color"].default_value = (0.035, 0.036, 0.038, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.88
                        bsdf.inputs["Metallic"].default_value = 0.0
                    elif cat in ("emissive_taillight", "emissive_brakelight", "emissive_thirdbrakelight"):
                        bsdf.inputs["Base Color"].default_value = (0.42, 0.02, 0.02, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.08
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                    elif cat == "emissive_headlight":
                        bsdf.inputs["Base Color"].default_value = (0.78, 0.82, 0.88, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.08
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                    elif cat == "carbon_fiber":
                        bsdf.inputs["Base Color"].default_value = (0.04, 0.042, 0.046, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.25
                        bsdf.inputs["Coat Weight"].default_value = 0.80
                    elif has_tex and alpha_mode != "BLEND":
                        bsdf.inputs["Roughness"].default_value = 0.35
                        bsdf.inputs["Coat Weight"].default_value = 0.65
                        bsdf.inputs["Coat Roughness"].default_value = 0.08

                elif g == "midnight-club-los-angeles":
                    sh = extras.get("sourceShader") or ""
                    if not bsdf:
                        continue
                    if sh in ("CarPaintCustomizable", "AmbientCarPaint", "CarPaintNormalMapped"):
                        if car_rgb is not None:
                            bsdf.inputs["Base Color"].default_value = (*car_rgb, 1.0)
                        bsdf.inputs["Metallic"].default_value = 0.22
                        bsdf.inputs["Roughness"].default_value = 0.22
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                        bsdf.inputs["Coat Roughness"].default_value = 0.05
                    elif sh in ("CarGlass", "AmbientCarGlass", "bumpedglass", "BlackOpaqueGlass"):
                        for lnk in list(bsdf.inputs["Base Color"].links):
                            nt.links.remove(lnk)
                        bsdf.inputs["Base Color"].default_value = (0.015, 0.022, 0.032, 1.0)
                        bsdf.inputs["Metallic"].default_value = 0.12
                        bsdf.inputs["Roughness"].default_value = 0.04
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                        bsdf.inputs["Coat Roughness"].default_value = 0.02
                    elif sh in ("blackmatte", "AmbientBlackMatte", "Underbody", "BumperSubframe", "Grill", "GrillOpaque", "EngineBay"):
                        if not has_tex:
                            bsdf.inputs["Base Color"].default_value = (0.025, 0.027, 0.030, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.78
                    elif sh in ("Chrome", "BumpedAlphaChrome", "RimMain", "RimBadge"):
                        bsdf.inputs["Metallic"].default_value = 0.90
                        bsdf.inputs["Roughness"].default_value = 0.14
                    elif sh in ("BrushedMetal", "BumpedBrushedMetal", "AnisotropicBilletMetal"):
                        bsdf.inputs["Metallic"].default_value = 0.80
                        bsdf.inputs["Roughness"].default_value = 0.30
                    elif sh in ("WheelRubber", "AmbientTire"):
                        bsdf.inputs["Roughness"].default_value = 0.88
                        bsdf.inputs["Metallic"].default_value = 0.0
                    elif sh == "CarbonFiber":
                        bsdf.inputs["Base Color"].default_value = (0.04, 0.042, 0.046, 1.0)
                        bsdf.inputs["Roughness"].default_value = 0.25
                        bsdf.inputs["Coat Weight"].default_value = 0.85
                    elif sh in ("CarLight", "AmbientCarLight"):
                        if not has_tex:
                            bsdf.inputs["Base Color"].default_value = (0.76, 0.80, 0.86, 1.0)
                            bsdf.inputs["Metallic"].default_value = 0.45
                        bsdf.inputs["Roughness"].default_value = 0.10
                        bsdf.inputs["Coat Weight"].default_value = 1.0
                    elif has_tex:
                        bsdf.inputs["Roughness"].default_value = 0.35
                        bsdf.inputs["Coat Weight"].default_value = 0.65
                        bsdf.inputs["Coat Roughness"].default_value = 0.08

            # Compute world bounding box of surviving meshes
            bpy.context.view_layer.update()
            pts = [obj.matrix_world @ Vector(co) for obj in meshes for co in obj.bound_box]
            bmin = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
            bmax = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))

            # Center laterally on X=0 for X-asymmetric GT4 cars; otherwise center on bbox midpoint
            center_x = 0.0 if code in GT4_CENTER_X_ZERO else (bmin.x + bmax.x) * 0.5
            center_y = (bmin.y + bmax.y) * 0.5
            shift = Vector((-center_x, -center_y, -bmin.z))
            for obj in [o for o in bpy.data.objects if o.name not in keep_names and o.parent is None]:
                obj.location += shift
            bpy.context.view_layer.update()

            length_m = float(bmax.y - bmin.y)
            if code in GT4_CENTER_X_ZERO:
                width_m = float(2.0 * max(abs(bmin.x), abs(bmax.x)))
            else:
                width_m = float(bmax.x - bmin.x)
            height_m = float(bmax.z - bmin.z)

            # Frame with 8% margin so zero edges ever clip
            canvas_m = max(length_m * 1.08, width_m * 2.0 * 1.08)
            nose_sign_y = 1.0 if g == "ford-racing-2" else -1.0
            cam_rot_z = -math.pi / 2.0 if g == "ford-racing-2" else math.pi / 2.0
            cam_data.ortho_scale = canvas_m
            cam_obj.location = (0.0, 0.0, height_m + 8.0)
            cam_obj.rotation_euler = (0.0, 0.0, cam_rot_z)

            is_bike = width_m < 1.05
            anchors = extract_lamps(meshes, g, nose_sign_y, canvas_m, is_bike)

            tmp_png.parent.mkdir(parents=True, exist_ok=True)
            out_webp.parent.mkdir(parents=True, exist_ok=True)
            scene.render.filepath = str(tmp_png)
            bpy.ops.render.render(write_still=True)

            # Convert PNG -> high-quality WebP via cwebp (atomic rename for live TUI readers)
            tmp_webp = out_webp.with_name(out_webp.name + ".tmp")
            subprocess.run(
                ["cwebp", "-q", "93", "-alpha_q", "98", "-m", "6", str(tmp_png), "-o", str(tmp_webp)],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            os.replace(tmp_webp, out_webp)
            tmp_png.unlink(missing_ok=True)

            meta = {
                "bake_version": BAKE_VERSION,
                "code": code,
                "glb_sha256": job["glb_sha256"],
                "length_m": round(length_m, 3),
                "width_m": round(width_m, 3),
                "height_m": round(height_m, 3),
                "canvas_m": round(canvas_m, 4),
                "is_bike": is_bike,
                "paint_rgb": car_rgb,
                **anchors,
            }
            meta_path.parent.mkdir(parents=True, exist_ok=True)
            meta_path.write_text(json.dumps(meta))
            done += 1
            if done % 25 == 0 or done == total:
                print(f"[worker] {done}/{total} last={code} ({time.time() - t0:.2f}s)", flush=True)
        except Exception as exc:
            print(f"[worker-error] {code}: {exc}", flush=True)
            raise


# ---------------------------------------------------------------------------
# Coordinator Mode (normal Python 3 with Pillow)
# ---------------------------------------------------------------------------

def deterministic_pixel_qa(webp_path: pathlib.Path) -> dict:
    from PIL import Image

    with Image.open(webp_path) as im:
        rgba = im.convert("RGBA")
        w, h = rgba.size
        if (w, h) != (SPRITE_W, SPRITE_H):
            return {"ok": False, "reason": f"bad_size:{w}x{h}"}
        px = rgba.tobytes()

    total = w * h
    opaque = 0
    edge_opaque = 0
    white_px = 0
    green_marker = 0
    teal_marker = 0
    r_sum = g_sum = b_sum = 0

    for idx in range(total):
        o = idx * 4
        a = px[o + 3]
        if a > 20:
            opaque += 1
            r, g, b = px[o], px[o + 1], px[o + 2]
            r_sum += r
            g_sum += g
            b_sum += b
            x = idx % w
            y = idx // w
            if x == 0 or x == w - 1 or y == 0 or y == h - 1:
                edge_opaque += 1
            if r > 248 and g > 248 and b > 248:
                white_px += 1
            if abs(r - 8) <= 6 and g >= 240 and b <= 65:
                green_marker += 1
            if r <= 24 and 145 <= g <= 180 and 145 <= b <= 180:
                teal_marker += 1

    cov = opaque / total
    white_frac = white_px / max(opaque, 1)
    issues = []
    if cov < 0.08:
        issues.append(f"too_empty:{cov:.3f}")
    if cov > 0.88:
        issues.append(f"too_full:{cov:.3f}")
    if edge_opaque > 24:
        issues.append(f"border_clipped:{edge_opaque}")
    if white_frac > 0.72:
        issues.append(f"blown_white:{white_frac:.3f}")
    if green_marker > 80:
        issues.append(f"green_marker_leak:{green_marker}")
    if teal_marker > 500:
        issues.append(f"teal_overlay_leak:{teal_marker}")

    avg_hex = "#{:02x}{:02x}{:02x}".format(
        int(r_sum / max(opaque, 1)),
        int(g_sum / max(opaque, 1)),
        int(b_sum / max(opaque, 1)),
    )
    return {
        "ok": len(issues) == 0,
        "issues": issues,
        "alpha_cov": round(cov, 4),
        "edge_opaque": edge_opaque,
        "white_frac": round(white_frac, 4),
        "avg_hex": avg_hex,
    }


def build_thumbnail_sheets(entries: list[dict]) -> int:
    from PIL import Image

    sheet_count = math.ceil(len(entries) / THUMBS_PER_SHEET)
    for si in range(sheet_count):
        sheet = Image.new("RGBA", (THUMB_W * THUMB_COLS, THUMB_H * THUMB_ROWS), (0, 0, 0, 0))
        chunk = entries[si * THUMBS_PER_SHEET : (si + 1) * THUMBS_PER_SHEET]
        for local_i, entry in enumerate(chunk):
            sprite_path = ASSETS_CARS_DIR / entry["file"]
            with Image.open(sprite_path) as im:
                thumb = im.convert("RGBA").resize((THUMB_W, THUMB_H), Image.Resampling.LANCZOS)
            col = local_i % THUMB_COLS
            row = local_i // THUMB_COLS
            sheet.paste(thumb, (col * THUMB_W, row * THUMB_H))
            entry["thumb_sheet"] = si
            entry["thumb_idx"] = local_i

        tmp_png = CACHE_DIR / f"thumbs-{si:02d}.png"
        out_webp = ASSETS_CARS_DIR / f"thumbs-{si:02d}.webp"
        sheet.save(tmp_png, "PNG")
        subprocess.run(
            ["cwebp", "-q", "84", "-alpha_q", "90", "-m", "5", str(tmp_png), "-o", str(out_webp)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        tmp_png.unlink(missing_ok=True)
    return sheet_count


_MC3_HELPER_CACHE: dict = {}


def build_mc3_extra_stock_glb(
    source_code: str, carmodels_dir: pathlib.Path
) -> pathlib.Path | None:
    """Build an overlay GLB containing factory MC3 stock parts (hoods/bumpers/skirts/coplights) missed by strict `_stk_` matching."""
    code = source_code.lower()
    cars_root = carmodels_dir / "games" / "midnight-club-3-remix" / "cars"
    mf_path = cars_root / code / "manifest.json"
    if not mf_path.is_file():
        return None

    cached_out = CACHE_DIR / "mc3_complete" / f"{code}_extra.glb"
    tools_dir = str(carmodels_dir / "tools")
    if "mod" not in _MC3_HELPER_CACHE:
        if tools_dir not in sys.path:
            sys.path.insert(0, tools_dir)
        import mc3_model  # type: ignore
        idx_path = cars_root / "index.json"
        _MC3_HELPER_CACHE["mod"] = mc3_model
        _MC3_HELPER_CACHE["index"] = json.loads(idx_path.read_text()) if idx_path.is_file() else {}
    mc3 = _MC3_HELPER_CACHE["mod"]
    ext_index = _MC3_HELPER_CACHE["index"]

    manifest = json.loads(mf_path.read_text())
    assets = [
        mc3.source_path(cars_root, row["file"])
        for row in manifest["members"]
        if row["file"].endswith(".pck")
    ]
    main_list = [p for p in assets if p.name == code + ".pck"]
    if len(main_list) != 1:
        return None

    veh = mc3.read_vehicle(main_list[0])
    by_name_exact = {p.name.removesuffix(".pck"): p for p in assets if p.name.endswith(".mesh.pck")}
    by_name_ci = {k.lower(): v for k, v in by_name_exact.items()}

    def is_aftermarket(name: str) -> bool:
        return bool(re.search(
            r"(?:^|_)(?:onesht\d|lonsht\d|lbum[fr]\d|mbum[fr]\d|sbum[fr]\d|bum[fr]\d|lfg_stk|m?l?s?splr\d|m?l?s?hd\d|m?l?s?ss\d|kit0?[1-9]|kit[1-9]\d)",
            name,
            re.I,
        ))

    exact_stk_names = {
        p["name"] for p in veh["lods"]["high"]
        if p["mesh"] is None and "_stk_" in p["name"] and p["name"] in by_name_exact
    }
    has_any_stk = any(p["mesh"] is None and "_stk_" in p["name"].lower() for p in veh["lods"]["high"])

    extra_names: list[str] = []
    for p in veh["lods"]["high"]:
        if p["mesh"] is not None:
            continue
        nm = p["name"]
        nl = nm.lower()
        if nm in exact_stk_names or nl not in by_name_ci:
            continue
        if "_stk_" in nl:
            extra_names.append(nm)
        elif not has_any_stk:
            if not is_aftermarket(nm):
                extra_names.append(nm)
        elif re.search(r"(_stk\.mesh|_stock\.mesh|_kit_stock_|_kit00_)", nl) and not is_aftermarket(nm):
            extra_names.append(nm)

    if not extra_names:
        return None

    if cached_out.is_file() and cached_out.stat().st_size > 256:
        return cached_out

    # Build lightweight overlay GLB containing ONLY the recovered stock parts in exact native bone rest poses
    main_data = main_list[0].read_bytes()
    materials = mc3.read_material_table(main_data, veh["material_collection_offset"])
    inputs = mc3.native_input_table(main_data, veh["material_collection_offset"])
    for mat in materials:
        mat["native_input_table"] = inputs
    textures, shared_rows = {}, mc3.shared_texture_rows(ext_index)
    mc3.bind_textures(
        main_data,
        materials,
        textures,
        shared_rows,
        cars_root,
        main_list[0].relative_to(cars_root).as_posix(),
    )

    sources = [veh["source"]]
    extra_set = set(extra_names)
    bones = veh["skeleton"]["bones"]
    frames = mc3.native_rest_frames(bones)
    posed = []
    for part in veh["lods"]["high"]:
        if part["mesh"] is not None or part["name"] not in extra_set:
            continue
        src_pck = by_name_ci.get(part["name"].lower())
        if src_pck is None or not (0 <= part["bone"] < len(bones)):
            continue
        mesh = mc3.read_mesh(src_pck)
        sources.append(mesh["source"])
        bone = bones[part["bone"]]
        posed.append({
            **part,
            "mesh": mesh,
            "translation": frames[part["bone"]]["translation"],
            "rotation_raw": bone["rotation_raw"],
            "rotation": frames[part["bone"]]["rotation"],
        })

    if not posed:
        return None

    for s in sources:
        s["file"] = pathlib.Path(s["file"]).relative_to(cars_root).as_posix()
    appearance = mc3.read_native_appearance(cars_root, ext_index, code)
    skeleton = {**veh["skeleton"], "source_sha256": veh["source"]["sha256"]}
    glb_bytes, _ = mc3.build_glb(code, posed, materials, sources, textures, appearance, skeleton)
    cached_out.parent.mkdir(parents=True, exist_ok=True)
    tmp = cached_out.with_suffix(".glb.tmp")
    tmp.write_bytes(glb_bytes)
    os.replace(tmp, cached_out)
    print(f"  [mc3-complete] {code}: recovered +{len(posed)} stock part(s) ({', '.join(extra_names[:4])}{'...' if len(extra_names) > 4 else ''})")
    return cached_out


def run_coordinator(args: argparse.Namespace) -> None:
    carmodels_root = pathlib.Path(args.carmodels)
    dealership_dir = carmodels_root / "dealership"
    cars_raw = json.loads((dealership_dir / "public" / "dealership" / "cars.json").read_text())
    paints_raw = json.loads((dealership_dir / "public" / "game-paints.json").read_text())["colors"]

    mc3_class_map = {}
    mc3_idx_path = carmodels_root / "games" / "midnight-club-3-remix" / "recovered-models" / "index.json"
    if mc3_idx_path.exists():
        for row in json.loads(mc3_idx_path.read_text()).get("cars", []):
            cls = (row.get("wheels") or {}).get("class") or row.get("class")
            if cls:
                mc3_class_map[row["code"].lower()] = cls

    mc3_paints: dict[str, list[list[float]]] = {}
    mcla_paints: dict[str, list[list[float]]] = {}
    for p in paints_raw:
        prefix = p["name"].split(" / ")[0].strip().lower()
        if p["game"] == "midnight-club-3-remix":
            mc3_paints.setdefault(prefix, []).append(p["rgb"])
        elif p["game"] == "midnight-club-los-angeles":
            mcla_paints.setdefault(prefix, []).append(p["rgb"])

    excluded_counts: dict[str, int] = {}
    kept_cars = []
    for c in cars_raw:
        excl, reason = is_excluded_vehicle(c)
        if excl:
            excluded_counts[reason] = excluded_counts.get(reason, 0) + 1
            continue
        kept_cars.append(c)

    print(f"Loaded {len(cars_raw)} cars from carmodels; excluded {sum(excluded_counts.values())} ({excluded_counts}); kept {len(kept_cars)}.")

    only_set = set(args.only) if args.only else None
    # Verify zero slug collisions across the entire kept corpus before baking
    seen_ids: set[str] = set()
    for c in kept_cars:
        cid = f"{c['game']}/{slugify(c['code'])}"
        if cid in seen_ids:
            raise ValueError(f"Duplicate car slug detected: {cid} ({c['code']})")
        seen_ids.add(cid)
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    ASSETS_CARS_DIR.mkdir(parents=True, exist_ok=True)

    jobs = []
    for c in kept_cars:
        code = c["code"]
        if only_set and code not in only_set:
            continue
        g = c["game"]
        slug = slugify(code)
        rel_file = f"{g}/{slug}.webp"
        out_webp = ASSETS_CARS_DIR / rel_file
        meta_path = CACHE_DIR / "meta" / g / f"{slug}.json"
        glb_sha = c["model"]["source"]["sha256"]

        need_bake = args.force or not out_webp.is_file() or not meta_path.is_file()
        if not need_bake:
            try:
                old_meta = json.loads(meta_path.read_text())
                if old_meta.get("bake_version") != BAKE_VERSION or old_meta.get("glb_sha256") != glb_sha:
                    need_bake = True
            except Exception:
                need_bake = True

        if need_bake:
            glb_path = dealership_dir / c["model"]["source"]["glb"]
            extra_glb = None
            if g == "midnight-club-3-remix":
                mc3_src_code = c.get("sourceCode") or code.removeprefix("MC3_")
                extra_glb = build_mc3_extra_stock_glb(mc3_src_code, carmodels_root)
            doc_colors = []
            if g in ("midnight-club-3-remix", "midnight-club-los-angeles"):
                doc = read_glb_doc(glb_path)
                doc_colors = [col["rgb"] for col in (doc.get("extras", {}).get("gamePaint", {}).get("colors") or [])]
            paint_rgb = pick_paint_rgb(c, mc3_paints, mcla_paints, doc_colors)
            jobs.append({
                "code": code,
                "game": g,
                "glb": str(glb_path),
                "extra_glb": str(extra_glb) if extra_glb else None,
                "glb_sha256": glb_sha,
                "out_webp": str(out_webp),
                "meta_path": str(meta_path),
                "tmp_png": str(CACHE_DIR / "tmp" / f"{g}__{slug}.png"),
                "paint_rgb": paint_rgb,
            })

    if jobs:
        t_start = time.time()
        n_workers = max(1, min(args.workers, len(jobs)))
        run_state_path = CACHE_DIR / "run_state.json"
        CACHE_DIR.mkdir(parents=True, exist_ok=True)
        run_state_path.write_text(json.dumps({
            "started_at": t_start,
            "bake_version": BAKE_VERSION,
            "force": bool(args.force),
            "total": len(jobs),
            "workers": n_workers,
            "done": False,
        }))
        print(f"Baking {len(jobs)} cars with {n_workers} Blender Cycles Metal GPU worker(s)...")
        shards = [jobs[i::n_workers] for i in range(n_workers)]
        manifest_paths = []
        for wi, shard in enumerate(shards):
            mp = CACHE_DIR / f"worker_{wi}.json"
            mp.write_text(json.dumps(shard))
            manifest_paths.append(mp)

        blender_bin = shutil.which("blender") or "/opt/homebrew/bin/blender"

        def run_shard(mp: pathlib.Path) -> tuple[int, str]:
            proc = subprocess.run(
                [blender_bin, "--background", "--python", str(pathlib.Path(__file__).resolve()), "--", "--worker-manifest", str(mp)],
                capture_output=True,
                text=True,
            )
            if proc.returncode != 0:
                raise RuntimeError(f"Blender worker failed ({mp.name}):\n{proc.stdout[-1500:]}\n{proc.stderr[-1500:]}")
            return len(json.loads(mp.read_text())), proc.stdout

        try:
            with ThreadPoolExecutor(max_workers=n_workers) as pool:
                futs = [pool.submit(run_shard, mp) for mp in manifest_paths]
                for fut in as_completed(futs):
                    cnt, out = fut.result()
                    for line in out.splitlines():
                        if line.startswith("[worker"):
                            print(" ", line, flush=True)
        finally:
            run_state_path.write_text(json.dumps({
                "started_at": t_start,
                "bake_version": BAKE_VERSION,
                "force": bool(args.force),
                "total": len(jobs),
                "workers": n_workers,
                "done": True,
                "finished_at": time.time(),
            }))
        print(f"Finished baking {len(jobs)} cars in {time.time() - t_start:.1f}s.")
    else:
        print("All requested cars are already up to date in cache.")

    if only_set:
        print("Partial --only run complete; skipping full catalog/thumbnail rebuild.")
        return

    # Deterministic 100%-corpus pixel QA + catalog assembly
    print(f"Running deterministic pixel QA across all {len(kept_cars)} cars...")
    entries = []
    flagged = []
    total_webp_bytes = 0

    for c in kept_cars:
        code = c["code"]
        g = c["game"]
        slug = slugify(code)
        rel_file = f"{g}/{slug}.webp"
        out_webp = ASSETS_CARS_DIR / rel_file
        meta_path = CACHE_DIR / "meta" / g / f"{slug}.json"
        if not out_webp.is_file() or not meta_path.is_file():
            raise FileNotFoundError(f"Missing baked sprite or metadata for {code}")

        meta = json.loads(meta_path.read_text())
        qa = deterministic_pixel_qa(out_webp)
        if not qa["ok"]:
            flagged.append({"code": code, "game": g, "name": clean_display_name(c), **qa})
        total_webp_bytes += out_webp.stat().st_size

        sc = (c.get("sourceCode") or code).lower()
        vclass = "bike" if meta["is_bike"] else (
            mc3_class_map.get(sc, "").lower()
            or (c.get("bodyStyle") if c.get("bodyStyle") not in (None, "unknown") else "")
            or (c.get("group") or "").lower()
            or "car"
        )
        entries.append({
            "id": f"{g}/{slug}",
            "code": code,
            "name": clean_display_name(c),
            "game": g,
            "game_short": GAME_SHORT[g],
            "year": catalog_year(c),
            "class": vclass,
            "file": rel_file,
            "length_m": meta["length_m"],
            "width_m": meta["width_m"],
            "canvas_m": meta["canvas_m"],
            "nose_x": meta["nose_x"],
            "tail_x": meta["tail_x"],
            "half_w": meta["half_w"],
            "headlamps": meta["headlamps"],
            "taillamps": meta["taillamps"],
            "accent_hex": qa["avg_hex"],
        })

    # Canonical deterministic sort: game order then display name then code
    game_order = {
        "gran-turismo-4": 0,
        "gran-turismo": 1,
        "midnight-club-3-remix": 2,
        "midnight-club-los-angeles": 3,
        "ford-racing-2": 4,
    }
    entries.sort(key=lambda e: (game_order.get(e["game"], 9), e["name"].lower(), e["code"]))

    print(f"Building paginated {THUMB_W}x{THUMB_H} thumbnail contact sheets ({THUMBS_PER_SHEET}/sheet)...")
    sheet_count = build_thumbnail_sheets(entries)
    thumb_bytes = sum((ASSETS_CARS_DIR / f"thumbs-{i:02d}.webp").stat().st_size for i in range(sheet_count))

    catalog = {
        "schema": 1,
        "bake_version": BAKE_VERSION,
        "sprite_size": [SPRITE_W, SPRITE_H],
        "thumb_size": [THUMB_W, THUMB_H],
        "thumb_grid": [THUMB_COLS, THUMB_ROWS],
        "thumb_sheets": sheet_count,
        "total_cars": len(entries),
        "excluded": excluded_counts,
        "default_grid": [
            "gran-turismo-4/gt4_mazd0013",           # YOU  — Mazda 787B Race Car '91 (GT4)
            "gran-turismo/gt_simulation_a_a7r",      # NOVA — RX-7 A spec LM Edition (GT1)
            "midnight-club-los-angeles/mcla_vp_am_vantage_07",  # APEX — 2007 V8 Vantage Roadster (MCLA)
            "midnight-club-3-remix/mc3_vp_350z_04",  # VOLT — 350Z '04 (MC3)
        ],
        "cars": entries,
    }
    entry_ids = {e["id"] for e in entries}
    for did in catalog["default_grid"]:
        if did not in entry_ids:
            raise ValueError(f"default_grid entry {did!r} not found in catalog")
    catalog_path = ASSETS_CARS_DIR / "catalog.json"
    catalog_path.write_text(json.dumps(catalog, separators=(",", ":")))

    qa_report = {
        "total_cars": len(entries),
        "passed": len(entries) - len(flagged),
        "flagged_count": len(flagged),
        "flagged": flagged,
        "total_sprite_mb": round(total_webp_bytes / 1e6, 2),
        "total_thumb_mb": round(thumb_bytes / 1e6, 2),
        "catalog_kb": round(catalog_path.stat().st_size / 1024, 1),
    }
    (CACHE_DIR / "qa_report.json").write_text(json.dumps(qa_report, indent=2))
    print(
        f"DONE! {len(entries)} cars baked -> {qa_report['total_sprite_mb']} MB sprites + "
        f"{qa_report['total_thumb_mb']} MB ({sheet_count} thumb sheets) + {qa_report['catalog_kb']} KB catalog. "
        f"Deterministic QA: {qa_report['passed']}/{len(entries)} clean, {len(flagged)} flagged."
    )
    if flagged:
        print("Flagged samples:", flagged[:15])


def main() -> None:
    if "--worker-manifest" in sys.argv:
        idx = sys.argv.index("--worker-manifest")
        run_blender_worker(sys.argv[idx + 1])
        return

    parser = argparse.ArgumentParser(description="Bake top-down carmodels sprites for Frankenrace")
    parser.add_argument("--carmodels", default=str(DEFAULT_CARMODELS), help="Path to carmodels repo")
    parser.add_argument("--workers", type=int, default=4, help="Parallel Blender workers")
    parser.add_argument("--force", action="store_true", help="Re-bake even if cached")
    parser.add_argument("--only", nargs="*", help="Only bake specific car codes")
    run_coordinator(parser.parse_args())


if __name__ == "__main__":
    main()

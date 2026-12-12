#!/usr/bin/env python3
"""Offline headless Blender 5.2+ LTS geometry refiner for Frankenrace legacy cars.

Can be invoked in two ways:
1. Directly by Blender:
     /opt/homebrew/bin/blender --background --python tools/carmodels/refine_geometry_blender.py -- <in.bin> <out.bin>
2. Imported from `export_cars_3d.py` via `refine_bodies_batch(items, workers=...)`,
   which batches body meshes across headless Blender worker processes in parallel.

Wire format (`FRREFINE1`):
- Input: `u32 count`, then per car: `u16 game_len + utf8`, `u32 n_prims`, then per prim:
  `u32 n_pos`, `f32[3*n_pos]`, `u32 n_uv`, `f32[2*n_uv]`, `u32 n_idx`, `u32[n_idx]`.
- Output: `u32 count`, then per car: `u32 ok (0/1)`, `u32 n_prims`, then per prim:
  `u32 n_verts`, `f32[3*n_verts] pos`, `f32[3*n_verts] nrm`, `f32[2*n_verts] uv`, `u32 n_idx`, `u32[n_idx]`.
"""

from __future__ import annotations

import concurrent.futures
import math
import os
import pathlib
import struct
import subprocess
import tempfile
from typing import Any

BLENDER_BIN = pathlib.Path("/opt/homebrew/bin/blender")
WIRE_MAGIC = b"FRREFN01"


def _write_input_batch(path: pathlib.Path, items: list[tuple[str, list[tuple]]]) -> None:
    """Packs `(game, prim_list)` items into `FRREFN01` binary file."""
    buf = bytearray(WIRE_MAGIC)
    buf += struct.pack("<I", len(items))
    for game, prims in items:
        gb = game.encode("utf-8")
        buf += struct.pack("<HI", len(gb), len(prims))
        buf += gb
        for s_pos, _w_nrm, w_uv, idx_raw, *_rest in prims:
            n_pos = len(s_pos)
            n_uv = len(w_uv)
            n_idx = len(idx_raw)
            buf += struct.pack("<3I", n_pos, n_uv, n_idx)
            if n_pos:
                flat_p = [c for p in s_pos for c in p]
                buf += struct.pack(f"<{3 * n_pos}f", *flat_p)
            if n_uv:
                flat_u = [c for u in w_uv for c in u]
                buf += struct.pack(f"<{2 * n_uv}f", *flat_u)
            if n_idx:
                buf += struct.pack(f"<{n_idx}I", *idx_raw)
    path.write_bytes(buf)


def _read_output_batch(path: pathlib.Path) -> list[list[tuple] | None]:
    raw = path.read_bytes()
    if raw[:8] != WIRE_MAGIC:
        raise ValueError("Invalid FRREFN01 output magic")
    off = 8
    count = struct.unpack_from("<I", raw, off)[0]
    off += 4
    out: list[list[tuple] | None] = []
    for _ in range(count):
        ok, n_prims = struct.unpack_from("<2I", raw, off)
        off += 8
        if not ok:
            out.append(None)
            continue
        prims: list[tuple] = []
        for _ in range(n_prims):
            n_v, n_idx = struct.unpack_from("<2I", raw, off)
            off += 8
            if n_v:
                pf = struct.unpack_from(f"<{3 * n_v}f", raw, off)
                off += 12 * n_v
                nf = struct.unpack_from(f"<{3 * n_v}f", raw, off)
                off += 12 * n_v
                uf = struct.unpack_from(f"<{2 * n_v}f", raw, off)
                off += 8 * n_v
                pos = [(pf[i], pf[i + 1], pf[i + 2]) for i in range(0, 3 * n_v, 3)]
                nrm = [(nf[i], nf[i + 1], nf[i + 2]) for i in range(0, 3 * n_v, 3)]
                uv = [(uf[i], uf[i + 1]) for i in range(0, 2 * n_v, 2)]
            else:
                pos, nrm, uv = [], [], []
            if n_idx:
                idx = list(struct.unpack_from(f"<{n_idx}I", raw, off))
                off += 4 * n_idx
            else:
                idx = []
            prims.append((pos, nrm, uv, idx))
        out.append(prims)
    return out


def _run_blender_chunk(chunk: list[tuple[str, list[tuple]]]) -> list[list[tuple] | None]:
    if not chunk or not BLENDER_BIN.is_file():
        return [None] * len(chunk)
    with tempfile.TemporaryDirectory(prefix="fr_refine_") as td:
        td_p = pathlib.Path(td)
        in_p = td_p / "in.bin"
        out_p = td_p / "out.bin"
        _write_input_batch(in_p, chunk)
        res = subprocess.run(
            [
                str(BLENDER_BIN),
                "--background",
                "--factory-startup",
                "--python",
                str(pathlib.Path(__file__).resolve()),
                "--",
                str(in_p),
                str(out_p),
            ],
            capture_output=True,
            text=True,
            timeout=600,
        )
        if res.returncode != 0 or not out_p.is_file():
            return [None] * len(chunk)
        return _read_output_batch(out_p)


def refine_bodies_batch(
    items: list[tuple[str, list[tuple]]],
    workers: int = 4,
) -> list[list[tuple] | None]:
    """Refines `(game, body_prims)` meshes in parallel headless Blender chunks.

    Returns a list aligned with `items`; each element is either a list of `(pos, nrm, uv, idx)`
    tuples (matching original `body_prims` length) or `None` if skipped/failed.
    """
    if not items or not BLENDER_BIN.is_file():
        return [None] * len(items)
    n_workers = max(1, min(workers, len(items)))
    if n_workers == 1 or len(items) <= 4:
        return _run_blender_chunk(items)
    chunk_sz = (len(items) + n_workers - 1) // n_workers
    chunks = [items[i : i + chunk_sz] for i in range(0, len(items), chunk_sz)]
    results: list[list[tuple] | None] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=n_workers) as ex:
        for ch_res in ex.map(_run_blender_chunk, chunks):
            results.extend(ch_res)
    return results


def _anchor_palette_panels(ev_mesh: Any) -> None:
    """Limit sliding along a panel while retaining most of the normal displacement."""
    from mathutils import Vector
    xy_data = ev_mesh.uv_layers["SourceXY"].data
    z_data = ev_mesh.uv_layers["SourceZ"].data
    points = {}
    # EdgeSplit can give a single point multiple normals. Apply one position
    # to all of its copies so a crease cannot open a gap in the shell.
    offsets = {}
    for loop in ev_mesh.loops:
        index = loop.vertex_index
        if index in points:
            continue
        x, y = xy_data[loop.index].uv
        base = Vector((x, y, z_data[loop.index].uv.x))
        vert = ev_mesh.vertices[index]
        key = tuple(base) + tuple(vert.co)
        if key not in offsets:
            delta = vert.co - base
            normal = vert.normal
            bend = normal * delta.dot(normal)
            # Keep 80% of the curvature but only 20% of tangential motion.
            offsets[key] = base + delta * 0.20 + bend * 0.60
        points[index] = offsets[key]
    for index, point in points.items():
        ev_mesh.vertices[index].co = point
    ev_mesh.update()

def _blender_process_one(game: str, prims: list[tuple]) -> list[tuple] | None:
    import bpy  # type: ignore
    import bmesh  # type: ignore

    n_prims = len(prims)
    if n_prims == 0:
        return None

    is_gt1 = game == "gran-turismo"
    weld_dist = 1.0e-3 if is_gt1 else 5.0e-4
    crease_cos = math.cos(math.radians(48.0 if is_gt1 else 38.0))

    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    # Each palette pass needs its own UVs, but only one copy of the
    # surface may participate in welding and subdivision.
    overlays = [bm.loops.layers.uv.new(f"Overlay{i}") for i in range(2)] if is_gt1 else []
    layers = [(i,) for i in range(n_prims)]
    surfaces = {}

    for prim_id, (pos, uv, idx) in enumerate(prims):
        vlist = [bm.verts.new(p) for p in pos]
        for ti in range(0, len(idx) - 2, 3):
            i0, i1, i2 = idx[ti], idx[ti + 1], idx[ti + 2]
            if i0 == i1 or i1 == i2 or i0 == i2:
                continue
            v0, v1, v2 = vlist[i0], vlist[i1], vlist[i2]
            if v0 == v1 or v1 == v2 or v0 == v2:
                continue
            if is_gt1:
                corners = (i0, i1, i2)
                key = tuple(sorted(pos[k] for k in corners))
                if key in surfaces:
                    f = surfaces[key]
                    stack = layers[f.material_index]
                    if len(stack) > len(overlays):
                        raise ValueError("too many stacked GT1 palette passes")
                    overlay = overlays[len(stack) - 1]
                    stack = (*stack, prim_id)
                    if stack not in layers:
                        layers.append(stack)
                    f.material_index = layers.index(stack)
                    by_point = {pos[k]: uv[k] for k in corners}
                    for loop in f.loops:
                        loop[overlay].uv = by_point[tuple(loop.vert.co)]
                    continue
            try:
                f = bm.faces.new((v0, v1, v2))
            except ValueError:
                continue
            if is_gt1:
                surfaces[key] = f
            f.material_index = prim_id
            f.smooth = True
            u0 = uv[i0] if i0 < len(uv) else (0.0, 0.0)
            u1 = uv[i1] if i1 < len(uv) else (0.0, 0.0)
            u2 = uv[i2] if i2 < len(uv) else (0.0, 0.0)
            f.loops[0][uv_layer].uv = u0
            f.loops[1][uv_layer].uv = u1
            f.loops[2][uv_layer].uv = u2

    if len(bm.faces) == 0:
        bm.free()
        return None

    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=weld_dist)
    if is_gt1:
        # Mixed face winding otherwise pushes some headlamp overlays inward.
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.normal_update()

    # Tag creases, seams, and sharp edges before quad conversion & subdivision
    crease_layer = bm.edges.layers.float.get("crease_edge") or bm.edges.layers.float.new("crease_edge")

    def loop_uv_at(face, vert):
        for lp in face.loops:
            if lp.vert == vert:
                return lp[uv_layer].uv
        return (0.0, 0.0)

    for e in bm.edges:
        lfs = e.link_faces
        if len(lfs) != 2:
            # Open boundary (e.g. wheel arch lip): preserve sharp corners while smoothing arc
            e[crease_layer] = 0.0
            e.smooth = True
            e.seam = True
            continue
        f0, f1 = lfs[0], lfs[1]
        mat_diff = f0.material_index != f1.material_index
        uv_diff = False
        for v in e.verts:
            ua = loop_uv_at(f0, v)
            ub = loop_uv_at(f1, v)
            if abs(ua[0] - ub[0]) > 2e-3 or abs(ua[1] - ub[1]) > 2e-3:
                uv_diff = True
                break
        dot_n = f0.normal.dot(f1.normal)
        sharp_angle = dot_n < crease_cos

        if is_gt1 and (mat_diff or uv_diff) and not sharp_angle:
            # Palette changes split a continuous panel into separate primitives.
            # Keep the UV seam without embossing its outline into the body.
            e[crease_layer] = 0.15
            e.seam = True
            e.smooth = True
        elif mat_diff:
            e[crease_layer] = 1.0
            e.seam = True
            e.smooth = False
        elif uv_diff:
            e[crease_layer] = 0.90
            e.seam = True
            e.smooth = not sharp_angle
        elif sharp_angle:
            e[crease_layer] = 0.85
            e.smooth = False
        else:
            e[crease_layer] = 0.0
            e.smooth = True

    # Convert coplanar quad-friendly triangle pairs into quads before Catmull-Clark
    bmesh.ops.join_triangles(
        bm,
        faces=bm.faces,
        angle_face_threshold=math.radians(35.0),
        angle_shape_threshold=math.radians(35.0),
        cmp_seam=True,
        cmp_sharp=True,
        cmp_uvs=True,
        cmp_materials=is_gt1,
        cmp_vcols=False,
    )

    me = bpy.data.meshes.new("car_body_tmp")
    for mi in range(len(layers)):
        me.materials.append(None)
    if is_gt1:
        # Interpolate an undeformed reference in lockstep with linear UVs.
        # Catmull-Clark alone drags artwork along sparsely sampled doors.
        xy = bm.loops.layers.uv.new("SourceXY")
        z = bm.loops.layers.uv.new("SourceZ")
        for f in bm.faces:
            for loop in f.loops:
                co = loop.vert.co
                loop[xy].uv = (co.x, co.y)
                loop[z].uv = (co.z, 0.0)

    bm.to_mesh(me)
    bm.free()

    obj = bpy.data.objects.new("car_body_tmp", me)
    bpy.context.collection.objects.link(obj)
    for p in obj.data.polygons:
        p.use_smooth = True

    sub = obj.modifiers.new("Subsurf", "SUBSURF")
    sub.levels = 2 if is_gt1 else 1
    sub.render_levels = sub.levels
    sub.uv_smooth = "NONE" if is_gt1 else "PRESERVE_CORNERS"
    sub.boundary_smooth = "PRESERVE_CORNERS"

    es = obj.modifiers.new("EdgeSplit", "EDGE_SPLIT")
    es.split_angle = math.radians(52.0 if is_gt1 else 42.0)
    es.use_edge_angle = True
    es.use_edge_sharp = True

    deps = bpy.context.evaluated_depsgraph_get()
    ev_obj = obj.evaluated_get(deps)
    ev_mesh = ev_obj.to_mesh()

    if is_gt1:
        _anchor_palette_panels(ev_mesh)

    # Triangulate quads/n-gons cleanly using polygon fan while preserving exact corner_normals & UVs
    base_uv = ev_mesh.uv_layers["UVMap"].data if "UVMap" in ev_mesh.uv_layers else None
    corner_normals = ev_mesh.corner_normals
    verts_co = ev_mesh.vertices

    per_prim_pos: list[list[tuple[float, float, float]]] = [[] for _ in range(n_prims)]
    per_prim_nrm: list[list[tuple[float, float, float]]] = [[] for _ in range(n_prims)]
    per_prim_uv: list[list[tuple[float, float]]] = [[] for _ in range(n_prims)]
    per_prim_idx: list[list[int]] = [[] for _ in range(n_prims)]
    per_prim_dedup: list[dict[tuple[int, int, int, int, int, int, int, int], int]] = [{} for _ in range(n_prims)]

    uv_maps = [base_uv] + [ev_mesh.uv_layers[f"Overlay{i}"].data for i in range(len(overlays))]
    for poly in ev_mesh.polygons:
        slot = poly.material_index
        if slot < 0 or slot >= len(layers) or poly.loop_total < 3:
            continue
        for depth, mi in enumerate(layers[slot]):
            uv_data = uv_maps[depth]
            ls = poly.loop_start
            lt = poly.loop_total
            dedup = per_prim_dedup[mi]
            p_pos = per_prim_pos[mi]
            p_nrm = per_prim_nrm[mi]
            p_uv = per_prim_uv[mi]
            p_idx = per_prim_idx[mi]

            def emit_loop(li: int) -> int:
                lp = ev_mesh.loops[li]
                nv = corner_normals[li].vector
                co = verts_co[lp.vertex_index].co
                if depth:
                    # Separate coincident passes by 0.6 mm to avoid depth ties.
                    co = co + nv * (depth * 0.0006)
                uv_xy = uv_data[li].uv if uv_data is not None else (0.0, 0.0)
                dk = (
                    round(co.x * 10000.0),
                    round(co.y * 10000.0),
                    round(co.z * 10000.0),
                    round(nv.x * 1024.0),
                    round(nv.y * 1024.0),
                    round(nv.z * 1024.0),
                    round(uv_xy[0] * 65536.0),
                    round(uv_xy[1] * 65536.0),
                )
                vi = dedup.get(dk)
                if vi is None:
                    vi = len(p_pos)
                    dedup[dk] = vi
                    p_pos.append((float(co.x), float(co.y), float(co.z)))
                    p_nrm.append((float(nv.x), float(nv.y), float(nv.z)))
                    p_uv.append((float(uv_xy[0]), float(uv_xy[1])))
                return vi

            v0 = emit_loop(ls)
            for k in range(1, lt - 1):
                v1 = emit_loop(ls + k)
                v2 = emit_loop(ls + k + 1)
                if v0 != v1 and v1 != v2 and v0 != v2:
                    p_idx.extend((v0, v1, v2))

    ev_obj.to_mesh_clear()
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.meshes.remove(me, do_unlink=True)

    return [
        (per_prim_pos[i], per_prim_nrm[i], per_prim_uv[i], per_prim_idx[i])
        for i in range(n_prims)
    ]


def _blender_cli_main(in_path: pathlib.Path, out_path: pathlib.Path) -> None:
    raw = in_path.read_bytes()
    if raw[:8] != WIRE_MAGIC:
        raise ValueError("Invalid FRREFN01 input magic")
    off = 8
    count = struct.unpack_from("<I", raw, off)[0]
    off += 4

    out_buf = bytearray(WIRE_MAGIC)
    out_buf += struct.pack("<I", count)

    for _ in range(count):
        glen, n_prims = struct.unpack_from("<HI", raw, off)
        off += 6
        game = raw[off : off + glen].decode("utf-8")
        off += glen
        prims = []
        for _ in range(n_prims):
            n_pos, n_uv, n_idx = struct.unpack_from("<3I", raw, off)
            off += 12
            if n_pos:
                pf = struct.unpack_from(f"<{3 * n_pos}f", raw, off)
                off += 12 * n_pos
                pos = [(pf[i], pf[i + 1], pf[i + 2]) for i in range(0, 3 * n_pos, 3)]
            else:
                pos = []
            if n_uv:
                uf = struct.unpack_from(f"<{2 * n_uv}f", raw, off)
                off += 8 * n_uv
                uv = [(uf[i], uf[i + 1]) for i in range(0, 2 * n_uv, 2)]
            else:
                uv = []
            if n_idx:
                idx = list(struct.unpack_from(f"<{n_idx}I", raw, off))
                off += 4 * n_idx
            else:
                idx = []
            prims.append((pos, uv, idx))

        try:
            refined = _blender_process_one(game, prims)
        except Exception:
            refined = None

        if not refined:
            out_buf += struct.pack("<2I", 0, 0)
            continue
        out_buf += struct.pack("<2I", 1, len(refined))
        for r_pos, r_nrm, r_uv, r_idx in refined:
            nv, ni = len(r_pos), len(r_idx)
            out_buf += struct.pack("<2I", nv, ni)
            if nv:
                out_buf += struct.pack(f"<{3 * nv}f", *(c for p in r_pos for c in p))
                out_buf += struct.pack(f"<{3 * nv}f", *(c for n in r_nrm for c in n))
                out_buf += struct.pack(f"<{2 * nv}f", *(c for u in r_uv for c in u))
            if ni:
                out_buf += struct.pack(f"<{ni}I", *r_idx)

    out_path.write_bytes(out_buf)


if __name__ == "__main__":
    import sys

    if "--" in sys.argv:
        argv_after = sys.argv[sys.argv.index("--") + 1 :]
        if len(argv_after) >= 2:
            _blender_cli_main(pathlib.Path(argv_after[0]), pathlib.Path(argv_after[1]))

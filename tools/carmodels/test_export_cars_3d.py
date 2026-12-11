#!/usr/bin/env python3
"""Regression tests for car exports, visual donors and baked geometry."""

import glob
import json
import math
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(__file__))
from PIL import Image, ImageDraw

from export_cars_3d import (
    MAT_GLASS,
    MAT_LIVERY,
    MAT_PAINT,
    MAT_TRIM,
    REPO_ROOT,
    _fr2_livery_material,
    _arch_surfaces,
    _clamp_projected_uvs,
    _gt4_reflection_passes,
    _recompute_welded_body_normals,
    _viper_front_panels,
    build_jobs,
    classify_material,
    classify_node,
    compute_tangents,
    finalize_car_data,
    pack_texture_atlas,
)
from parametric_wheels import (
    MAT_CALIPER,
    MAT_ROTOR,
    clamp_wheel_for_arch,
    generate_wheel_assembly,
    select_wheel_style,
)
from pbr_maps import BUCKET_DETAIL, BUCKET_FLAT, BUCKET_PAINT, synthesize_normal_and_orm, upscale_tile_2x
from refine_geometry_blender import BLENDER_BIN, refine_bodies_batch


class TestWheelClassification(unittest.TestCase):
    def test_mcla_exhaust_primary_is_not_classified_as_wheel(self):
        # "primary" contains the substring "rim" — must stay on body (node 0).
        names = [
            "vp_chv_camaro_06/resources/vehicle/vp_chv_camaro_06/exh_pipe0_lod_0.xrsc@exst_primary_00/model0",
            "vp_frd_gt_06/resources/vehicle/vp_frd_gt_06/exh_pipe0_lod_0.xrsc@exstPrimary0/model0",
            "vp_am_vantage_07/resources/vehicle/vp_am_vantage_07/exh_pipe0_lod_0.xrsc@exstPrimary/model0",
            "va_citybus_07/resources/vehicle/va_citybus_07/body_lod_0.xrsc@wheel_family/model0",
        ]
        for nm in names:
            with self.subTest(name=nm):
                self.assertEqual(classify_node(nm), 0)

    def test_mcla_ford_rims_use_geometric_quadrant_not_frd_substring(self):
        # "frd" contains "fr" — must NOT force all 4 axles into FR wheel (bucket 2).
        for axl in range(4):
            nm = f"shared/resources/rims/whl_stk_frd_gt_06@axl_{axl}/model0"
            with self.subTest(name=nm):
                self.assertEqual(classify_node(nm), -1)

    def test_camaro_and_all_mcla_baked_wheels_are_centered_and_symmetric(self):
        cars = sorted(glob.glob("assets3d/cars/midnight-club-los-angeles/*.fr3d"))
        if not cars:
            self.skipTest("assets3d/cars/midnight-club-los-angeles not present")
        failures = []
        for path in cars:
            with open(path, "rb") as f:
                data = f.read()
            stride = 64 if data[:8] == b"FR3DCAR2" else 48
            v_cnt, i_cnt, n_cnt, _ = struct.unpack_from("<4I", data, 8)
            v_off = 24
            i_off = v_off + v_cnt * stride
            n_off = i_off + i_cnt * 4
            nodes = {}
            for k in range(n_cnt):
                nid, fi, ic, px, py, pz = struct.unpack_from("<3I3f", data, n_off + k * 24)
                if 1 <= nid <= 4 and ic > 0:
                    idxs = struct.unpack_from(f"<{ic}I", data, i_off + fi * 4)
                    xs, ys, zs = [], [], []
                    for idx in set(idxs):
                        x, y, z = struct.unpack_from("<3f", data, v_off + idx * stride)
                        xs.append(x)
                        ys.append(y)
                        zs.append(z)
                    nodes[nid] = (
                        (px, py, pz),
                        (max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs)),
                    )
            slug = os.path.basename(path)
            for nid, (_, (ex, ey, ez)) in nodes.items():
                if abs(ex - ey) > 0.05 or ez > ey * 0.85:
                    failures.append(f"{slug} n{nid} ext=({ex:.2f},{ey:.2f},{ez:.2f})")
            for a, b in ((1, 2), (3, 4)):
                if a in nodes and b in nodes:
                    pa, pb = nodes[a][0], nodes[b][0]
                    if abs(pa[0] - pb[0]) > 0.04 or abs(pa[1] - pb[1]) > 0.04:
                        failures.append(
                            f"{slug} asym({a},{b}) dx={pa[0]-pb[0]:+.2f} dy={pa[1]-pb[1]:+.2f}"
                        )
            if all(k in nodes for k in (1, 2, 3, 4)):
                front_mid_z = 0.5 * (nodes[1][0][2] + nodes[2][0][2])
                rear_mid_z = 0.5 * (nodes[3][0][2] + nodes[4][0][2])
                if abs(front_mid_z - rear_mid_z) > 0.04:
                    failures.append(
                        f"{slug} axle_mid_z_mismatch front={front_mid_z:+.2f} rear={rear_mid_z:+.2f}"
                    )
        self.assertEqual(failures, [], f"Corrupted wheel nodes found: {failures[:10]}")


class TestMaterialClassification(unittest.TestCase):
    def test_mc3_textured_bumper_marker_is_not_solid_taillamp(self):
        res = classify_material(
            "emissive_taillight",
            "vroot_bumf_bumf_stk_sky02_bumf_stk_sky02_geo.mesh",
            0,
            True,
            (1.0, 1.0, 1.0, 1.0),
            0.0,
            0.6,
            "OPAQUE",
            (0.0, 0.0, 0.0),
            "midnight-club-3-remix",
            shader_category="emissive_taillight",
        )
        self.assertIsNotNone(res)
        self.assertEqual(res[0], MAT_LIVERY)

    def test_stock_car_uses_matching_mapped_livery_only_for_swatch(self):
        materials = [
            {"name": name, "pbrMetallicRoughness": {"baseColorTexture": {"index": i}}}
            for i, name in enumerate(("TAURUS_512C", "other", "TAURUS_512C", "TAURUS_512C"))
        ]
        mappings = [{"material": i, "variants": [i]} for i in (0, 1, 2, 3)]
        prim = {"material": 0, "extensions": {"KHR_materials_variants": {"mappings": mappings}}}
        sizes = [(8, 8), (512, 512), (512, 512), (512, 512)]
        self.assertEqual(_fr2_livery_material(prim, materials, sizes.__getitem__), 2)
        sizes[0] = (128, 128)
        self.assertEqual(_fr2_livery_material(prim, materials, sizes.__getitem__), 0)
        sizes[0] = (8, 8)
        mappings.clear()
        self.assertEqual(_fr2_livery_material(prim, materials, sizes.__getitem__), 0)

    def test_gt4_reflection_pass_requires_matching_opaque_surface(self):
        base = {"name": "body/set0/tex53/mat1/OPAQUE/paint0"}
        reflection = {"name": "body/set0/tex54/mat-1/BLEND/paint0", "alphaMode": "BLEND"}
        bounds = {"min": [-0.78, 0.61, -0.74], "max": [0.78, 1.01, 1.18]}
        gltf = {"materials": [base, reflection], "accessors": [bounds, dict(bounds)]}
        mesh = {"primitives": [{"attributes": {"POSITION": i}, "material": i} for i in (1, 0)]}
        self.assertEqual(_gt4_reflection_passes(gltf, mesh), {0})
        base["alphaMode"] = "MASK"
        self.assertEqual(_gt4_reflection_passes(gltf, mesh), set())
        base["alphaMode"] = "OPAQUE"
        base["name"] = "body/set0/tex53/mat1/OPAQUE/paint1"
        self.assertEqual(_gt4_reflection_passes(gltf, mesh), set())
        base["name"] = "body/set0/tex53/mat1/OPAQUE/paint0"
        gltf["accessors"][1]["max"] = [0.8, 1.2, 1.18]
        self.assertEqual(_gt4_reflection_passes(gltf, mesh), set())

    def test_gt4_teal_paint_keeps_arch_cutouts(self):
        kind, _ = classify_material(
            "body/set0/tex28/mat9/MASK/paint0", "body", 0, True,
            (1, 1, 1, 1), 0, 0.7, "MASK", (0, 0, 0), "gran-turismo-4",
            tex_avg_rgba=(10, 62, 66, 73),
        )
        self.assertEqual(kind, MAT_LIVERY)

    def test_gt4_projected_banner_appears_only_once(self):
        source = Image.new("RGBA", (17, 9), "navy")
        source.putpixel((8, 4), (255, 255, 255, 255))
        tile, coords = _clamp_projected_uvs(source, [(-1, -2), (0.5, 0.5), (1, 3)])
        self.assertEqual(tile.size, (33, 41))
        self.assertEqual(coords, [(0, 0), (0.75, 0.5), (1, 1)])
        self.assertEqual(tile.getpixel((24, 20)), (255, 255, 255, 255))
        self.assertEqual(tile.getpixel((24, 28)), source.getpixel((8, 8)))
        self.assertEqual(tile.getpixel((0, 0)), source.getpixel((0, 0)))
        for uv in ([], [(0, 0), (1, 1)]):
            self.assertEqual(_clamp_projected_uvs(source, uv), (source, uv))
        self.assertEqual(_clamp_projected_uvs(source, [(0, -200), (1, 0)]),
                         (source, [(0, 0), (1, 0)]))

    def test_gt4_cyan_mask_and_blend_window_map_to_glass(self):
        for mat_name, am in (
            ("body/set0/tex34/mat-1/BLEND/paint0", "BLEND"),
            ("body/set0/tex34/mat1/MASK/paint0", "MASK"),
        ):
            res = classify_material(
                mat_name,
                "body",
                0,
                True,
                (1.0, 1.0, 1.0, 1.0),
                0.0,
                0.7,
                am,
                (0.0, 0.0, 0.0),
                "gran-turismo-4",
                tex_avg_rgba=(16, 83, 106, 213),
            )
            self.assertEqual(res, (MAT_GLASS, 1.0))

    def test_mc3_composite_wrapper_carpaint_stays_paint(self):
        res = classify_material(
            "carpaint",
            "vroot_hd_hd_stk_sky02_hd.mesh",
            0,
            False,
            (0.65, 0.65, 0.65, 1.0),
            0.0,
            0.6,
            "OPAQUE",
            (0.0, 0.0, 0.0),
            "midnight-club-3-remix",
            shader_category="composite_material_wrapper",
        )
        self.assertIsNotNone(res)
        self.assertEqual(res[0], MAT_PAINT)

    def test_gt1_black_untextured_maps_to_trim_not_paint(self):
        res = classify_material(
            "Native face RGB (0, 0, 0)",
            "Native body LOD0",
            0,
            False,
            (0.0, 0.0, 0.0, 1.0),
            0.0,
            0.7,
            "OPAQUE",
            (0.0, 0.0, 0.0),
            "gran-turismo",
        )
        self.assertIsNotNone(res)
        self.assertEqual(res[0], MAT_TRIM)
        self.assertNotEqual(res[0], MAT_PAINT)


class TestAtlasAndWelding(unittest.TestCase):
    def test_atlas_never_wraps_a_tile_wider_than_a_shelf(self):
        banner = Image.new("RGBA", (512, 64), (20, 40, 80, 255))
        for limit in (256, 1024):
            atlas, rects = pack_texture_atlas({0: banner}, max_dim=limit)
            u, v, du, dv = rects[0]
            self.assertLessEqual((u + du) * atlas.width, atlas.width - 8)
            self.assertLessEqual((v + dv) * atlas.height, atlas.height - 8)
            self.assertEqual(atlas.getpixel((int((u + du) * atlas.width), int(v * atlas.height))), banner.getpixel((0, 0)))

    def test_atlas_packing_respects_budget_and_gutters(self):
        imgs = {i: Image.new("RGBA", (40 + i, 10 + i), (i, 0, 0, 255)) for i in range(32)}
        atlas, rects = pack_texture_atlas(imgs, max_dim=256)
        self.assertEqual(set(rects), set(imgs))
        self.assertEqual(atlas.size, (256, 256))
        for i, (u, v, du, dv) in rects.items():
            for x in (int(u * 256) - 8, int((u + du) * 256) + 8):
                for y in (int(v * 256) - 8, int((v + dv) * 256) + 8):
                    self.assertEqual(atlas.getpixel((x, y)), (i, 0, 0, 255))
        self.assertEqual(pack_texture_atlas(imgs, max_dim=32), (None, {}))

    def test_small_trim_tiles_do_not_force_door_downsampling(self):
        imgs = {i: Image.new("RGBA", (32, 32)) for i in range(64)}
        imgs[64] = Image.new("RGBA", (1024, 256))
        atlas, rects = pack_texture_atlas(imgs)
        self.assertEqual(rects[64][2] * atlas.width, 1023)
        self.assertEqual(rects[0][2] * atlas.width, 31)

    def test_pack_texture_atlas_preserves_gt4_tiles_above_88px(self):
        # Simulate 50 GT4 tiles of 160x160: 2048x2048 atlas should preserve 160px tiles without 88px clamping.
        imgs = {i: Image.new("RGBA", (160, 160), (20, 40, 80, 255)) for i in range(50)}
        atlas, rects = pack_texture_atlas(imgs)
        self.assertIsNotNone(atlas)
        self.assertEqual(atlas.size, (2048, 2048))
        self.assertEqual(len(rects), 50)
        sample_du = rects[0][2] * atlas.size[0]
        self.assertGreaterEqual(sample_du, 150.0)

    def test_recompute_welded_body_normals_deduplicates_shared_vertices(self):
        # Two coplanar triangles sharing edge (0..1) -> 4 deduplicated vertices (not 6-vert triangle soup).
        pos = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 0.0, 1.0), (0.0, 0.0, 1.0)]
        nrm = [(0.0, 1.0, 0.0)] * 4
        uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        idx = [0, 1, 2, 0, 2, 3]
        out = _recompute_welded_body_normals([(pos, nrm, uv, idx, (255, 255, 255, 255), MAT_LIVERY, None, 0.86)])
        self.assertEqual(len(out[0][0]), 4)
        self.assertEqual(len(out[0][3]), 6)


    def test_replacement_nose_is_symmetric_and_faces_outwards(self):
        parts = _viper_front_panels((210, 170, 30, 255))
        points = {p for pr in parts for p in pr[0]}
        self.assertEqual(points, {(x, y, -z) for x, y, z in points})
        self.assertTrue(all(0 < x < 2.3 and 0.09 < y < 0.95 and abs(z) <= 1 for x, y, z in points))
        self.assertTrue(any(x > 2.1 and y < 0.3 for x, y, z in points))
        for pos, normals, uv, indices, *_ in parts:
            self.assertEqual(len(normals), len(pos))
            self.assertEqual(len(uv), len(pos))
            for i in range(0, len(indices), 3):
                a, b, c = (pos[k] for k in indices[i:i + 3])
                ab = [q - p for p, q in zip(a, b)]
                ac = [q - p for p, q in zip(a, c)]
                cross = [ab[j - 2] * ac[j - 1] - ab[j - 1] * ac[j - 2] for j in range(3)]
                self.assertGreater(math.hypot(*cross), 1e-10)
                if pos is parts[0][0]:
                    self.assertGreater(cross[1], 0)


class TestParametricWheels(unittest.TestCase):
    def test_wheel_profile_faces_out_and_rotor_marks_spin_with_it(self):
        for node, sign in [(1, -1), (2, 1)]:
            rotating, fixed = generate_wheel_assembly(node, 0.33, 0.24, "jdm_6")
            tire, lip, backing, spokes, _, rotor = rotating
            for (x, y, z), (nx, ny, nz) in zip(tire[0], tire[1]):
                if abs(z) < 0.001:
                    self.assertGreater(nx * x + ny * y, 0.32)
            exposed = max(range(len(lip[0])), key=lambda i: sign * lip[0][i][2])
            self.assertGreater(sign * lip[1][exposed][2], 0)
            self.assertTrue(any(z * sign > 0 for x, y, z in backing[0]))
            self.assertGreater(len(spokes[0]), 6 * 4 * 4)
            self.assertEqual(rotor[5], MAT_ROTOR)
            self.assertEqual([pr[5] for pr in fixed], [MAT_CALIPER])


    def test_all_six_styles_centered_round_and_emit_calipers(self):
        styles = ("jdm_6", "split_y_10", "classic_5", "mesh_12", "muscle_5", "vintage_dish")
        for st in styles:
            for nid in (1, 2, 3, 4):
                rot, cal = generate_wheel_assembly(nid, 0.33, 0.24, st)
                self.assertGreater(len(rot), 4)
                self.assertEqual(len(cal), 1)
                self.assertEqual(cal[0][5], MAT_CALIPER)
                self.assertTrue(any(pr[5] == MAT_ROTOR for pr in rot))
                xs = [p[0] for pr in rot for p in pr[0]]
                ys = [p[1] for pr in rot for p in pr[0]]
                zs = [p[2] for pr in rot for p in pr[0]]
                self.assertAlmostEqual(max(xs) - min(xs), 0.66, places=2)
                self.assertAlmostEqual(max(ys) - min(ys), 0.66, places=2)
                self.assertAlmostEqual(max(zs) - min(zs), 0.24, places=2)

    def test_gt1_masked_sheet_and_well_backing_do_not_reduce_tire_radius(self):
        def panel(kind, alpha):
            points = [(0.28, 0.08, 0), (0.0, 0.28, 0), (-0.28, 0.08, 0)]
            return (points, [], [], [0, 1, 2], (255, 255, 255, alpha), kind, None, 0.5)

        body = [panel(MAT_LIVERY, 64), panel(MAT_TRIM, 255)]
        raw = (0.33, 0.20)
        pivot = (0, 0, 0)
        self.assertEqual(clamp_wheel_for_arch(pivot, *raw, _arch_surfaces("gran-turismo", body)), raw)
        self.assertLess(clamp_wheel_for_arch(pivot, *raw, _arch_surfaces("gran-turismo-4", body))[0], raw[0])
        body.append(panel(MAT_LIVERY, 255))
        self.assertEqual(_arch_surfaces("gran-turismo", body), body[-1:])

    def test_arch_clearance_clamps_oversized_wheel(self):
        # Body fender vertices at radius 0.30 around pivot (1.3, 0.33, -0.75) should clamp 0.34 down
        body_pts = [(1.3 + 0.30 * c, 0.33 + 0.30 * s, -0.75) for c, s in ((0.0, 1.0), (0.7, 0.7), (-0.7, 0.7), (0.5, 0.86))]
        body_prims = [(body_pts, [(0, 1, 0)] * len(body_pts), [(0, 0)] * len(body_pts), [0, 1, 2], (255, 255, 255, 255), MAT_LIVERY, None, 0.8)]
        safe_r, _safe_w = clamp_wheel_for_arch((1.3, 0.33, -0.75), 0.34, 0.22, body_prims)
        self.assertLess(safe_r, 0.30)

    def test_style_selection_deterministic(self):
        self.assertEqual(select_wheel_style("gran-turismo-4/gt4_niss0046", "Skyline GT-R", 1999), "jdm_6")
        self.assertEqual(select_wheel_style("gran-turismo-4/gt4_chev0003", "Chevelle SS", 1970), "muscle_5")


class TestBlenderRefinement(unittest.TestCase):
    @unittest.skipUnless(BLENDER_BIN.is_file(), "Blender binary not installed")
    def test_gt1_shallow_palette_seam_keeps_uv_split_and_shared_normals(self):
        def patch(x0, y0, x1, y1):
            pos = [(x0, y0, 0), (x0, y0, 1), (x1, y1, 1), (x1, y1, 0)]
            return pos, [], [(0, 0), (0, 1), (1, 1), (1, 0)], [0, 1, 2, 0, 2, 3]

        prims = [patch(-1, 0, 0, 0.25), patch(0, 0.25, 1, 0)]
        left, right = refine_bodies_batch([("gran-turismo", prims)], workers=1)[0]
        def seam(prim):
            pos, normals, uv, _ = prim
            return {round(p[2], 4): (n, t[0]) for p, n, t in zip(pos, normals, uv) if abs(p[0]) < 1e-5}

        a, b = seam(left), seam(right)
        self.assertEqual(a.keys(), b.keys())
        self.assertGreaterEqual(len(a), 3)
        for z, (normal, u) in a.items():
            self.assertGreater(sum(x * y for x, y in zip(normal, b[z][0])), 0.99)
            self.assertAlmostEqual(u, 1.0, places=5)
            self.assertAlmostEqual(b[z][1], 0.0, places=5)

    def test_refine_bodies_batch_increases_tris_and_preserves_bounds(self):
        if not BLENDER_BIN.is_file():
            self.skipTest("Blender binary not installed")
        # Simple cube body
        pos = [
            (-1.0, 0.0, -0.5), (1.0, 0.0, -0.5), (1.0, 1.0, -0.5), (-1.0, 1.0, -0.5),
            (-1.0, 0.0, 0.5), (1.0, 0.0, 0.5), (1.0, 1.0, 0.5), (-1.0, 1.0, 0.5),
        ]
        nrm = [(0.0, 1.0, 0.0)] * 8
        uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] * 2
        idx = [
            0, 2, 1, 0, 3, 2,
            4, 5, 6, 4, 6, 7,
            0, 1, 5, 0, 5, 4,
            2, 3, 7, 2, 7, 6,
            0, 4, 7, 0, 7, 3,
            1, 2, 6, 1, 6, 5,
        ]
        prim = (pos, nrm, uv, idx, (255, 255, 255, 255), MAT_LIVERY, None, 0.86)
        out = refine_bodies_batch([("gran-turismo-4", [prim])], workers=1)
        self.assertIsNotNone(out[0])
        r_pos, r_nrm, r_uv, r_idx = out[0][0]
        self.assertGreater(len(r_idx) // 3, len(idx) // 3)
        self.assertEqual(len(r_pos), len(r_nrm))
        self.assertEqual(len(r_pos), len(r_uv))
        xs = [p[0] for p in r_pos]
        self.assertGreater(max(xs) - min(xs), 1.8)

    def test_gt4_non_glass_mat1vc_blend_skipped(self):
        self.assertIsNone(
            classify_material(
                "mat-1+vc",
                "body",
                0,
                True,
                (1.0, 1.0, 1.0, 1.0),
                0.0,
                0.5,
                "BLEND",
                (0.0, 0.0, 0.0),
                "gran-turismo-4",
                tex_avg_rgba=(220, 140, 40, 255),
            )
        )
        self.assertEqual(
            classify_material(
                "mat-1+vc",
                "body",
                0,
                True,
                (1.0, 1.0, 1.0, 1.0),
                0.0,
                0.5,
                "BLEND",
                (0.0, 0.0, 0.0),
                "gran-turismo-4",
                tex_avg_rgba=(10, 45, 75, 255),
            ),
            (MAT_GLASS, 1.0),
        )

    def test_finalize_car_data_keeps_trim_untouched(self):
        ext_orig = (
            [(-1.0, 0.2, -0.5), (1.0, 0.2, -0.5), (0.0, 0.9, 0.5)],
            [(0.0, 1.0, 0.0)] * 3,
            [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)],
            [0, 1, 2],
            (255, 255, 255, 255),
            MAT_LIVERY,
            None,
            0.86,
        )
        trim_orig = (
            [(-0.9, 0.0, -0.4), (0.9, 0.0, -0.4), (0.0, 0.4, 0.4)],
            [(0.0, 1.0, 0.0)] * 3,
            [(0.0, 0.0)] * 3,
            [0, 1, 2],
            (0, 0, 0, 255),
            MAT_TRIM,
            None,
            0.0,
        )
        refined_ext = [(ext_orig[0] + [(0.0, 0.6, 0.0)], [(0.0, 1.0, 0.0)] * 4, ext_orig[2] + [(0.5, 0.5)], [0, 1, 3, 1, 2, 3])]
        with tempfile.TemporaryDirectory() as tmp:
            out_path = os.path.join(tmp, "car.fr3d")
            prep = {
                "id": "gran-turismo-4/test_car",
                "ok": True,
                "job": {
                    "id": "gran-turismo-4/test_car",
                    "game": "gran-turismo-4",
                    "name": "Test Car",
                    "parametric_wheels": False,
                },
                "out_path": out_path,
                "atlas_img": Image.new("RGBA", (4, 4), (255, 255, 255, 255)),
                "uv_rects": {},
                "node_buckets": {0: [ext_orig, trim_orig], 1: [], 2: [], 3: [], 4: []},
            }
            cid, ok, _msg = finalize_car_data(prep, refined_body=refined_ext)
            self.assertTrue(ok)
            self.assertEqual(cid, "gran-turismo-4/test_car")
            self.assertEqual(len(prep["node_buckets"][0][0][0]), 4)
            self.assertEqual(prep["node_buckets"][0][1][0], trim_orig[0])


class TestCanonicalTwinDonors(unittest.TestCase):
    def test_build_jobs_selects_visual_donor_and_respects_livery_flag(self):
        twins_path = REPO_ROOT / "assets/cars/canonical_twins.json"
        only = {
            "gran-turismo-4/gt4_niss0046",
            "gran-turismo/gt_simulation_hnsxn",
            "gran-turismo/gt_simulation_c_30n",
        }
        # Job selection needs real paths, but never decodes the GLBs. Keep the
        # tracked catalog and twin rules, replacing only the external dealership.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            catalog = root / "cars.json"
            models = []
            for car_id in sorted(only | {
                "midnight-club-los-angeles/mcla_vp_nsn_skyline_99",
                "gran-turismo-4/gt4_acra0003",
                "gran-turismo-4/gt4_chev0005",
            }):
                game, code = car_id.split("/")
                glb = f"{code}.glb"
                (root / glb).touch()
                models.append({"game": game, "code": code, "model": {"source": {"glb": glb}}})
            catalog.write_text(json.dumps(models))
            with patch.multiple("export_cars_3d", DEALERSHIP_DIR=root, DEALERSHIP_CARS_JSON=catalog):
                jobs = {
                    j["id"]: j
                    for j in build_jobs(only, hero_only=False, force=True, twins_path=twins_path)
                }
                self.assertEqual(set(jobs), only)
                (root / "gt4_acra0003.glb").unlink()
                nsx = "gran-turismo/gt_simulation_hnsxn"
                (fallback,) = build_jobs({nsx}, hero_only=False, force=True, twins_path=twins_path)
                self.assertEqual(fallback["visual_donor_id"], nsx)
                self.assertEqual(Path(fallback["glb"]), root / "gt_simulation_hnsxn.glb")
        # GT4 Skyline R34 borrows MCLA donor GLB while scaling to GT4 canonical wheelbase
        j_r34 = jobs["gran-turismo-4/gt4_niss0046"]
        self.assertEqual(j_r34["glb_game"], "midnight-club-los-angeles")
        self.assertEqual(j_r34["visual_donor_id"], "midnight-club-los-angeles/mcla_vp_nsn_skyline_99")
        self.assertIsNotNone(j_r34["target_wheelbase_m"])
        # GT1 NSX borrows GT4 Acura NSX donor
        j_nsx = jobs["gran-turismo/gt_simulation_hnsxn"]
        self.assertEqual(j_nsx["glb_game"], "gran-turismo-4")
        # Special anniversary GT1 Camaro keeps its native GLB (livery_compatible=False)
        j_c30 = jobs["gran-turismo/gt_simulation_c_30n"]
        self.assertEqual(j_c30["glb_game"], "gran-turismo")
        self.assertEqual(j_c30["visual_donor_id"], "gran-turismo/gt_simulation_c_30n")


class TestPbrMapsAndTangents(unittest.TestCase):
    def test_upscale_tile_2x_doubles_small_tiles_and_preserves_alpha(self):
        im = Image.new("RGBA", (64, 64), (20, 40, 200, 0))
        ImageDraw.Draw(im).rectangle([16, 16, 48, 48], fill=(220, 40, 40, 255))
        up = upscale_tile_2x(im)
        self.assertEqual(up.size, (128, 128))
        self.assertEqual(up.getpixel((4, 4))[3], 0)
        self.assertEqual(up.getpixel((64, 64))[3], 255)
        # Transparent pixel immediately adjacent to opaque red cutout keeps red RGB (no black halo bleed)
        edge_px = up.getpixel((30, 64))
        self.assertGreater(edge_px[0], 150)
        big = Image.new("RGBA", (1024, 1024), (10, 20, 30, 255))
        self.assertEqual(upscale_tile_2x(big).size, (1024, 1024))

    def test_synthesize_normal_and_orm_gates_paint_vs_detail(self):
        atlas = Image.new("RGBA", (128, 64), (200, 30, 30, 255))
        d = ImageDraw.Draw(atlas)
        # Left tile (BUCKET_PAINT): panel seam at x=32; smooth interior at (12, 32)
        d.line([(32, 0), (32, 63)], fill=(30, 5, 5, 255), width=2)
        # Right tile (BUCKET_DETAIL): high-contrast grille slats
        for y in range(4, 60, 6):
            d.line([(68, y), (124, y)], fill=(20, 20, 20, 255), width=2)
        uv_rects = {0: (0.0, 0.0, 0.5, 1.0), 1: (0.5, 0.0, 0.5, 1.0)}
        norm, orm = synthesize_normal_and_orm(atlas, {0: BUCKET_PAINT, 1: BUCKET_DETAIL}, uv_rects, pad_px=0)
        # Smooth paint spot stays flat (128, 128, 248) and neutral AO/rough (255, 128, 0)
        self.assertEqual(norm.getpixel((12, 32))[:3], (128, 128, 248))
        self.assertEqual(orm.getpixel((12, 32))[:3], (255, 128, 0))
        # Dark shutline seam bevels normal and reduces AO
        self.assertNotEqual(norm.getpixel((31, 32))[0], 128)
        self.assertLess(orm.getpixel((32, 32))[0], 240)
        # Flat bucket stays neutral even over dark strokes
        norm_f, orm_f = synthesize_normal_and_orm(atlas, {0: BUCKET_FLAT, 1: BUCKET_FLAT}, uv_rects, pad_px=0)
        self.assertEqual(norm_f.getpixel((31, 32))[:3], (128, 128, 248))
        self.assertEqual(orm_f.getpixel((32, 32))[:3], (255, 128, 0))

    def test_compute_tangents_and_fr3dcar2_serialization(self):
        pos = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 0.0, 1.0), (0.0, 0.0, 1.0)]
        nrm = [(0.0, 1.0, 0.0)] * 4
        uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        idx = [0, 1, 2, 0, 2, 3]
        tans = compute_tangents(pos, nrm, uv, idx)
        self.assertEqual(len(tans), 4)
        for tx, ty, tz, tw in tans:
            self.assertAlmostEqual(tx * tx + ty * ty + tz * tz, 1.0, places=4)
            self.assertAlmostEqual(ty, 0.0, places=4)
            self.assertIn(tw, (-1.0, 1.0))

        # Degenerate UV fallback stays orthogonal to normal
        deg_tans = compute_tangents(pos, nrm, [(0.0, 0.0)] * 4, idx)
        self.assertEqual(len(deg_tans), 4)
        for tx, ty, tz, _tw in deg_tans:
            self.assertAlmostEqual(tx * tx + ty * ty + tz * tz, 1.0, places=4)
            self.assertAlmostEqual(ty, 0.0, places=4)

        atlas = Image.new("RGBA", (8, 8), (200, 40, 40, 255))
        norm, orm = synthesize_normal_and_orm(atlas, {0: BUCKET_PAINT}, {0: (0.0, 0.0, 1.0, 1.0)}, pad_px=0)
        with tempfile.TemporaryDirectory() as tmp:
            out_path = os.path.join(tmp, "v2.fr3d")
            prep = {
                "id": "gran-turismo-4/test_v2",
                "ok": True,
                "job": {
                    "id": "gran-turismo-4/test_v2",
                    "game": "gran-turismo-4",
                    "name": "Test V2",
                    "parametric_wheels": False,
                },
                "out_path": out_path,
                "atlas_img": atlas,
                "normal_img": norm,
                "orm_img": orm,
                "uv_rects": {0: (0.0, 0.0, 1.0, 1.0)},
                "node_buckets": {0: [(pos, nrm, uv, idx, (255, 255, 255, 255), MAT_LIVERY, 0, 0.85)], 1: [], 2: [], 3: [], 4: []},
            }
            _, ok, _ = finalize_car_data(prep)
            self.assertTrue(ok)
            with open(out_path, "rb") as rf:
                raw = rf.read()
            self.assertEqual(raw[:8], b"FR3DCAR2")
            vc, ic, nc, tc = struct.unpack_from("<4I", raw, 8)
            self.assertEqual((vc, ic, nc, tc), (4, 6, 1, 3))

    def test_full_fleet_fr3dcar2_integrity_symmetry_and_calipers(self):
        cars = sorted(glob.glob("assets3d/cars/*/*.fr3d"))
        if len(cars) < 1200:
            self.skipTest(f"Full 1,262-car fleet not exported ({len(cars)} present)")
        failures = []
        v_hdr = struct.Struct("<3f3f2f4B2If4f")
        n_hdr = struct.Struct("<3I3f")
        for path in cars:
            game = os.path.basename(os.path.dirname(path))
            slug = f"{game}/{os.path.basename(path)}"
            with open(path, "rb") as f:
                data = f.read()
            if data[:8] != b"FR3DCAR2":
                failures.append(f"{slug}: expected FR3DCAR2 magic")
                continue
            vc, ic, nc, _tc = struct.unpack_from("<4I", data, 8)
            if vc == 0 or ic == 0 or nc == 0:
                failures.append(f"{slug}: empty mesh ({vc}v/{ic}i/{nc}n)")
                continue
            v_off = 24
            i_off = v_off + vc * 64
            n_off = i_off + ic * 4
            nodes = {}
            for k in range(nc):
                nid, fi, nic, px, py, pz = n_hdr.unpack_from(data, n_off + k * 24)
                if not (math.isfinite(px) and math.isfinite(py) and math.isfinite(pz)):
                    failures.append(f"{slug}: non-finite pivot on node {nid}")
                nodes[nid] = (fi, nic, (px, py, pz))
            if 0 not in nodes or nodes[0][1] == 0:
                failures.append(f"{slug}: missing body node 0")
            # Sample boundary + wheel pivot vertices to confirm finite coordinates, normals & tangents
            step = max(1, vc // 32)
            for vi in range(0, vc, step):
                unp = v_hdr.unpack_from(data, v_off + vi * 64)
                if not all(math.isfinite(x) for x in unp[:8] + unp[14:]):
                    failures.append(f"{slug}: non-finite vertex {vi}")
                    break
            if all(k in nodes and nodes[k][1] > 0 for k in (1, 2, 3, 4)):
                for a, b in ((1, 2), (3, 4)):
                    pa, pb = nodes[a][2], nodes[b][2]
                    if abs(pa[0] - pb[0]) > 0.06 or abs(pa[1] - pb[1]) > 0.06:
                        failures.append(f"{slug}: axle asym({a},{b})")
                fmz = 0.5 * (nodes[1][2][2] + nodes[2][2][2])
                rmz = 0.5 * (nodes[3][2][2] + nodes[4][2][2])
                if abs(fmz - rmz) > 0.10:
                    failures.append(f"{slug}: center z mismatch {fmz - rmz:+.3f}")
        self.assertEqual(failures, [], f"Fleet audit failures: {failures[:10]}")


if __name__ == "__main__":
    unittest.main()

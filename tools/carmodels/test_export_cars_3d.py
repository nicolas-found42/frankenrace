#!/usr/bin/env python3
"""Regression tests for FR3DCAR1 wheel classification and baked wheel geometry."""

import glob
import os
import struct
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
from PIL import Image

from export_cars_3d import (
    MAT_GLASS,
    MAT_LIVERY,
    MAT_PAINT,
    MAT_TRIM,
    _recompute_welded_body_normals,
    classify_material,
    classify_node,
    pack_texture_atlas,
)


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
            v_cnt, i_cnt, n_cnt, _ = struct.unpack_from("<4I", data, 8)
            v_off = 24
            i_off = v_off + v_cnt * 48
            n_off = i_off + i_cnt * 4
            nodes = {}
            for k in range(n_cnt):
                nid, fi, ic, px, py, pz = struct.unpack_from("<3I3f", data, n_off + k * 24)
                if 1 <= nid <= 4 and ic > 0:
                    idxs = struct.unpack_from(f"<{ic}I", data, i_off + fi * 4)
                    xs, ys, zs = [], [], []
                    for idx in set(idxs):
                        x, y, z = struct.unpack_from("<3f", data, v_off + idx * 48)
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


if __name__ == "__main__":
    unittest.main()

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
    REPO_ROOT,
    _recompute_welded_body_normals,
    build_jobs,
    classify_material,
    classify_node,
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


class TestParametricWheels(unittest.TestCase):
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
        import tempfile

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
        if not twins_path.is_file():
            self.skipTest("canonical_twins.json not present")
        only = {
            "gran-turismo-4/gt4_niss0046",
            "gran-turismo/gt_simulation_hnsxn",
            "gran-turismo/gt_simulation_c_30n",
        }
        jobs = {
            j["id"]: j
            for j in build_jobs(only, hero_only=False, force=True, twins_path=twins_path)
        }
        if not jobs:
            self.skipTest("dealership GLBs not available")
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


if __name__ == "__main__":
    unittest.main()

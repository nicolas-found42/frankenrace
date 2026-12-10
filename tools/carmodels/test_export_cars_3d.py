#!/usr/bin/env python3
"""Regression tests for FR3DCAR1 wheel classification and baked wheel geometry."""

import glob
import os
import struct
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
from export_cars_3d import classify_node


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


if __name__ == "__main__":
    unittest.main()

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
    prepare_car_data,
    MAT_GLASS,
    MAT_LIVERY,
    MAT_PAINT,
    MAT_TRIM,
    REPO_ROOT,
    _fr2_livery_material,
    _mount_original_wheels,
    _order_palette_layers,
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
    MAT_RUBBER,
    align_gt4_wheel_normals,
    inset_brakes,
    profile_palette_wheel,
    wheel_bounds,
)
from pbr_maps import BUCKET_DETAIL, BUCKET_FLAT, BUCKET_PAINT, palette_face_tile, synthesize_normal_and_orm, upscale_tile_2x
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


class TestOriginalWheels(unittest.TestCase):
    @staticmethod
    def wheel(node, texture=0, radius=0.3, width=0.2):
        # Unequal spoke holes, per-axle UVs and tint make incorrect swaps visible.
        side = -1 if node in (1, 3) else 1
        points = [(-radius, 0, 0), (radius, 0, 0), (0, radius, 0), (0, -radius, 0),
                  (0.07, 0.02, side * width / 2), (0, 0, -side * width / 2)]
        return (points, [(0, 0, side)] * 6, [(node / 8, i / 8) for i in range(6)],
                [0, 1, 4, 1, 2, 4, 2, 3, 5], (100, 60, 20 + node, 255), MAT_LIVERY, texture, 0.45)

    def test_four_original_wheels_fit_donor_but_keep_topology_and_maps(self):
        body = (0, *self.wheel(1))
        original = [(n, *self.wheel(n)) for n in range(1, 5)]
        donor = [body]
        for n in range(1, 5):
            points, *attrs = self.wheel(n, radius=0.36, width=0.16)
            placed = [(x + n, y + 0.36, z - 0.8) for x, y, z in points]
            donor.append((n, placed, *attrs))
        images = {0: Image.new("RGBA", (4, 4), "red")}
        source = {0: Image.new("RGBA", (8, 8), "gold")}
        mounted = _mount_original_wheels(donor, images, original, source)
        self.assertIs(mounted[0], body)
        self.assertEqual(images[0].size, (4, 4))
        self.assertEqual(len(images), 2)
        for expected, actual in zip(original, mounted[1:], strict=True):
            self.assertEqual(actual[0], expected[0])
            self.assertEqual(actual[3:7], expected[3:7])
            self.assertIs(images[actual[7]], source[0])
            center, radius, width = wheel_bounds([actual[1:]])
            for a, b in zip(center, (expected[0], 0.36, -0.8)):
                self.assertAlmostEqual(a, b)
            self.assertAlmostEqual(radius, 0.36)
            self.assertAlmostEqual(width, 0.16)
            self.assertAlmostEqual(actual[1][4][0] - expected[0], 0.07 * 1.2)
        with self.assertRaisesRegex(ValueError, "missing wheel 4"):
            _mount_original_wheels(donor, images, original[:-1], source)

    def test_original_wheel_swap_preserves_the_body_windscreen(self):
        body, pane = (0, *self.wheel(1)), (10, *self.wheel(1))
        wheels = [(n, *self.wheel(n)) for n in range(1, 5)]
        images = {0: Image.new("RGBA", (4, 4), "red")}
        mounted = _mount_original_wheels([body, *wheels, pane], images, wheels, images.copy())
        self.assertIs(mounted[1], pane)
        self.assertEqual([p[0] for p in mounted], [0, 10, 1, 2, 3, 4])

    def test_missing_catalog_wheels_cannot_silently_publish_donor_rims(self):
        job = {
            "id": "gran-turismo/source", "game": "gran-turismo",
            "glb": "donor.glb", "glb_game": "gran-turismo-4",
            "wheel_glb": "original.glb", "out": "unused.fr3d",
            "length_m": 4.0, "accent_hex": "#224466",
        }
        with patch("export_cars_3d._read_primitives", side_effect=[([], {}), FileNotFoundError("original.glb")]):
            prep = prepare_car_data(job)
        self.assertFalse(prep["ok"])
        self.assertIn("original.glb", prep["msg"])

    def test_gt4_sidewalls_correct_only_the_axial_normal_component(self):
        for node in range(1, 5):
            rim = self.wheel(node)
            side = -1 if node in (1, 3) else 1
            tread = [(-1, 0, 0), (1, 0, 0), (0, 1, 0), (0, -1, 0)]
            normals = tread + [(0.6, 0, -0.8 * side), (0, 0, side)]
            tire = (rim[0], normals, *rim[2:7], 0.0)
            rotor = (*rim[:5], MAT_ROTOR, None, 0.35)
            fixed = align_gt4_wheel_normals([rim, tire, rotor])
            self.assertIs(fixed[2], rotor)
            self.assertEqual(fixed[0][1], [(0, 0, -side)] * 6)
            self.assertEqual(fixed[1][1], tread + [(0.6, 0, 0.8 * side), (0, 0, -side)])
            for before, after in zip((rim, tire), fixed):
                self.assertEqual(before[0], after[0])
                self.assertEqual(before[2:], after[2:])
            self.assertIs(align_gt4_wheel_normals(fixed), fixed)

    def test_gt4_requires_two_inward_textured_sidewalls(self):
        rim = self.wheel(2)
        for tire in [
            rim,
            (*rim[:-1], 0.0),  # Only one side points in.
            (rim[0], [(0, 0, -1)] * 6, rim[2], [0, 1, 4], *rim[4:7], 0.0),
            (rim[0], [(0, 0, -1)] * 5 + [(0, 0, 1)], *rim[2:6], None, 0.0),
        ]:
            parts = [rim, tire]
            self.assertIs(align_gt4_wheel_normals(parts), parts)

    def test_inset_brakes_leave_native_face_and_require_clearance(self):
        for n in (1, 2, 3, 4):
            side = -1 if n in (1, 3) else 1
            source = self.wheel(n)
            rotating, fixed = inset_brakes(n, [source], 0.3, 0.2)
            self.assertEqual(rotating[-1][5], MAT_ROTOR)
            self.assertEqual([p[5] for p in fixed], [MAT_CALIPER])
            self.assertLess(max(side * v[2] for p in rotating + fixed for v in p[0]), 0.1)
            self.assertEqual(inset_brakes(n, [source, *rotating], 0.3, 0.2), ([], []))
            self.assertEqual(inset_brakes(n, [source], 0.3, 0.06), ([], []))

    def test_profile_preserves_mirrored_hub_and_outer_uv_on_both_sides(self):
        for n in (1, 2, 3, 4):
            side = -1 if n in (1, 3) else 1
            angles = [i * math.tau / 16 for i in range(16)]
            points = [(math.cos(a), math.sin(a), side * 0.1) for a in angles] + [(0, 0, side * 0.1)]
            uv = [(0.4 + side * x * 0.2, 0.5 - y * 0.3) for x, y, _ in points]
            indices = [v for i in range(16) for v in (16, i, (i + 1) % 16)]
            source = (points, [], uv, indices, (255, 255, 255, 64), MAT_LIVERY, 13, 0.45)
            face, tread = profile_palette_wheel(n, source, 1, 0.2)
            self.assertEqual(face[4:], source[4:])
            self.assertEqual(tread[5], MAT_RUBBER)
            self.assertIn(uv[-1], face[2])
            self.assertGreater(len(face[3]), len(indices))
            for (x, y, z), (u, v), normal in zip(face[0], face[2], face[1], strict=True):
                self.assertAlmostEqual(u, 0.4 + side * x * 0.2, delta=0.005)
                self.assertAlmostEqual(v, 0.5 - y * 0.3, delta=0.007)
                self.assertGreater(normal[2] * side, 0)
            self.assertAlmostEqual(wheel_bounds([face, tread])[1], 1)
            self.assertAlmostEqual(wheel_bounds([face, tread])[2], 0.2)

    def test_unknown_topology_is_never_replaced_with_a_preset(self):
        for node in range(1, 5):
            original = self.wheel(node)
            self.assertEqual(profile_palette_wheel(node, original, 0.3, 0.2), [original])

    def test_palette_face_isolated_from_adjacent_body_pixels_and_reused(self):
        page = Image.new("RGBA", (16, 16), "lime")
        page.paste((210, 80, 20, 255), (2, 4, 10, 12))
        uv = [(2.5 / 16, 4.5 / 16), (9.5 / 16, 11.5 / 16)]
        tiles = {}
        index, normalized = palette_face_tile(page, uv, tiles, 3)
        self.assertEqual(palette_face_tile(page, uv, tiles, 3), (index, normalized))
        self.assertEqual(len(tiles), 1)
        self.assertLess(index, 0)
        tile = next(iter(tiles.values()))[1]
        self.assertEqual(tile.size, (32, 32))
        self.assertLess(tile.getchannel("G").getextrema()[1], 85)
        self.assertAlmostEqual(normalized[0][0], 1.5 / 31)
        self.assertIsNone(palette_face_tile(page, [(-0.5, 0.5)], tiles, 3)[0])


class TestPaletteLayers(unittest.TestCase):
    def test_opaque_lamp_survives_flat_paint_but_similar_detail_keeps_order(self):
        pos = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
        uv = [(0, 0), (1, 0), (0, 1)]
        prims = [(pos, [], uv, [0, 1, 2], (255, 255, 255, 64), MAT_LIVERY, i, 0.8)
                 for i in range(2)]
        lamp = Image.new("RGBA", (10, 10), (0, 0, 0, 255))
        lamp.paste((200, 200, 200, 255), (0, 0, 5, 10))
        paint = Image.new("RGBA", lamp.size, (30, 30, 30, 255))
        layers = _order_palette_layers(prims, {0: lamp, 1: paint})
        self.assertEqual([p[6] for p in layers], [1, 0])
        paint.paste((160, 160, 160, 255), (0, 0, 5, 10))
        self.assertEqual(_order_palette_layers(prims, {0: lamp, 1: paint}), prims)

    def test_masked_layers_sort_by_coverage_without_moving_neighbor(self):
        pos = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0)]
        uv = [(0, 0), (1, 0), (0, 1), (1, 1)]
        images = {i: Image.new("RGBA", (16, 16), (0, 0, 0, 255)) for i in range(3)}
        images[0].paste((0, 0, 0, 0), (0, 0, 8, 16))
        images[1].paste((0, 0, 0, 0), (0, 0, 4, 16))

        def patch(i, indices):
            return pos, [], uv, indices, (255, 255, 255, 64), MAT_LIVERY, i, 0.8

        prims = [patch(0, [1, 0, 2, 1, 2, 3]), patch(1, [2, 1, 0]), patch(2, [0, 1, 2])]
        ordered = _order_palette_layers(prims, images)
        self.assertEqual([(p[6], p[3]) for p in ordered], [
            (0, [1, 2, 3]), (2, [0, 1, 2]), (1, [2, 1, 0]), (0, [1, 0, 2]),
        ])
        self.assertEqual(prims[0][3], [1, 0, 2, 1, 2, 3])

    def test_overlapping_passes_in_one_palette_keep_distinct_uv_indices(self):
        pos = [(0, 0, 0), (1, 0, 0), (0, 1, 0)] * 2
        uv = [(0.25, 0.25)] * 3 + [(0.75, 0.75)] * 3
        tile = Image.new("RGBA", (8, 8), (0, 0, 0, 255))
        tile.paste((0, 0, 0, 0), (0, 0, 4, 4))
        prim = (pos, [], uv, list(range(6)), (255, 255, 255, 64), MAT_LIVERY, 0, 0.8)
        ordered = _order_palette_layers([prim], {0: tile})
        self.assertEqual([p[3] for p in ordered], [[3, 4, 5], [0, 1, 2]])


class TestBlenderRefinement(unittest.TestCase):
    @unittest.skipUnless(BLENDER_BIN.is_file(), "Blender binary not installed")
    def test_gt1_three_palette_passes_follow_one_subdivided_surface(self):
        pos = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
        prims = [
            (pos, [], [(x * 0.25 + i * 0.3, y) for x, y, _ in pos], order)
            for i, order in enumerate(([0, 1, 2], [1, 0, 2], [2, 0, 1]))
        ]
        refined = refine_bodies_batch([("gran-turismo", prims)], workers=1)[0]
        self.assertIsNotNone(refined)
        points, normals, base_uv, indices = refined[0]
        self.assertGreater(len(indices), 3)
        for depth, (verts, _, uvs, tris) in enumerate(refined[1:], 1):
            self.assertEqual(len(tris), len(indices))
            for i, j in zip(indices, tris):
                for axis in range(3):
                    expected = points[i][axis] + depth * 0.0006 * normals[i][axis]
                    self.assertAlmostEqual(verts[j][axis], expected, places=6)
                self.assertAlmostEqual(uvs[j][0], base_uv[i][0] + depth * 0.3, places=6)
                self.assertAlmostEqual(uvs[j][1], base_uv[i][1], places=6)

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
        self.assertEqual(Path(j_r34["wheel_glb"]).name, "gt4_niss0046.glb")
        self.assertNotEqual(j_r34["wheel_glb"], j_r34["glb"])
        # GT1 NSX borrows GT4 Acura NSX donor
        j_nsx = jobs["gran-turismo/gt_simulation_hnsxn"]
        self.assertEqual(j_nsx["glb_game"], "gran-turismo-4")
        # Special anniversary GT1 Camaro keeps its native GLB (livery_compatible=False)
        j_c30 = jobs["gran-turismo/gt_simulation_c_30n"]
        self.assertEqual(j_c30["glb_game"], "gran-turismo")
        self.assertEqual(j_c30["wheel_glb"], j_c30["glb"])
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
            for caliper in range(5, 9):
                if caliper in nodes:
                    if caliper - 4 not in nodes or nodes[caliper][2] != nodes[caliper - 4][2]:
                        failures.append(f"{slug}: unmatched caliper {caliper}")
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

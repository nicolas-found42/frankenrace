from copy import deepcopy
import json
import unittest

from gt4_overhang import (
    RECEIPT, ROOT, add_gt4_overhangs, code_for, packet_positions, read_receipt, split,
)


class Gt4OverhangTest(unittest.TestCase):
    def setUp(self):
        self.row = {
            "layout": [0, 0],
            "variation_sets": 1,
            "stock_wheelbase_mm": 2600,
            "race_z_mm": [-2300, 2100],
            "showroom_z_mm": [-2300, 2100],
            "variation_z_mm": [-2300, 2100],
        }

    def test_only_signed_packed_positions_use_shape_scale(self):
        commands = [
            (0xC0C0, 8, [(1, 2, 3)]),
            (0x8000, 9, [(4096, -2048, 8192)]),
            (0xC001, 8, [(0, 0, 0)]),
            (0x8040, 5, [(1, 2)]),
        ]
        decoded = [(1.0, -0.5, 2.0), (0.4, 0.6, 0.8)]
        self.assertEqual(packet_positions(commands, decoded, 1 / 8192), [
            (0.5, -0.25, 1.0), (0.4, 0.6, 0.8),
        ])
        with self.assertRaisesRegex(ValueError, "vertex scale"):
            packet_positions(commands, decoded, 0)

    def test_gate_checks_orientation_paints_and_three_way_span(self):
        self.assertEqual(split(self.row, 4.4, 2.6), (0.55555556, None))
        for change in (
            {"layout": [2, 0]},
            {"variation_sets": 2},
            {"race_z_mm": [2300, -2100]},
            {"race_z_mm": [-1200, 3200], "showroom_z_mm": [-1200, 3200], "variation_z_mm": [-1200, 3200]},
            {"showroom_z_mm": [-2293, 2100], "variation_z_mm": [-2307, 2100]},
            {"decode_error": "strip lengths differ from vertex count"},
        ):
            with self.subTest(change=change):
                self.assertIsNone(split({**self.row, **change}, 4.4, 2.6)[0])

    def test_gate_checks_wheelbase_length_and_surplus_separately(self):
        for length, wheelbase in ((4.451, 2.6), (4.4, 2.651), (4.43, 2.565)):
            with self.subTest((length, wheelbase)):
                self.assertEqual(split(self.row, length, wheelbase), (None, "active dimensions disagree"))

    def test_offline_native_source_projection(self):
        receipt = read_receipt(RECEIPT)
        source = receipt["cars"]
        cars = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
        profiles = json.loads((ROOT / "assets/gt_stock.json").read_text())
        bulk = json.loads((ROOT / "assets/bulk_vehicle_specs.json").read_text())
        published = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
        for car_id in source:
            profiles[car_id].pop("front_overhang_fraction", None)
            profiles[car_id].pop("front_overhang_source", None)
        omitted = add_gt4_overhangs(cars, profiles, bulk, published, receipt)
        self.assertEqual(len(source), 730)
        self.assertEqual(sum("race_z_mm" in row for row in source.values()), 724)
        self.assertEqual(len(omitted), 179)
        self.assertEqual(omitted["gran-turismo-4/gt4_mbnz0018"], "strip lengths differ from vertex count")
        self.assertEqual(omitted["gran-turismo-4/gt4_benz0001"], "nonstandard wheel layout")
        self.assertEqual(omitted["gran-turismo-4/gt4_niss0077"], "native body sources disagree")
        self.assertLess(profiles["gran-turismo-4/gt4_mits0017"]["front_overhang_fraction"], 0.5)
        self.assertGreater(profiles["gran-turismo-4/gt4_fdeu0005"]["front_overhang_fraction"], 0.5)
        enlarged = "gran-turismo-4/gt4_mits0017"
        overlay = {**published, enlarged: {**published.get(enlarged, {}), "length_m": 9.0}}
        self.assertEqual(
            add_gt4_overhangs(cars, profiles, bulk, overlay, receipt)[enlarged], "active dimensions disagree"
        )
        self.assertNotIn("front_overhang_fraction", profiles[enlarged])
        self.assertNotIn("front_overhang_source", profiles[enlarged])
        renamed = deepcopy(receipt)
        renamed["cars"]["gran-turismo-4/gt4_mits0017"]["code"] = "mits0015"
        with self.assertRaisesRegex(ValueError, "identity differs"):
            add_gt4_overhangs(cars, profiles, bulk, published, renamed)
        self.assertEqual(code_for({"code":"GT4_AC__0014", "id":"gran-turismo-4/gt4_ac_0014"}), "ac__0014")


if __name__ == "__main__":
    unittest.main()

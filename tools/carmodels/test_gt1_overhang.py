import json
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from gt1_overhang import active_dimensions, compatible, read_geometry

ROOT = Path(__file__).resolve().parents[2]


class BodyGeometryTests(unittest.TestCase):
    def test_nose_sign_units_and_active_lod_faces(self):
        lod = {"vertices": [(0, 0, -2.25), (0, 0, 1.75), (0, 0, -9)],
               "scale": 18, "faces": [{"vertices": [0, 1]}]}
        source = {"wheels": [(0, 0, z, 0) for z in (4500, 4500, -4500, -4500)], "lods": [lod]}
        with patch.dict(sys.modules, {"gt_model": SimpleNamespace(parse_car=lambda _: source)}):
            geometry = read_geometry(b"original body")
            self.assertEqual(geometry["length_m"], 4.0)
            self.assertEqual(geometry["wheelbase_m"], 9000 / 4096)
            self.assertGreater(geometry["front_m"], geometry["rear_m"])
            self.assertEqual(geometry["lod_endpoints_m"], [(2.25, -1.75)])
            source["wheels"][1] = (0, 0, 4499, 0)
            with self.assertRaisesRegex(ValueError, "wheel anchors"):
                read_geometry(b"original body")

    def test_active_layers_and_closure_are_separate(self):
        car = {"length_m": 4.5}
        source = {"length_m": 4.5, "wheelbase_m": 2.5}
        self.assertEqual(active_dimensions(car, source, {"wheelbase_m": 2.53},
                                           {"estimated": {"length_m": 4.47}, "length_m": 4.48}),
                         (4.48, 2.53))
        self.assertTrue(compatible(4.52, 2.53, source))
        # Both individual discrepancies pass, while total-overhang discrepancy does not.
        self.assertFalse(compatible(4.54, 2.46, source))
        self.assertFalse(compatible(4.54, 2.46, source, 0.075))
        self.assertFalse(compatible(4.5, 4.6, source))

    def test_positive_and_ambiguous_controls(self):
        receipt = json.loads((ROOT / "evidence/vehicle-sources/gt1-overhang/comparison.json").read_text())
        self.assertEqual(receipt["fleet_bodies"], 339)
        self.assertEqual(receipt["day_night_agree"], 339)
        self.assertEqual(receipt["thresholds_mm"]["50"]["fleet_donor_rows"], 322)
        self.assertIn("ccrcr", receipt["thresholds_mm"]["50"]["identity_negative_geometry_gate_pass_ids"])
        self.assertFalse(receipt["panel"]["negative"]["ccrcr"]["identity_qualified"])
        self.assertIn("dvpgn", receipt["production_gate_rejections_mm"])
        self.assertIn("hinrn", receipt["production_gate_rejections_mm"])
        self.assertEqual(receipt["thresholds_mm"]["50"]["identity_negative_alias_approved"], 0)
        controls = receipt["panel"]["valid"]
        self.assertGreater(controls["ccrcn"]["original"]["front_m"], controls["ccrcn"]["original"]["rear_m"])
        self.assertLess(controls["cc67n"]["original"]["front_m"], controls["cc67n"]["original"]["rear_m"])


if __name__ == "__main__":
    unittest.main()

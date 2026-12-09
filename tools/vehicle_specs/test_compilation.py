"""Exercise conflicts and provenance at the boundary between source adapters and the game."""
import copy
import importlib.util
import unittest
from pathlib import Path

from compile_profiles import compile_profiles, unique_keys

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("vehicle_input_checks", ROOT / "scripts/verify-vehicle-inputs.py")
checks = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checks)


def fixture(width=1.8):
    return {"stock": {"source": "Test authority", "references": ["https://opendata.astra.admin.ch/test", "https://www.nissan-global.com/test"],
                      "width_m": width, "field_sources": {"width_m": "version-1"}}}


class CompileTests(unittest.TestCase):
    def build(self, *adapters, published=None):
        return compile_profiles([{"id": "stock"}], published or {}, adapters)

    def test_two_sources_for_one_field_retain_both_locators(self):
        row = self.build(("registry", fixture()), ("nissan", fixture()))["stock"]
        self.assertEqual(row["width_m"], 1.8)
        self.assertEqual(set(row["field_sources"]["width_m"]), {"registry", "nissan"})

    def test_invalid_sources_require_a_resolution(self):
        invalid = [
            ({"other": fixture()["stock"]}, {}),
            (fixture(float("nan")), {}),
            (fixture(1815), {}),
            (fixture(), {"stock": {"estimated": {"width_m": 1.9}}}),
            (fixture(), {"stock": {"width_m": 1.9}}),
        ]
        for field, value in [("field_sources", {}), ("references", []), ("references", ["https://example.org/file"]), ("power_kg", 270)]:
            row = fixture()
            row["stock"][field] = value
            invalid.append((row, {}))
        for rows, published in invalid:
            with self.subTest(rows=rows, published=published), self.assertRaises(ValueError):
                self.build(("registry", rows), published=published)
        with self.assertRaises(ValueError):
            self.build(("registry", fixture()), ("nissan", fixture(1.81)))
        with self.assertRaises(ValueError):
            unique_keys([("stock", 1), ("stock", 1)])

    def test_donor_and_direct_fields_have_independent_precedence(self):
        car = {"class": "stock", "length_m": 4.0, "width_m": 1.8}
        stock = {"gear_count": 4, "gears": [3.2, 2.1, 1.4, 1.0], "mass_kg": 1200.0,
                 "torque_curve": [[1000, 100], [2000, 200]]}
        bulk = {"gear_count": 5, "width_m": 1.86, "road_load": [10., 1., 0.3]}
        published = {"power_kw": 150.0, "mass_kg": 1250.0, "width_with_mirrors_m": 2.02}
        fields = checks.source_fields(car, {}, {}, stock, bulk, published, None)
        self.assertNotIn("gears", fields)
        self.assertNotIn("torque_curve", fields)
        self.assertEqual(fields["mass_kg"], (1250., "external"))
        self.assertEqual(fields["width_m"], (1.86, "qualified bulk"))
        self.assertEqual(fields["gear_count"], (5, "qualified bulk"))
        self.assertEqual(fields["visible_width_m"], (2.02, "external"))

    def test_distinguishes_shape_and_primitive_type(self):
        for a, b in [(1, True), (True, 1), ([[0, 2]], [[0, 2], [1, 2]]),
                     ({"samples": [2, 3]}, {"samples": [3, 2]}), (None, False)]:
            self.assertFalse(checks.same(a, b))
        original = {"road_load": [150., 1.2, 0.32]}
        self.assertTrue(checks.same(original, copy.deepcopy(original)))


if __name__ == "__main__":
    unittest.main()

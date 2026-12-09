"""Exercise conflicts and provenance at the boundary between source adapters and the game."""
import copy
import importlib.util
import unittest
from pathlib import Path

from check_federal_receipts import EVIDENCE, epa, read
from compile_profiles import check_engine, compile_profiles, unique_keys
from toyota.lineage import STEERING_FIELD
from toyota.lineage import replay as replay_toyota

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

    def test_explicit_transmission_replaces_donor_cvt(self):
        car = {"class": "stock", "length_m": 3.8, "width_m": 1.7}
        stock = {"cvt": {"min_ratio": 0.407, "max_ratio": 2.367}, "reverse_ratio": 4.226}
        for fixed in ({"gear_count": 4}, {"gears": [2.367]}, {"electric_drive": True, "gears": [2.367]}):
            fields = checks.source_fields(car, {}, {}, stock, {}, fixed, None)
            self.assertEqual(fields["cvt"], (None, "external"))
            self.assertNotIn("reverse_ratio", fields)
        updated = {"cvt": {"min_ratio": 0.427, "max_ratio": 2.561}, "gears": [2.561], "gear_count": 1}
        fields = checks.source_fields(car, {}, {}, stock, {}, updated, None)
        self.assertEqual(fields["cvt"], (updated["cvt"], "external"))
        self.assertEqual(fields["gears"], ([2.561], "external"))
        fields = checks.source_fields(car, {}, {}, stock, {}, {"gear_count": 1}, None)
        self.assertEqual(fields["cvt"], (stock["cvt"], "donor"))

    def test_combined_engine_ratings_must_be_attainable(self):
        physical = {"power_kw": 218, "power_rpm": 5500, "torque_nm": 454,
                    "torque_rpm": 2800, "redline_rpm": 6000}
        check_engine("example", physical)
        for bad in ({"power_kw": 671}, {"torque_rpm": 5400}, {"redline_rpm": 5000}):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                check_engine("example", {**physical, **bad})

    def test_federal_power_units_and_source_row_must_agree(self):
        decisions = read(EVIDENCE / "epa/qa.json")["decisions"]
        approved = read(EVIDENCE / "epa/accepted.json")
        ident = next(key for key, record in approved.items() if "power_kw" in record)
        for field in ("units", "row"):
            modified = copy.deepcopy(approved)
            if field == "units":
                modified[ident]["power_kw"] *= 0.98632  # substituting metric horsepower
            else:
                modified[ident]["field_sources"]["power_kw"] += " from another configuration"
            with self.subTest(field=field), self.assertRaises(ValueError):
                epa(modified, decisions)

    def test_compiler_checks_engine_with_estimated_authored_fields(self):
        profile = {"source": "EPA", "references": ["https://www.epa.gov/test"],
                   "power_kw": 218, "field_sources": {"power_kw": "test vehicle"}}
        estimated = {"torque_nm": 50, "power_rpm": 5500, "torque_rpm": 2800, "redline_rpm": 5000}
        with self.assertRaises(ValueError):
            self.build(("epa", {"stock": profile}), published={"stock": {"estimated": estimated}})

    def test_manufacturer_values_match_receipt_value_units_and_url(self):
        actual = read(EVIDENCE / "oem-engine/accepted.json")
        original = next(record for record in actual.values() if record["torque_nm"] == 454)
        for key, value in (("value", 455), ("unit", "lb-ft"), ("source_url", "https://example.com/")):
            record = copy.deepcopy(original)
            record["field_sources"]["torque_nm"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.build(("oem-engine", {"stock": record}))

    def test_toyota_steering_is_tied_to_exact_grade_replay(self):
        original = read(EVIDENCE / "toyota/accepted.json")
        catalog = read(ROOT / "assets/cars/catalog.json")["cars"]
        published = read(ROOT / "assets/vehicle_specs.json")
        expected, _ = replay_toyota(
            catalog, read(EVIDENCE / "toyota/receipt.json"), read(ROOT / "assets/gt_stock.json"), published,
            read(EVIDENCE / "toyota/steering-controls.json")["same_market_period_radius_checks"],
        )
        ident = next(key for key, row in original.items() if STEERING_FIELD in row)
        compile_profiles(catalog, published, [("toyota", original)], expected)
        for alteration in ("lock", "unit", "radius", "basis", "source", "missing"):
            rows = copy.deepcopy(original)
            row = rows[ident]
            receipt = row["field_sources"][STEERING_FIELD]
            if alteration == "lock":
                row[STEERING_FIELD] += 0.001
                receipt["value"] = row[STEERING_FIELD]
            elif alteration == "unit":
                receipt["unit"] = "deg"
            elif alteration == "radius":
                receipt["inputs"][0]["outer_tire_center_radius_m"] += 0.1
            elif alteration == "basis":
                receipt["radius_basis"] = "outer body envelope"
            elif alteration == "source":
                receipt["inputs"][0]["url"] = "https://toyota.jp/ucar/wrong-grade/"
            else:
                rows.pop(ident)
            with self.subTest(alteration=alteration), self.assertRaises(ValueError):
                compile_profiles(catalog, published, [("toyota", rows)], expected)
        with self.assertRaises(ValueError):
            compile_profiles(catalog, published, [("nissan", {ident: original[ident]})], expected)


if __name__ == "__main__":
    unittest.main()

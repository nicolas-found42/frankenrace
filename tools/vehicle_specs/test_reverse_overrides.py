"""Verify exact-grade reverse-only authored source records."""

import json
import unittest
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/gt4-stock-reverse/controls.json"


class ReverseOverrideTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profiles = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
        cls.stock = json.loads((ROOT / "assets/gt_stock.json").read_text())
        cls.evidence = json.loads(EVIDENCE.read_text())

    def test_original_controls_preserve_duplicate_source_structure(self):
        controls = self.evidence["original_cohort"]["controls"]
        exact = [
            row
            for row in controls.values()
            if row["raw_ratio"] == row["factory_reverse"]
        ]
        source_sets = Counter(tuple(sorted(row["references"])) for row in exact)
        self.assertEqual(len(controls), 18)
        self.assertEqual(len(exact), 17)
        self.assertEqual(len(source_sets), 13)
        self.assertEqual(sorted(source_sets.values()).count(2), 4)

    def test_trueno_replaces_decimal_discrepancy_without_replacing_gearset(self):
        ident = "gran-turismo-4/gt4_toyt0017"
        source = self.evidence["additional_controls"][ident]
        profile = self.profiles[ident]
        donor = self.stock[ident]
        self.assertEqual(source["raw_reverse_s16"], 325)
        self.assertEqual(profile["reverse_ratio"], 3.25)
        self.assertEqual(donor["gear_count"], 6)
        self.assertAlmostEqual(donor["final_drive"], 4.529)
        self.assertNotIn("gears", profile)
        self.assertNotIn("final_drive", profile)
        self.assertEqual(
            profile["field_sources"]["reverse_ratio"]["source_url"],
            source["source_url"],
        )

    def test_audi_reverse_preserves_two_output_dsg_reduction(self):
        ident = "gran-turismo-4/gt4_audi0004"
        source = self.evidence["additional_controls"][ident]
        profile = self.profiles[ident]
        donor = self.stock[ident]
        self.assertEqual(profile["reverse_ratio"], 3.857)
        self.assertEqual(profile["gear_count"], donor["gear_count"])
        self.assertNotIn("gears", profile)
        self.assertNotIn("final_drive", profile)
        self.assertNotIn("gearset_reduction", profile)
        self.assertEqual(
            profile["field_sources"]["reverse_ratio"]["source_url"],
            source["source_url"],
        )
        runtime = source["observed_runtime"]
        self.assertEqual(
            runtime["gearset_reduction"], {"layout": "upper_gears", "ratio": 3.6}
        )
        self.assertAlmostEqual(
            runtime["reverse_ratio"] * runtime["gearset_reduction"]["ratio"], 13.8852
        )


if __name__ == "__main__":
    unittest.main()

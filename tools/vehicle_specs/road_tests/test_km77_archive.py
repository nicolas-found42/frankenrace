"""Exercise source identity and measurement admission without network data."""

import unittest
from copy import deepcopy

from km77_archive import EVIDENCE, ROOT, check_accepted, read_json, supplemental

BMW = "gran-turismo-4/gt4_bmw_0002"


class Km77QualificationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.evidence = read_json(EVIDENCE / "source-panel.json")
        cls.catalog = {
            car["id"]: car
            for car in read_json(ROOT / "assets/cars/catalog.json")["cars"]
        }
        cls.authored = read_json(ROOT / "assets/vehicle_specs.json")
        cls.donor = read_json(ROOT / "assets/gt_stock.json")
        cls.approvals = read_json(EVIDENCE.parent / "registry/projection.json")[
            "qualified_european_approval_families"
        ]

    def admit(self, evidence):
        return supplemental(
            evidence, self.catalog, self.authored, self.donor, self.approvals
        )

    def test_offline_accepted_panels(self):
        values = check_accepted(None, False)
        self.assertEqual(values, read_json(EVIDENCE / "accepted.json"))
        metric = {
            item["metric"] for row in values["panels"] for item in row["endpoints"]
        }
        self.assertNotIn("60–0 km/h", metric)
        self.assertNotIn("0–100 km/h", metric)

    def test_reject_adjacent_model_year(self):
        evidence = deepcopy(self.evidence)
        evidence["bindings"][BMW]["model_year"] = 2007
        with self.assertRaisesRegex(ValueError, "identity differs"):
            self.admit(evidence)

    def test_reject_comparator_only_column(self):
        evidence = deepcopy(self.evidence)
        owner = evidence["bindings"][BMW]["publisher_path"]
        evidence["variants"][owner]["own_column_confirmed"] = False
        with self.assertRaisesRegex(ValueError, "directly attributable"):
            self.admit(evidence)

    def test_reject_another_trim_under_same_year_and_make(self):
        evidence = deepcopy(self.evidence)
        evidence["bindings"][BMW]["publisher_path"] = evidence["bindings"][
            "gran-turismo-4/gt4_bmw_0006"
        ]["publisher_path"]
        with self.assertRaisesRegex(ValueError, "locator, period, or unique owner"):
            self.admit(evidence)

    def test_reject_implausible_publisher_distance(self):
        evidence = deepcopy(self.evidence)
        owner = evidence["bindings"][BMW]["publisher_path"]
        evidence["variants"][owner]["metrics"]["braking_120_0_kmh_m"] = 14
        with self.assertRaisesRegex(ValueError, "invalid braking"):
            self.admit(evidence)

    def test_reject_recovery_faster_than_best_gear(self):
        evidence = deepcopy(self.evidence)
        owner = evidence["bindings"][BMW]["publisher_path"]
        evidence["variants"][owner]["metrics"]["recovery_from_gear4_80_120_kmh_s"] = 2.3
        with self.assertRaisesRegex(ValueError, "faster than optimized time"):
            self.admit(evidence)


if __name__ == "__main__":
    unittest.main()

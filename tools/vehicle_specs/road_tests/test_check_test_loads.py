"""Exercise source assignment and loading checks without building the solver."""

import unittest
from copy import deepcopy

from check_test_loads import load_manifest, metric_values, total_kg, verify_load


class TestRoadTestLoads(unittest.TestCase):
    def setUp(self):
        self.case = next(c for c in load_manifest() if c["id"] == "rt-cadillac-xlr")
        self.baseline = {"operating_mass_kg": 1654.0}
        requested_mass = total_kg(self.case)
        reference = {
            "source": self.case["source"],
            "configuration": self.case["configuration"],
            "kind": "instrumented",
        }
        self.loaded = {
            "operating_mass_kg": requested_mass,
            "test_load": {
                "catalog_operating_mass_kg": self.baseline["operating_mass_kg"],
                "total_mass_kg": requested_mass,
                "catalog_front_fraction": 0.52,
                "applied_front_fraction": 0.48,
                "specified_front_fraction": 0.48,
            },
            "metrics": [
                {
                    "name": name,
                    "unit": expected["unit"],
                    "value": expected["value"] + 0.1,
                    "reference": {
                        **reference,
                        "value": expected["value"],
                        "source": "unrelated publisher",
                    },
                    "additional_references": [
                        {"reference": {**reference, "value": expected["value"]}}
                    ],
                }
                for name, expected in self.case["metrics"].items()
            ],
        }

    def test_xlr_enrolls_measured_panel_under_its_own_load(self):
        self.assertEqual(self.case["reported_total_lb"], 3840)
        self.assertEqual(self.case["front_fraction"], 0.48)
        self.assertEqual(
            {name: (metric["value"], metric["unit"]) for name, metric in self.case["metrics"].items()},
            {
                "0–30 mph": (2.1, "s"),
                "0–60 mph": (5.6, "s"),
                "0–100 mph": (13.3, "s"),
                "quarter-mile elapsed": (14.0, "s"),
                "quarter-mile final 66-ft average": (102.6, "mph"),
                "60–0 mph": (122.0, "ft"),
                "200-ft skidpad": (0.88, "g"),
            },
        )

    def test_exact_source_among_growing_enrollment(self):
        self.loaded["metrics"][0]["additional_references"].append(
            {
                "reference": {
                    "source": "new publisher",
                    "value": 190,
                    "kind": "instrumented",
                },
            }
        )
        self.loaded["metrics"].append(
            {"name": "new endpoint", "unit": "s", "value": 10}
        )
        actual = metric_values(self.case, self.loaded)
        self.assertEqual(actual.keys(), self.case["metrics"].keys())
        for metric in actual.values():
            self.assertAlmostEqual(metric["residual"], 0.1)
        verify_load(self.case, self.baseline, self.loaded, apply_split=True)

    def test_rejects_wrong_source_value_configuration_kind_and_unit(self):
        for field, value in (
            ("source", "other publisher"),
            ("kind", "manufacturer claim"),
            ("configuration", "different engine / gear"),
            ("value", 123),
        ):
            with self.subTest(field=field):
                report = deepcopy(self.loaded)
                report["metrics"][0]["additional_references"][0]["reference"][field] = (
                    value
                )
                with self.assertRaises(ValueError):
                    metric_values(self.case, report)
        self.loaded["metrics"][0]["unit"] = "m"
        with self.assertRaises(ValueError):
            metric_values(self.case, self.loaded)

    def test_rejects_duplicate_source(self):
        references = self.loaded["metrics"][0]["additional_references"]
        references.append(deepcopy(references[0]))
        with self.assertRaises(ValueError):
            metric_values(self.case, self.loaded)

    def test_rejects_wrong_total_and_axle(self):
        self.loaded["operating_mass_kg"] += 1
        with self.assertRaises(ValueError):
            verify_load(self.case, self.baseline, self.loaded, apply_split=True)
        self.loaded["operating_mass_kg"] -= 1
        self.loaded["test_load"]["applied_front_fraction"] = 0.52
        with self.assertRaises(ValueError):
            verify_load(self.case, self.baseline, self.loaded, apply_split=True)

    def test_mass_override_does_not_require_positive_payload(self):
        self.baseline["operating_mass_kg"] = 2000.0
        self.loaded["test_load"].update(
            {
                "catalog_operating_mass_kg": 2000.0,
                "specified_front_fraction": None,
                "applied_front_fraction": 0.52,
            }
        )
        verify_load(self.case, self.baseline, self.loaded, apply_split=False)


if __name__ == "__main__":
    unittest.main()

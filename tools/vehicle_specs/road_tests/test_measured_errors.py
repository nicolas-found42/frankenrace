import runpy
import unittest
from pathlib import Path

EXPORT = runpy.run_path(str(Path(__file__).resolve().parents[3] / "scripts/summarize-vehicle-sweep.py"))


class MeasuredErrorsTest(unittest.TestCase):
    def test_repeated_assets_do_not_outweigh_an_independent_measurement(self):
        def case(identifier, delta, scope="same_configuration", role="independent_measurement"):
            return {"car_id": identifier, "delta": delta, "match_scope": scope, "comparison_role": role}

        def observation(*cases):
            return {"metric": "0–60 mph", "unit": "s", "comparisons": cases}

        groups = EXPORT["measured_errors"]([
            observation(case("a", 2.0), case("b", -4.0), case("c", 7.0, scope="market_proxy")),
            observation(case("a", 1.0)),
            observation(case("a", 9.0, role="calibration_target"), case("b", None)),
        ])
        exact = groups["same_configuration"]["0–60 mph"]
        self.assertEqual(exact["published_observations"], 2)
        self.assertEqual(exact["asset_comparisons"], 3)
        self.assertEqual(exact["catalog_ids"], 2)
        self.assertEqual(exact["mean_absolute_error"], 2.0)
        self.assertEqual(exact["mean_signed_error"], 0.0)
        self.assertEqual(exact["largest_asset_absolute_error"], 4.0)
        self.assertEqual(groups["market_proxy"]["0–60 mph"]["mean_absolute_error"], 7.0)

    def test_sensitivity_runs_cannot_replace_canonical_fleet_results(self):
        catalog = {"total_cars": 1, "cars": [{"id": "a"}]}
        for changes in [
            {"added_payload_kg": 111},
            {"lateral_mu_override": 1.4},
            {"skidpad_start": "tangent"},
        ]:
            with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, "canonical fleet"):
                list(EXPORT["sweep_rows"](catalog, [{"car_id": "a", **changes}]))

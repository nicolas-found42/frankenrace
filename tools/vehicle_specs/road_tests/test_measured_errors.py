import runpy
import unittest
from pathlib import Path

EXPORT = runpy.run_path(str(Path(__file__).resolve().parents[3] / "scripts/summarize-vehicle-sweep.py"))


class MeasuredErrorsTest(unittest.TestCase):
    def test_engine_method_selection_only_excludes_the_observation_actually_used(self):
        report = {"car_id": "gran-turismo/gt_simulation_dvpgn", "physical_profile": "GT1 stock"}
        mt = "https://www.motortrend.com/reviews/1997-dodge-viper-gts"
        cd = "https://www.caranddriver.com/reviews/a35728264/1997-dodge-viper-gts-vs-porsche-911-turbo-s-vs-acura-nsx-t-comparison-test/"
        for metric, unit, value, source, role in [
            ("0–60 mph", "s", 4.0, mt, "model_selection_control"),
            ("0–60 mph", "s", 4.0, cd, "independent_measurement"),
            ("quarter-mile final 66-ft average", "mph", 119.3, mt, "independent_measurement"),
        ]:
            with self.subTest(metric=metric, source=source):
                observation = {"kind": "instrumented", "model_match": "representative trim for asset",
                               "configuration": "1997 US GTS coupe", "published": "1997",
                               "protocol": "period test", "source": source, "value": value}
                _, result = EXPORT["reference_match"](
                    report, {"name": metric, "unit": unit, "value": value}, 0,
                    {"reference": observation, "delta": 0},
                )
                self.assertEqual(result["comparison_role"], role)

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
            {"test_load": {"total_mass_kg": 1741.793, "applied_front_fraction": 0.48}},
            {"lateral_mu_override": 1.4},
            {"skidpad_start": "tangent"},
        ]:
            with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, "canonical fleet"):
                list(EXPORT["sweep_rows"](catalog, [{"car_id": "a", **changes}]))

import csv
import json
import runpy
import unittest
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory

EXPORT = runpy.run_path(str(Path(__file__).resolve().parents[3] / "scripts/summarize-vehicle-sweep.py"))
AUDIT = runpy.run_path(str(Path(__file__).resolve().parents[3] / "scripts/audit-vehicle-specs.py"))


class MeasuredErrorsTest(unittest.TestCase):
    def test_catalog_lookup_keeps_every_original_comparison_with_its_vehicle(self):
        root = Path(__file__).resolve().parents[3]
        cars = json.loads((root / "assets/cars/catalog.json").read_text())["cars"]
        lookup = AUDIT["performance_evidence"]({car["id"] for car in cars})
        report = json.loads((root / "evidence/vehicle-performance-validation.json").read_text())
        vehicles = lookup["vehicles"]
        self.assertEqual(lookup["simulation_protocols"], report["simulation_protocols"])
        self.assertEqual(sum(not v["published_comparisons"] for v in vehicles.values()),
                         report["catalog_ids_without_references"])
        seen = 0
        for observation in report["observations"]:
            source = {k: v for k, v in observation.items() if k != "comparisons"}
            for case in observation["comparisons"]:
                self.assertIn(source | case, vehicles[case["car_id"]]["published_comparisons"])
                seen += 1
        self.assertEqual(seen, sum(len(v["published_comparisons"]) for v in vehicles.values()))

    def test_shared_road_tests_requires_one_measurement_exact_match_and_common_protocol(self):
        def case(identifier, value, scope="same_configuration", role="independent_measurement", protocol=0):
            return {
                "car_id": identifier,
                "simulation_protocol": protocol,
                "comparison_role": role,
                "match_scope": scope,
                "simulated_value": value,
                "delta": value - 170.0 if value is not None else None,
            }

        observation = {
            "metric": "70–0 mph",
            "unit": "ft",
            "reference_kind": "instrumented",
            "published_value": 170.0,
            "configuration": "Exact model, manual",
            "published": "Original publication",
            "source": "https://example.org/comparison",
            "reference_protocol": "Standing stop",
        }
        a = case("a", 175.0)
        a_duplicate = case("a-alias", 176.0)
        b = case("b", 166.0)
        proxy = case("proxy", 144.0, scope="market_proxy")
        partial = case("partial", 146.0, scope="same_road_model_donor_inputs")
        calibrated = case("cal", 170.0, role="calibration_target")
        selected = case("selected", 170.0, role="model_selection_control")
        unreached = case("unreached", None)
        crossed = case("crossed", 140.0, protocol=1)
        report = {
            "dt_s_counts": {"0.008333333333333333": 9},
            "simulation_protocols": ["Standing stop", "Moving start"],
            "observations": [
                observation | {"comparisons": [b, proxy, a, partial, calibrated, selected, unreached, crossed]},
                observation | {"comparisons": [a, crossed], "configuration": "Other body"},
                observation | {"comparisons": [a, a_duplicate], "configuration": "Only one game"},
                observation | {"comparisons": [a, b], "reference_kind": "manufacturer claim"},
                observation | {"comparisons": [a], "configuration": "Only a left specimen"},
                observation | {"comparisons": [b], "configuration": "Only a right specimen"},
            ],
        }
        games = {"a": "A", "a-alias": "A", "b": "B", "proxy": "C", "partial": "D",
                 "cal": "E", "selected": "F", "unreached": "G", "crossed": "H"}
        lookup = AUDIT["shared_road_tests"]
        result = lookup(report, games)
        group, = result["shared_road_tests"]
        self.assertEqual(group["configuration"], "Exact model, manual")
        self.assertEqual(group["source"], observation["source"])
        self.assertEqual(group["published_value"], 170.0)
        self.assertEqual(group["unit"], "ft")
        self.assertEqual(group["simulation_protocol"], 0)
        self.assertEqual(group["simulated_spread"], 9.0)
        self.assertEqual([(c["car_id"], c["signed_residual"]) for c in group["comparisons"]],
                         [("a", 5.0), ("b", -4.0)])
        self.assertEqual([(c["car_id"], c["comparison_role"], c["match_scope"])
                          for c in group["excluded_comparisons"]],
                         [("cal", "calibration_target", "same_configuration"),
                          ("partial", "independent_measurement", "same_road_model_donor_inputs"),
                          ("proxy", "independent_measurement", "market_proxy"),
                          ("selected", "model_selection_control", "same_configuration"),
                          ("unreached", "independent_measurement", "same_configuration")])
        self.assertEqual(lookup(report, games, "a"), result)
        self.assertEqual(lookup(report, games, "proxy")["shared_road_tests"], [])
        with self.assertRaisesRegex(ValueError, "one timestep"):
            lookup(report | {"dt_s_counts": {"0.008333333333333333": 5, "0.004166666666666667": 4}}, games)

    def test_unmapped_configuration_and_evidence_labels_are_reported(self):
        report = {"car_id": "test-car", "physical_profile": "test profile"}
        metric = {"name": "0–60 mph", "unit": "s", "value": 5.0}
        observation = {
            "kind": "instrumented", "model_match": "exact model year, trim and transmission",
            "configuration": "test car", "published": "2004", "protocol": "standing start",
            "source": "test publication", "value": 5.0,
        }
        for field, error in [("model_match", "configuration scope"), ("kind", "evidence kind")]:
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, error):
                EXPORT["reference_match"](report, metric, 0, {
                    "reference": observation | {field: "unrecognized"}, "delta": 0.0,
                })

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

    def test_supplemental_article_counts_distinct_specimens_once_each(self):
        def run(car_id, configuration, time, test_id="magazine:article"):
            reference = {
                "source_test_id": test_id, "source_metric": "0–60 mph", "source_region": "US",
                "transmission": "manual", "test_model_year": 2005, "test_gear_count": 5,
                "match_scope": "same_configuration", "source_timing": "unspecified",
                "independent": True, "kind": "instrumented", "model_match": "synthetic",
                "configuration": configuration, "published": "synthetic comparison",
                "protocol": "synthetic", "source": "https://example.org/compare", "value": time,
            }
            return {
                "car_id": car_id, "physical_profile": "test profile", "dt_s": 1 / 120,
                "protocol": "standing start", "top_speed": {"stop": "stable_window"},
                "metrics": [{"name": "0–60 mph", "unit": "s", "value": 6.0,
                             "reference": reference, "delta": 6.0 - time}],
            }

        for other_id in ("magazine:article", "magazine:other-specimen"):
            reports = [run("a", "specimen A", 5.0), run("b", "specimen A", 5.0),
                       run("c", "specimen B", 7.0, other_id)]
            report = EXPORT["reference_report"](reports)
            self.assertEqual(report["sources"], 1)
            self.assertEqual(report["published_observations"], 2)
            self.assertEqual([len(row["comparisons"]) for row in report["observations"]], [2, 1])
        reports[1]["metrics"][0]["reference"]["value"] = 5.5
        reports[1]["metrics"][0]["delta"] = 0.5
        with self.assertRaisesRegex(ValueError, "inconsistent published observation"):
            EXPORT["reference_report"](reports)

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


class FleetReplayTest(unittest.TestCase):
    def setUp(self):
        self.report = {
            "schema": 1,
            "catalog_ids": 2,
            "metrics": {"0–60 mph": {"unit": "s", "with_reference": 1}},
            "observations": [{
                "metric": "0–60 mph",
                "unit": "s",
                "source": "published test",
                "published_value": 5.0,
                "comparisons": [
                    {"car_id": "a", "match_scope": "same_configuration",
                     "comparison_role": "independent_measurement", "simulated_value": 5.5, "delta": 0.5},
                    {"car_id": "b", "match_scope": "market_proxy",
                     "comparison_role": "independent_measurement", "simulated_value": None, "delta": None},
                ],
            }],
            "independent_errors_by_match_scope": {
                "same_configuration": {"0–60 mph": {"unit": "s", "mean_signed_error": 0.5}},
            },
        }

    def test_roundoff_only_on_simulated_report_fields(self):
        replay = deepcopy(self.report)
        replay["observations"][0]["comparisons"][0]["simulated_value"] += 5e-9
        replay["observations"][0]["comparisons"][0]["delta"] += 5e-9
        replay["independent_errors_by_match_scope"]["same_configuration"]["0–60 mph"]["mean_signed_error"] += 5e-9
        EXPORT["check_report"](replay, self.report)
        replay["observations"][0]["published_value"] += 5e-9
        with self.assertRaisesRegex(ValueError, "published_value"):
            EXPORT["check_report"](replay, self.report)

    def test_rejects_wider_report_drift_and_changes_to_published_metadata(self):
        for field, value in (("source", "different article"), ("unit", "ms")):
            replay = deepcopy(self.report)
            replay["observations"][0][field] = value
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, field):
                EXPORT["check_report"](replay, self.report)

        for field, value in (
            ("match_scope", "market_proxy"),
            ("comparison_role", "calibration_target"),
            ("car_id", "stale id"),
            ("simulated_value", 5.5 + 2e-8),
            ("delta", -0.5),
        ):
            replay = deepcopy(self.report)
            replay["observations"][0]["comparisons"][0][field] = value
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, field):
                EXPORT["check_report"](replay, self.report)

        replay = deepcopy(self.report)
        replay["observations"][0]["comparisons"][1]["simulated_value"] = 5.0
        with self.assertRaisesRegex(ValueError, "simulated_value"):
            EXPORT["check_report"](replay, self.report)
        replay["observations"].clear()
        with self.assertRaisesRegex(ValueError, "observations"):
            EXPORT["check_report"](replay, self.report)

    def test_sign_and_zero_transitions_fail_even_within_tolerance(self):
        self.assertFalse(EXPORT["simulated_value_matches"](-1e-10, 1e-10))
        self.assertFalse(EXPORT["simulated_value_matches"](0.0, 1e-10))
        self.assertFalse(EXPORT["simulated_value_matches"](-0.0, 0.0))
        self.assertFalse(EXPORT["simulated_value_matches"](float("nan"), float("nan")))

    def test_csv_preserves_catalog_order_and_missing_values(self):
        columns = EXPORT["COLUMNS"]
        row = dict.fromkeys(columns)
        row.update(car_id="a", car_name="Car A", asset_source="game", physical_profile="stock",
                   dt_s=1 / 120, terminal_stop_reason="time_limit", zero_to_60_mph_s=6.0)
        other = row | {"car_id": "b", "car_name": "Car B"}
        expected = row | {"zero_to_60_mph_s": 6.0 + 5e-9}
        with TemporaryDirectory() as directory:
            path = Path(directory) / "performance.csv"
            with path.open("w", encoding="utf-8", newline="") as file:
                writer = csv.DictWriter(file, fieldnames=columns)
                writer.writeheader()
                writer.writerows([expected, other])
            EXPORT["check_csv"](path, [row, other])
            for altered, error in (
                ([other, row], "car_id"),
                ([row], "surplus"),
                ([row | {"terminal_speed_mph": 100.0}, other], "terminal_speed_mph"),
                ([row | {"terminal_stop_reason": "stable_window"}, other], "terminal_stop_reason"),
                ([row | {"zero_to_60_mph_s": 6.0 + 2e-8}, other], "zero_to_60_mph_s"),
            ):
                with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                    EXPORT["check_csv"](path, altered)

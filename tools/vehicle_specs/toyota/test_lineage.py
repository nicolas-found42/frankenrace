import csv
import json
import unittest
from copy import deepcopy

from lineage import (
    EVIDENCE,
    ROOT,
    detail_fields,
    matches_detail,
    replay,
    steering_fields,
    steering_geometry,
)


class ToyotaLineageTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cars = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
        cls.stock = json.loads((ROOT / "assets/gt_stock.json").read_text())
        cls.authored = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
        cls.receipts = json.loads((EVIDENCE / "receipt.json").read_text())
        cls.controls = json.loads((EVIDENCE / "steering-controls.json").read_text())[
            "same_market_period_radius_checks"
        ]
        cls.accepted, cls.audit = replay(
            cls.cars, cls.receipts, cls.stock, cls.authored, cls.controls
        )
        cls.voltz = "gran-turismo-4/gt4_toyt0050"
        cls.ist = "gran-turismo-4/gt4_toyt0024"
        cls.caldina = "gran-turismo-4/gt4_toyt0054"
        cls.prius = "gran-turismo-4/gt4_toyt0008"

    def test_replay_matches_checked_output(self):
        self.assertEqual(
            self.accepted, json.loads((EVIDENCE / "accepted.json").read_text())
        )
        self.assertEqual(self.audit, json.loads((EVIDENCE / "qa.json").read_text()))
        self.assertEqual(
            set(self.accepted), {self.voltz, self.ist, self.caldina, self.prius}
        )
        self.assertEqual(self.audit["catalog_rows"], 60)

    def test_body_and_ratios_and_donor_curves(self):
        for ident, kg, reverse in (
            (self.ist, 1020, 2.343),
            (self.voltz, 1250, 3.272),
            (self.caldina, 1480, 3.141),
        ):
            overlay = self.accepted[ident]
            self.assertEqual(overlay["mass_kg"], kg)
            self.assertEqual(overlay["reverse_ratio"], reverse)
            for field in (
                "power_kw",
                "power_rpm",
                "front_track_m",
                "rear_track_m",
                "final_drive",
            ):
                self.assertNotIn(field, overlay)
            self.assertEqual(
                self.audit["decisions"][ident]["grade_detail_identity"], "matched"
            )

    def test_identity_uses_independent_axle_and_not_candidate_metrics(self):
        stock = deepcopy(self.stock)
        stock[self.voltz].update(
            length_m=1.5, width_m=1.0, wheelbase_m=1.1, mass_kg=1320, power_kw=92
        )
        accepted, _ = replay(
            self.cars, self.receipts, stock, self.authored, self.controls
        )
        self.assertEqual(accepted[self.voltz], self.accepted[self.voltz])

    def test_wrong_year_and_race_livery_are_excluded(self):
        cars = [
            dict(car, year="2003") if car["id"] == self.voltz else car
            for car in self.cars
        ]
        accepted, _ = replay(
            cars, self.receipts, self.stock, self.authored, self.controls
        )
        self.assertNotIn(self.voltz, accepted)
        self.assertEqual(
            self.audit["decisions"]["gran-turismo-4/gt4_toyt0042"]["status"],
            "race_concept_or_modified",
        )

    def test_competing_drives_abstain_on_conflicting_mass(self):
        stock = deepcopy(self.stock)
        stock[self.ist]["front_drive_fraction_estimated"] = True
        accepted, audit = replay(
            self.cars, self.receipts, stock, self.authored, self.controls
        )
        self.assertEqual(
            set(audit["decisions"][self.ist]["selected_stock_drive"]), {"front", "awd"}
        )
        self.assertNotIn("mass_kg", accepted[self.ist])
        self.assertEqual(accepted[self.ist]["reverse_ratio"], 2.343)

    def test_detail_requires_matching_title_type_year_drive_gearbox_and_body(self):
        row = self.audit["decisions"][self.voltz]["retail_configurations"][0]
        page = self.receipts["retail_detail_pages"][row["url"]]
        self.assertTrue(matches_detail(row, page))
        for field, mismatch in (
            ("grade", "Z"),
            ("type", "UA-ZZE138"),
            ("month", "200308"),
            ("drive", "4WD"),
            ("transmission", "6速マニュアル"),
            ("doors", "3ドア"),
        ):
            with self.subTest(field=field):
                self.assertFalse(matches_detail(row, dict(page, **{field: mismatch})))
        self.assertNotIn(
            "reverse_ratio", detail_fields([page, dict(page, reverse_ratio="3.111")])
        )

    def test_later_same_grade_and_uncovered_chassis_hold(self):
        receipts = deepcopy(self.receipts)
        rows = receipts["grade_registries"]["Voltz"]["rows"]
        chosen = next(row for row in rows if row["type"] == "UA-ZZE136")
        rows.append(dict(chosen, month="200212"))
        accepted, audit = replay(
            self.cars, receipts, self.stock, self.authored, self.controls
        )
        self.assertNotIn(self.voltz, accepted)
        self.assertEqual(
            audit["decisions"][self.voltz]["status"],
            "same_grade_later_release_uncovered",
        )
        rows.pop()
        rows.append(dict(chosen, type="UA-ZZE999"))
        accepted, audit = replay(
            self.cars, receipts, self.stock, self.authored, self.controls
        )
        self.assertNotIn(self.voltz, accepted)
        self.assertEqual(
            audit["decisions"][self.voltz]["status"],
            "representative_lineage_columns_do_not_cover_retail_types",
        )

    def test_same_chassis_package_cannot_stand_in_for_named_grade(self):
        receipts = deepcopy(self.receipts)
        columns = receipts["detail_pages"]["60000430"]["columns"]
        columns[0]["Grade"] += "_Package"
        accepted, _ = replay(
            self.cars, receipts, self.stock, self.authored, self.controls
        )
        self.assertNotIn(self.voltz, accepted)

    def test_steering_abstains_for_rear_steer_and_unsupported_geometry(self):
        row = self.audit["decisions"][self.voltz]["retail_configurations"][0]
        detail = self.receipts["retail_detail_pages"][row["url"]]
        vol = next(car for car in self.cars if car["id"] == self.voltz)
        self.assertEqual(
            steering_fields(vol, [dict(detail, rear_steering_mentioned=True)], 2.6), []
        )
        self.assertEqual(
            steering_fields(dict(vol, name="Voltz 4WS"), [detail], 2.6), []
        )
        self.assertEqual(steering_fields(vol, [detail], 2.601), [])
        self.assertIsNone(steering_geometry(2.5, 2.6, 1.5, 1.5))
        self.assertIsNone(steering_geometry(5.4, 2.6, 1.5, 4.0))
        self.assertNotIn("steering_lock_rad", self.accepted[self.caldina])
        self.assertEqual(
            self.audit["decisions"][self.caldina]["steering_abstention"],
            "conflicting_same_launch_grade_radius",
        )

    def test_runtime_circles_use_accepted_full_lock_in_both_directions(self):
        with (EVIDENCE / "steering-runtime.csv").open() as handle:
            runtime = list(csv.DictReader(handle))
        locks = {
            ident for ident, row in self.accepted.items() if "steering_lock_rad" in row
        }
        self.assertEqual({row["catalog_id"] for row in runtime}, locks)
        self.assertEqual(len(runtime), len(locks) * 8)
        cases = {
            (row["catalog_id"], row["hz"], row["direction"], row["mode"]): row
            for row in runtime
        }
        for ident in locks:
            radius = self.audit["decisions"][ident]["steering_geometry"][0][
                "outer_tire_center_radius_m"
            ]
            expected_lock = self.accepted[ident]["steering_lock_rad"]
            for hz in ("120", "240"):
                for direction in ("left", "right"):
                    actual = cases[(ident, hz, direction, "active")]
                    baseline = cases[(ident, hz, direction, "baseline")]
                    self.assertAlmostEqual(
                        float(actual["virtual_lock_rad"]), expected_lock, places=9
                    )
                    self.assertAlmostEqual(
                        float(actual["ideal_outer_m"]), radius, places=6
                    )
                    self.assertLess(abs(float(actual["actual_outer_m"]) - radius), 0.03)
                    self.assertGreater(float(baseline["actual_outer_m"]) - radius, 0.5)


if __name__ == "__main__":
    unittest.main()

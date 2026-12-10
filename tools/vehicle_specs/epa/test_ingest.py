import json
import unittest
from pathlib import Path

from ingest import (
    ROOT,
    accepted_profile,
    asset_family_check,
    build,
    existing_asset_check,
    family_consensus,
    rate_stock_fields,
    read_inputs,
    stock_profiles,
    strict_identity,
    target_tuple,
    to_si,
)


class EpaAuditTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        here = Path(__file__).resolve().parent
        cls.anchors = json.loads((here / "anchors.json").read_text())
        known = json.loads((here / "known-road-load.json").read_text())
        catalog = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
        existing = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
        stock = stock_profiles(ROOT / "assets" / name for name in ("gt_stock.json", "additional_stock.json"))
        cls.rows = read_inputs()
        cls.accepted, cls.discovery, cls.audit = build(cls.rows, catalog, cls.anchors, known, {}, existing, stock)
        cls.decisions = cls.audit["decisions"]

    def test_source_coverage_and_review_funnel(self):
        self.assertEqual(len(self.discovery), 1262)
        self.assertEqual(len(self.rows), 52865)
        self.assertEqual(sum(target_tuple(row) is not None for row in self.rows), 21007)
        self.assertTrue(all(target_tuple(row) is None for row in self.rows if row["year"] < 1998))
        self.assertEqual(len(self.accepted), 11)
        self.assertEqual(self.audit["existing_asset_qualification"]["automatically_accepted"], [])
        self.assertEqual(self.audit["existing_asset_qualification"]["reviewed_exact_year_target_leads"], 124)

    def test_manual_automatic_mismatch(self):
        ident = "gran-turismo-4/gt4_acra0012"
        row = self.decisions[ident]["strict_rows"][0]
        for field, alternative in (("transmission", "L5"), ("rated_hp", 160), ("year", 2003),
                                   ("maker", "Acura"), ("model", "RSX Other"), ("drive", "R")):
            with self.subTest(field=field):
                self.assertFalse(strict_identity(dict(row, **{field: alternative}), self.anchors[ident]))

    def test_sport_supercharged_target_excludes_full_size_range_rover(self):
        sport = "midnight-club-los-angeles/mcla_vpd_lr_sport_08"
        full_size = "midnight-club-los-angeles/mcla_vpd_lr_hse_08"
        rows = self.decisions[sport]["strict_rows"]
        self.assertEqual({row["vehicle_id"] for row in rows}, {"07CP1064"})
        self.assertEqual({row["test_id"] for row in rows}, {"1072887", "1072888"})
        self.assertEqual({row["rated_hp"] for row in rows}, {390})
        self.assertEqual(self.accepted[sport]["road_load"], to_si(target_tuple(rows[0])))
        self.assertNotIn("power_kw", self.accepted[sport])
        self.assertNotIn(full_size, self.accepted)

    def test_eclipse_spyder_federal_rating_and_gearbox_control(self):
        ident = "midnight-club-los-angeles/mcla_vpd_mit_eclipse_09"
        rows = [row for row in self.rows if row["year"] == 2009 and row["model"] == "ECLIPSE SPYDER"
                and row["cubic_inches"] == 234]
        self.assertEqual({row["rated_hp"] for row in rows}, {260})
        self.assertEqual({(row["drive"], row["transmission"], row["vehicle_id"]) for row in rows},
                         {("F", "M6", "EB08-B832"), ("F", "L5", "EB08-B831")})
        self.assertEqual(len({target_tuple(row) for row in rows}), 2)
        self.assertNotIn(ident, self.accepted)

    def test_consensus_and_negative_controls(self):
        r8 = self.decisions["midnight-club-los-angeles/mcla_vp_aud_r8_08"]
        self.assertEqual(r8["status"], "candidate")
        self.assertEqual({row["transmission"] for row in r8["strict_rows"]}, {"M6", "L6"})
        self.assertEqual(len({target_tuple(row) for row in r8["strict_rows"]}), 1)
        for ident, status in (
            ("midnight-club-los-angeles/mcla_vpd_aud_s5_08", "conflicting_target_coefficients"),
            ("midnight-club-los-angeles/mcla_vp_aud_rs4_07", "conflicting_target_coefficients"),
            ("gran-turismo-4/gt4_chry0002", "no_exact_epa_configuration"),
            ("gran-turismo-4/gt4_acra0002", "missing_target_coefficients_in_configuration"),
            ("midnight-club-3-remix/mc3_vp_350z_04", "native_or_test_grade_unresolved"),
            ("midnight-club-los-angeles/mcla_vp_nsn_350z_06", "native_or_test_grade_unresolved"),
        ):
            self.assertEqual(self.decisions[ident]["status"], status, ident)
            self.assertNotIn(ident, self.accepted)

    def test_force_si_conversion(self):
        row = {"target_original_abc": ["41", "0.58", "0.0162"]}
        a, b, c = to_si(target_tuple(row))
        speed_mph = 60
        speed_mps = speed_mph * 0.44704
        force_lbf = 41 + 0.58 * speed_mph + 0.0162 * speed_mph**2
        self.assertAlmostEqual(a + b * speed_mps + c * speed_mps**2, force_lbf * 4.4482216152605)

    def test_complete_family_bound_and_missing_target(self):
        family = self.audit["existing_asset_family_bounds"]
        self.assertEqual(sum(family["status_counts"].values()), 124)
        self.assertEqual(family["observed_consensus_ids"], [])
        self.assertEqual(family["status_counts"]["observed_family_targets_conflict"], 10)
        z33 = self.audit["existing_asset_family_audit"]["midnight-club-3-remix/mc3_vp_350z_04"]
        self.assertEqual(z33, "estimated_identity_fields")
        vantage = self.decisions["midnight-club-los-angeles/mcla_vp_am_vantage_07"]
        self.assertEqual(vantage["all_discovered_family_rows_status"], "observed_family_consensus_unproven_coverage")
        self.assertEqual(vantage["status"], "native_or_test_grade_unresolved")
        rows = {"coupe": [{"target_original_abc": ["40", "0.60", "0.015"]}],
                "convertible": [{"target_original_abc": ["", "", ""]}]}
        self.assertEqual(family_consensus(rows, rows), "observed_family_target_incomplete")
        rows["convertible"] = [{"target_original_abc": ["41", "0.60", "0.015"]}]
        self.assertEqual(family_consensus(rows, rows), "observed_family_targets_conflict")

    def test_quoted_diagnostics_scope_estimates_without_qualifying_family(self):
        ident = "gran-turismo-4/gt4_acra0012"
        row = self.decisions[ident]["strict_rows"][0]
        grouped = {(row["year"], row["maker"], row["model"]): [row]}
        car = {"name": "Acura RSX Type-S '04", "year": "2004"}
        profile = {
            "references": ["oem-document"],
            "variant": "US 2004 Acura RSX Type-S",
            "notes": "2.0 liter, 200 hp, 6-speed manual",
            "front_drive_fraction": 1,
            "estimated": {"tire_radius_m": 0.3, "drag_area_m2": 0.66},
        }
        self.assertEqual(existing_asset_check(car, profile, grouped, grouped)["status"],
                         "printed_attributes_join_without_exact_grade_or_gearbox_proof")
        self.assertEqual(asset_family_check(car, profile, grouped, grouped),
                         "observed_family_consensus_unproven_coverage")
        for field in ("front_drive_fraction", "power_kw", "cvt", "gears", "unknown_estimate"):
            estimated = dict(profile, estimated={field: True})
            self.assertEqual(existing_asset_check(car, estimated, grouped, grouped)["status"],
                             "estimated_identity_fields")
            self.assertEqual(asset_family_check(car, estimated, grouped, grouped), "estimated_identity_fields")
        cvt = dict(row, transmission="C6")
        self.assertFalse(strict_identity(cvt, self.anchors[ident]))
        automatic = dict(profile, notes="2.0 liter, 200 hp, 6-speed automatic")
        grouped[next(iter(grouped))] = [cvt]
        self.assertEqual(existing_asset_check(car, automatic, grouped, grouped)["status"],
                         "no_printed_attribute_join")

    def test_stock_power_corrections_have_traceable_raw_ratings(self):
        power = self.audit["stock_field_qualification"]["power_kw"]
        self.assertEqual(power["accepted_ids"], [
            "midnight-club-3-remix/mc3_vp_g500_03", "midnight-club-3-remix/mc3_vp_silverado_ss_04",
            "midnight-club-los-angeles/mcla_vp_mit_eclipse_99",
        ])
        self.assertEqual(self.audit["stock_field_qualification"]["front_drive_fraction"]["accepted_ids"], [])
        for ident, hp, kw, tests in (
            (power["accepted_ids"][0], 292, 217.7443625020229, {"1044916", "1044882"}),
            (power["accepted_ids"][1], 345, 257.2664556958832, {"1050462", "1050461"}),
            (power["accepted_ids"][2], 210, 156.59697303227674, {"940745", "940746"}),
        ):
            profile = accepted_profile(self.accepted[ident])
            self.assertAlmostEqual(profile["power_kw"], kw)
            self.assertIn(f"{hp} mechanical hp", profile["field_sources"]["power_kw"])
            rows = self.decisions[ident]["strict_rows"]
            self.assertEqual({row["rated_hp"] for row in rows}, {hp})
            self.assertEqual({row["test_id"] for row in rows}, tests)
            self.assertEqual({row["drive"] for row in rows}, {"4"})
            self.assertNotIn("mass_kg", profile)
            self.assertNotIn("front_drive_fraction", profile)

    def test_gsx_uses_only_manual_awd_rating_and_no_road_load(self):
        ident = "midnight-club-los-angeles/mcla_vp_mit_eclipse_99"
        row = self.decisions[ident]
        self.assertEqual(row["status"], "missing_target_coefficients_in_configuration")
        self.assertEqual({(r["drive"], r["transmission"]) for r in row["strict_rows"]}, {("4", "M5")})
        rejected = {(r["drive"], r["transmission"], r["rated_hp"])
                    for r in row["same_model_other_engine_or_transmission"]}
        self.assertIn(("4", "L4", 205), rejected)
        self.assertIn(("F", "M5", 210), rejected)
        profile = accepted_profile(self.accepted[ident])
        self.assertEqual(set(profile["field_sources"]), {"power_kw"})
        self.assertTrue(profile["field_sources"]["power_kw"].startswith("rhp, 210 mechanical hp; "))

    def test_rated_fields_are_independent_of_coastdown_consensus(self):
        ident = "gran-turismo-4/gt4_acra0012"
        anchor = self.anchors[ident]
        source_row = self.decisions[ident]["strict_rows"][0]
        conflicting_records = [
            dict(source_row, target_original_abc=["1", "0", "0.08"]),
            dict(source_row, target_original_abc=["2", "0", "0.08"]),
            dict(source_row, target_original_abc=["", "", ""]),
        ]
        rating = rate_stock_fields(anchor, conflicting_records, {}, {
            "front_drive_fraction": 0.0, "front_drive_fraction_estimated": True,
        })
        self.assertEqual(rating["power_kw"]["status"], "candidate")
        self.assertEqual(rating["front_drive_fraction"]["status"], "candidate")
        self.assertEqual(rating["front_drive_fraction"]["binary_front_drive_fraction"], 1.0)
        untraceable = [dict(source_row, test_id="")]
        rating = rate_stock_fields(anchor, untraceable, {}, {})
        self.assertEqual(rating["power_kw"]["status"], "source_record_untraceable")

    def test_authored_power_and_unverified_torque_curves_are_preserved(self):
        ident = "gran-turismo-4/gt4_pont0002"
        anchor = self.anchors[ident]
        rows = self.decisions[ident]["strict_rows"]
        assessment = self.decisions[ident]["stock_field_assessment"]["power_kw"]
        self.assertEqual(assessment["status"], "corroborated_donor_rating_retained")
        self.assertEqual(assessment["torque_curve_compatibility"], "unverified_existing_curve_retained")
        rating = rate_stock_fields(anchor, rows, {}, {"power_kw": 150, "torque_curve": [[1000, 200]]})
        self.assertEqual(rating["power_kw"]["status"], "held_for_donor_curve_compatibility")
        rating = rate_stock_fields(anchor, rows, {"estimated": {"power_kw": 150}}, {})
        self.assertEqual(rating["power_kw"]["status"], "authored_rating_retained")


if __name__ == "__main__":
    unittest.main()

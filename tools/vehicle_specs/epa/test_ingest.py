import json
import unittest
from pathlib import Path

from ingest import (
    ROOT,
    build,
    family_consensus,
    read_inputs,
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
        cls.rows = read_inputs()
        cls.accepted, cls.discovery, cls.audit = build(cls.rows, catalog, cls.anchors, known, {}, existing)
        cls.decisions = cls.audit["decisions"]

    def test_source_coverage_and_review_funnel(self):
        self.assertEqual(len(self.discovery), 1262)
        self.assertEqual(len(self.rows), 52865)
        self.assertEqual(sum(target_tuple(row) is not None for row in self.rows), 21007)
        self.assertTrue(all(target_tuple(row) is None for row in self.rows if row["year"] < 1998))
        self.assertEqual(len(self.accepted), 9)
        self.assertEqual(self.audit["existing_asset_qualification"]["automatically_accepted"], [])
        self.assertEqual(self.audit["existing_asset_qualification"]["reviewed_exact_year_target_leads"], 124)

    def test_manual_automatic_mismatch(self):
        ident = "gran-turismo-4/gt4_acra0012"
        row = self.decisions[ident]["strict_rows"][0]
        for field, alternative in (("transmission", "L5"), ("rated_hp", 160), ("year", 2003),
                                   ("maker", "Acura"), ("model", "RSX Other"), ("drive", "R")):
            with self.subTest(field=field):
                self.assertFalse(strict_identity(dict(row, **{field: alternative}), self.anchors[ident]))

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
        self.assertEqual(family["status_counts"]["observed_family_targets_conflict"], 11)
        vantage = self.decisions["midnight-club-los-angeles/mcla_vp_am_vantage_07"]
        self.assertEqual(vantage["all_discovered_family_rows_status"], "observed_family_consensus_unproven_coverage")
        self.assertEqual(vantage["status"], "native_or_test_grade_unresolved")
        rows = {"coupe": [{"target_original_abc": ["40", "0.60", "0.015"]}],
                "convertible": [{"target_original_abc": ["", "", ""]}]}
        self.assertEqual(family_consensus(rows, rows), "observed_family_target_incomplete")


if __name__ == "__main__":
    unittest.main()

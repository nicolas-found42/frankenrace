"""Verify the complete GT4 ISO specification extract and live ISO parity."""

import json
import unittest
from pathlib import Path

from gt4_iso import extract_catalog_specs, open_iso_specdb

ROOT = Path(__file__).resolve().parents[2]
ISO_PATH = ROOT / "reference/gt4.iso"
CATALOG_PATH = ROOT / "assets/cars/catalog.json"
SPECS_PATH = ROOT / "assets/gt4_iso_specs.json"
STOCK_PATH = ROOT / "assets/gt_stock.json"


class Gt4IsoSpecsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalog = json.loads(CATALOG_PATH.read_text())["cars"]
        cls.gt4_ids = {c["id"] for c in cls.catalog if c["game"] == "gran-turismo-4"}
        cls.specs = json.loads(SPECS_PATH.read_text())
        cls.stock = json.loads(STOCK_PATH.read_text())

    def test_covers_every_gt4_catalog_entry_with_complete_sections(self):
        vehicles = self.specs["vehicles"]
        self.assertEqual(set(vehicles), self.gt4_ids)
        self.assertEqual(self.specs["catalog_gt4_count"], 730)
        self.assertEqual(self.specs["source_iso_disc_id"], "SCUS_973.28")
        self.assertEqual(self.specs["source_specdb"], "GT4_US2560")
        self.assertEqual(sum(self.specs["match_counts"].values()), 730)
        self.assertEqual(self.specs["match_counts"]["iso_direct"], 672)
        self.assertEqual(self.specs["match_counts"]["iso_regional_alias"], 57)
        self.assertEqual(self.specs["match_counts"]["pal_fallback"], 1)

        required_sections = {
            "chassis", "aero", "engine", "drivetrain", "transmission",
            "brakes", "suspension", "tires", "steering_and_assists",
        }
        for cid, rec in vehicles.items():
            self.assertTrue(required_sections <= set(rec), cid)
            self.assertGreater(rec["chassis"]["length_m"], 0, cid)
            self.assertGreater(rec["chassis"]["width_m"], 0, cid)
            self.assertGreater(rec["chassis"]["wheelbase_m"], 0, cid)
            self.assertGreater(rec["chassis"]["mass_kg"], 0, cid)
            self.assertIn(rec["drivetrain"]["layout"], ("FR", "FF", "4WD", "MR", "RR"), cid)
            self.assertTrue(len(rec["engine"]["raw_torque_curve"]) >= 2, cid)
            self.assertTrue(
                rec["transmission"].get("gears") or rec["transmission"].get("cvt"),
                cid,
            )

    def test_known_vehicle_specs_and_stock_transfers(self):
        vehicles = self.specs["vehicles"]

        celica = vehicles["gran-turismo-4/gt4_toyt0049"]
        self.assertEqual(celica["gt4_label"], "celica_gtr_4ws_91")
        self.assertEqual(celica["engine"]["displacement"], "1998cc")
        self.assertEqual(celica["tires"]["front"]["label"], "205/55R15")
        self.assertEqual(celica["chassis"]["mass_kg"], 1310)

        evo8 = vehicles["gran-turismo-4/gt4_mits0046"]
        self.assertEqual(evo8["drivetrain"]["layout"], "4WD")
        self.assertEqual(evo8["drivetrain"]["awd_front_default_pct"], 30)
        self.assertEqual(self.stock["gran-turismo-4/gt4_mits0046"]["front_drive_fraction"], 0.3)

        fgt = vehicles["gran-turismo-4/gt4_org_0001"]
        self.assertEqual(fgt["tires"]["front"]["compound_mu"], 180)
        self.assertAlmostEqual(
            self.stock["gran-turismo-4/gt4_org_0001"]["tire_mu"], 180 / 135, places=4
        )

        # Every non-electric GT4 model now carries a GT4 engine torque curve in gt_stock.json.
        missing = [
            cid for cid in self.gt4_ids
            if "torque_curve" not in self.stock[cid]
        ]
        self.assertEqual(missing, ["gran-turismo-4/gt4_nike0001"])

    def test_live_iso_table_hashes_match_when_iso_present(self):
        if not ISO_PATH.exists():
            self.skipTest("local reference/gt4.iso not present")
        with open_iso_specdb(ISO_PATH) as src:
            self.assertEqual(src.disc_id, self.specs["source_iso_disc_id"])
            for filename, expected_hash in self.specs["iso_table_sha256"].items():
                src.read_file(filename)
                self.assertEqual(src.hashes[filename], expected_hash, filename)


if __name__ == "__main__":
    unittest.main()

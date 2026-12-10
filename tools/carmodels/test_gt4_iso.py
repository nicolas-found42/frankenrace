"""Verify the complete GT4 ISO specification extract and live ISO parity."""

import json
import struct
import unittest
from pathlib import Path

from extract_gt_stock import drive_fields, gt4_native_engine_map, gt4_rpm_value
from gt4_iso import open_iso_specdb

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

        # Verify full 21-table GT4 physics transfer across all 5 drive types and active aero.
        dc5 = self.stock["gran-turismo-4/gt4_hond0036"]
        self.assertEqual(dc5["front_diff"]["kind"], "helical")
        self.assertEqual(dc5["rear_diff"]["kind"], "open")

        m3 = self.stock["gran-turismo-4/gt4_bmw_0010"]
        self.assertEqual(m3["rear_diff"]["kind"], "mechanical")
        self.assertAlmostEqual(m3["tires"]["front_width_m"], 0.225, places=4)
        self.assertAlmostEqual(m3["tires"]["rear_width_m"], 0.255, places=4)

        nsx = self.stock["gran-turismo-4/gt4_hond0031"]
        self.assertEqual(nsx["estimated"]["yaw_inertia_scale"], 0.796)
        self.assertEqual(nsx["rear_diff"]["kind"], "helical")

        ruf = self.stock["gran-turismo-4/gt4_ruf_0005"]
        self.assertTrue(ruf["turbo"]["twin_stage"])
        self.assertGreater(ruf["suspension"]["rear_spring_rate_n_m"], ruf["suspension"]["front_spring_rate_n_m"])

        evo = self.stock["gran-turismo-4/gt4_mits0046"]
        self.assertEqual(evo["rear_diff"]["kind"], "active_yaw")

        r34 = self.stock["gran-turismo-4/gt4_niss0051"]
        self.assertEqual(r34["awd_control"]["awd_type"], 3)

        chap = self.stock["gran-turismo-4/gt4_chap0002"]
        self.assertEqual(chap["fan_downforce_n"], 2940.0)
        self.assertEqual(chap["abs_enabled"], [False, False])

        slr = self.stock["gran-turismo-4/gt4_mbnz0018"]
        self.assertGreater(slr["active_wing_rear_area_m2"], 0.0)

    def test_gt4_stock_helper_edge_cases(self):
        self.assertEqual(gt4_rpm_value("6000"), 6000)
        self.assertEqual(gt4_rpm_value("3500-5500"), 4500)
        self.assertIsNone(gt4_rpm_value("5500-3500"))
        self.assertIsNone(gt4_rpm_value("-"))
        self.assertIsNone(gt4_rpm_value(""))

        self.assertEqual(drive_fields("4WD", 30), {"front_drive_fraction": 0.3})
        self.assertEqual(
            drive_fields("4WD", 0),
            {"front_drive_fraction": 0.5, "front_drive_fraction_estimated": True},
        )
        self.assertEqual(drive_fields("FF"), {"front_drive_fraction": 1.0})
        self.assertEqual(drive_fields("FR"), {"front_drive_fraction": 0.0})

        # Synthetic 113-byte ENGINE row: revlimit 7500 rpm, 3 knots up to 8000 rpm, torquevol 100%.
        engine = bytearray(113)
        engine[81] = 75
        engine[84] = 3
        engine[85:88] = bytes([20, 50, 80])
        struct.pack_into("<3h", engine, 30, 2000, 2500, 1900)
        engine[111] = 100
        # Existing profile display ratings are preserved while adding the clipped curve.
        existing = {"power_kw": 150.0, "power_rpm": 6500}
        mapped = gt4_native_engine_map(bytes(engine), existing)
        self.assertIsNotNone(mapped)
        self.assertEqual(mapped["torque_curve"][-1][0], 7500)
        self.assertNotIn("power_kw", mapped)
        self.assertNotIn("power_rpm", mapped)
        self.assertIn("torque_nm", mapped)
        self.assertIn("torque_rpm", mapped)

        # Fallback path when map ends below rev_limit (like gt4_hond0061).
        engine[81] = 95
        mapped_short = gt4_native_engine_map(bytes(engine), {})
        self.assertIsNotNone(mapped_short)
        self.assertEqual(mapped_short["torque_curve"][-1][0], 8000)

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

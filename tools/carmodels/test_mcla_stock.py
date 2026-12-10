import copy
import json
import struct
import unittest

from tools.carmodels.check_mcla_stock import MASS_SOURCE, RECEIPT, ROOT, compile_masses
from tools.carmodels.extract_additional_stock import add_mcla_mass_and_powertrain


def load(path):
    return json.loads(path.read_text())


class MclaStockMassTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.receipt = load(RECEIPT)
        cls.eng_receipt = load(RECEIPT.parent.parent / "mcla-engine/receipt.json")
        cls.dt_receipt = load(RECEIPT.parent.parent / "mcla-drivetrain/receipt.json")
        cars = load(ROOT / "assets/cars/catalog.json")["cars"]
        cls.cars = {car["id"]: car for car in cars if car["game"] == "midnight-club-los-angeles"}
        cls.published = load(ROOT / "assets/vehicle_specs.json")
        cls.bulk = load(ROOT / "assets/bulk_vehicle_specs.json")

    def test_enrolled_rows_reproduce_catalog_mass_fields(self):
        additional = load(ROOT / "assets/additional_stock.json")
        native = {
            identifier: struct.unpack(">f", bytes.fromhex(record["base"]["word_be"]))[0]
            for identifier, record in self.receipt["records"].items()
        }
        actual = {
            identifier: row["mass_kg"]
            for identifier, row in additional.items()
            if identifier.startswith("midnight-club-los-angeles/") and "mass_kg" in row
        }
        self.assertEqual(actual, native)

        qualified = compile_masses(self.receipt, self.cars, self.published, self.bulk)
        self.assertEqual(
            qualified["midnight-club-los-angeles/mcla_vp_mzd_rx8_06"],
            {"mass_kg": 1373.0, "mass_kg_source": MASS_SOURCE},
        )
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_nsn_gtr_08", qualified)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_chv_camaro_06_dub", qualified)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_duc_999r_06", qualified)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_chv_corvettez06_07", qualified)

        rows = {}
        add_mcla_mass_and_powertrain(
            rows, self.receipt, self.eng_receipt, self.dt_receipt, self.cars.values()
        )
        self.assertEqual(set(rows), set(self.cars))
        for identifier, row in rows.items():
            for field in (
                "mass_kg",
                "power_kw",
                "power_rpm",
                "redline_rpm",
                "front_drive_fraction",
                "gear_count",
                "gears",
                "final_drive",
                "reverse_ratio",
            ):
                if field in row:
                    self.assertEqual(additional[identifier][field], row[field])

    def test_eclipse_six_forward_selects_manual_curb_weight_and_transaxle(self):
        identifier = "midnight-club-los-angeles/mcla_vpd_mit_eclipse_09"
        report = load(RECEIPT.parent / "physical-comparisons.json")[identifier]["mass_kg"]
        weights = report["manufacturer_candidates_lb"]
        native = load(RECEIPT.parent.parent / "mcla-drivetrain/receipt.json")["records"][identifier]
        base = bytes.fromhex(native["base"])
        self.assertEqual(int.from_bytes(base[:4], "big"), 1)  # Front drive
        self.assertEqual(int.from_bytes(base[4:8], "big") - 2, 6)  # Exclude reverse and neutral
        donor = self.receipt["records"][identifier]["base"]["mass_kg"]
        self.assertEqual(donor, report["donor_base_kg"])
        self.assertLess(donor, min(weights.values()) * 0.45359237)
        published = self.published[identifier]
        self.assertEqual(published["mass_kg"], report["selected_published_kg"])
        self.assertEqual(published["mass_kg"], round(weights["GT Spyder 6MT"] * 0.45359237, 3))
        self.assertEqual(published["gears"], [3.214, 2.238, 1.535, 1.171, 1.085, 0.790])
        self.assertEqual(published["reverse_ratio"], 3.456)
        self.assertEqual(published["final_drive"], 3.777)
        self.assertEqual(published["gearset_reduction"], {"layout": "upper_gears", "ratio": 3.238})

    def test_geometry_preserved_when_mass_is_added(self):
        identifier = "midnight-club-los-angeles/mcla_vp_mzd_rx8_06"
        geometry = {
            "wheelbase_m": 2.7,
            "rear_track_m": 1.5,
            "rear_track_source": "MCLA render",
        }
        rows = {identifier: geometry.copy()}
        add_mcla_mass_and_powertrain(
            rows, self.receipt, self.eng_receipt, self.dt_receipt, self.cars.values()
        )
        self.assertEqual({key: rows[identifier][key] for key in geometry}, geometry)
        self.assertEqual(rows[identifier]["mass_kg"], 1373.0)

    def test_mutated_source_receipt_rejected(self):
        identifier = "midnight-club-los-angeles/mcla_vp_mzd_rx8_06"
        for field, value in (("owner", "vp_mzd_rx8_06_mods"), ("word_be", "44800000"), ("mass_kg", 1100)):
            with self.subTest(field=field):
                mutated = copy.deepcopy(self.receipt)
                mutated["records"][identifier]["base"][field] = value
                with self.assertRaisesRegex(ValueError, "Wrong native mass reading"):
                    compile_masses(mutated, self.cars, self.published, self.bulk)

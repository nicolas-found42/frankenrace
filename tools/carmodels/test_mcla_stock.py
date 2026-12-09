import copy
import json
import unittest

from tools.carmodels.check_mcla_stock import RECEIPT, ROOT, compile_masses
from tools.carmodels.extract_additional_stock import add_mcla_mass


def load(path):
    return json.loads(path.read_text())


class MclaStockMassTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.receipt = load(RECEIPT)
        cars = load(ROOT / "assets/cars/catalog.json")["cars"]
        cls.cars = {car["id"]: car for car in cars if car["game"] == "midnight-club-los-angeles"}
        cls.published = load(ROOT / "assets/vehicle_specs.json")
        cls.bulk = load(ROOT / "assets/bulk_vehicle_specs.json")

    def test_enrolled_rows_reproduce_catalog_mass_fields(self):
        expected = compile_masses(self.receipt, self.cars, self.published, self.bulk)
        additional = load(ROOT / "assets/additional_stock.json")
        actual = {
            identifier: {key: row[key] for key in ("mass_kg", "mass_kg_source")}
            for identifier, row in additional.items()
            if identifier in self.cars and "mass_kg" in row
        }
        self.assertEqual(actual, expected)
        self.assertEqual(actual["midnight-club-los-angeles/mcla_vp_mzd_rx8_06"]["mass_kg"], 1373.0)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_nsn_gtr_08", actual)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_chv_camaro_06_dub", actual)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_duc_999r_06", actual)
        self.assertNotIn("midnight-club-los-angeles/mcla_vp_chv_corvettez06_07", actual)

    def test_eclipse_estimate_minimizes_the_endpoint_error_without_selecting_a_transmission(self):
        identifier = "midnight-club-los-angeles/mcla_vpd_mit_eclipse_09"
        report = load(RECEIPT.parent / "physical-comparisons.json")[identifier]["mass_kg"]
        weights = report["manufacturer_candidates_lb"]
        qualifying = [weight * 0.45359237 for mode, weight in weights.items() if mode.startswith("GT Spyder")]
        donor = self.receipt["records"][identifier]["base"]["mass_kg"]
        self.assertEqual(donor, report["donor_base_kg"])
        self.assertLess(donor, min(weights.values()) * 0.45359237)
        estimate = self.published[identifier]["estimated"]["mass_kg"]
        self.assertEqual(estimate, report["selected_estimate_kg"])
        self.assertEqual(estimate, round(sum(qualifying) / len(qualifying), 3))
        self.assertEqual(report["qualified_bounds_kg"], [round(weight, 3) for weight in qualifying])
        self.assertLess(max(abs(estimate - endpoint) for endpoint in qualifying), 15)
        self.assertGreater(max(abs(donor - endpoint) for endpoint in qualifying), 300)

    def test_geometry_preserved_when_mass_is_added(self):
        identifier = "midnight-club-los-angeles/mcla_vp_mzd_rx8_06"
        rows = {identifier: {"source": "MCLA render", "wheelbase_m": 2.7, "rear_track_m": 1.5}}
        add_mcla_mass(rows, self.receipt, self.cars.values(), self.published, self.bulk)
        self.assertEqual(rows[identifier]["wheelbase_m"], 2.7)
        self.assertEqual(rows[identifier]["rear_track_m"], 1.5)
        self.assertEqual(rows[identifier]["wheelbase_source"], "MCLA render")

    def test_mutated_source_receipt_rejected(self):
        identifier = "midnight-club-los-angeles/mcla_vp_mzd_rx8_06"
        for field, value in (("owner", "vp_mzd_rx8_06_mods"), ("word_be", "44800000"), ("mass_kg", 1100)):
            with self.subTest(field=field):
                mutated = copy.deepcopy(self.receipt)
                mutated["records"][identifier]["base"][field] = value
                with self.assertRaisesRegex(ValueError, "Wrong native mass reading"):
                    compile_masses(mutated, self.cars, self.published, self.bulk)

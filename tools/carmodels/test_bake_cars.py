import json
import unittest
from pathlib import Path

from tools.carmodels.bake_cars import catalog_year, clean_display_name


class CatalogYearTests(unittest.TestCase):
    def test_1886_gt4_variants(self):
        for code in ("GT4_BENZ0001", "GT4_DMLR0001"):
            with self.subTest(code=code):
                car = {"game": "gran-turismo-4", "code": code, "year": "1986"}
                self.assertEqual(catalog_year(car), "1886")

    def test_other_abbreviated_and_explicit_years(self):
        self.assertEqual(
            catalog_year(
                {
                    "game": "gran-turismo-4",
                    "code": "GT4_TOYT0013",
                    "name": "Toyota CELICA 2000GT-R '86",
                }
            ),
            "1986",
        )
        self.assertEqual(catalog_year({"name": "Toyota PRIUS G (J) '02"}), "2002")
        self.assertEqual(
            catalog_year({"name": "Ford Model T Tourer '15", "year": 1915}), "1915"
        )

    def test_two_south_central_range_rovers_keep_original_package_ids(self):
        root = Path(__file__).resolve().parents[2]
        catalog = json.loads((root / "assets/cars/catalog.json").read_text())
        published = json.loads((root / "assets/vehicle_specs.json").read_text())
        cars = {car["code"]: car for car in catalog["cars"]}
        for code, name, power_kw, final_drive in [
            (
                "MCLA_VPD_LR_HSE_08",
                "Land Rover Range Rover Supercharged '08",
                298.28,
                3.73,
            ),
            (
                "MCLA_VPD_LR_SPORT_08",
                "Land Rover Range Rover Sport Supercharged '08",
                290.823,
                3.54,
            ),
        ]:
            with self.subTest(code=code):
                entry = cars[code]
                archive_name = code.removeprefix("MCLA_").lower()
                ident = f"midnight-club-los-angeles/mcla_{archive_name}"
                self.assertEqual(entry["id"], ident)
                self.assertEqual(entry["name"], name)
                self.assertEqual(catalog_year(entry), "2008")
                self.assertEqual(
                    clean_display_name(dict(entry, name=archive_name)), name
                )
                self.assertEqual(published[ident]["power_kw"], power_kw)
                self.assertEqual(published[ident]["final_drive"], final_drive)

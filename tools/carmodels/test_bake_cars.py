import unittest

from tools.carmodels.bake_cars import catalog_year


class CatalogYearTests(unittest.TestCase):
    def test_1886_gt4_variants(self):
        for code in ("GT4_BENZ0001", "GT4_DMLR0001"):
            with self.subTest(code=code):
                car = {"game": "gran-turismo-4", "code": code, "year": "1986"}
                self.assertEqual(catalog_year(car), "1886")

    def test_other_abbreviated_and_explicit_years(self):
        self.assertEqual(
            catalog_year({
                "game": "gran-turismo-4",
                "code": "GT4_TOYT0013",
                "name": "Toyota CELICA 2000GT-R '86",
            }),
            "1986",
        )
        self.assertEqual(catalog_year({"name": "Toyota PRIUS G (J) '02"}), "2002")
        self.assertEqual(catalog_year({"name": "Ford Model T Tourer '15", "year": 1915}), "1915")

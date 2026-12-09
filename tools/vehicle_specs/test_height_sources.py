"""Exercise overall-height authority and cross-source variant checks."""

import unittest
from copy import deepcopy
from decimal import Decimal

from compile_profiles import compile_profiles
from height_sources import EVIDENCE, ROOT, SUPPLEMENT, read, resolve_heights

BMW = "gran-turismo-4/gt4_bmw_0014"
R32 = "gran-turismo-4/gt4_niss0077"
IST = "gran-turismo-4/gt4_toyt0024"
C3 = "gran-turismo-4/gt4_chev0002"
AUDI = "midnight-club-los-angeles/mcla_vp_aud_r8_08"
FORD = "ford-racing-2/crown_victoria"
S600 = "midnight-club-los-angeles/mcla_vp_mbz_s600_07"
S600_DUB = "midnight-club-los-angeles/mcla_vp_mbz_s600_07_dub"
IMPALA = "midnight-club-3-remix/mc3_vp_impalass_96"


class HeightSourceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalog = read(ROOT / "assets/cars/catalog.json")["cars"]
        cls.receipt = read(EVIDENCE / "receipt.json")
        cls.supplement = read(SUPPLEMENT)
        cls.accepted = resolve_heights(cls.receipt, cls.catalog, cls.supplement)

    def test_replay_and_held_results(self):
        self.assertEqual(self.accepted, read(EVIDENCE / "accepted.json"))
        self.assertEqual(self.accepted[BMW]["height_m"], 1.469)
        self.assertNotIn(C3, self.accepted)
        self.assertTrue(self.receipt["intervals"].keys().isdisjoint(self.accepted))

    def test_binding_cannot_choose_one_value_from_approval_range(self):
        altered = deepcopy(self.receipt)
        altered["positive"][BMW]["approval_keys"]["1BB271:0"]["height_max_mm"] = 1490
        with self.assertRaisesRegex(ValueError, "one point height"):
            resolve_heights(altered, self.catalog)

    def test_nissan_racing_exhibit_cannot_bind_stock_height(self):
        altered = deepcopy(self.receipt)
        altered["positive"][R32]["collection_ids"] = ["126"]
        with self.assertRaisesRegex(ValueError, "pinned Nissan exhibit"):
            resolve_heights(altered, self.catalog)

    def test_toyota_same_grade_name_cannot_borrow_other_drive_height(self):
        altered = deepcopy(self.receipt)
        altered["positive"][IST]["height_mm"] = 1535
        with self.assertRaisesRegex(ValueError, "verified Toyota grade"):
            resolve_heights(altered, self.catalog)

    def test_compiler_keeps_source_for_height_and_rejects_unverified_value(self):
        subset = {BMW: self.accepted[BMW]}
        compiled = compile_profiles(
            self.catalog, {}, [("physical-height", subset)], height_authority=subset
        )[BMW]
        source = compiled["field_sources"]["height_m"]["physical-height"]
        self.assertEqual(compiled["height_source"], source["height_source"])
        altered = deepcopy(subset)
        altered[BMW]["height_m"] = 1.49
        with self.assertRaisesRegex(ValueError, "source receipts"):
            compile_profiles(
                self.catalog, {}, [("physical-height", altered)], height_authority=subset
            )

    def test_audi_stock_shell_width_and_visible_width_are_separate(self):
        row = self.accepted[AUDI]
        self.assertEqual((row["width_m"], row["width_with_mirrors_m"], row["height_m"]),
                         (1.904, 2.029, 1.252))
        self.assertEqual(row["field_sources"]["width_m"]["basis"], "excludes_exterior_mirrors")
        self.assertEqual(row["field_sources"]["width_with_mirrors_m"]["basis"], "includes_exterior_mirrors")

    def test_audi_mirror_width_cannot_replace_chassis_width(self):
        modified = deepcopy(self.receipt)
        drawing = modified["positive"][AUDI]["production_geometry"]["CA"]
        drawing["body_width_mm"] = drawing["mirror_inclusive_width_mm"]
        with self.assertRaisesRegex(ValueError, "incompatible manufacturer body"):
            resolve_heights(modified, self.catalog)

    def test_audi_later_v10_cannot_replace_v8_coupe(self):
        modified = deepcopy(self.receipt)
        modified["positive"][AUDI]["production_identity"]["engine"] = "5.2 FSI V10 quattro"
        with self.assertRaisesRegex(ValueError, "exact stock MY2008 Audi V8"):
            resolve_heights(modified, self.catalog)

    def test_supplement_is_exact_and_withholds_loaded_geometry(self):
        self.assertEqual(self.accepted[FORD]["height_m"], 1.44272)
        self.assertEqual(self.accepted[S600]["height_m"], 1.4732)
        self.assertTrue(self.supplement["held"].keys().isdisjoint(self.accepted))
        modified = deepcopy(self.supplement)
        modified["positive"][IMPALA] = modified["positive"][FORD]
        with self.assertRaisesRegex(ValueError, "conflicting or duplicate identities"):
            resolve_heights(self.receipt, self.catalog, modified)

    def test_supplement_rejects_swapped_dub_body(self):
        modified = deepcopy(self.supplement)
        modified["positive"][S600_DUB] = modified["positive"].pop(S600)
        del modified["held"][S600_DUB]
        with self.assertRaisesRegex(ValueError, "exact catalog code or class"):
            resolve_heights(self.receipt, self.catalog, modified)

    def test_supplement_rejects_design_height_and_bad_conversion(self):
        for field, value, message in (
            ("quantity", "H101 EPA loaded design height", "published curb or overall height"),
            ("value", "58.0", "differs from the manufacturer cell"),
        ):
            with self.subTest(field=field):
                modified = deepcopy(self.supplement)
                modified["positive"][FORD]["original_cell"][field] = value
                with self.assertRaisesRegex(ValueError, message):
                    resolve_heights(self.receipt, self.catalog, modified)

    def test_supplement_checks_held_catalog_ids(self):
        modified = deepcopy(self.supplement)
        modified["held"]["wrong/crown-victoria"] = modified["held"][IMPALA]
        with self.assertRaisesRegex(ValueError, "held source has stale catalog identity"):
            resolve_heights(self.receipt, self.catalog, modified)

    def test_cobra_r_period_dimensions_bind_only_to_production_grade(self):
        authored = read(ROOT / "assets/vehicle_specs.json")
        cars = {car["id"]: car for car in self.catalog}
        exact = {
            "gran-turismo-4/gt4_ford0008": "GT4_FORD0008",
            "ford-racing-2/cobra": "COBRA",
        }
        car_and_driver = "https://www.caranddriver.com/reviews/a15140269/ford-svt-mustang-cobra-r-road-test/"
        road_and_track = (
            "https://bringatrailer.com/wp-content/uploads/2020/10/"
            "16019223032498ef18cadCobra-R-04012000-73-scaled.jpg"
        )
        dimensions = {
            "height_m": ("52.2", car_and_driver),
            "front_track_m": ("59.7", road_and_track),
            "rear_track_m": ("59.7", road_and_track),
        }
        for ident, code in exact.items():
            with self.subTest(ident=ident):
                car, row = cars[ident], authored[ident]
                self.assertEqual((car["code"], car["year"]), (code, "2000"))
                self.assertEqual(row["evidence"]["name"], car["name"])
                self.assertEqual(row["variant"], "US 2000 SVT Mustang Cobra R 5.4 6MT")
                self.assertIn("load unspecified", row["height_source"])
                self.assertIn(road_and_track, row["references"])
                for field, (inches, url) in dimensions.items():
                    self.assertEqual(Decimal(str(row[field])), Decimal(inches) * Decimal("0.0254"))
                    self.assertEqual(row["evidence"]["field_sources"][field], url)
                    self.assertEqual(row["evidence"]["field_source_types"][field], "primary")
        for field, (_, url) in dimensions.items():
            recipients = {
                ident for ident, row in authored.items()
                if row.get("evidence", {}).get("field_sources", {}).get(field) == url
            }
            self.assertEqual(recipients, exact.keys())
        for ident, name in (
            ("gran-turismo-4/gt4_ford0011", "Ford Mustang GT '05"),
            ("ford-racing-2/fr500", "MUSTANG FR500"),
            ("midnight-club-los-angeles/mcla_vp_frd_cobra_04", "COBRA CONCEPT"),
        ):
            self.assertEqual(cars[ident]["name"], name)
            self.assertTrue({car_and_driver, road_and_track}.isdisjoint(authored.get(ident, {}).get("references", [])))


if __name__ == "__main__":
    unittest.main()

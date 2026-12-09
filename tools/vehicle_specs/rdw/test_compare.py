import unittest

from compare import (
    CONTROLS,
    EVIDENCE,
    approval_key,
    dimensions,
    eligible_approval,
    load,
    registration_modes,
    single_points,
)


class RegistryTests(unittest.TestCase):
    def test_full_codes_are_required(self):
        row = {"typegoedkeuringsnummer": "e1*2001/116*0235*00", "codevarianttgk": "A",
               "codeuitvoeringtgk": "A01", "begindatumrevisieuitvoering": "2003-09-18",
               "voertuigcategorie": "M1"}
        constraints = CONTROLS["gt4_niss0004"][1]
        self.assertTrue(eligible_approval(row, constraints, 2003))
        for invalid in ({"typegoedkeuringsnummer": "e1*2001/116*0235*04"},
                        {"codevarianttgk": "B"}, {"codeuitvoeringtgk": "A02"},
                        {"codeuitvoeringtgk": ""}, {"begindatumrevisieuitvoering": "2004-01-01"},
                        {"voertuigcategorie": "N1"}):
            with self.subTest(invalid=invalid):
                self.assertFalse(eligible_approval(row | invalid, constraints, 2003))
        self.assertIsNone(approval_key(row | {"typegoedkeuringsnummer": "e1*2001/116*0235"}))

    def test_dimension_conversion_and_equipment_envelopes(self):
        registration = {"lengte": "418", "wielbasis": "262", "breedte": "0", "registrations": "43"}
        approval = {"lengteondergrens": "4182", "lengtebovengrens": "4182",
                    "wielbasisondergrens": "2615", "wielbasisbovengrens": "2615",
                    "breedteondergrens": "1762", "breedtebovengrens": "1998"}
        self.assertEqual(dimensions(registration, (100,) * 3, exact=False),
                         {"length_m": 4.18, "wheelbase_m": 2.62})
        self.assertEqual(single_points([approval]), {"length_m": 4.182, "wheelbase_m": 2.615})
        self.assertEqual(single_points([approval, approval | {"lengtebovengrens": "4292"}]),
                         {"wheelbase_m": 2.615})
        self.assertEqual(single_points([]), {})
        self.assertEqual(registration_modes([registration, registration | {"wielbasis": "261"}]),
                         {"length_m": 4.18})

    def test_snapshot_positive_negative_and_unknown(self):
        study = load(EVIDENCE / "comparison.json")
        cases = study["cases"]
        self.assertEqual(study["catalog_size"], 1262)
        self.assertEqual(study["accepted_runtime_fields"], {})
        self.assertEqual(cases["gran-turismo-4/gt4_niss0004"]["linked_registration_count"], 0)
        self.assertEqual(cases["gran-turismo-4/gt4_niss0004"]["tgk_exact_m"]["length_m"], 4.31)
        ford = cases["gran-turismo-4/gt4_fdeu0005"]
        self.assertEqual(ford["tgk_non_point_mm"]["width_m"], [[1762, 1998]])
        self.assertIn([1255, 1355], ford["linked_registered_kg_pairs"])
        csl = cases["gran-turismo-4/gt4_bmw_0011"]
        self.assertEqual(csl["tgk_running_order_kg"], [[1460, 1460]])
        self.assertEqual(csl["tgk_absolute_errors_mm"]["wheelbase_m"], 2.0)
        self.assertEqual(study["family_counts"]["s2000"]["full_approval_key_join"], 0)
        self.assertEqual(study["scores"]["shared"]["tgk"], {"n": 10, "mae_mm": 0.2})


if __name__ == "__main__":
    unittest.main()

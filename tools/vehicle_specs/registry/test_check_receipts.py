"""Mutation checks for the offline Swiss evidence replay."""
import unittest

from check_receipts import EVIDENCE, check_receipts, read

FOCUS = "gran-turismo-4/gt4_fdeu0007"
Z33 = "gran-turismo-4/gt4_niss0004"


class ReceiptReplay(unittest.TestCase):
    def setUp(self):
        self.projection = read(EVIDENCE / "projection.json")
        self.accepted = read(EVIDENCE / "accepted.json")

    def test_replays_current_receipts(self):
        vehicles, fields = check_receipts(self.projection, self.accepted)
        self.assertEqual(vehicles, len(self.accepted))
        self.assertEqual(fields, sum(len(row["field_sources"]) for row in self.accepted.values()))

    def test_rejects_locator_for_a_different_real_approval(self):
        self.accepted[Z33]["field_sources"]["width_m"] = "1FH231:0"
        with self.assertRaisesRegex(ValueError, "accepted approval locator"):
            check_receipts(self.projection, self.accepted)

    def test_rejects_url_for_a_different_real_approval(self):
        self.accepted[Z33]["references"] = self.accepted[FOCUS]["references"]
        with self.assertRaisesRegex(ValueError, "accepted references"):
            check_receipts(self.projection, self.accepted)

    def test_rejects_omitting_one_invariant_candidate(self):
        focus = self.projection["corroborated_geometry_additions"][FOCUS]
        focus["field_independent_candidate_ids"]["width_m"] = ["1FH231:0"]
        self.accepted[FOCUS]["field_sources"]["width_m"] = "1FH231:0"
        with self.assertRaisesRegex(ValueError, "candidate versions differ"):
            check_receipts(self.projection, self.accepted)

    def test_rejects_changing_metre_claims_together_to_millimetres(self):
        self.accepted[Z33]["width_m"] = 1815
        self.projection["corroborated_geometry_additions"][Z33]["geometry"]["width_m"] = 1815
        self.projection["qualified_european_approval_families"][Z33]["invariant_dimensions"]["width_m"] = 1815
        with self.assertRaisesRegex(ValueError, "expected 1.815 m"):
            check_receipts(self.projection, self.accepted)

    def test_rejects_range_and_version_mismatch(self):
        record = self.projection["corroborated_geometry_additions"][Z33]["approval_records"]["1NA259:0"]
        record["widthMaximum"] = 1825
        with self.assertRaisesRegex(ValueError, "positive scalar in millimetres"):
            check_receipts(self.projection, self.accepted)
        del record["widthMaximum"]
        record["versionNo"] = 1
        with self.assertRaisesRegex(ValueError, "identifier or version"):
            check_receipts(self.projection, self.accepted)


if __name__ == "__main__":
    unittest.main()

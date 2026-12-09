"""Controls for the frozen Japanese grade selection and evidence gate."""

import copy
import tempfile
import unittest
from pathlib import Path

from probe import EVIDENCE, compare, decide, emit_projection, read


class JapanGradeTests(unittest.TestCase):
    def setUp(self):
        self.projection = read(EVIDENCE / "projection.json")
        self.report = read(EVIDENCE / "comparison.json")

    def test_independently_reviewed_grade_controls(self):
        rows = self.report["decisions"]
        for identifier, grade_id, code, gearbox in (
            ("gt4_hond0031", "2003621", "LA-NA2", "6MT"),
            ("gt4_mazd0007", "2502954", "GF-FD3S", "5MT"),
            ("gt4_niss0087", "1507031", "UA-PV35", "CVT"),
        ):
            row = rows["gran-turismo-4/" + identifier]
            choice = decide(
                row, self.projection["family_index"], self.projection["grades"]
            )
            path = choice["strict"]
            family = path.rsplit("/", 3)[0] + "/"
            record = self.projection["grades"][family][path]
            self.assertTrue(path.endswith(f"/{grade_id}/"))
            self.assertEqual((record["type"], record["gear"]), (code, gearbox))
            if identifier == "gt4_hond0031":
                self.assertTrue(choice["name_only"].endswith("/199211/2001771/"))

    def test_year_drive_gears_and_ambiguity(self):
        family = "/ucar/catalog/brand-HONDA/car-NSX/"
        target = {
            "make": "HONDA",
            "body": "NSX Type R",
            "year": 2002,
            "chassis": ["NA2"],
            "drive": "rwd",
            "gear_count": 6,
            "cvt": False,
        }
        correct = {
            "grade": "NSX Type R",
            "start": 200205,
            "end": 200508,
            "type": "LA-NA2",
            "drive": "ミッドシップ",
            "gear": "6MT",
            "doors": "2",
        }
        options = {
            "correct": correct,
            "wrong_year": {**correct, "start": 199211, "end": 199508},
            "wrong_generation": {**correct, "type": "E-NA1"},
            "wrong_drive": {**correct, "drive": "FF"},
            "wrong_gears": {**correct, "gear": "5MT"},
            "wrong_trim": {**correct, "grade": "NSX Type S"},
        }
        self.assertEqual(
            decide(target, {family: "NSX"}, {family: options})["strict"], "correct"
        )
        options["ambiguous"] = copy.copy(correct)
        result = decide(target, {family: "NSX"}, {family: options})
        self.assertEqual(result["reason"], "more_than_one_grade_or_edition")
        self.assertNotIn("strict", result)

    def test_changed_ucar_track_disqualifies_import(self):
        target = "gran-turismo-4/gt4_hond0031"
        path = self.report["decisions"][target]["strict"]
        raw_fields = self.projection["grade_details"][path]
        self.assertEqual(raw_fields["track_mm"], "1510/1540mm")
        raw_fields["track_mm"] = "1510/1590mm"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            emit_projection(root / "projection.json", self.projection)
            source = "original-oem-controls.json"
            (root / source).write_bytes((EVIDENCE / source).read_bytes())
            compare(root)
            self.assertNotIn(target, read(root / "accepted.json"))
            rows = read(root / "comparison.json")["decisions"]
            self.assertEqual(
                rows[target]["field_results"]["rear_track_m"]["status"], "disagreement"
            )


if __name__ == "__main__":
    unittest.main()

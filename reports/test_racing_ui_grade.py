"""Offline checks for the racing rubric and evidence rules."""

import csv
import runpy
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).parent
grade = runpy.run_path(str(HERE / "racing-ui-grade.py"))


def screen(view):
    return {
        "view": view,
        "version": 2,
        "sha256": view,
        "scores": dict.fromkeys(grade["questions_for"](view), 1),
    }


class RubricTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.sheet = Path(temp.name) / "review.csv"
        grade["review_sheet"](self.sheet)
        with self.sheet.open(newline="") as file:
            self.rows = list(csv.DictReader(file))
        self.screens = [screen("menu"), screen("hud")]

    def score(self, cases):
        with self.sheet.open("w", newline="") as file:
            writer = csv.DictWriter(file, grade["FIELDS"])
            writer.writeheader()
            writer.writerows(cases)
        return grade["summary"](self.screens, self.sheet)

    def test_question_inventory(self):
        doc = (HERE / "racing-ui-rubric.md").read_text()
        for group in grade["RUBRIC"].values():
            for key, question in group.items():
                self.assertEqual(doc.count(f"**{key}** {question}"), 1)
        self.assertEqual(len(self.rows), 45)
        old = grade["load_rubric"](1)
        self.assertEqual(sum(map(len, old.values())), 100)
        self.assertEqual(
            len(grade["questions_for"]("hud", 1)), len(old["shared"]) + len(old["hud"])
        )

    def test_unscored_questions_do_not_disappear(self):
        result = self.score(self.rows)
        self.assertIsNone(result["total"])
        self.assertEqual(result["points"], 55)
        self.assertEqual(len(result["missing"]), 45)
        result = grade["summary"]([screen("menu")])
        self.assertIn("01", result["missing"])
        self.assertIn("21", result["missing"])

    def test_full_grade_requires_every_case(self):
        cases = [
            dict(row, case=str(n), score="1", evidence="test frame")
            for row in self.rows
            for n in range(5 if row["section"] == "player" else 1)
        ]
        self.assertEqual(self.score(cases)["total"], 100)
        player = next(row for row in cases if row["id"] == "86")
        player["score"] = "0"
        result = self.score(cases)
        self.assertEqual(result["total"], 99.8)
        self.assertNotIn("86", result["below_target"])
        self.assertIsNone(
            self.score([*cases, dict(player, case="pending", score="")])["total"]
        )
        cases.remove(player)
        self.assertIn("86", self.score(cases)["missing"])

    def test_invalid_cases_fail_closed(self):
        case = dict(self.rows[0], case="clip", score="1", evidence="frame 23")
        for cases in [
            [case, case],
            [dict(case, evidence="")],
            [dict(case, score="1.5")],
            [dict(case, question="changed")],
        ]:
            with self.assertRaises(ValueError):
                self.score(cases)
        with self.assertRaises(ValueError):
            grade["summary"]([screen("menu"), screen("menu")])

    def test_model_and_thresholds(self):
        answers = {
            str(i): {"type": "noul", "noul": p}
            for i, p in enumerate([0.30, 0.31, 0.69, 0.70])
        }
        response = {"model": grade["REVISION"], "answers": answers}
        self.assertEqual(
            list(grade["grade"](response, answers).values()), [0, 0.5, 0.5, 1]
        )
        with self.assertRaises(ValueError):
            grade["grade"](dict(response, model="unknown"), answers)


if __name__ == "__main__":
    unittest.main()

import unittest

import car_photo_audit as audit


class PhotoAuditTests(unittest.TestCase):
    def test_expansion(self):
        rules = audit.read_csv(audit.REPORTS / "car-criteria.csv")
        self.assertEqual(len(rules), 30)
        self.assertEqual(len({r["key"] for r in rules}), 30)
        for kind, count in [("body", 20), ("wheel", 10)]:
            questions = audit.questions(rules, kind)
            self.assertEqual(len(questions), 2 * count)
            for name, q in questions.items():
                if q["type"] == "score":
                    self.assertEqual(len(set(q["criteria"])), 3)
                    self.assertEqual(questions["visible_" + name]["type"], "noul")

    def test_visibility(self):
        self.assertEqual(audit.observed({"a": 0, "visible_a": 0.7}, ["a"]), {"a": 0})
        self.assertEqual(audit.observed({"a": 2, "visible_a": 0.69}, ["a"]), {})
        for bad in [-0.1, 2.1, float("nan")]:
            with self.assertRaises(ValueError):
                audit.observed({"a": bad, "visible_a": 0}, ["a"])
        with self.assertRaises(ValueError):
            audit.compare({}, {"a": 1})

    def test_each_car_gets_one_vote(self):
        samples = [
            {"gallery": g, "panel": i, "a": v, "visible_a": 1}
            for i, (g, v) in enumerate([("red", 0), ("red", 1), ("blue", 2)])
        ]
        self.assertEqual(audit.reference(samples, ["a"]), {"a": 1.25})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            audit.reference(samples + samples, ["a"])
        with self.assertRaisesRegex(ValueError, "no visible"):
            audit.reference([], ["a"])

    def test_reference_and_surplus(self):
        goals = {"a": 1.5, "b": 1}
        self.assertEqual(audit.compare(goals, goals)["photo"], 100)
        scores = audit.compare({"a": 1, "b": 2}, goals)
        self.assertEqual(scores["photo"], 87.5)
        self.assertEqual(scores["met"], 1)
        self.assertEqual(scores["largest_gap"], "a")
        self.assertEqual(scores["raw"], 75)

    def test_saved_population_and_controls(self):
        for file, count, groups in [
            ("photo-panels", 36, 9),
            ("photo-views", 585, 9),
            ("car-ratings", 1248, 0),
        ]:
            rows = audit.read_csv(audit.REPORTS / (file + ".csv"))
            self.assertEqual(len(rows), count)
            if groups:
                self.assertEqual(len({r["gallery"] for r in rows}), groups)
            else:
                self.assertEqual(len({r["car_id"] for r in rows}), count)


if __name__ == "__main__":
    unittest.main()

import io
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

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

    def test_combined_fleet_replay(self):
        args = ["car_photo_audit.py"]
        for batch in ("gt1-surface", "gt4-material", "gt4-wheel",
                      "gt4-axle", "gt4-door", "gt4-windscreen", "gt4-headlamp"):
            args.extend(["--updates", str(audit.REPORTS / f"{batch}-ratings.csv")])
        output = io.StringIO()
        with patch("sys.argv", args), redirect_stdout(output):
            audit.main()
        summary = output.getvalue().splitlines()
        self.assertIn("1248 vehicles, 36 reference panels, 30 criteria", summary)
        self.assertIn("Photo comparison mean 81.14", summary)
        self.assertIn("Individual photo comparison mean 77.38", summary)
        self.assertIn("0 at 100. Lowest ten", summary)

    def test_saved_surface_pass_reproduces_photo_scores(self):
        keys = [r["key"] for r in audit.read_csv(audit.REPORTS / "car-criteria.csv")]
        target = audit.reference(audit.read_csv(audit.REPORTS / "photo-panels.csv"), keys)
        full = audit.reference(audit.read_csv(audit.REPORTS / "photo-views.csv"), keys)
        rows = audit.read_csv(audit.REPORTS / "car-ratings.csv")
        batch = audit.read_csv(audit.REPORTS / "gt1-surface-ratings.csv")
        self.assertEqual(len(batch), 278)
        ranking, changes = audit.rerank(rows, batch, keys, target)
        self.assertEqual(len(ranking), len(rows))
        self.assertEqual(len(changes), len(batch))
        for row in batch:
            visible = audit.observed(row, keys)
            for field, value in audit.compare(visible, target).items():
                self.assertEqual(str(value), row[field])
            self.assertEqual(audit.compare(visible, full)["photo"], float(row["all_views"]))
            for field in ("archive_sha256", "sheet_sha256", "axle_sha256"):
                self.assertRegex(row[field], r"^[a-f0-9]{64}$")

    def test_saved_gt4_material_pass_reproduces_photo_scores(self):
        keys = [r["key"] for r in audit.read_csv(audit.REPORTS / "car-criteria.csv")]
        target = audit.reference(audit.read_csv(audit.REPORTS / "photo-panels.csv"), keys)
        full = audit.reference(audit.read_csv(audit.REPORTS / "photo-views.csv"), keys)
        rows = audit.read_csv(audit.REPORTS / "car-ratings.csv")
        batch = audit.read_csv(audit.REPORTS / "gt4-material-ratings.csv")
        self.assertEqual(len(batch), 363)
        ranking, changes = audit.rerank(rows, batch, keys, target)
        self.assertEqual(len(ranking), len(rows))
        self.assertEqual(len(changes), len(batch))
        baseline = {r["car_id"]: float(r["photo"]) for r in rows}
        gt4 = [float(r["photo"]) - baseline[r["car_id"]] for r in ranking
               if r["car_id"].startswith("gran-turismo-4/")]
        self.assertEqual(len(gt4), 730)
        self.assertEqual(sum(d > 0 for d in gt4), 273)
        self.assertEqual(sum(d < 0 for d in gt4), 63)
        for row in batch:
            visible = audit.observed(row, keys)
            for field, value in audit.compare(visible, target).items():
                self.assertEqual(str(value), row[field])
            self.assertEqual(audit.compare(visible, full)["photo"], float(row["all_views"]))
            for field in ("archive_sha256", "sheet_sha256", "axle_sha256"):
                self.assertRegex(row[field], r"^[a-f0-9]{64}$")

    def test_wheel_review_replaces_every_gt4_row_after_material_review(self):
        keys = [r["key"] for r in audit.read_csv(audit.REPORTS / "car-criteria.csv")]
        target = audit.reference(audit.read_csv(audit.REPORTS / "photo-panels.csv"), keys)
        full = audit.reference(audit.read_csv(audit.REPORTS / "photo-views.csv"), keys)
        baseline = audit.read_csv(audit.REPORTS / "car-ratings.csv")
        materials = audit.read_csv(audit.REPORTS / "gt4-material-ratings.csv")
        wheels = audit.read_csv(audit.REPORTS / "gt4-wheel-ratings.csv")
        prior, _ = audit.rerank(baseline, materials, keys, target)
        current, changes = audit.rerank(prior, wheels, keys, target)
        self.assertEqual(len(changes), 730)
        before = {r["car_id"]: r for r in prior}
        self.assertEqual({r["car_id"] for r in wheels}, {k for k in before if k.startswith("gran-turismo-4/")})
        for row in wheels:
            previous = before[row["car_id"]]
            self.assertEqual(row["prior"], previous["rerun"])
            if "archive_sha256" in previous:
                self.assertEqual(row["before_archive_sha256"], previous["archive_sha256"])
            for field in ("before_archive_sha256", "archive_sha256", "sheet_sha256", "axle_sha256"):
                self.assertRegex(row[field], r"^[a-f0-9]{64}$")
            self.assertNotEqual(row["before_archive_sha256"], row["archive_sha256"])
        scores = audit.verified_scores(current, keys, target, full)
        self.assertEqual(len(scores), 1248)
        self.assertEqual(sum(r["photo"] > float(before[k]["photo"]) for k, r in scores.items()), 453)
        self.assertEqual(sum(r["photo"] < float(before[k]["photo"]) for k, r in scores.items()), 275)
        bad = dict(wheels[0], photo="100")
        with self.assertRaisesRegex(ValueError, "disagrees on photo"):
            audit.verified_scores([bad], keys, target, full)
        axles = audit.read_csv(audit.REPORTS / "gt4-axle-ratings.csv")
        self.assertEqual(len(axles), 4)
        previous = {r["car_id"]: r for r in wheels}
        for row in axles:
            self.assertEqual(row["before_archive_sha256"], previous[row["car_id"]]["archive_sha256"])
            self.assertNotEqual(row["before_archive_sha256"], row["archive_sha256"])
        final, _ = audit.rerank(current, axles, keys, target)
        self.assertEqual(len(audit.verified_scores(final, keys, target, full)), 1248)
        doors = audit.read_csv(audit.REPORTS / "gt4-door-ratings.csv")
        self.assertEqual(len(doors), 2)
        for row in doors:
            self.assertEqual(row["before_archive_sha256"], previous[row["car_id"]]["archive_sha256"])
            self.assertNotEqual(row["before_archive_sha256"], row["archive_sha256"])
        closed, _ = audit.rerank(final, doors, keys, target)
        self.assertEqual(len(audit.verified_scores(closed, keys, target, full)), 1248)
        glass = audit.read_csv(audit.REPORTS / "gt4-windscreen-ratings.csv")
        self.assertEqual(len(glass), 3)
        prior = {r["car_id"]: r for r in closed}
        for row in glass:
            old = prior[row["car_id"]]
            self.assertEqual(row["before_archive_sha256"], old["archive_sha256"])
            self.assertEqual(row["prior"], old["rerun"])
        current, _ = audit.rerank(closed, glass, keys, target)
        self.assertEqual(len(audit.verified_scores(current, keys, target, full)), 1248)

        lamps = audit.read_csv(audit.REPORTS / "gt4-headlamp-ratings.csv")
        self.assertEqual(len(lamps), 20)
        prior = {r["car_id"]: r for r in current}
        for row in lamps:
            old = prior[row["car_id"]]
            self.assertEqual(row["before_archive_sha256"], old["archive_sha256"])
            self.assertNotEqual(row["before_archive_sha256"], row["archive_sha256"])
            self.assertEqual(row["prior"], old["rerun"])
        updated, _ = audit.rerank(current, lamps, keys, target)
        self.assertEqual(len(audit.verified_scores(updated, keys, target, full)), 1248)

    def test_rerank_keeps_untouched_cars_and_compares_like_for_like(self):
        row = dict(car_id="a", photo=25, a=1, b=0, visible_a=1, visible_b=1)
        baseline = [row, dict(row, car_id="b", photo=65)]
        updated = dict(row, photo=100, a=2, visible_b=0)
        args = ["a", "b"], {"a": 2, "b": 2}
        ranked, delta = audit.rerank(baseline, [updated], *args)
        self.assertEqual(ranked, [baseline[1], updated])
        self.assertEqual(delta, [50])
        for invalid in ([updated, updated], [dict(updated, car_id="c")], [dict(updated, visible_a=0)]):
            with self.assertRaises(ValueError):
                audit.rerank(baseline, invalid, *args)


if __name__ == "__main__":
    unittest.main()

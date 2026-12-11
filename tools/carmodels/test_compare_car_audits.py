"""Tests for the offline audit comparison and evidence safeguards."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from compare_car_audits import compare, load_rows


class TestComparison(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.path = Path(work.name)
        self.a = dict(car_id="a", game="test", visual_donor_id="a", model="pinned",
                      composite_100=25, sheet=str(self.path / "before.png"),
                      scores={"body": 1}, nouls={"has_blur": 0.5, "has_arch": 0.8})
        self.b = dict(self.a, sheet=str(self.path / "after.png"), composite_100=24,
                      scores={"body": 1.5}, nouls={"has_blur": 0.6, "has_arch": 0.5})
        for row in (self.a, self.b):
            Path(row["sheet"]).write_bytes(b"same screenshot")

    def test_noise_on_identical_images_and_excess_penalty_boundary(self):
        row, = compare({"a": self.a}, {"a": self.b})
        self.assertTrue(row["identical_png"])
        self.assertEqual(row["new_penalties"], "has_blur")
        self.assertEqual(row["cleared_penalties"], "has_arch")
        self.assertEqual(row["delta"], -1)
        self.assertEqual(row["delta_body"], 0.5)

    def test_rejects_stale_or_unmatched_evidence(self):
        before = {"a": self.a, "b": dict(self.a, car_id="b")}
        with self.assertRaisesRegex(ValueError, "unmatched"):
            compare(before, {"a": self.b})
        self.assertEqual(len(compare(before, {"a": self.b}, subset=True)), 1)
        for patch in (dict(sheet=self.a["sheet"]), dict(model="other"), dict(scores={}),
                      dict(scores={"body": float("nan")})):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                compare({"a": self.a}, {"a": dict(self.b, **patch)})

    def test_rejects_duplicate_rows(self):
        src = self.path / "results.json"
        src.write_text(json.dumps({"results": [self.a, self.a]}))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            load_rows(src)

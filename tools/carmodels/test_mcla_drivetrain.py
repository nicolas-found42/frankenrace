import json
import struct
import unittest

from check_mcla_drivetrain import GAME, RECEIPT, ROOT, cohort, read_words, relative_gears


class MclaDrivetrainTests(unittest.TestCase):
    def test_counts_exclude_reverse_and_neutral_and_reject_invalid_words(self):
        raw = struct.pack(">IIffff", 2, 8, 45, 40, 175, 0)
        self.assertEqual(read_words(raw.hex()), (2, 6, 45, 40, 175, 0))
        with self.assertRaises(ValueError):
            read_words((raw[:4] + struct.pack(">I", 2) + raw[8:]).hex())

    def test_bias_changes_only_intermediate_relative_ratios(self):
        straight = relative_gears(6, 40, 175, 0)
        biased = relative_gears(6, 40, 175, 0.2)
        self.assertEqual((straight[0], straight[-1]), (biased[0], biased[-1]))
        self.assertNotEqual(straight[1:-1], biased[1:-1])
        self.assertEqual(biased[-1], 40 / 175)

    def test_stock_receipt_and_dual_reduction_exclusion(self):
        assets = ROOT / "assets"
        cars = {
            car["id"]: car
            for car in json.loads((assets / "cars/catalog.json").read_text())["cars"]
            if car["game"] == GAME
        }
        stock = json.loads(RECEIPT.read_text())["records"]
        authored = json.loads((assets / "vehicle_specs.json").read_text())
        focus = f"{GAME}/mcla_vp_frd_focus_04"
        authored[focus] = {
            "gears": [4.44, 2.67, 1.33, 1.08, 1.33, 1.08],
            "gearset_reduction": {"layout": "middle_gears", "ratio": 4.25},
        }
        report = cohort(stock, cars, authored)
        self.assertEqual(report["forward_counts"], {4: 14, 5: 20, 6: 30})
        self.assertEqual(report["axle_codes"], {0: 45, 1: 5, 2: 12, 3: 2})
        self.assertIn(focus, report["excluded_multi_reduction"])
        self.assertNotIn(focus, report["controls"])


if __name__ == "__main__":
    unittest.main()

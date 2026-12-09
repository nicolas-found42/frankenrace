import copy
import json
import unittest

from gt1_race_powertrain import RECEIPT, project_row


class Gt1RacePowertrainTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.receipt = json.loads(RECEIPT.read_text())

    def test_viper_uses_stock_gearbox_despite_equal_tuned_peak(self):
        row = self.receipt["rows"]["dvpgr"]
        recipes = {("shop", 163): (163, 163), (5, 15): (163, 163)}
        profile = project_row("dvpgr", row, recipes)
        self.assertEqual(profile["gears"], [2.66, 1.78, 1.3, 1.0, 0.74, 0.5])
        self.assertEqual(profile["final_drive"], 3.07)
        self.assertEqual(profile["front_drive_fraction"], 0.0)
        self.assertEqual(profile["redline_rpm"], 8500)
        self.assertAlmostEqual(profile["power_kw"], 333.327843, places=6)
        self.assertEqual(
            dict(profile["torque_curve"])[profile["torque_rpm"]], profile["torque_nm"]
        )
        self.assertEqual(
            profile["torque_curve"][0], [600, profile["torque_curve"][1][1]]
        )
        changed = copy.deepcopy(row)
        changed["recipe"] = [5, 15]
        with self.assertRaisesRegex(ValueError, "stock RACING purchase"):
            project_row("dvpgr", changed, recipes)

    def test_assumed_awd_split_and_cross_owner_preset_are_explicit(self):
        row = self.receipt["rows"]["tceer"]
        profile = project_row("tceer", row, {(12, 2): (178, 6)})
        self.assertEqual(
            profile["source"], "GT1 preset powertrain + Racing Modification"
        )
        self.assertEqual(profile["front_drive_fraction"], 0.5)
        self.assertTrue(profile["front_drive_fraction_estimated"])
        self.assertEqual(profile["final_drive"], 4.474)
        with self.assertRaisesRegex(ValueError, "active SPEC"):
            project_row("tceer", row, {(12, 2): (6, 6)})
        with self.assertRaisesRegex(ValueError, "Unqualified GT1 preset"):
            project_row("tceer", row, {(12, 2): (178, 6), (12, 3): (178, 6)})

    def test_declines_unit_corruption_and_mismatched_limiter(self):
        recipes = {("shop", 163): (163, 163), (5, 15): (163, 163)}
        row = self.receipt["rows"]["dvpgr"]
        for values in ({"limit_rpm": 6200}, {"peak_lbft_x10_at_rpm": [493, 3500]}):
            with (
                self.subTest(values=values),
                self.assertRaisesRegex(ValueError, "dyno points"),
            ):
                project_row("dvpgr", row | values, recipes)

    def test_unresolved_bodies_have_no_powertrain_receipt(self):
        self.assertEqual(self.receipt["unresolved"], ["a-odn", "c-67n"])
        self.assertTrue(
            set(self.receipt["unresolved"]).isdisjoint(self.receipt["rows"])
        )


if __name__ == "__main__":
    unittest.main()

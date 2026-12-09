"""Exercise identity, authority, and orientation guards without a source download."""
from copy import deepcopy
import unittest

from check_gt4_oem_overhangs import (
    CONTROLS,
    EVIDENCE,
    FRACTION,
    NATIVE_RECEIPT,
    ROOT,
    check_authored,
    check_donor_panel,
    check_receipt,
    read,
)

CAMARO = "gran-turismo-4/gt4_chev0001"
CAMARO_RACE = "gran-turismo-4/gt4_chev0016"
FOCUS = "gran-turismo-4/gt4_fdeu0007"
CL = "gran-turismo-4/gt4_mbnz0007"


class Gt4OemOverhangTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalog = {car["id"]: car for car in read(ROOT / "assets/cars/catalog.json")["cars"]}
        cls.approvals = read(EVIDENCE / "registry/projection.json")["qualified_european_approval_families"]
        cls.authored = read(ROOT / "assets/vehicle_specs.json")
        cls.receipt = read(CONTROLS)
        cls.profiles = check_receipt(cls.receipt, cls.catalog, cls.approvals)

    def test_rejects_adjacent_model_year(self):
        receipt = deepcopy(self.receipt)
        receipt["records"][CAMARO]["year"] = "1970"
        with self.assertRaisesRegex(ValueError, "exact roster identity changed"):
            check_receipt(receipt, self.catalog, self.approvals)

    def test_rejects_type_approval_range(self):
        receipt = deepcopy(self.receipt)
        approval = receipt["records"][FOCUS]["approvals"][0]["projection_mm"]
        approval["rearOverhangMaximum"] = approval["rearOverhangMinimum"] + 1
        with self.assertRaisesRegex(ValueError, "approval range"):
            check_receipt(receipt, self.catalog, self.approvals)

    def test_rejects_disagreeing_type_approval_variants(self):
        receipt = deepcopy(self.receipt)
        receipt["records"][FOCUS]["approvals"][0]["projection_mm"]["rearOverhangMinimum"] += 1
        with self.assertRaisesRegex(ValueError, "type approvals disagree"):
            check_receipt(receipt, self.catalog, self.approvals)

    def test_rejects_unreported_front_described_as_direct(self):
        receipt = deepcopy(self.receipt)
        for record in receipt["records"][CL]["approvals"]:
            record["projection_mm"]["chFrontOverhangMinimum"] = None
        with self.assertRaisesRegex(ValueError, "differs from the qualified projection"):
            check_receipt(receipt, self.catalog, self.approvals)

    def test_rejects_production_geometry_on_race_alias(self):
        authored = deepcopy(self.authored)
        authored[CAMARO_RACE] = authored[CAMARO]
        with self.assertRaisesRegex(ValueError, "excluded alias"):
            check_authored(self.profiles, self.receipt, authored)

    def test_rejects_reversed_authored_fraction(self):
        authored = deepcopy(self.authored)
        authored[CAMARO][FRACTION] = 1 - authored[CAMARO][FRACTION]
        with self.assertRaisesRegex(ValueError, "authored front_overhang_fraction differs"):
            check_authored(self.profiles, self.receipt, authored)

    def test_replays_external_panel_and_wrong_identity_challenges(self):
        check_authored(self.profiles, self.receipt, self.authored)
        replay = check_donor_panel(self.receipt, self.approvals, read(NATIVE_RECEIPT))
        metrics = replay["metrics"]
        normalized = metrics["scaled_native_oem_total_mm"]
        self.assertEqual(normalized["distinct_body_groups"], 15)
        self.assertLess(normalized["mean_absolute_error_mm"], metrics["equal_oem_total_mm"]["mean_absolute_error_mm"])
        self.assertLess(normalized["mean_absolute_error_mm"], metrics["reversed_scaled_native_oem_total_mm"]["mean_absolute_error_mm"])
        negatives = replay["false_alias_controls"]
        self.assertEqual(len(negatives), 8)
        # Dimension closeness does not establish variant identity.
        self.assertEqual(sum(
            max(abs(row["active_length_difference_mm"]), abs(row["active_wheelbase_difference_mm"])) <= 7
            for row in negatives.values()
        ), 7)


if __name__ == "__main__":
    unittest.main()

import unittest
from copy import deepcopy

from check_japan_steering import RECEIPT, ROOT, check, estimate, read


class JapaneseSteeringTests(unittest.TestCase):
    def setUp(self):
        self.receipt = read(RECEIPT)
        self.catalog = {row["id"]: row for row in read(ROOT / "assets/cars/catalog.json")["cars"]}
        self.authored = read(ROOT / "assets/vehicle_specs.json")
        self.ident = "gran-turismo-4/gt4_subr0014"

    def test_authored_round_trip_accepts_road_grades_only(self):
        result = check(self.receipt, self.catalog, self.authored)
        self.assertEqual(result.keys(), self.receipt.keys())
        self.assertNotIn("gran-turismo-4/gt4_hond0035", result)  # Touring car
        self.assertNotIn("gran-turismo/gt_simulation_av16n", result)  # Later Roadster V-Special

    def test_wrong_identity_or_measurement_basis_refused(self):
        car = self.catalog[self.ident]
        row = self.receipt[self.ident]
        for updates in (
            {"name": "Subaru LEGACY B4 RS '98"}, {"year": 2003}, {"market": "Europe"},
            {"front_steered_rear_unsteered": False}, {"locator": "4WS equipped"},
            {"radius_semantics": "wall_to_wall_diameter"}, {"outer_radius_m": 11.2},
            {"outer_radius_m": 5.4}, {"front_track_m": 1465.0},
            {"source": "https://example.org/wrong-market"},
        ):
            with self.subTest(updates=updates), self.assertRaises(ValueError):
                estimate(car, row | updates)

    def test_asset_override_drift_refused(self):
        props = deepcopy(self.authored)
        props[self.ident]["estimated"]["steering_lock_rad"] = 0.46
        with self.assertRaises(ValueError):
            check(self.receipt, self.catalog, props)


if __name__ == "__main__":
    unittest.main()

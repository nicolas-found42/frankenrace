"""Offline comparison of the stock asset to the scoped original-game receipts."""

import json
import unittest
from pathlib import Path

from check_gt1_race_bodies import (
    chassis_catalog_projection,
    chassis_projection,
    chassis_sha256,
)
from check_gt4_original_gears import (
    gearbox_projection,
    projection_digest,
    stock_catalog_projection,
)

ROOT = Path(__file__).resolve().parents[2]


def read(path):
    return json.loads((ROOT / path).read_bytes())


class ScopedStockReceiptTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.gt1 = read("evidence/vehicle-sources/gt1-race-body-check.json")
        cls.gt4 = read("evidence/vehicle-sources/gt4-original-gears-check.json")
        cls.catalog = read("assets/cars/catalog.json")
        cls.stock = read("assets/gt_stock.json")

    def gt1_sha(self, stock):
        return chassis_sha256(
            chassis_projection(stock, **self.gt1["gt1_chassis_cohorts"])
        )

    def gt4_sha(self, stock):
        return projection_digest(
            gearbox_projection(
                stock,
                self.gt4["stock_generated_ids"],
                self.gt4["stock_variator_records"],
            )
        )

    def test_current_asset_matches_original_scoped_replays(self):
        self.assertEqual(
            self.gt1_sha(self.stock), self.gt1["gt1_chassis_fields_sha256"]
        )
        self.assertEqual(
            chassis_sha256(
                chassis_catalog_projection(
                    self.catalog["cars"], self.gt1["gt1_chassis_cohorts"]["configured"]
                )
            ),
            self.gt1["gt1_catalog_fields_sha256"],
        )
        self.assertEqual(
            self.gt4_sha(self.stock), self.gt4["donor_transmission_fields_sha256"]
        )
        self.assertEqual(
            projection_digest(stock_catalog_projection(self.catalog)),
            self.gt4["stock_catalog_identities_sha256"],
        )

    def test_experiment_ignores_out_of_scope_changes(self):
        chassis_id = self.gt1["gt1_chassis_cohorts"]["configured"][0]
        gears_id = self.gt4["stock_generated_ids"][0]
        stock = self.stock | {
            chassis_id: self.stock[chassis_id]
            | {"power_kw": 999, "front_overhang_fraction": 0.49},
            gears_id: self.stock[gears_id] | {"mass_kg": 999, "length_m": 9},
        }
        self.assertEqual(self.gt1_sha(stock), self.gt1_sha(self.stock))
        self.assertEqual(self.gt4_sha(stock), self.gt4_sha(self.stock))

    def test_verified_values_and_unresolved_chassis_mutations_fail(self):
        chassis_id = self.gt1["gt1_chassis_cohorts"]["configured"][0]
        gears_id = self.gt4["stock_generated_ids"][0]
        stock = self.stock | {
            chassis_id: self.stock[chassis_id] | {"mass_kg": 999},
            gears_id: self.stock[gears_id] | {"final_drive": 9.0},
        }
        self.assertNotEqual(self.gt1_sha(stock), self.gt1_sha(self.stock))
        self.assertNotEqual(self.gt4_sha(stock), self.gt4_sha(self.stock))
        unresolved = self.gt1["gt1_chassis_cohorts"]["unresolved"][0]
        stock[unresolved] = stock[unresolved] | {"mass_kg": 999}
        with self.assertRaisesRegex(ValueError, "Unresolved GT1 alias"):
            self.gt1_sha(stock)

import json
import unittest
from pathlib import Path

from mc3_overhang import PREVIEW_PROFILE, SOURCE, enroll, longitudinal_axes, projection

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/midnight-overhang"


def load(path):
    return json.loads(path.read_bytes())


class StockOverhangs(unittest.TestCase):
    def test_wheel_anchor_basis_and_stagger(self):
        slots = [
            {"axle": 0, "translation": [-0.8, 0.3, -1.4]},
            {"axle": 0, "translation": [0.8, 0.3, -1.4]},
            {"axle": 1, "translation": [-0.8, 0.3, 1.5]},
            {"axle": 1, "translation": [0.8, 0.3, 1.5]},
        ]
        self.assertEqual(longitudinal_axes(slots), (-1.4, 1.5))
        self.assertIsNone(longitudinal_axes(slots[:2]))
        slots[0]["translation"][2] -= 0.01
        self.assertIsNone(longitudinal_axes(slots))
        slots[0]["translation"][2] = 1.4
        self.assertIsNone(longitudinal_axes(slots))

    def test_dimension_overlays_gate_normalized_transfer(self):
        model = {"length_m": 5.0}
        original = {"front_m": 0.8, "rear_m": 1.2, "length_m": 5.0, "wheelbase_m": 3.0}
        self.assertEqual(
            enroll(model, original, {"wheelbase_m": 3.0}, {}, {}),
            {"front_overhang_fraction": 0.4, "front_overhang_source": SOURCE},
        )
        # Separate absolute differences pass, while their sum exceeds the guard.
        active = {"length_m": 5.03, "wheelbase_m": 2.96}
        self.assertEqual(enroll(model, original, {"wheelbase_m": 3.0}, {}, active), {})
        self.assertEqual(enroll(model, None, {}, {}, {}), {})

    def test_stock_asset_matches_all_qualified_derived_receipts(self):
        stock = load(ROOT / "assets/additional_stock.json")
        receipt = load(EVIDENCE / "mc3-projection.json")
        actual = projection(stock)
        self.assertEqual(actual["native_index_sha256"], receipt["native_index_sha256"])
        self.assertEqual(actual["preview_index_sha256"], receipt["preview_index_sha256"])
        generated = receipt["donor_fractions"]
        self.assertEqual(len(generated), 53)
        for ident, expected_frac in generated.items():
            self.assertEqual(actual["donor_fractions"].get(ident), expected_frac)
        self.assertEqual(generated.keys(), receipt["admitted_geometry"].keys())
        for ident, row in receipt["admitted_geometry"].items():
            with self.subTest(ident=ident):
                nose, tail = row["body_endpoint_z_m"]
                front, rear = row["axle_z_m"]
                self.assertTrue(nose < front < 0 < rear < tail)
                self.assertEqual(row["stock_variant"], PREVIEW_PROFILE)
                self.assertEqual(row["native_vehicle_code"], ident.split("/mc3_", 1)[1])
                fraction = round((front - nose) / ((front - nose) + (tail - rear)), 8)
                self.assertEqual(generated[ident], fraction)
                length_delta = row["active_length_m"] - (tail - nose)
                wheelbase_delta = row["active_wheelbase_m"] - (rear - front)
                self.assertLessEqual(
                    max(
                        abs(length_delta),
                        abs(wheelbase_delta),
                        abs(length_delta - wheelbase_delta),
                    ),
                    0.05,
                )
        self.assertTrue(
            all(ident.startswith("midnight-club-3-remix/") for ident in generated)
        )
        self.assertTrue(any(share < 0.5 for share in generated.values()))
        self.assertTrue(any(share > 0.5 for share in generated.values()))
        self.assertNotIn("midnight-club-3-remix/mc3_vp_impalass_cop_a_96", generated)
        self.assertNotIn("midnight-club-3-remix/mc3_vp_corvettez06_03", generated)

    def test_factory_profile_projection_and_package_exclusions(self):
        profiles = load(ROOT / "assets/vehicle_specs.json")
        controls = load(EVIDENCE / "oem-controls.json")
        receipt = load(EVIDENCE / "oem-admission.json")["factory_cases"]
        catalog = {
            row["id"]: row for row in load(ROOT / "assets/cars/catalog.json")["cars"]
        }
        factories = {
            ident: row
            for row in controls["independent_factory"]
            for ident in row["ids"]
        }
        self.assertEqual(len(receipt), 6)
        for ident, expected in receipt.items():
            with self.subTest(ident=ident):
                row = catalog[ident]
                self.assertEqual(row["name"], expected["identity"])
                self.assertEqual(row["year"], expected["catalog_year"])
                factory = factories[ident]
                profile = profiles[ident]
                fraction = factory["front"] / (factory["front"] + factory["rear"])
                self.assertAlmostEqual(
                    profile["front_overhang_fraction"], fraction, places=12
                )
                provenance = profile["evidence"]
                self.assertEqual(
                    provenance["field_sources"]["front_overhang_fraction"],
                    factory["source"],
                )
                self.assertEqual(
                    provenance["field_source_types"]["front_overhang_fraction"],
                    "manufacturer_document",
                )
                length, wheelbase = (
                    profile[key] for key in ("length_m", "wheelbase_m")
                )
                self.assertEqual(
                    expected["active_dimensions_m"],
                    {"length_m": length, "wheelbase_m": wheelbase},
                )
                scale = {"mm": 1, "in": 25.4}[factory["unit"]]
                for axis, share, recorded_error in zip(
                    ("front", "rear"),
                    (fraction, 1 - fraction),
                    expected["active_front_rear_projection_error_mm"],
                    strict=True,
                ):
                    error = (length - wheelbase) * share * 1000 - factory[axis] * scale
                    self.assertAlmostEqual(error, recorded_error, places=7)
                    self.assertLess(abs(error), 3)
        for negative in controls["identity_negatives"]:
            self.assertNotIn(
                "front_overhang_fraction", profiles.get(negative["id"], {})
            )

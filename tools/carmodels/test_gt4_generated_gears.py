"""Stock equipment and original R5900 output controls for GT4's gear builder."""

import hashlib
import json
from pathlib import Path
import struct
import unittest

from extract_gt_stock import gt4_cvt_fields, gt4_fixed_gear_fields
from gt4_generated_gears import build_ratios, stock_gear_fields, tire_radius

# Original Play! output words for 150, 200, 250, 300, 340, and 400 km/h.
# Same inputs in every case: 8500 rpm, 3.353 final, nominal 250/30R18.
# Each string is the original signed little-endian reverse and forward slots.
ORIGINAL = {
    5: (
        "90143016b10faf0b28098e07",
        "8510ed114f0c0209f506aa05",
        "260e700f4b0a6807a3058804",
        "9e0cd70df6085806c104c703",
        "c00bf00c3008b8053d045503",
        "d20afc0b54070405a703d502",
    ),
    6: (
        "bb1428167710bf0c470aa2088e07",
        "f11037121f0df909ea078e06aa05",
        "c10ef50f260b52087f064e058804",
        "610d8d0edd093a078e057904c703",
        "9f0cca0d1f0997060005fc035503",
        "da0b080d5208e20561046f03d502",
    ),
    7: (
        "2c1573165a11d30d5b0b9d0965088e07",
        "a511d512160e000be00866075e06aa05",
        "ac0fd510310c55096507110627058804",
        "7c0ea80ffb0a3e086b062f055804c703",
        "e10d120f4e0a9e07d905aa04de035503",
        "570d960e9a09ef06370515045503d502",
    ),
    9: (
        "5f262f29f21d73165a11d30d5b0b9d0965088e07",
        "9c2154247719a212160e000be00866075e06aa05",
        "5f1f242213177c10310c55096507110627058804",
        "791e6121c2152d0ffb0a3e086b062f055804c703",
        "5e1e6f212d157e0e4e0a9e07d905aa04de035503",
        "f31e5322d414db0d9a09ef06370515045503d502",
    ),
}

# BMW M3 GTR ALMS '01 stock PAL input and original US constructor gear outputs.
M3_GEAR = bytes.fromhex(
    "000000000000000000000000000000000000000000000000d0078813190d0000000003000601152d2200000000"
)
M3_ENGINE = bytes(81) + bytes([90])
M3_DRIVETRAIN = bytes(16) + bytes([0, 254])
M3_TIRES = {
    "front_tire": {"width_mm": 270, "aspect": 35, "rim_inches": 18},
    "rear_tire": {"width_mm": 270, "aspect": 40, "rim_inches": 18},
}
M3_EQUIPMENT = bytes.fromhex("d10e3010b60abd07df05ad04e903")


class StockGearTests(unittest.TestCase):
    def test_shipped_ratios_match_all_original_opcode_outputs(self):
        root = Path(__file__).resolve().parents[2]
        receipt = json.loads((root / "evidence/vehicle-sources/gt4-original-gears-check.json").read_text())
        stock = json.loads((root / "assets/gt_stock.json").read_text())
        selected = {}
        for car in receipt["stock_generated_ids"]:
            row = stock[car]
            ratios = [row["reverse_ratio"], *row["gears"]]
            words = [round(ratio * 1000) for ratio in ratios]
            self.assertEqual(ratios, [word / 1000 for word in words], car)
            selected[car] = words
        self.assertEqual(len(selected), 127)
        self.assertEqual(sum(map(len, selected.values())), 854)
        packed = json.dumps(selected, sort_keys=True, separators=(",", ":")).encode()
        self.assertEqual(hashlib.sha256(packed).hexdigest(), receipt["stock_result_sha256"])

    def test_native_variator_reads_bounds_and_powered_reverse_only_for_mode_one(self):
        gear = bytearray(45)
        struct.pack_into("<2h", gear, 0, 2367, 407)
        struct.pack_into("<4h", gear, 22, 4226, 5777, 5777, 5777)
        gear[35:38] = bytes((1, 2, 0))
        self.assertEqual(
            gt4_cvt_fields(gear),
            {
                "cvt": {"min_ratio": 0.407, "max_ratio": 2.367},
                "reverse_ratio": 4.226,
                "final_drive": 5.777,
            },
        )
        for mode in (0, 2, 3, 4):
            with self.subTest(mode=mode):
                alternate = gear.copy()
                alternate[35] = mode
                self.assertIsNone(gt4_cvt_fields(alternate))
        for offset, value in ((2, 0), (22, 0), (24, 5000), (30, 3000), (36, 1), (37, 1), (41, 1)):
            with self.subTest(offset=offset):
                alternate = gear.copy()
                if offset < 35:
                    struct.pack_into("<h", alternate, offset, value)
                else:
                    alternate[offset] = value
                with self.assertRaisesRegex(ValueError, "stock variator"):
                    gt4_cvt_fields(alternate)

    def test_fixed_gear_constructor_limits_and_truncation(self):
        for raw, count, reverse, expected in [
            (
                [3800, 2235, 1520, 1156, 914, 816],
                5,
                3545,
                [3.8, 2.235, 1.52, 1.156, 0.914],
            ),
            (
                [3730, 2950, 1950, 1340, 1000, 800],
                5,
                2760,
                [3.73, 2.95, 1.95, 1.34, 1.0],
            ),
            ([3382, 2013, 1312, 1000, 0], 5, 3365, [3.382, 2.013, 1.312, 1.0]),
            ([3500, 99, 1200], 3, 3000, [3.5]),
        ]:
            with self.subTest(raw=raw, count=count):
                gear = bytearray(45)
                struct.pack_into(f"<{len(raw)}h", gear, 0, *raw)
                struct.pack_into("<h", gear, 22, reverse)
                self.assertEqual(
                    gt4_fixed_gear_fields(gear, count),
                    {
                        "gear_count": len(expected),
                        "gears": expected,
                        "reverse_ratio": reverse / 1000,
                    },
                )

    def test_fixed_gear_constructor_rejects_unobserved_scalar_fallbacks(self):
        for first, reverse in [(99, 3000), (3500, 99)]:
            with self.subTest(first=first, reverse=reverse):
                gear = bytearray(45)
                struct.pack_into("<h", gear, 0, first)
                struct.pack_into("<h", gear, 22, reverse)
                with self.assertRaisesRegex(ValueError, "first or reverse ratio"):
                    gt4_fixed_gear_fields(gear, 1)

    def test_original_numeric_controls(self):
        radius = tire_radius(50, 18, 6)
        for count, controls in ORIGINAL.items():
            for speed, expected in zip(
                (150, 200, 250, 300, 340, 400), controls, strict=True
            ):
                with self.subTest(count=count, speed=speed):
                    ratios = build_ratios(count, 85, speed, 3353, radius)
                    self.assertEqual(
                        struct.pack(f"<{count + 1}h", *ratios), bytes.fromhex(expected)
                    )

    def test_original_stock_constructor(self):
        actual = stock_gear_fields(M3_GEAR, M3_ENGINE, M3_DRIVETRAIN, M3_TIRES)
        ratios = [actual["reverse_ratio"], *actual["gears"]]
        self.assertEqual(actual["final_drive"], 3.353)
        self.assertEqual(
            struct.pack("<7h", *(round(v * 1000) for v in ratios)), M3_EQUIPMENT
        )

    def test_rejects_direct_and_auxiliary_gear_rows(self):
        for offset, replacement in ((37, 0), (41, 1), (35, 3)):
            with self.subTest(offset=offset):
                gear = bytearray(M3_GEAR)
                gear[offset] = replacement
                with self.assertRaises(ValueError):
                    stock_gear_fields(gear, M3_ENGINE, M3_DRIVETRAIN, M3_TIRES)

    def test_awd_axle_branch_uses_native_submode(self):
        def final_gear(submode):
            mode = bytes(16) + bytes([2, submode])
            return stock_gear_fields(M3_GEAR, M3_ENGINE, mode, M3_TIRES)["gears"][-1]

        self.assertEqual(final_gear(0), 0.961)
        self.assertEqual(final_gear(2), 1.001)


if __name__ == "__main__":
    unittest.main()

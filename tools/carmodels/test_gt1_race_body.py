import struct
import unittest

from gt1_race_body import (
    default_reverse_ratios,
    equipped_rows,
    race_body_candidates,
    selected_body,
    unique_field_values,
    word,
)


def spec(code, kg):
    row = bytearray(424)
    row[:5] = code.encode("ascii")
    struct.pack_into("<H", row, 0x5A, kg)
    return row


def part(owner, percentage, width, price):
    row = bytearray(32)
    struct.pack_into("<3H", row, 0, 1570, 1540, width)
    row[7] = percentage
    struct.pack_into("<HI", row, 0x0E, owner, price)
    return row


def equipment(spec_id, racing_id=0, lightweight=0):
    row = bytearray(108)
    struct.pack_into("<H", row, 0, spec_id)
    struct.pack_into("<H", row, 0x18, lightweight)
    struct.pack_into("<H", row, 0x22, racing_id)
    return row


class Gt1RaceBodyTests(unittest.TestCase):
    def test_default_reverse_requires_an_exact_body_and_forward_gearset(self):
        stock = spec("dvpgn", 1470)
        stock[0x2A] = 2
        forward = (2660, 1780, 0, 0, 0, 0, 0, 3070)
        struct.pack_into("<H8H", stock, 0x18, 2900, *forward)
        archive = {"dvpgn", "dvpgr"}
        self.assertEqual(
            default_reverse_ratios(archive, [stock], [equipment(1)], []),
            {"dvpgn": 2.9},
        )
        self.assertEqual(default_reverse_ratios(archive, [stock], [], []), {})
        self.assertEqual(
            default_reverse_ratios(archive, [stock], [equipment(1, racing_id=1)], []),
            {},
        )
        selected = equipment(1)
        struct.pack_into("<H", selected, 0x14, 1)
        struct.pack_into("<8H", selected, 0x2E, *forward)
        kit = bytes([2]) + bytes(67)
        self.assertEqual(
            default_reverse_ratios(archive, [stock], [selected], [kit]),
            {"dvpgn": 2.9},
        )
        struct.pack_into("<H", selected, 0x3C, 4333)
        self.assertEqual(
            default_reverse_ratios(archive, [stock], [selected], [kit]), {}
        )
        struct.pack_into("<8H", selected, 0x2E, *forward)
        self.assertEqual(
            default_reverse_ratios(
                archive, [stock], [selected], [bytes([3]) + bytes(67)]
            ),
            {},
        )
        with self.assertRaisesRegex(ValueError, "Invalid GT1 default SPEC"):
            default_reverse_ratios(archive, [stock], [selected, selected], [kit])
        struct.pack_into("<H", stock, 0x18, 0)
        self.assertEqual(
            default_reverse_ratios(archive, [stock], [selected], [kit]), {}
        )

    def test_native_exact_body_lookup_and_variant_fallback(self):
        archive = {"dvpgn", "dvpgr", "d-pgr", "n590n"}
        self.assertEqual(selected_body("dvpgn", 0, archive), "dvpgn")
        self.assertEqual(selected_body("dvpgn", 163, archive), "dvpgr")
        self.assertEqual(selected_body("d-pgr", 163, archive), "d-pgr")
        self.assertEqual(selected_body("n590n", 163, archive), "n590n")

    def test_shop_install_clears_prior_lightweight(self):
        stock = equipment(0xA001, lightweight=3)
        shipped, purchased = list(
            equipped_rows([[stock]], [part(1, 67, 1923, 8500000)])
        )
        self.assertEqual(word(shipped[1], 0x18), 3)
        self.assertEqual(word(purchased[1], 0x18), 0)
        self.assertEqual(word(purchased[1], 0x22), 1)

    def test_cross_owner_uses_active_spec_and_selected_part(self):
        s = [spec("tcegn", 1450), spec("tceen", 1380)]
        parts = [part(1, 72, 1750, 0)]
        setups = [[equipment(1), equipment(2)], [equipment(0x1002, racing_id=1)]]
        candidates = race_body_candidates({"tcegn", "tceen", "tceer"}, s, parts, setups)
        self.assertEqual(set(candidates), {"tceer"})
        self.assertEqual(
            unique_field_values(candidates["tceer"]),
            {
                "mass_kg": 993,
                "width_mm": 1750,
                "front_tread_mm": 1570,
                "rear_tread_mm": 1540,
            },
        )

    def test_shared_body_can_withhold_only_conflicting_fields(self):
        fields = {
            "mass_kg": 984,
            "width_mm": 1923,
            "front_tread_mm": 1574,
            "rear_tread_mm": 1599,
        }
        self.assertEqual(
            unique_field_values([fields, dict(fields, mass_kg=1249)]),
            {field: value for field, value in fields.items() if field != "mass_kg"},
        )


if __name__ == "__main__":
    unittest.main()

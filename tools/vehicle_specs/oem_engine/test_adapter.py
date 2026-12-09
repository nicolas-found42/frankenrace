import copy
import tempfile
import unittest
from pathlib import Path

import adapter

SILVERADO_PAGE = """Silverado SS AWD  04
Vortec high-output 6000 V8 SFI
    345 hp @ 5200 rpm
    380 lb.-ft. of torque @ 4000 rpm
    standard on Silverado SS models
04CHESILSPE01
"""
KIT_TITLE = "2004 Chevrolet Silverado Truck Restoration Kit"
OPTIONS_PAGE = f"{KIT_TITLE}\nNP3\n[Transfer Case, All-Wheel Drive\nNP8\n[Transfer Case Active, 2 Speed Push Button Control\n"
TRANSFER_PAGE = f"""{KIT_TITLE}
Transfer Case - NVG 149-NP3 (One Speed Automatic)

The NVG 149 RPO NP3 is a single speed, single mode transfer case. The mode is full-time all wheel
drive. It has a planetary differential gear set that splits the torque, normally 38 percent to the front wheels
and 62 percent to the rear wheels.

In hump mode, the coupling can bias torque 100 percent to one axle.
"""


class OemEngineTest(unittest.TestCase):
    def setUp(self):
        self.receipt = adapter.load(adapter.EVIDENCE / "g500-manual-page-312.json")

    def test_g500_fields(self):
        fields = adapter.g500_fields(self.receipt, 292)
        self.assertEqual(
            {key: datum[0] for key, datum in fields.items()},
            {
                "power_rpm": 5500,
                "torque_nm": 454,
                "torque_rpm": 2800,
                "redline_rpm": 6000,
            },
        )

    def test_g500_exact_market_model_year_and_engine(self):
        for key, value in (("year", 2004), ("market", "Germany"), ("page", 311)):
            with self.subTest(key=key):
                altered = copy.deepcopy(self.receipt)
                altered[key] = value
                with self.assertRaisesRegex(
                    ValueError, "year, market, or printed page"
                ):
                    adapter.g500_fields(altered, 292)

        for key, value in (
            ("model", "G 55 AMG"),
            ("type", "463.246"),
            ("engine", "112"),
        ):
            with self.subTest(key=key):
                altered = copy.deepcopy(self.receipt)
                altered["rows"][0][key] = value
                with self.assertRaisesRegex(ValueError, "standard G 500 column"):
                    adapter.g500_fields(altered, 292)

        self.receipt["rows"] = self.receipt["rows"][1:]
        with self.assertRaisesRegex(ValueError, "standard G 500 column"):
            adapter.g500_fields(self.receipt, 292)

    def test_g500_rejects_wrong_rating_and_definition(self):
        for key, value, reason in (
            ("power", "292 PS/5500 rpm", "mechanical hp"),
            ("power", "349 hp/5500 rpm", "reviewed EPA control"),
            ("power_si", "215 kW/5500 rpm", "SI equivalent contradicts"),
            ("torque", "454 hp/2800 rpm", "expected torque"),
            ("torque_label", "Output acc. to SAE J 1349", "wrong torque source label"),
            (
                "limit_label",
                "Maximum output engine speed",
                "wrong engine speed source label",
            ),
        ):
            with self.subTest(key=key, value=value):
                altered = copy.deepcopy(self.receipt)
                altered["rows"][0][key] = value
                with self.assertRaisesRegex(ValueError, reason):
                    adapter.g500_fields(altered, 292)

    def test_silverado_fields_and_no_redline(self):
        fields = adapter.silverado_fields(SILVERADO_PAGE, 345)
        self.assertEqual(set(fields), {"power_rpm", "torque_nm", "torque_rpm"})
        self.assertEqual(fields["power_rpm"][0], 5200)
        self.assertAlmostEqual(fields["torque_nm"][0], 515.2108204)
        self.assertEqual(fields["torque_rpm"][0], 4000)

    def test_silverado_wrong_scope_or_wrong_ratings(self):
        for old, new, reason in (
            ("04CHESILSPE01", "05CHESILSPE01", "sheet identifier"),
            ("Silverado SS AWD", "Silverado SS 2WD", "AWD price row"),
            (
                "Vortec high-output 6000 V8 SFI",
                "Vortec 6000 V8 SFI",
                "high-output 6000",
            ),
            (
                "standard on Silverado SS models",
                "standard on 1500HD",
                "does not name Silverado SS",
            ),
            ("345 hp", "345 PS", "rated hp"),
            ("345 hp", "300 hp", "reviewed EPA control"),
            ("380 lb.-ft.", "380 hp", "rated torque"),
        ):
            with (
                self.subTest(old=old, new=new),
                self.assertRaisesRegex(ValueError, reason),
            ):
                adapter.silverado_fields(SILVERADO_PAGE.replace(old, new), 345)

    def test_pinned_sources_reject_changed_bytes(self):
        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            path = directory / "doc.pdf"
            path.write_bytes(b"another source")
            entry = {"file": path.name, "sha256": "0" * 64}
            with self.assertRaisesRegex(ValueError, "source hash differs"):
                adapter.source_file(directory, entry, restore=False)

    def test_silverado_nominal_front_fraction(self):
        self.assertEqual(
            adapter.silverado_drive_fraction(OPTIONS_PAGE, TRANSFER_PAGE)[0], 0.38
        )

    def test_silverado_rejects_wrong_transfer_case_or_torque_split(self):
        for old, new, reason in (
            ("149-NP3", "261-NP2", "normal specification"),
            ("full-time", "part-time", "wrong transfer-case drive mode"),
            ("normally", "when locked", "normal front and rear torque split"),
            (
                "38 percent to the front wheels",
                "62 percent to the front wheels",
                "differs",
            ),
            (
                "62 percent to the rear wheels",
                "38 percent to the rear wheels",
                "differs",
            ),
            ("front wheels", "rear wheels", "normal front and rear torque split"),
        ):
            with (
                self.subTest(old=old, new=new),
                self.assertRaisesRegex(ValueError, reason),
            ):
                adapter.silverado_drive_fraction(
                    OPTIONS_PAGE, TRANSFER_PAGE.replace(old, new)
                )

        with self.assertRaisesRegex(ValueError, "differs"):
            swapped = (
                TRANSFER_PAGE.replace("38", "XX")
                .replace("62", "38")
                .replace("XX", "62")
            )
            adapter.silverado_drive_fraction(OPTIONS_PAGE, swapped)
        with self.assertRaisesRegex(ValueError, "NP3 all-wheel-drive option"):
            adapter.silverado_drive_fraction(
                OPTIONS_PAGE.replace("NP3", "NP8"), TRANSFER_PAGE
            )
        with self.assertRaisesRegex(ValueError, "wrong Chevrolet kit year"):
            adapter.silverado_drive_fraction(
                OPTIONS_PAGE.replace("2004", "2005"), TRANSFER_PAGE
            )


if __name__ == "__main__":
    unittest.main()

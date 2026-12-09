import json
import unittest

from check_gt_height import (
    GT1_SOURCE,
    GT4_SOURCE,
    RECEIPT,
    ROOT,
    retained_rows,
    verify_stock,
)
from extract_gt_stock import native_height_fields


class GtExteriorHeightTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.receipt = json.loads(RECEIPT.read_text())
        cls.rows = retained_rows(cls.receipt)
        cls.stock = json.loads((ROOT / "assets/gt_stock.json").read_text())

    def test_native_tags_and_unit_conversion(self):
        self.assertEqual(
            native_height_fields(1170, GT1_SOURCE),
            {
                "height_m": 1.170,
                "height_source": GT1_SOURCE,
            },
        )
        self.assertEqual(native_height_fields(0, GT4_SOURCE), {})
        self.assertEqual(native_height_fields(-1, GT4_SOURCE), {})
        verify_stock(self.rows, self.stock)

    def test_alternate_display_and_render_height_cannot_replace_native(self):
        id = "gran-turismo-4/gt4_mbnz0002"
        self.assertEqual(self.stock[id]["height_m"], 1.102)
        for unexpected in (1.119, 1.003390551, 0.0):
            with self.subTest(unexpected=unexpected):
                altered = {**self.stock, id: {**self.stock[id], "height_m": unexpected}}
                with self.assertRaisesRegex(ValueError, "exterior height differs"):
                    verify_stock(self.rows, altered)

    def test_base_stock_height_is_not_an_exact_racing_body_dimension(self):
        base = "gran-turismo/gt_simulation_ccrcn"
        race = "gran-turismo/gt_simulation_ccrcr"
        self.assertEqual(self.stock[base]["height_m"], 1.212)
        self.assertNotIn("height_m", self.stock[race])
        self.assertNotIn("height_source", self.stock[race])
        altered = {
            **self.stock,
            race: {**self.stock[race], "height_m": self.stock[base]["height_m"]},
        }
        with self.assertRaisesRegex(ValueError, "height ID set differs"):
            verify_stock(self.rows, altered)

    def test_gt1_locator_is_record_offset_and_field_offset(self):
        id = "gran-turismo/gt_simulation_hnsxn"
        height, index, offset = self.receipt["rows"][id]
        self.assertEqual(offset, 24 + 424 * index + 14)
        bad_rows = {**self.receipt["rows"], id: [height, index, offset + 2]}
        with self.assertRaisesRegex(ValueError, "SPEC byte locator"):
            retained_rows({**self.receipt, "rows": bad_rows})


if __name__ == "__main__":
    unittest.main()

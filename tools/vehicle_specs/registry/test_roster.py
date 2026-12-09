"""Focused checks for ambiguous trims and field-independent geometry."""
import unittest

from roster import evaluate_car, same_approval_identity


def approval(name, *, body=163, doors="2", approval_date="2003-10-09",
             expiry="2005-12-31", width=1815):
    return {
        "makeName": "NISSAN", "commercialName": name, "type": "Z33", "versionNo": 0,
        "vehicleCategoryCode": "M1", "chVehicleBodyFormCode": body, "chNrOfDoors": doors,
        "dateOfApproval": approval_date, "dateOfApprovalExpiry": expiry,
        "maximumNetPower": 206, "lengthMinimum": 4310, "widthMinimum": width,
        "axleSpacingMinimum12": 2650,
    }


class ApprovalQualification(unittest.TestCase):
    def evaluate(self, title, variant, approvals, *, year="2005", **fields):
        car = {"name": title, "class": "showroom", "year": year}
        profile = {
            "power_kw": 206, "references": ["https://uk.nissannews.com/en-GB/releases/z-start"],
            "variant": variant, **fields,
        }
        return evaluate_car(car, profile, approvals, {"350Z": set(approvals)}, {"NISSAN"})

    def test_coupe_and_roadster_use_different_body_codes(self):
        approvals = {
            "1NA259:0": approval("350Z"),
            "1NA285:0": approval("350Z Roadster", body=176),
            "example-sedan:0": approval("350Z", doors="4"),
        }
        coupe, _ = self.evaluate("Nissan 350Z Coupe (Z33)", "2005 European coupe", approvals)
        roadster, _ = self.evaluate("Nissan 350Z Roadster (Z33)", "2005 European roadster", approvals)
        self.assertEqual(coupe["trim_supported_candidate_ids"], ["1NA259:0"])
        self.assertEqual(roadster["trim_supported_candidate_ids"], ["1NA285:0"])

    def test_hatchback_and_wagon_use_different_body_codes(self):
        approvals = {
            "hatch:0": approval("350Z", doors="4+1"),
            "wagon:0": approval("350Z", body=161, doors="4+1"),
        }
        hatch, _ = self.evaluate("Nissan 350Z (Z33)", "2005 European hatchback", approvals)
        wagon, _ = self.evaluate("Nissan 350Z (Z33)", "2005 European wagon", approvals)
        self.assertEqual(hatch["trim_supported_candidate_ids"], ["hatch:0"])
        self.assertEqual(wagon["trim_supported_candidate_ids"], ["wagon:0"])

    def test_direct_record_corroborates_revision_and_period(self):
        record = approval("350Z")
        self.assertTrue(same_approval_identity(record, record))
        self.assertFalse(same_approval_identity(record, {**record, "versionNo": 1}))
        self.assertFalse(same_approval_identity(record, {**record, "dateOfApproval": "2004-10-09"}))

    def test_shared_chassis_does_not_override_track_trim(self):
        row, offered = self.evaluate(
            "Nissan 350Z Track (Z33)", "2005 European 350Z Track",
            {"1NA259:0": approval("350Z")},
        )
        self.assertEqual(row["trim_supported_candidate_ids"], [])
        self.assertFalse(offered)

    def test_mentioning_europe_does_not_establish_market(self):
        approvals = {"1NA259:0": approval("350Z")}
        for description, expected in [
            ("2005 USDM coupe, compared with European output", "outside_europe"),
            ("2005 European coupe / North American grade ambiguity", "conflicting"),
            ("2005 launch coupe, as seen in European documentation", "unspecified"),
        ]:
            with self.subTest(description=description):
                row, offered = self.evaluate("Nissan 350Z Coupe (Z33)", description, approvals)
                self.assertEqual(row["inputs"]["market"], expected)
                self.assertFalse(offered)

    def test_approval_period_must_overlap_catalog_year(self):
        for record in [approval("350Z", approval_date="2006-01-01"),
                       approval("350Z", expiry="2004-12-31"),
                       {**approval("350Z"), "cancelationDate": "2004-12-31"}]:
            with self.subTest(record=record):
                row, offered = self.evaluate(
                    "Nissan 350Z (Z33)", "2005 European coupe", {"1NA259:0": record},
                )
                self.assertEqual(row["plausible_candidate_ids"], [])
                self.assertFalse(offered)

    def test_dimension_must_agree_across_identity_qualified_rows(self):
        approvals = {"1NA259:0": approval("350Z"), "second:0": approval("350Z", width=1835)}
        row, offered = self.evaluate(
            "Nissan 350Z (Z33)", "2005 European coupe", approvals, length_m=4.31,
        )
        self.assertNotIn("width_m", offered)
        self.assertEqual(offered["wheelbase_m"], 2.65)
        self.assertEqual(row["field_independent_candidate_ids"]["wheelbase_m"], ["1NA259:0", "second:0"])

    def test_existing_estimates_remain_authored(self):
        _, offered = self.evaluate(
            "Nissan 350Z (Z33)", "2005 European coupe",
            {"1NA259:0": approval("350Z")}, estimated={"width_m": 1.8},
        )
        self.assertNotIn("width_m", offered)


if __name__ == "__main__":
    unittest.main()

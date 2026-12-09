#!/usr/bin/env python3
"""Rebuild the Swiss accepted geometry from the checked-in approval receipts."""
import json
import re
from pathlib import Path

EVIDENCE = Path(__file__).resolve().parents[3] / "evidence/vehicle-sources/registry"
APPROVAL_URL = (
    "https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/"
)
DIMENSIONS = {
    "length_m": ("lengthMinimum", "lengthMaximum"),
    "width_m": ("widthMinimum", "widthMaximum"),
    "wheelbase_m": ("axleSpacingMinimum12", "axleSpacingMaximum12"),
}
SOURCE = "Swiss FEDRO type approval"


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_keys)


def approval_number(key, record):
    number = record["chTypeApprovalNumber"]
    version = record["versionNo"]
    if (not isinstance(number, str) or not re.fullmatch(r"[0-9A-Z]{6}", number)
            or type(version) not in (int, float) or not float(version).is_integer()
            or version < 0 or key != f"{number}:{int(version)}"):
        raise ValueError(f"approval {key}: identifier or version differs from the projected record")
    return number


def scalar_mm(record, field, key):
    low, high = DIMENSIONS[field]
    minimum = record.get(low)
    maximum = record.get(high, minimum)
    if type(minimum) is not int or minimum <= 0 or type(maximum) is not int or minimum != maximum:
        raise ValueError(f"approval {key}: {field} is not a positive scalar in millimetres")
    return minimum


def check_receipts(projection, accepted):
    additions = projection["corroborated_geometry_additions"]
    families = projection["qualified_european_approval_families"]
    receipts = projection["direct_approval_receipts"]
    if additions.keys() != accepted.keys() or projection["proposed_ids"] != len(accepted):
        raise ValueError("accepted vehicle IDs differ from the projected additions")
    used_approvals = set()
    field_count = 0
    for ident, addition in additions.items():
        accepted_row = accepted[ident]
        fields = addition["geometry"]
        candidates = addition["field_independent_candidate_ids"]
        records = addition["approval_records"]
        family = families[ident]
        if not fields or fields.keys() - DIMENSIONS.keys() or fields.keys() != candidates.keys():
            raise ValueError(f"{ident}: projected geometry and field candidate keys differ")
        if set(accepted_row) != set(fields) | {"source", "references", "field_sources"}:
            raise ValueError(f"{ident}: accepted geometry fields differ from the projection")
        if accepted_row["source"] != SOURCE or accepted_row["field_sources"].keys() != fields.keys():
            raise ValueError(f"{ident}: accepted source or field locator keys differ")
        used_records = set()
        urls = set()
        for field, projected in fields.items():
            keys = candidates[field]
            if not isinstance(keys, list) or not keys or keys != sorted(set(keys)):
                raise ValueError(f"{ident}/{field}: expected unique ordered candidate versions")
            if keys != family["approval_keys"]:
                raise ValueError(f"{ident}/{field}: candidate versions differ from the qualified family")
            if accepted_row["field_sources"][field] != ", ".join(keys):
                raise ValueError(f"{ident}/{field}: accepted approval locator differs from candidate versions")
            millimetres = {scalar_mm(records[key], field, key) for key in keys}
            if len(millimetres) != 1:
                raise ValueError(f"{ident}/{field}: candidate dimensions disagree")
            metres = millimetres.pop() / 1000
            captured = accepted_row[field]
            if (type(projected) not in (int, float) or type(captured) not in (int, float)
                    or projected != metres or captured != metres
                    or family["invariant_dimensions"].get(field) != metres):
                raise ValueError(f"{ident}/{field}: expected {metres} m from raw approval millimetres")
            for key in keys:
                number = approval_number(key, records[key])
                url = f"{APPROVAL_URL}MV_{number}.json"
                receipt = receipts[number]
                if (receipt["url"] != url or type(receipt["bytes"]) is not int or receipt["bytes"] <= 0
                        or not re.fullmatch(r"[0-9a-f]{64}", receipt["sha256"])):
                    raise ValueError(f"approval {key}: invalid official URL or receipt metadata")
                used_approvals.add(number)
                urls.add(url)
            used_records.update(keys)
            field_count += 1
        if used_records != records.keys() or accepted_row["references"] != sorted(urls):
            raise ValueError(f"{ident}: accepted references or projected records differ from the field receipts")
    if used_approvals != receipts.keys():
        raise ValueError("direct approval receipts differ from the approvals used by accepted fields")
    return len(accepted), field_count


def main():
    try:
        vehicles, fields = check_receipts(read(EVIDENCE / "projection.json"), read(EVIDENCE / "accepted.json"))
    except (KeyError, OSError, TypeError, ValueError) as error:
        raise SystemExit(f"Swiss receipt replay failed: {error}") from error
    print(f"Swiss receipt replay checked {fields} geometry fields across {vehicles} catalog IDs")


if __name__ == "__main__":
    main()

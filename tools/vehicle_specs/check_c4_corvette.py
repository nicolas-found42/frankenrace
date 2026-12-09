#!/usr/bin/env python3
"""Check exact C4 profile identities, field conversions, provenance and runtime values."""
import argparse
import hashlib
import json
import math
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "evidence/vehicle-sources/c4-corvette/receipt.json"


def read_json(path):
    return json.loads(path.read_text())


def convert(field):
    raw = field["raw"]
    unit = field["unit"]
    if unit == "front_kg_over_total_kg":
        front, total = raw
        return front / total
    return raw * {"mm": 0.001, "in": 0.0254, "kg": 1.0}[unit]


def same_number(left, right):
    return isinstance(left, (int, float)) and math.isclose(left, right, rel_tol=0, abs_tol=1e-8)


def exact_vehicle(car, accepted):
    row = accepted.get(car["id"])
    return row if row and (car["name"], car["year"]) == (row["name"], str(row["year"])) else None


def check(receipt, cars, authored, effective):
    by_id = {car["id"]: car for car in cars}
    accepted = receipt["accepted"]
    excluded = receipt["excluded_controls"]
    if len(by_id) != len(cars) or accepted.keys() & excluded.keys():
        raise ValueError("duplicate catalog ID or conflicting qualification")
    for car_id in excluded:
        car = by_id[car_id]
        if exact_vehicle(car, accepted) is not None:
            raise ValueError(f"{car_id}: road overlay reached an exclusion control")
        # An alias may resemble the roster name. Identity must still agree.
        for row in accepted.values():
            alias = {**car, "name": row["name"], "year": str(row["year"])}
            if exact_vehicle(alias, accepted) is not None:
                raise ValueError(f"{car_id}: overlay joined through a name alias")
    field_count = 0
    for car_id, row in accepted.items():
        car = by_id[car_id]
        if exact_vehicle(car, accepted) is None:
            raise ValueError(f"{car_id}: receipt identity differs from catalog")
        for change in ({"name": car["name"] + " Convertible"},
                       {"name": car["name"] + " Racing Modification"},
                       {"year": str(row["year"] + 1)}):
            if exact_vehicle(car | change, accepted) is not None:
                raise ValueError(f"{car_id}: body/grade/year mutation joined a factory row")
        profile = authored[car_id]
        provenance = profile["evidence"]
        field_sources = provenance["field_sources"]
        if provenance["variant"] != row["variant"] or row["fields"].keys() != row["expected"].keys():
            raise ValueError(f"{car_id}: variant or field set differs")
        if row["year"] == 1996 and {"mass_kg", "front_weight"} & row["fields"].keys():
            raise ValueError(f"{car_id}: reviewed LT4 source lacks exact curb mass and split")
        for key, field in row["fields"].items():
            output_key = "visible_width_m" if key == "width_with_mirrors_m" else key
            values = (row["expected"][key], profile[key], effective[car_id][output_key])
            if not all(same_number(value, convert(field)) for value in values):
                raise ValueError(f"{car_id}: {key} conversion or runtime mismatch")
            if (field["url"] != field_sources[key]
                    or field_sources[key] not in profile["references"]
                    or provenance["field_source_types"][key] != "manufacturer_document"):
                raise ValueError(f"{car_id}: {key} missing OEM provenance")
            field_count += 1
    return field_count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--effective", required=True, type=Path, help="JSON from Rust vehicle_inputs")
    parser.add_argument("--source-dir", type=Path, help="Optional directory with the three original PDFs")
    args = parser.parse_args()
    receipt = read_json(RECEIPT)
    if args.source_dir:
        for source, digest in receipt["source_sha256"].items():
            with (args.source_dir / source).open("rb") as stream:
                actual = hashlib.file_digest(stream, "sha256").hexdigest()
            if actual != digest:
                raise ValueError(f"{source}: source hash differs")
    cars = read_json(ROOT / "assets/cars/catalog.json")["cars"]
    authored = read_json(ROOT / "assets/vehicle_specs.json")
    field_count = check(receipt, cars, authored, read_json(args.effective))
    print(f"{len(receipt['accepted'])} exact C4 profiles, {field_count} verified fields, "
          f"{len(receipt['excluded_controls'])} excluded roster controls")


if __name__ == "__main__":
    main()

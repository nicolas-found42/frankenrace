#!/usr/bin/env python3
"""Compile independently qualified fields into the simulation's bulk input layer."""
import argparse
import json
import math
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
GEOMETRY = {"length_m", "width_m", "wheelbase_m", "rear_track_m"}
# Each adapter owns the fields and source authority that its qualification checks cover.
ADAPTERS = {
    "canada": (GEOMETRY, {"open.canada.ca", "carsp.ca"}),
    "epa": ({"road_load"}, {"www.epa.gov"}),
    "fuel-economy": ({"front_drive_fraction", "gear_count"}, {"www.fueleconomy.gov"}),
    "nissan": (GEOMETRY, {"www.nissan-global.com", "www2.nissan-global.com"}),
    "registry": (GEOMETRY, {"opendata.astra.admin.ch"}),
}
# These broad envelopes for the garage catch mm-as-m or axle/unit mix-ups.
METRE_LIMITS = {"length_m": (0.5, 25), "width_m": (0.25, 5),
                "wheelbase_m": (0.5, 20), "rear_track_m": (0.25, 5)}


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key}")
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(), object_pairs_hook=unique_keys)


def valid_value(field, value):
    if field == "road_load":
        if not (isinstance(value, list) and len(value) == 3
                and all(type(v) in (float, int) and math.isfinite(v) for v in value)):
            return False
        constant, linear, quadratic = value
        # Minimum of A+Bv+Cv² over nonnegative speed, including a negative fitted B.
        if quadratic <= 0 or constant < 0:
            return False
        return linear >= 0 or constant >= linear * linear / (4 * quadratic)
    if field == "gear_count":
        return type(value) is int and 1 <= value <= 8
    if type(value) not in (float, int) or not math.isfinite(value):
        return False
    if field == "front_drive_fraction":
        return 0 <= value <= 1
    minimum, maximum = METRE_LIMITS[field]
    return minimum <= value <= maximum


def compile_profiles(catalog, published, adapters):
    ids = {car["id"] for car in catalog}
    if len(ids) != len(catalog):
        raise ValueError("duplicate catalog ID")
    result = {}
    for adapter, rows in adapters:
        allowed_fields, authorities = ADAPTERS[adapter]
        for ident, row in rows.items():
            if ident not in ids:
                raise ValueError(f"{adapter}: unknown vehicle {ident}")
            fields = set(row) - {"source", "references", "field_sources"}
            if not fields or fields - allowed_fields or fields != set(row["field_sources"]):
                raise ValueError(f"{adapter}/{ident}: fields and source locators disagree")
            references = row["references"]
            if not row["source"] or not isinstance(references, list) or not references or not all(
                isinstance(url, str) and urlsplit(url).scheme == "https" and urlsplit(url).netloc
                for url in references
            ):
                raise ValueError(f"{adapter}/{ident}: missing attribution")
            if not authorities.intersection(urlsplit(url).hostname for url in references):
                raise ValueError(f"{adapter}/{ident}: missing primary source")
            entry = result.setdefault(ident, {"field_sources": {}, "references": []})
            for field in sorted(fields):
                value = row[field]
                if not valid_value(field, value) or not row["field_sources"][field]:
                    raise ValueError(f"{adapter}/{ident}: invalid {field} or missing field locator")
                # An editor may subsequently qualify this field from a more specific source.
                # Never let an obsolete generated assertion silently conflict with it.
                prior = published.get(ident, {})
                if field in prior or field in prior.get("estimated", {}):
                    raise ValueError(f"{adapter}/{ident}: {field} already exists in the authored profile")
                if field in entry and entry[field] != value:
                    raise ValueError(f"{adapter}/{ident}: sources disagree on {field}")
                entry[field] = value
                entry["field_sources"].setdefault(field, {})[adapter] = row["field_sources"][field]
            entry["references"] = sorted(set(entry["references"]) | set(references))
            sources = entry.setdefault("sources", [])
            if row["source"] not in sources:
                sources.append(row["source"])
    for entry in result.values():
        entry["source"] = " + ".join(sorted(entry.pop("sources")))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare with the checked-in asset")
    args = parser.parse_args()
    assets = ROOT / "assets"
    profiles = compile_profiles(
        read(assets / "cars/catalog.json")["cars"], read(assets / "vehicle_specs.json"),
        [(name, read(ROOT / "evidence/vehicle-sources" / name / "accepted.json")) for name in ADAPTERS],
    )
    output = assets / "bulk_vehicle_specs.json"
    encoded = json.dumps(profiles, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    if args.check:
        if output.read_text() != encoded:
            raise SystemExit("bulk_vehicle_specs.json differs from the accepted source records")
    else:
        output.write_text(encoded)
    print(f"{len(profiles)} catalog IDs, {sum(len(p['field_sources']) for p in profiles.values())} qualified fields")


if __name__ == "__main__":
    main()

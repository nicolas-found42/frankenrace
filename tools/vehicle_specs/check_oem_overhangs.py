#!/usr/bin/env python3
"""Verify exact GT1 production overhangs and their effective authored profiles."""

import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTROLS = ROOT / "evidence/vehicle-sources/gt1-overhang/oem-controls.json"
FRACTION = "front_overhang_fraction"
PROVENANCE = "front_overhang_source"
# The reviewed legacy inputs differ from source length or wheelbase by at most
# 2 mm. Keep their precision and check that the declared projection still closes.
DIMENSION_TOLERANCE_M = 0.003


def read_json(path):
    return json.loads(path.read_text())


def vehicle_id(raw_code):
    return "gran-turismo/gt_simulation_" + raw_code.replace("-", "_")


def control_match(control, car):
    return (car["id"], car["name"], car["year"]) == (
        vehicle_id(control["raw_id"]), control["label"], control["year"]
    )


def projection(control, profile, actual):
    factor = {"mm": 0.001, "in": 0.0254}[control["unit"]]
    front, rear, length, wheelbase = (
        control[key] * factor for key in ("front", "rear", "length", "wheelbase")
    )
    ident = actual["id"]
    if min(front, rear, wheelbase) <= 0 or not math.isclose(
        front + rear + wheelbase, length, rel_tol=0.0, abs_tol=0.001
    ):
        raise ValueError(f"{ident}: original factory dimensions do not close")
    fraction = front / (front + rear)
    for observed in (profile[FRACTION], actual[FRACTION]):
        if not isinstance(observed, (int, float)) or not math.isclose(
            fraction, observed, rel_tol=0.0, abs_tol=1e-12
        ):
            raise ValueError(f"{ident}: factory overhang fraction differs")
    tag = profile[PROVENANCE]
    evidence = profile["evidence"]
    source = control["source"]
    if (not tag or actual[PROVENANCE] != tag or source not in profile["references"]
            or evidence["field_sources"][FRACTION] != source
            or evidence["field_source_types"][FRACTION] != "manufacturer_document"):
        raise ValueError(f"{ident}: factory overhang provenance differs")
    active_length = actual["length_m"]
    active_wheelbase = actual["wheelbase_m"]
    if any(abs(a - b) >= DIMENSION_TOLERANCE_M for a, b in (
        (active_length, length), (active_wheelbase, wheelbase)
    )):
        raise ValueError(f"{ident}: active geometry differs from the qualified factory body")
    active_total = active_length - active_wheelbase
    projected = [active_total * fraction, active_total * (1.0 - fraction)]
    return {
        "source": source,
        "source_tag": tag,
        "factory_front_overhang_fraction": fraction,
        "active_length_m": active_length,
        "active_wheelbase_m": active_wheelbase,
        "front_and_rear_projection_error_mm": [
            round((a - b) * 1000, 6) for a, b in zip(projected, (front, rear), strict=True)
        ],
    }


def check(controls, cars, authored, runtime):
    by_id = {car["id"]: car for car in cars}
    if len(by_id) != len(cars):
        raise ValueError("duplicate vehicle IDs in catalog")
    validated = {}
    known_sources = {row["source"] for row in controls["valid"]}
    for row in controls["valid"]:
        ident = vehicle_id(row["raw_id"])
        if not control_match(row, by_id[ident]) or ident in validated:
            raise ValueError(f"{ident}: factory body identity conflicts with catalog")
        validated[ident] = projection(row, authored[ident], {"id": ident, **runtime[ident]})
    for row in controls["negative"] + controls["shared_or_unqualified"]:
        ident = vehicle_id(row["raw_id"])
        fields = authored.get(ident, {}).get("evidence", {}).get("field_sources", {})
        if ident not in by_id or ident in validated or fields.get(FRACTION) in known_sources:
            raise ValueError(f"{ident}: inexact body mapped to a reviewed factory split")
    return validated


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--effective", type=Path, required=True, help="JSON from Rust vehicle_inputs")
    args = parser.parse_args()
    cars = read_json(ROOT / "assets/cars/catalog.json")["cars"]
    authored = read_json(ROOT / "assets/vehicle_specs.json")
    records = check(read_json(CONTROLS), cars, authored, read_json(args.effective))
    print(json.dumps(records, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

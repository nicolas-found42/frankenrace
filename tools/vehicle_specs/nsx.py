"""Replay the first NA1 fixed-roof source join against the whole roster."""

import argparse
import json
import math
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/nsx"


def matches_number(value, target, *, tolerance=0.001):
    return type(value) in (int, float) and math.isclose(
        value, target, rel_tol=0, abs_tol=tolerance
    )


def identify(car, donor, source):
    # Market name + sole simple road badge + model year exclude Acura, the
    # separate fixed-roof R, open T, concepts and race cars before field checks.
    match = re.fullmatch(r"(?:Honda )?NSX '(90|91|93|95)", car["name"])
    if match is None or car["year"] != "19" + match[1]:
        return "outside early standard Honda coupe badge/year"
    if not donor:
        return "missing native stock specification"
    if (
        donor.get("gears") != source["ratios"]
        or donor.get("final_drive") != source["final_drive"]
    ):
        return "different transmission tuple"
    if any(
        not matches_number(donor.get(field), expected)
        for field, expected in (
            ("power_kw", source["metric_power_ps"] * 0.73549875),
            ("torque_nm", source["torque_kgf_m"] * 9.80665),
            ("power_rpm", source["power_rpm"]),
            ("torque_rpm", source["torque_rpm"]),
        )
    ):
        return "JDM transmission but different rated engine"
    if any(
        not matches_number(donor.get(field), source[field])
        for field in (
            "length_m",
            "width_m",
            "height_m",
            "wheelbase_m",
            "mass_kg",
            "front_track_m",
            "rear_track_m",
            "reverse_ratio",
        )
    ):
        return "different or unreported factory configuration"
    return "tuple corroborated"


def evaluate(root):
    projection = json.loads((EVIDENCE / "source-controls.json").read_text())
    stock = json.loads((root / "assets/gt_stock.json").read_text())
    catalog = json.loads((root / "assets/cars/catalog.json").read_text())["cars"]
    source = projection["jp_type_approval"]
    negatives = projection["negative_checks"]
    wrong_configuration = {
        "final_drive": negatives["jp_1992_type_r_5mt"]["final_drive"],
        "gears": negatives["jp_1990_4at"]["ratios"],
        "power_kw": negatives["us_1991_5mt"]["sae_power_hp"] * 0.745699872,
        "mass_kg": negatives["jp_1995_open_roof_5mt"]["mass_kg"],
    }
    matched, candidates, mutation_rejections = {}, {}, 0
    direct_spec = {"1990": "jp_1990_spec", "1995": "jp_1995_tech"}
    for car in catalog:
        key = car["id"]
        if "nsx" not in (car["name"] + " " + key).lower():
            continue
        donor = stock.get(key, {})
        outcome = identify(car, donor, source)
        candidates[key] = outcome
        if outcome != "tuple corroborated":
            continue
        for field, value in wrong_configuration.items():
            test = dict(donor)
            test[field] = value
            if identify(car, test, source) == outcome:
                raise ValueError(f"Mutation escaped identity gate: {key}, {field}")
            mutation_rejections += 1
        loc = direct_spec.get(car["year"], "jp_1995_timeline")
        matched[key] = {
            "identity_source": projection["sources"][loc],
            "source_scope": "direct model-year"
            if car["year"] in direct_spec
            else "engine/driveline corroborated by both bounding years",
            "qualified_drag_area": None,
        }
        if loc == "jp_1990_spec":
            matched[key]["qualified_drag_area"] = {
                "value_m2": source["drag_area_m2"],
                "source": projection["sources"]["jp_1990_aero"],
                "source_type": "manufacturer_document",
            }
            matched[key]["separate_tach_reference"] = {
                "value": source["tach_redzone_rpm"],
                "source": projection["sources"]["jp_1990_engine"],
                "numeric_real_fuel_cutoff": None,
            }
    expected = {
        "gran-turismo-4/gt4_hond0073",
        "gran-turismo-4/gt4_hond0074",
        "gran-turismo-4/gt4_hond0075",
    }
    if set(matched) != expected:
        raise ValueError(
            f"Exact frozen rejoin did not produce expected IDs: {sorted(matched)}"
        )
    return {
        "searched_catalog_rows": len(catalog),
        "reviewed_nsx_candidates": len(candidates),
        "mutation_rejections": mutation_rejections,
        "outcomes": candidates,
        "accepted_corroboration": matched,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    receipt = evaluate(args.root)
    if not args.check:
        print(json.dumps(receipt, indent=2))
    else:
        if receipt != json.loads((EVIDENCE / "identity-replay.json").read_text()):
            raise ValueError("NSX identity receipt differs from the current replay")
        authored = json.loads((args.root / "assets/vehicle_specs.json").read_text())
        for car_id, row in receipt["accepted_corroboration"].items():
            drag = row["qualified_drag_area"]
            if drag is None:
                continue
            profile = authored[car_id]
            evidence = profile["evidence"]
            if (
                profile.get("drag_area_m2") != drag["value_m2"]
                or evidence["field_sources"].get("drag_area_m2") != drag["source"]
                or evidence["field_source_types"].get("drag_area_m2")
                != drag["source_type"]
            ):
                raise ValueError(
                    f"NSX authored aerodynamic input differs from its receipt: {car_id}"
                )
        print("NSX factory specification and exact authored drag receipt verified.")

#!/usr/bin/env python3
"""Compare authored, donor and bulk inputs with every configuration used by the race."""
import argparse
import copy
import csv
import json
import math
import sys
from collections import Counter, defaultdict
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[1] / "assets"
OVERHANG = "front_overhang_fraction"
OVERHANG_SOURCE = "front_overhang_source"
BODY_OFFSET = "body_center_offset_m"
DIRECT = {
    "length_m", "width_m", "wheelbase_m", "front_track_m", "rear_track_m",
    "steering_lock_rad", "mass_kg", "front_weight", "motorcycle_fuel_l",
    "motorcycle_fluids_and_battery_kg", "cg_height_m", "front_drive_fraction", "electric_drive",
    "power_kw", "power_rpm", "torque_nm", "torque_rpm",
    "redline_rpm", "final_drive", "gearset_reduction", "reverse_ratio", "lift_area_m2",
    "axle_lift_area_m2",
    "tire_radius_m", "drag_area_m2", "tire_mu", "lateral_mu", "service_brake_mu",
    "cvt", "road_load", "governed_speed_mps", "gears",
    "gear_count", "torque_curve",
}
RATINGS = {"power_kw", "power_rpm", "torque_nm", "torque_rpm"}
BRAKE_HARDWARE = ("front_brake_torque_nm", "rear_brake_torque_nm", "handbrake_torque_nm",
                  "front_tire_radius_m", "rear_tire_radius_m")


def unique_object(pairs):
    record = {}
    for key, value in pairs:
        if key in record:
            raise ValueError(f"duplicate JSON key {key!r}")
        record[key] = value
    return record


def read(path):
    return json.loads(path.read_text(), object_pairs_hook=unique_object)


def same(expected, actual):
    if isinstance(expected, bool):
        return type(actual) is bool and expected == actual
    if isinstance(expected, (float, int)):
        return type(actual) in (int, float) and math.isclose(expected, actual, rel_tol=1e-12, abs_tol=1e-12)
    if isinstance(expected, list):
        return isinstance(actual, list) and len(expected) == len(actual) and all(
            same(a, b) for a, b in zip(expected, actual)
        )
    if isinstance(expected, dict):
        return isinstance(actual, dict) and expected.keys() == actual.keys() and all(
            same(value, actual[key]) for key, value in expected.items()
        )
    return expected == actual


def source_fields(car, handling, mc3_drivetrain, stock, bulk, published, hybrid):
    # Compare values supplied by evidence. Leave solver-derived quantities outside
    # the denominator rather than validating the implementation against itself.
    fields = {
        "length_m": (car["length_m"], "mesh"), "width_m": (car["width_m"], "mesh"),
        "visible_width_m": (car["width_m"], "mesh"),
        "is_motorcycle": (car["class"] in ("bike", "copbike", "chopper"), "catalog"),
    }
    if handling:
        fields.update({
            "mass_kg": (handling["mass_kg"], "MC3"),
            "power_kw": (handling["hp_base"] * 0.745699872, "MC3"),
            "power_rpm": (max(1500.0, handling["opt_rpm"]), "MC3"),
            "redline_rpm": (handling["max_rpm"], "MC3"),
            "gear_count": (handling["num_gears"], "MC3"),
        })
    if "front_drive_fraction" in mc3_drivetrain:
        fields["front_drive_fraction"] = (mc3_drivetrain["front_drive_fraction"], "MC3 drivetrain")
    for record, origin in [(stock, "donor"), (bulk, "qualified bulk"), (published, "external")]:
        for layer, label in [(record.get("estimated", {}), origin + " estimate"), (record, origin)]:
            cvt = layer.get("cvt")
            cvt_is_valid = cvt is not None and (
                math.isfinite(cvt["min_ratio"]) and math.isfinite(cvt["max_ratio"])
                and 0 < cvt["min_ratio"] < cvt["max_ratio"]
            )
            replaces_cvt = (
                fields.get("cvt", (None,))[0] is not None and not cvt_is_valid
                and (
                    "gears" in layer or layer.get("gear_count", 0) > 1
                    or layer.get("electric_drive") is True
                    or (layer.get("gearset_reduction") or {}).get("ratio", 0) >= 0.5
                )
            )
            if replaces_cvt:
                fields["cvt"] = (None, label)
            changes_gearset = replaces_cvt or cvt_is_valid or any(
                key in layer and layer[key] != fields.get(key, (None,))[0]
                for key in ("final_drive", "gear_count", "gears")
            )
            if changes_gearset:
                fields.pop("gearset_reduction", None)
                fields.pop("reverse_ratio", None)
            if RATINGS.intersection(layer) and "torque_curve" not in layer:
                fields.pop("torque_curve", None)
            if "gear_count" in layer and fields.get("gear_count", (None,))[0] != layer["gear_count"]:
                fields.pop("gears", None)
            if "lift_area_m2" in layer:
                fields.pop("axle_lift_area_m2", None)
            for key in DIRECT.intersection(layer):
                if key == "cvt" and not cvt_is_valid:
                    continue
                source = origin + " estimate" if layer.get(key + "_estimated") else label
                fields[key] = (layer[key], source)
            if OVERHANG in layer:
                fraction = layer[OVERHANG]
                if fraction is not None:
                    if type(fraction) not in (int, float):
                        raise ValueError(f"{car['id']}: {OVERHANG} must be a numeric fraction")
                    if 0 < fraction < 1:
                        fields[OVERHANG] = (fraction, label)
                        fields[OVERHANG_SOURCE] = (layer.get(OVERHANG_SOURCE), label)
                    else:
                        fields.pop(OVERHANG, None)
                        fields.pop(OVERHANG_SOURCE, None)
            if "axle_lift_area_m2" in layer:
                fields["lift_area_m2"] = (sum(layer["axle_lift_area_m2"]), label)
            if not fields["is_motorcycle"][0] and all(key in layer for key in BRAKE_HARDWARE):
                front, rear, parking, front_radius, rear_radius = (layer[key] for key in BRAKE_HARDWARE)
                fields["brake_force_caps_n"] = (
                    [2 * front / front_radius, 2 * rear / rear_radius, 2 * parking / rear_radius],
                    label,
                )
            if "gears" in layer:
                fields["gear_count"] = (len(layer["gears"]), label)
            if "width_with_mirrors_m" in layer or "width_m" in layer:
                width = layer.get("width_with_mirrors_m", layer.get("width_m"))
                fields["visible_width_m"] = (width, label)
        # A chart with independent ratings in the same profile is retained.
        if "torque_curve" in record.get("estimated", {}) and "torque_curve" not in record:
            fields["torque_curve"] = (record["estimated"]["torque_curve"], origin + " estimate")
    if hybrid:
        reverse_inputs = {key: value for key, value in hybrid["reverse"].items() if key not in ("basis", "references")}
        fields["hybrid"] = ({"samples": hybrid["samples"], "reverse": reverse_inputs}, "hybrid chart")
    if fields["is_motorcycle"][0]:
        fields["reverse_ratio"] = (0.0, "motorcycle constraint")
    if fields.get("cvt", (None,))[0] is not None:
        cvt, label = fields["cvt"]
        if fields.get("electric_drive", (False,))[0] and fields.get("gear_count", (None,))[0] == 1:
            fields["cvt"] = (None, fields["electric_drive"][1])
        else:
            fields["gears"] = ([cvt["max_ratio"]], label)
            fields["gear_count"] = (1, label)
    # A donor limit below the published rated-power RPM is deliberately replaced.
    if ("redline_rpm" in fields and "power_rpm" in published
            and fields["redline_rpm"][1] in ("donor", "MC3")
            and fields["redline_rpm"][0] < published["power_rpm"]):
        del fields["redline_rpm"]
    return fields


def check_body_placement(ident, expected, actual):
    """Check the geometry from axle and body endpoints in the solver CG frame."""
    fraction, source = expected.get(OVERHANG, (None, "model fallback"))
    errors = []
    if OVERHANG not in actual or not same(fraction, actual[OVERHANG]):
        errors.append({"vehicle": ident, "field": OVERHANG, "source": source,
                       "expected": fraction, "actual": actual.get(OVERHANG)})
    provenance = expected.get(OVERHANG_SOURCE, (None,))[0]
    if OVERHANG_SOURCE not in actual or not same(provenance, actual[OVERHANG_SOURCE]):
        errors.append({"vehicle": ident, "field": OVERHANG_SOURCE, "source": source,
                       "expected": provenance, "actual": actual.get(OVERHANG_SOURCE)})
    wheelbase = actual["wheelbase_m"]
    overhang = actual["length_m"] - wheelbase
    offset = 0.0
    method = "CG-centered model fallback"
    if fraction is not None and overhang > 0:
        rear_axle_x = -actual["front_weight"] * wheelbase
        front_axle_x = rear_axle_x + wheelbase
        nose_x = front_axle_x + fraction * overhang
        tail_x = rear_axle_x - (1 - fraction) * overhang
        offset = (nose_x + tail_x) / 2
        method = "model derived from " + source
    if BODY_OFFSET not in actual or not same(offset, actual[BODY_OFFSET]):
        errors.append({"vehicle": ident, "field": BODY_OFFSET, "source": method,
                       "expected": offset, "actual": actual.get(BODY_OFFSET)})
    return method, errors


def challenge_original_overhang_orientation():
    directory = ASSETS.parent / "evidence/vehicle-sources/gt1-overhang"
    controls = read(directory / "oem-controls.json")["valid"]
    comparison = read(directory / "comparison.json")
    panel = comparison["panel"]["valid"]
    stock = read(ASSETS / "gt_stock.json")
    for code in comparison["production_gate_rejections_mm"]:
        ident = "gran-turismo/gt_simulation_" + code.replace("-", "_")
        if OVERHANG in stock[ident] or OVERHANG_SOURCE in stock[ident]:
            raise ValueError(f"{ident}: dimension-incompatible donor geometry was enrolled")
    signs = set()
    for control in controls:
        entry = panel[control["raw_id"]]
        ident = entry["catalog_id"]
        if OVERHANG not in stock[ident]:
            continue  # The active dimensions can disqualify original geometry.
        original = entry["original"]
        front_axle, front_other, rear_axle, rear_other = original["wheel_z_q12"]
        nose, tail = original["lod_endpoints_m"][0]
        front = nose - front_axle / 4096
        rear = rear_axle / 4096 - tail
        if not (front_axle == front_other > rear_axle == rear_other and min(front, rear) > 0):
            raise ValueError(f"{ident}: original endpoints do not enclose ordered axle pairs")
        fraction = round(front / (front + rear), 8)
        if not same(fraction, stock[ident][OVERHANG]):
            raise ValueError(f"{ident}: donor overhang differs from raw endpoints and Q12 axles")
        unit_m = {"mm": 0.001, "in": 0.0254}[control["unit"]]
        factory_front = control["front"] * unit_m
        factory_rear = control["rear"] * unit_m
        total = (control["length"] - control["wheelbase"]) * unit_m
        if abs(factory_front + factory_rear - total) > 0.001:
            raise ValueError(f"{ident}: manufacturer overhang dimensions do not close")
        front_first = abs(fraction * total - factory_front)
        rear_first = abs((1 - fraction) * total - factory_front)
        if front_first >= rear_first:
            raise ValueError(f"{ident}: reversed axle orientation fits the manufacturer control better")
        signs.add(fraction > 0.5)
    if signs != {False, True}:
        raise ValueError("missing original front-biased and rear-biased overhang controls")


def compare(runtime, assets=ASSETS, field_rows=None):
    cars = read(assets / "cars/catalog.json")["cars"]
    ids = {car["id"] for car in cars}
    if len(ids) != len(cars) or runtime.keys() != ids:
        raise ValueError("runtime IDs differ from the unique complete garage roster")
    gt = read(assets / "gt_stock.json")
    additional = read(assets / "additional_stock.json")
    bulk = read(assets / "bulk_vehicle_specs.json")
    published = read(assets / "vehicle_specs.json")
    hybrids = read(assets / "prius_hybrid.json")
    drives = read(assets / "mc3_drivetrain.json")
    if gt.keys() & additional.keys() or (gt.keys() | additional.keys() | bulk.keys() | published.keys() | hybrids.keys()) - ids:
        raise ValueError("duplicate donor map or input outside the garage roster")
    stock = {**gt, **additional}
    mc3_rows = read(assets / "mc3_handling.json")["vehicles"]
    mc3 = {x["code"]: x for x in mc3_rows}
    if len(mc3) != len(mc3_rows) or drives.keys() != {c["id"] for c in cars if c["game"] == "midnight-club-3-remix"}:
        raise ValueError("MC3 handling codes repeat or drivetrain release does not cover MC3")
    checks = Counter()
    by_field = defaultdict(Counter)
    body_methods = Counter()
    body_sources = Counter()
    body_weight_sources = Counter()
    errors = []
    for car in cars:
        ident = car["id"]
        handling = mc3[car["code"].lower().removeprefix("mc3_")] if car["game"] == "midnight-club-3-remix" else {}
        expected = source_fields(car, handling, drives.get(ident, {}), stock.get(ident, {}),
                                 bulk.get(ident, {}), published.get(ident, {}), hybrids.get(ident))
        actual = runtime[ident]
        if actual["is_motorcycle"] or not actual["length_m"] > actual["wheelbase_m"]:
            expected.pop(OVERHANG, None)
            expected.pop(OVERHANG_SOURCE, None)
        body_method, body_errors = check_body_placement(ident, expected, actual)
        body_methods[body_method] += 1
        if OVERHANG in expected:
            body_sources[expected[OVERHANG_SOURCE][0] or "Unspecified overhang provenance"] += 1
            body_weight_sources[expected.get("front_weight", (None, "model fallback"))[1]] += 1
        errors.extend(body_errors)
        for key, (value, source) in expected.items():
            if key == OVERHANG_SOURCE:
                continue
            observed = actual.get(key)
            if key == "gears" and isinstance(observed, list):
                observed = observed[:actual["gear_count"]]
            if key != OVERHANG and (key not in actual or not same(value, observed)):
                errors.append({"vehicle": ident, "field": key, "source": source,
                               "expected": value, "actual": observed})
            checks[source] += 1
            by_field[key][source] += 1
        for key in ("brake_force_caps_n", "service_brake_mu", "gearset_reduction", "axle_lift_area_m2",
                    "cvt", "road_load", "hybrid", "governed_speed_mps", "front_track_m"):
            if key not in expected and actual.get(key) is not None:
                errors.append({"vehicle": ident, "field": key, "source": "unqualified",
                               "expected": None, "actual": actual[key]})
        if field_rows is not None:
            # Keep unchecked solver inputs in the export, including absent optional equipment.
            # The padded gearbox array only has gear_count active elements in the race.
            for key in sorted((actual.keys() | expected.keys() | {OVERHANG, OVERHANG_SOURCE, BODY_OFFSET}) - {"source"}):
                value = actual.get(key)
                if key == "gears" and isinstance(value, list):
                    value = value[:actual["gear_count"]]
                layer = expected[key][1] if key in expected else ""
                if key == BODY_OFFSET:
                    layer = body_method
                field_rows.append((ident, key, layer, json.dumps(value, separators=(",", ":"))))
    return {"catalog_ids": len(cars), "field_checks": sum(checks.values()),
            "checks_by_input_layer": dict(sorted(checks.items())),
            "checks_by_field": {key: sum(counts.values()) for key, counts in sorted(by_field.items())},
            "source_layers_by_field": {key: dict(sorted(counts.items())) for key, counts in sorted(by_field.items())},
            "model_body_center_checks_by_method": dict(sorted(body_methods.items())),
            "active_front_overhang_sources": dict(sorted(body_sources.items())),
            "model_body_center_front_weight_sources": dict(sorted(body_weight_sources.items())),
            "mismatches": errors}


def challenge(runtime):
    """Demonstrate detection on real selected fields without editing any source asset."""
    challenge_original_overhang_orientation()
    mutated = copy.deepcopy(runtime)
    expected = set()
    challenge_fields = ("wheelbase_m", "road_load", "torque_curve", "hybrid", "cvt",
                        "brake_force_caps_n", "service_brake_mu", "gearset_reduction", "axle_lift_area_m2")
    for field in challenge_fields:
        for ident, row in mutated.items():
            value = row[field]
            if not value:
                continue
            if field == "hybrid":
                value["samples"][0][1] += 100.0
            elif field == "cvt":
                value["min_ratio"] *= 0.5
            elif field == "gearset_reduction":
                value["ratio"] += 1.0
            elif field == "torque_curve":
                value[0][1] += 100.0
            elif field in ("road_load", "brake_force_caps_n", "axle_lift_area_m2"):
                value[0] += 100.0
            else:
                row[field] += 1.0
            expected.add((ident, field))
            break
    if len(expected) != len(challenge_fields):
        raise ValueError("one or more mutation controls have no runtime examples")
    # A transferred configuration can also introduce equipment the selected car did not have.
    for field in ("cvt", "road_load", "hybrid", "governed_speed_mps"):
        donor_value = next(row[field] for row in runtime.values() if row.get(field))
        ident = next(ident for ident, row in runtime.items() if row[field] is None)
        mutated[ident][field] = donor_value
        expected.add((ident, field))
    sourced_body = next(
        (ident for ident, row in runtime.items() if row[OVERHANG] is not None
         and not same(row[OVERHANG], 0.5)), None,
    )
    if sourced_body is None:
        raise ValueError("missing asymmetric overhang mutation control")
    mutated[sourced_body][OVERHANG] = 1.0 - runtime[sourced_body][OVERHANG]
    mutated[sourced_body][BODY_OFFSET] += 0.1
    mutated[sourced_body][OVERHANG_SOURCE] = "Invented source"
    expected.update({(sourced_body, OVERHANG), (sourced_body, BODY_OFFSET), (sourced_body, OVERHANG_SOURCE)})
    fallback_body = next(ident for ident, row in runtime.items() if row[OVERHANG] is None)
    mutated[fallback_body][OVERHANG] = runtime[sourced_body][OVERHANG]
    mutated[fallback_body][BODY_OFFSET] = 0.1
    expected.update({(fallback_body, OVERHANG), (fallback_body, BODY_OFFSET)})
    reverse_ids = {
        ident for path in ("gt_stock.json", "bulk_vehicle_specs.json", "vehicle_specs.json")
        for ident, profile in read(ASSETS / path).items() if "reverse_ratio" in profile
    }
    for ident in reverse_ids:
        row = mutated[ident]
        if row["reverse_ratio"] != row["gears"][0]:
            row["reverse_ratio"] = row["gears"][0]
            expected.add((ident, "reverse_ratio"))
    found = {(error["vehicle"], error["field"]) for error in compare(mutated)["mismatches"]}
    if found != expected:
        raise ValueError(f"runtime mutation checks failed: expected {expected}, observed {found}")
    mutated.pop(next(iter(mutated)))
    try:
        compare(mutated)
    except ValueError as exc:
        if "runtime IDs differ" not in str(exc):
            raise
    else:
        raise ValueError("missing catalog ID passed the runtime checks")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runtime_json", type=Path, help="output from the vehicle_inputs Rust example")
    parser.add_argument("--challenge", action="store_true", help="also verify known corruptions are detected")
    parser.add_argument("--field-report", type=Path, metavar="CSV",
                        help="write every active input and its checked source layer, including unsourced inputs")
    args = parser.parse_args()
    runtime = read(args.runtime_json)
    field_rows = [] if args.field_report else None
    result = compare(runtime, field_rows=field_rows)
    if args.challenge and not result["mismatches"]:
        challenge(runtime)
    if field_rows is not None:
        failures = {(row["vehicle"], row["field"]) for row in result["mismatches"]}
        with args.field_report.open("w", newline="", encoding="utf-8") as stream:
            writer = csv.writer(stream)
            writer.writerow(("catalog_id", "field", "input_check", "source_layer", "runtime_value_json"))
            for ident, key, layer, value in field_rows:
                if (ident, key) in failures:
                    status = "mismatch"
                elif key == BODY_OFFSET:
                    status = "model fallback" if layer == "CG-centered model fallback" else "model derived"
                elif key == OVERHANG_SOURCE:
                    status = "absent" if value == "null" else "provenance matched"
                elif layer:
                    status = "matched"
                else:
                    status = "absent" if value == "null" else "unverified"
                writer.writerow((ident, key, status, layer, value))
    print(json.dumps(result, indent=2))
    return bool(result["mismatches"])


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Summarize input coverage and query release vehicle evidence."""
import argparse
import collections
import csv
import json
import math
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[1] / "assets"
MCLA_MASS_COMPARISONS = ASSETS.parent / "evidence/vehicle-sources/mcla-mass/physical-comparisons.json"


PHYSICAL_FIELDS = (
    "length_m", "width_m", "height_m", "width_with_mirrors_m", "wheelbase_m", "front_track_m", "rear_track_m",
    "front_overhang_fraction",
    "mass_kg", "front_weight", "cg_height_m", "front_drive_fraction", "power_kw", "power_rpm",
    "torque_nm", "torque_rpm", "redline_rpm", "gears", "gear_count", "final_drive",
    "reverse_ratio", "gearset_reduction", "torque_curve", "road_load", "governed_speed_mps",
    "electric_drive", "cvt", "steering_lock_rad", "rear_steering", "service_brake_mu", "front_brake_torque_nm",
    "rear_brake_torque_nm", "handbrake_torque_nm", "front_tire_radius_m", "rear_tire_radius_m",
    "tire_radius_m", "drag_area_m2", "lift_area_m2", "axle_lift_area_m2", "lateral_mu", "tire_mu",
)


def load(path):
    return json.loads((ASSETS / path).read_text())


def performance_evidence(catalog_ids):
    """Join the release simulation and original published observations by exact asset ID."""
    evidence = ASSETS.parent / "evidence"
    with (evidence / "vehicle-performance.csv").open(newline="", encoding="utf-8") as source:
        vehicles = {}
        for row in csv.DictReader(source):
            car_id = row.pop("car_id")
            if car_id in vehicles:
                raise ValueError(f"Duplicate release benchmark for {car_id}")
            for key in row.keys() - {"car_name", "asset_source", "physical_profile", "terminal_stop_reason"}:
                row[key] = float(row[key]) if row[key] else None
            vehicles[car_id] = {"simulation": row, "published_comparisons": []}
    if vehicles.keys() != catalog_ids:
        raise ValueError("Release benchmark IDs differ from the garage catalog")
    references = json.loads((evidence / "vehicle-performance-validation.json").read_text())
    for observation in references["observations"]:
        source = {key: value for key, value in observation.items() if key != "comparisons"}
        for comparison in observation["comparisons"]:
            vehicle = vehicles[comparison["car_id"]]
            vehicle["published_comparisons"].append(source | comparison)
    return {"simulation_protocols": references["simulation_protocols"], "vehicles": vehicles}


def shared_road_tests(report, games_by_id, selected_car=None):
    """Compare independently simulated exact configurations on one original measurement."""
    groups = []
    protocols = report["simulation_protocols"]
    rates = report["dt_s_counts"]
    if len(rates) != 1:
        raise ValueError("The shared road-test query needs one timestep for the whole report")
    dt_s = float(next(iter(rates)))
    if not math.isfinite(dt_s) or dt_s <= 0:
        raise ValueError("Invalid shared road-test report timestep")
    for observation in report["observations"]:
        if observation["reference_kind"] != "instrumented":
            continue
        by_protocol = collections.defaultdict(list)
        excluded = []
        for case in observation["comparisons"]:
            car_id = case["car_id"]
            protocol = case["simulation_protocol"]
            game = games_by_id[car_id]
            if type(protocol) is not int or not 0 <= protocol < len(protocols):
                raise ValueError(f"Invalid simulation protocol for {car_id}")
            entry = {
                "car_id": car_id,
                "game": game,
                "comparison_role": case["comparison_role"],
                "match_scope": case["match_scope"],
            }
            if (case["comparison_role"] != "independent_measurement"
                    or case["match_scope"] != "same_configuration"
                    or case["simulated_value"] is None or case["delta"] is None):
                excluded.append(entry | {"simulation_protocol": protocol})
                continue
            by_protocol[protocol].append(entry | {
                "simulated_value": case["simulated_value"],
                "signed_residual": case["delta"],
            })
        for protocol, cases in by_protocol.items():
            if (len({case["game"] for case in cases}) < 2
                    or selected_car is not None and all(case["car_id"] != selected_car for case in cases)):
                continue
            values = [case["simulated_value"] for case in cases]
            metadata = {key: observation[key] for key in (
                "source", "published", "configuration", "metric", "unit",
                "published_value", "reference_protocol", "source_test_id",
            ) if key in observation}
            groups.append(metadata | {
                "simulation_protocol": protocol,
                "comparisons": sorted(cases, key=lambda case: case["car_id"]),
                "simulated_spread": max(values) - min(values),
                "excluded_comparisons": sorted(excluded, key=lambda case: case["car_id"]),
            })
    groups.sort(key=lambda group: (
        group["source"], group["published"], group["configuration"], group["metric"],
        group["unit"], group["published_value"], group["simulation_protocol"],
    ))
    return {"dt_s": dt_s, "simulation_protocols": protocols, "shared_road_tests": groups}


def check_published(identifier, record):
    if not record.get("source") or not record.get("references"):
        raise ValueError(f"{identifier}: missing source attribution")
    for layer in (record, record.get("estimated", {})):
        if "height_m" in layer or "height_source" in layer:
            height = layer.get("height_m")
            source = layer.get("height_source")
            if (type(height) not in (int, float) or not math.isfinite(height) or height <= 0
                    or not isinstance(source, str) or not source.strip()):
                raise ValueError(f"{identifier}: overall height needs a positive measurement and source")
        if "front_overhang_fraction" in layer:
            fraction = layer["front_overhang_fraction"]
            if type(fraction) not in (int, float) or not 0 < fraction < 1:
                raise ValueError(f"{identifier}: front_overhang_fraction must be in (0, 1)")
        if "axle_lift_area_m2" in layer:
            areas = layer["axle_lift_area_m2"]
            if len(areas) != 2 or not all(math.isfinite(area) for area in areas):
                raise ValueError(f"{identifier}: invalid front/rear aerodynamic areas")
            if "lift_area_m2" in layer:
                raise ValueError(f"{identifier}: both total and axle aerodynamic areas supplied")
        if "gear_count" in layer and not (isinstance(layer["gear_count"], int) and 1 <= layer["gear_count"] <= 8):
            raise ValueError(f"{identifier}: invalid gear count")
        if "gears" in layer:
            ratios = layer["gears"]
            if not (isinstance(ratios, list) and 1 <= len(ratios) <= 8 and
                    all(isinstance(r, (int, float)) and math.isfinite(r) and r > 0 for r in ratios)):
                raise ValueError(f"{identifier}: gears must contain positive ratios")
            if layer.get("gear_count", len(ratios)) != len(ratios):
                raise ValueError(f"{identifier}: gear count differs from ratio count")
        if "reverse_ratio" in layer:
            ratio = layer["reverse_ratio"]
            if not isinstance(ratio, (int, float)) or not math.isfinite(ratio) or ratio < 0:
                raise ValueError(f"{identifier}: invalid reverse ratio")


def field_sources(car, game, published, game_sources):
    source = {}
    estimates = published.get("estimated", {})
    overrides = {**estimates, **published}
    active_cvt = game.get("cvt")
    replaced_cvt = False
    for layer in (estimates, published):
        if layer.get("cvt"):
            active_cvt = layer["cvt"]
        elif active_cvt and (
            "gears" in layer or layer.get("gear_count", 0) > 1
            or layer.get("electric_drive") is True
            or (layer.get("gearset_reduction") or {}).get("ratio", 0) >= 0.5
        ):
            active_cvt = None
            replaced_cvt = True
    changed_engine = any(k in overrides for k in ("power_kw", "power_rpm", "torque_nm", "torque_rpm"))
    changed_gearset = replaced_cvt or "cvt" in overrides or any(
        key in overrides and overrides[key] != game.get(key)
        for key in ("gears", "gear_count", "final_drive")
    )
    body_length = overrides.get("length_m", game.get("length_m", car["length_m"]))
    wheelbase = overrides.get("wheelbase_m", game.get("wheelbase_m"))
    for key in PHYSICAL_FIELDS:
        if key == "front_overhang_fraction" and car["class"] in ("bike", "copbike", "chopper"):
            source[key] = "CG-centered model fallback for motorcycle"
        elif key == "front_overhang_fraction" and wheelbase is not None and body_length <= wheelbase:
            source[key] = "CG-centered model fallback without positive total overhang"
        elif key == "front_overhang_fraction" and key in published:
            source[key] = published.get("front_overhang_source", "Authored overhang with unspecified field provenance")
        elif key == "height_m" and key in overrides:
            source[key] = overrides["height_source"]
        elif active_cvt and key in ("gears", "gear_count"):
            source[key] = "Single Drive slot using the selected CVT's maximum launch reduction"
        elif key == "cvt" and replaced_cvt and not active_cvt:
            source[key] = "Replaced by the selected transmission"
        elif key in published:
            source[key] = published["source"]
        elif key in estimates:
            source[key] = "Profile-specific estimate"
        elif key == "lift_area_m2" and "axle_lift_area_m2" in overrides:
            source[key] = "Sum of the front and rear aerodynamic areas"
        elif key == "torque_curve" and changed_engine:
            source[key] = "Curve estimated from effective engine ratings"
        elif key == "gears" and "gear_count" in overrides and overrides["gear_count"] != game.get("gear_count"):
            source[key] = "Ratios estimated for published gear count"
        elif key == "reverse_ratio" and car["class"] in ("bike", "copbike", "chopper"):
            source[key] = "Motorcycle constraint"
        elif key == "reverse_ratio" and changed_gearset:
            source[key] = "First-gear fallback for replacement gearbox"
        elif key == "gearset_reduction" and (changed_gearset or key not in game):
            source[key] = "No secondary reduction specified for selected gearbox"
        elif key in game:
            source[key] = game_sources[key]
            if game.get(key + "_estimated"):
                source[key] += " (estimated)"
        elif key == "power_kw" and "hp_base" in game:
            source[key] = "MC3 base horsepower"
        elif key == "redline_rpm" and "max_rpm" in game:
            source[key] = "MC3 game data"
        elif key == "gear_count" and "num_gears" in game:
            source[key] = "MC3 game data"
        elif key == "front_track_m":
            source[key] = "No sourced front track"
        elif key == "height_m":
            source[key] = "No sourced overall height"
        elif key == "front_overhang_fraction":
            source[key] = "No sourced front-overhang split; CG-centered model fallback"
        elif key == "governed_speed_mps":
            source[key] = "No vehicle governor specified"
        elif key == "cvt":
            source[key] = "No CVT range specified"
        elif key in ("length_m", "width_m") and key in car:
            source[key] = "Catalog mesh bounds"
        else:
            source[key] = "Class or solver fallback"
    return source


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--car", help="exact catalog ID")
    view = parser.add_mutually_exclusive_group()
    view.add_argument("--list", action="store_true", help="list each ID and its available source layers")
    view.add_argument("--performance", action="store_true",
                      help="show each vehicle's release performance and original published comparisons")
    view.add_argument("--shared-road-tests", action="store_true",
                      help="compare exact vehicle configurations across source games on shared tests")
    args = parser.parse_args()
    cars = load("cars/catalog.json")["cars"]
    if args.shared_road_tests:
        games_by_id = {car["id"]: car["game"] for car in cars}
        if args.car and args.car not in games_by_id:
            parser.error("Unknown catalog ID")
        report = json.loads((ASSETS.parent / "evidence/vehicle-performance-validation.json").read_text())
        print(json.dumps(shared_road_tests(report, games_by_id, args.car),
                         indent=2, ensure_ascii=False, allow_nan=False))
        return
    stock = {**load("gt_stock.json"), **load("additional_stock.json")}
    mc3 = {r["code"]: r for r in load("mc3_handling.json")["vehicles"]}
    mc3_drive = load("mc3_drivetrain.json")
    bulk = load("bulk_vehicle_specs.json")
    published = load("vehicle_specs.json")
    hybrid = load("prius_hybrid.json")
    gt4_iso = load("gt4_iso_specs.json")["vehicles"]
    ids = {c["id"] for c in cars}
    if len(ids) != len(cars) or (stock.keys() | mc3_drive.keys() | bulk.keys() | published.keys() | hybrid.keys() | gt4_iso.keys()) - ids:
        raise ValueError("Unmatched or duplicate catalog ID")
    for identifier, record in published.items():
        check_published(identifier, record)
    if args.car and args.car not in ids:
        parser.error("Unknown catalog ID")
    performance = performance_evidence(ids) if args.car or args.performance else None
    if args.performance:
        if args.car:
            performance["vehicles"] = {args.car: performance["vehicles"][args.car]}
        print(json.dumps(performance, indent=2, ensure_ascii=False, allow_nan=False))
        return
    coverage = collections.Counter()
    supplemental_fields = collections.Counter()
    published_fields = collections.Counter()
    bulk_fields = collections.Counter()
    missing_inputs = collections.Counter(dict.fromkeys(
        ("wheelbase_m", "height_m", "mass_kg", "power_kw", "gears"), 0
    ))
    missing_forward_transmission = 0
    listings = {}
    for car in cars:
        identifier = car["id"]
        model = stock.get(identifier, {})
        handling = {}
        if car["game"] == "midnight-club-3-remix":
            handling = mc3.get(car["code"].lower().removeprefix("mc3_"), {})
        donor = {**handling, **model}
        game_sources = {key: "MC3 game data" for key in handling}
        game_sources.update({
            key: model.get(
                "front_overhang_source" if key == "front_overhang_fraction" else key.removesuffix("_m") + "_source",
                model["source"],
            )
            for key in model
        })
        drivetrain = mc3_drive.get(identifier, {})
        if "front_drive_fraction" in drivetrain:
            donor.setdefault("front_drive_fraction", drivetrain["front_drive_fraction"])
            game_sources.setdefault("front_drive_fraction", "MC3 native DrivetrainType")
        imported = bulk.get(identifier, {})
        records = published.get(identifier)
        base = "MC3 game data" if handling else model.get("source", "Class estimate")
        coverage[base] += 1
        layers = [base]
        if handling and model:
            layers.append(model["source"])
            supplemental_fields.update(key for key in PHYSICAL_FIELDS if key in model)
        if imported:
            layers.append(imported["source"])
            coverage["with bulk inputs"] += 1
            bulk_fields.update(imported["field_sources"].keys())
        if records:
            layers.append(records["source"])
            coverage["with authored profiles"] += 1
            if set(PHYSICAL_FIELDS).intersection(records):
                coverage["with published inputs"] += 1
            published_fields.update(key for key in PHYSICAL_FIELDS if key in records)
        if not records and not donor and not imported:
            coverage["class estimate only"] += 1
        # MC3 provides base horsepower and mass but only a count of forward gears.
        game_fields = {**donor, **{key: imported[key] for key in imported.get("field_sources", {})}}
        game_sources.update({
            key: imported["height_source"] if key == "height_m" else imported["source"]
            for key in imported.get("field_sources", {})
        })
        external_fields = records or {}
        if (identifier not in hybrid
                and not any(key in layer for layer in (game_fields, external_fields) for key in ("gears", "cvt"))):
            missing_forward_transmission += 1
        for k in missing_inputs:
            game_value = "hp_base" if k == "power_kw" and "hp_base" in game_fields else k
            if k not in external_fields and game_value not in game_fields:
                missing_inputs[k] += 1
        if args.list:
            listings[identifier] = layers
        if identifier == args.car:
            comparisons = json.loads(MCLA_MASS_COMPARISONS.read_text()).get(identifier, {})
            selected = {**car, **game_fields, **external_fields.get("estimated", {}), **external_fields}
            dimensions = {key: selected.get(key) for key in ("length_m", "width_m", "height_m", "wheelbase_m")}
            print(json.dumps({"catalog": car, "base": base, "game_record": donor,
                              "gt4_iso_record": gt4_iso.get(identifier),
                              "dimensions_m": dimensions,
                              "published_record": records, "bulk_record": imported,
                              "mc3_drivetrain": drivetrain, "hybrid_wheel_force_record": hybrid.get(identifier),
                              "physical_source_comparisons": comparisons,
                              "performance": performance["vehicles"][identifier],
                              "simulation_protocols": performance["simulation_protocols"],
                              "front_overhang_definition": "Front axle to nose divided by total front and rear overhang. This is geometry, separate from measured center of gravity.",
                              "layers": layers,
                              "input_sources": field_sources(car, game_fields, external_fields, game_sources)},
                             indent=2, ensure_ascii=False))
            return
    measured_fields = set(PHYSICAL_FIELDS)
    sourced = set(bulk) | {ident for ident, record in published.items() if measured_fields.intersection(record)}
    result = {"catalog_entries": len(cars), "with_any_published_or_bulk_input": len(sourced),
              "with_authored_or_bulk_profile": len(published.keys() | bulk.keys()),
              "by_game": dict(collections.Counter(c["game"] for c in cars)),
              "coverage": dict(coverage), "published_fields": dict(published_fields), "bulk_fields": dict(bulk_fields),
              "additional_fields_over_mc3_handling": dict(supplemental_fields),
              "without_published_or_donor_field": dict(missing_inputs),
              "without_published_or_donor_forward_transmission": missing_forward_transmission}
    if args.list:
        result["entries"] = listings
    print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()

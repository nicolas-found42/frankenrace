#!/usr/bin/env python3
"""Run each publisher's linked endpoints under its documented loading scenario."""

import argparse
import json
import math
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

MANIFEST = Path(__file__).with_name("test_loads.json")
CATALOG = MANIFEST.parents[3] / "assets/cars/catalog.json"
LB_TO_KG = 0.45359237


def total_kg(case):
    return case["reported_total_lb"] * LB_TO_KG


def run(binary, case, hz, condition):
    args = [str(binary), "--car", case["car_id"], "--dt", str(1 / hz)]
    if condition != "catalog":
        args.extend(["--test-mass-kg", str(total_kg(case))])
    if condition == "reported_mass_and_front_fraction":
        args.extend(["--test-front-fraction", str(case["front_fraction"])])
    (row,) = json.loads(subprocess.check_output(args))
    if row["car_id"] != case["car_id"] or row["dt_s"] != 1 / hz:
        raise ValueError(f"{case['id']}: wrong asset or timestep")
    return row


def verify_load(case, baseline, loaded, apply_split):
    details = loaded["test_load"]
    expected_total = total_kg(case)
    front = case["front_fraction"] if apply_split else None
    if (
        details["catalog_operating_mass_kg"] != baseline["operating_mass_kg"]
        or abs(loaded["operating_mass_kg"] - expected_total) > 1e-9
        or details["total_mass_kg"] != expected_total
        or details["specified_front_fraction"] != front
        or details["applied_front_fraction"]
        != (details["catalog_front_fraction"] if front is None else front)
    ):
        raise ValueError(
            f"{case['id']}: simulator did not apply the expected absolute loading"
        )
    return details


def metric_values(case, report):
    metrics = {m["name"]: m for m in report["metrics"]}
    endpoints = {}
    for name, expected in case["metrics"].items():
        metric = metrics[name]
        enrolled = [
            reference
            for reference in [
                metric.get("reference"),
                *(
                    item["reference"]
                    for item in metric.get("additional_references", [])
                ),
            ]
            if reference and reference["source"] == case["source"]
        ]
        if (
            len(enrolled) != 1
            or enrolled[0]["value"] != expected["value"]
            or enrolled[0]["kind"] != "instrumented"
            or enrolled[0]["configuration"] != case["configuration"]
            or metric["unit"] != expected["unit"]
        ):
            raise ValueError(
                f"{case['id']}: benchmark reference disagrees with source manifest for {name}"
            )
        value = metric["value"]
        if value is None or not math.isfinite(value):
            raise ValueError(f"{case['id']}: solver failed to produce finite {name}")
        endpoints[name] = {
            "value": value,
            "residual": value - expected["value"],
            "unit": metric["unit"],
        }
    return endpoints


def run_case(binary, case, hz):
    baseline = run(binary, case, hz, "catalog")
    if "test_load" in baseline:
        raise ValueError(f"{case['id']}: catalog run has a test-load override")
    label = case["mass_definition"]
    conditions = [label]
    if case["front_fraction_kind"] == "reported":
        conditions.append("reported_mass_and_front_fraction")
    scenarios = {"catalog": {"metrics": metric_values(case, baseline)}}
    for condition in conditions:
        loaded = run(binary, case, hz, condition)
        details = verify_load(
            case, baseline, loaded, condition == "reported_mass_and_front_fraction"
        )
        scenarios[condition] = {
            "test_load": details,
            "metrics": metric_values(case, loaded),
        }
    return {
        "case": case["id"],
        "car_id": case["car_id"],
        "source": case["source"],
        "hz": hz,
        "mass_definition": label,
        "catalog_operating_mass_kg": baseline["operating_mass_kg"],
        "reported_total_kg": total_kg(case),
        "mass_difference_kg": total_kg(case) - baseline["operating_mass_kg"],
        "scenarios": scenarios,
    }


def load_manifest(path=MANIFEST):
    manifest = json.loads(path.read_text())
    if manifest["schema"] != 1:
        raise ValueError("Unsupported test-load manifest schema")
    catalog_ids = {car["id"] for car in json.loads(CATALOG.read_text())["cars"]}
    ids = set()
    cases = []
    for case in manifest["cases"]:
        if "assets" in case:
            assets = case["assets"]
            if "id" in case or "car_id" in case or not isinstance(assets, list) or not assets:
                raise ValueError("A shared test load needs an assets list and no top-level id or car_id")
            if any(not isinstance(asset, dict) or asset.keys() != {"id", "car_id"} for asset in assets):
                raise ValueError("Each shared test-load asset needs only an id and car_id")
        else:
            assets = [{key: case.get(key) for key in ("id", "car_id")}]
        seen_assets = set()
        for asset in assets:
            ident, car_id = asset["id"], asset["car_id"]
            if (
                not isinstance(ident, str) or not ident or any(char.isspace() for char in ident)
                or ident in ids or not isinstance(car_id, str) or car_id not in catalog_ids
                or car_id in seen_assets
            ):
                raise ValueError(f"Invalid or duplicate test-load asset: {asset}")
            ids.add(ident)
            seen_assets.add(car_id)
        front = case["front_fraction"]
        split_kind = case["front_fraction_kind"]
        if (
            case["mass_definition"] not in {"reported_total", "estimated_total"}
            or not case["reported_total_lb"] > case["separate_curb_lb"] > 0
            or (split_kind is not None and split_kind not in {"reported", "estimated"})
            or (front is None) != (split_kind is None)
            or (front is not None and not 0 < front < 1)
            or (
                split_kind == "reported" and case["mass_definition"] != "reported_total"
            )
            or not case["metrics"]
        ):
            raise ValueError(f"Invalid test load for {case['source']}")
        data = {key: value for key, value in case.items() if key != "assets"}
        cases.extend(data | asset for asset in assets)
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "binary", type=Path, help="Compiled native vehicle_test example"
    )
    parser.add_argument(
        "--include-estimated",
        action="store_true",
        help="Include estimated test weight sensitivities",
    )
    args = parser.parse_args()
    cases = [
        c
        for c in load_manifest()
        if args.include_estimated or c["mass_definition"] == "reported_total"
    ]
    work = [(args.binary.resolve(), case, hz) for case in cases for hz in (120, 240)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(lambda args: run_case(*args), work))
    print(json.dumps(results, ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()

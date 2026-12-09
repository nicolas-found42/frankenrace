#!/usr/bin/env python3
"""Replay engine fields from the MCLA disc, or benchmark a retained native receipt."""

import argparse
import importlib.util
import json
from pathlib import Path
from statistics import mean, median
import struct

from extract_mcla_stock import GAME, IMAGE_SHA256, ROOT, extract

ENGINE_FIELDS = {"power_kw": "max_horsepower", "power_rpm": "opt_rpm", "redline_rpm": "max_rpm"}
NATIVE_FIELDS = ("max_horsepower", "idle_rpm", "opt_rpm", "max_rpm", "engage_rpm")
HP_KW = 0.745699872
EVIDENCE = ROOT / "evidence/vehicle-sources/mcla-engine"


def load(path):
    return json.loads(path.read_text())


def read_engine(unpacked, section):
    engine, = (f for f in section["fields"] if f["offset"] == 0x90)
    if engine["type"] != "pointer":
        raise ValueError("Native vehSim Engine is not a pointer")
    start = engine["value"] + 4
    words = unpacked[start:start + 20]
    if len(words) != 20:
        raise ValueError("Native engine values are truncated")
    return {"offset": start, "words_be": words.hex()}


def replay(iso, carmodels, cars):
    fields = {}

    def on_owner(car, _code, unpacked, decoded):
        fields[car["id"]] = {
            section["variant"]: read_engine(unpacked, section) for section in decoded["sections"][6:8]
        }

    mass_receipt = extract(iso, carmodels, cars.values(), on_owner=on_owner)
    records = {}
    for identifier, record in mass_receipt["records"].items():
        records[identifier] = {
            "archive_entry": record["archive_entry"],
            "stored_sha256": record["stored_sha256"],
            "qualification": record["qualification"],
            **fields[identifier],
        }
    return {"decrypted_image_sha256": IMAGE_SHA256, "index_sha256": mass_receipt["index_sha256"], "records": records}


def engine_words(words):
    return dict(zip(NATIVE_FIELDS, struct.unpack(">5f", bytes.fromhex(words)), strict=True))


def read_checked_receipt(cars, receipt, source):
    if receipt["decrypted_image_sha256"] != IMAGE_SHA256 or receipt["index_sha256"] != source["index_sha256"]:
        raise ValueError("Wrong MCLA native revision")
    records = receipt["records"]
    if records.keys() != source["records"].keys() or records.keys() != {i for i, car in cars.items() if car["game"] == GAME}:
        raise ValueError("Wrong MCLA identity coverage")
    for identifier, record in records.items():
        for field in ("stored_sha256", "archive_entry", "qualification"):
            if source["records"][identifier][field] != record[field]:
                raise ValueError("Wrong source owner or payload for " + identifier)
        for variant in ("base", "mods"):
            values = engine_words(record[variant]["words_be"])
            for key, value in values.items():
                if not 0 < value < (2500 if key == "max_horsepower" else 18000):
                    raise ValueError("Invalid native engine word for " + identifier)
    return records


def helpers():
    spec = importlib.util.spec_from_file_location("benchmark_basis", ROOT / "scripts/benchmark-vehicle-sources.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def metrics(rows, methods, field):
    out = {}
    for method in methods:
        errors = [abs(row["predictions"][method] - row["reference"][field])
                  for row in rows if row["predictions"].get(method) is not None]
        out[method] = {"count": len(errors)}
        if errors:
            out[method].update(mae=round(mean(errors), 4), median_absolute_error=round(median(errors), 4),
                               largest_absolute_error=round(max(errors), 4))
    return out


def benchmark(cars, records, controls):
    base = helpers()
    assets = ROOT / "assets"
    published = load(assets / "vehicle_specs.json")
    bulk = load(assets / "bulk_vehicle_specs.json")
    mc3 = load(assets / "mc3_handling.json")
    donors = base.exact_donors(cars, load(assets / "gt_stock.json"), load(assets / "additional_stock.json"), mc3)
    names = {identifier: base.name_info(car) for identifier, car in cars.items()}
    points = {field: [] for field in ENGINE_FIELDS}
    for identifier, row in records.items():
        car = cars[identifier]
        # Concepts and the Range Rover study belong to separate applicability sets.
        if row["qualification"] != "passenger_base" or "concept" in car["name"].lower() or "/mcla_vpd_lr_" in identifier:
            continue
        native = engine_words(row["base"]["words_be"])
        _, class_values = base.fallback(car, mc3["class_defaults"])
        _, cross_family, cross_ids = base.nearest(identifier, cars, names, donors)
        eligible = [
            other for other in donors
            if cars[other]["game"] != GAME and "power_kw" in donors[other][1]
            and set(names[other][3]).intersection(names[identifier][3])
        ]
        nearest = max(eligible, key=lambda other: (base.similarity(names[identifier], names[other]), other), default=None)
        name_only = donors[nearest][1] if nearest else {}
        references = {}
        for source in (bulk.get(identifier), published.get(identifier)):
            if source:
                for field, value, urls, kind, status in base.references_for(source):
                    if field in ENGINE_FIELDS and status == "primary_point":
                        references[field] = (value, urls, kind)
        for field, value in controls.get(identifier, {}).get("fields", {}).items():
            references.setdefault(field, (value, controls[identifier]["references"], "separate_reference_control"))
        for field, (value, urls, kind) in references.items():
            reading = native[ENGINE_FIELDS[field]] * (HP_KW if field == "power_kw" else 1.0)
            points[field].append({
                "id": identifier,
                "reference": {field: value, "sources": urls, "basis": kind},
                "nearest_name_id": nearest,
                "cross_family_ids": cross_ids,
                "predictions": {
                    "class_only": class_values[field],
                    "native_id": reading,
                    "nearest_name": name_only.get(field),
                    "cross_family_nearest": cross_family.get(field),
                },
            })
    results = {}
    for field, rows in points.items():
        methods = ("class_only", "native_id", "nearest_name", "cross_family_nearest")
        paired = [row for row in rows if row["predictions"]["nearest_name"] is not None]
        results[field] = {
            "available": metrics(rows, methods, field),
            "same_rows_as_naive_nearest": metrics(paired, methods, field),
            "cases": rows,
        }
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", type=Path)
    parser.add_argument("--carmodels", type=Path)
    parser.add_argument("--receipt", type=Path, default=EVIDENCE / "receipt.json")
    parser.add_argument("--controls", type=Path, default=EVIDENCE / "controls.json")
    args = parser.parse_args()
    if bool(args.iso) != bool(args.carmodels):
        parser.error("--iso and --carmodels are required together")
    cars = {car["id"]: car for car in load(ROOT / "assets/cars/catalog.json")["cars"]}
    if args.iso:
        result = replay(args.iso, args.carmodels, cars)
    else:
        source = load(EVIDENCE.parent / "mcla-mass/receipt.json")
        records = read_checked_receipt(cars, load(args.receipt), source)
        result = benchmark(cars, records, load(args.controls))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

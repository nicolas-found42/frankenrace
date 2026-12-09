#!/usr/bin/env python3
"""Summarize input coverage or print the evidence for a single catalog ID."""
import argparse
import collections
import json
import math
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[1] / "assets"


def load(path):
    return json.loads((ASSETS / path).read_text())


def check_published(identifier, record):
    if not record.get("source") or not record.get("references"):
        raise ValueError(f"{identifier}: missing source attribution")
    for layer in (record, record.get("estimated", {})):
        if "gear_count" in layer and not (isinstance(layer["gear_count"], int) and 1 <= layer["gear_count"] <= 8):
            raise ValueError(f"{identifier}: invalid gear count")
        if "gears" in layer:
            ratios = layer["gears"]
            if not (isinstance(ratios, list) and 1 <= len(ratios) <= 8 and
                    all(isinstance(r, (int, float)) and math.isfinite(r) and r > 0 for r in ratios)):
                raise ValueError(f"{identifier}: gears must contain positive ratios")
            if layer.get("gear_count", len(ratios)) != len(ratios):
                raise ValueError(f"{identifier}: gear count differs from ratio count")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--car", help="exact catalog ID")
    parser.add_argument("--list", action="store_true", help="list each ID and its available source layers")
    args = parser.parse_args()
    cars = load("cars/catalog.json")["cars"]
    stock = {**load("gt_stock.json"), **load("additional_stock.json")}
    mc3 = {r["code"]: r for r in load("mc3_handling.json")["vehicles"]}
    published = load("vehicle_specs.json")
    ids = {c["id"] for c in cars}
    if len(ids) != len(cars) or (stock.keys() | published.keys()) - ids:
        raise ValueError("Unmatched or duplicate catalog ID")
    for identifier, record in published.items():
        check_published(identifier, record)
    if args.car and args.car not in ids:
        parser.error("Unknown catalog ID")
    coverage = collections.Counter()
    published_fields = collections.Counter()
    listings = {}
    for car in cars:
        identifier = car["id"]
        donor = stock.get(identifier)
        if not donor and car["game"] == "midnight-club-3-remix":
            donor = mc3.get(car["code"].lower().removeprefix("mc3_"))
        records = published.get(identifier)
        base = stock.get(identifier, {}).get("source", "MC3 game data" if donor else "Class estimate")
        coverage[base] += 1
        layers = [base]
        if records:
            layers.append(records["source"])
            coverage["with published inputs"] += 1
            for k in ("length_m", "width_m", "wheelbase_m", "mass_kg", "power_kw",
                      "torque_nm", "gears", "road_load", "torque_curve"):
                if k in records:
                    published_fields[k] += 1
        if not records and not donor:
            coverage["class estimate only"] += 1
        if args.list:
            listings[identifier] = layers
        if identifier == args.car:
            print(json.dumps({"catalog": car, "base": base, "game_record": donor,
                              "published_record": records, "layers": layers},
                             indent=2, ensure_ascii=False))
            return
    result = {"catalog_entries": len(cars), "by_game": dict(collections.Counter(c["game"] for c in cars)),
              "coverage": dict(coverage), "published_fields": dict(published_fields)}
    if args.list:
        result["entries"] = listings
    print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()

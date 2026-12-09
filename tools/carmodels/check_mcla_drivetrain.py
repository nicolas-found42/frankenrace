#!/usr/bin/env python3
"""Replay stock MCLA axle modes and assess the game's generated gear ratios."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
from statistics import mean, median
import struct

if __package__:
    from .extract_mcla_stock import GAME, IMAGE_SHA256, ROOT, extract
else:
    from extract_mcla_stock import GAME, IMAGE_SHA256, ROOT, extract

RECEIPT = ROOT / "evidence/vehicle-sources/mcla-drivetrain/receipt.json"
MASS_RECEIPT = ROOT / "evidence/vehicle-sources/mcla-mass/receipt.json"
WORDS = ["DrivetrainType", "NumGears", "RevGearMPH", "LowGearMPH", "HighGearMPH", "GearBias"]


def load(path):
    return json.loads(path.read_text())


def owner_words(data, decoded):
    """Return the axle mode and registered gearbox inputs from each owner."""
    variants = {}
    for slot, variant in ((6, "base"), (7, "mods")):
        offset = decoded["sections"][slot]["offset"]
        axle = data[offset + 0x84:offset + 0x88]
        trans = struct.unpack_from(">I", data, offset + 0x94)[0]
        if trans >> 28 != 5 or (trans & 0x0fffffff) + 40 > len(data):
            raise ValueError("Unexpected transmission resource pointer")
        trans_offset = trans & 0x0fffffff
        count_and_mph = data[trans_offset:trans_offset + 16]
        bias = data[trans_offset + 36:trans_offset + 40]
        variants[variant] = (axle + count_and_mph + bias).hex()
    return variants


def read_words(hex_words):
    axle, count, reverse, low, high, bias = struct.unpack(">IIffff", bytes.fromhex(hex_words))
    if axle not in (0, 1, 2, 3) or count not in (6, 7, 8):
        raise ValueError("Unexpected native axle mode or gear count")
    if not all(math.isfinite(x) for x in (reverse, low, high, bias)) or not (0 < reverse < high and 0 < low < high):
        raise ValueError("Invalid native gearbox speed targets")
    return axle, count - 2, reverse, low, high, bias


def relative_gears(count, low, high, bias):
    # Vtable method 0x825613b0 generates a geometric set with a bias correction.
    span = count - 1
    return [(low / high) ** ((i - (i - span) * i * bias / span) / span) for i in range(count)]


def worst_relative_error(predicted, target):
    return round(max(abs(a / b - 1) for a, b in zip(predicted, target, strict=True)), 8)


def cohort(records, cars, published):
    if records.keys() != cars.keys() or records.keys() != load(MASS_RECEIPT)["records"].keys():
        raise ValueError("Native receipt has a different catalog cohort")
    axles = Counter()
    counts = Counter()
    controls = {}
    separate_reductions = []
    for ident, row in records.items():
        axle, count, reverse, low, high, bias = read_words(row["base"])
        mods = read_words(row["mods"])
        if (axle, count) != mods[:2]:
            raise ValueError("Unexpected tuned mode or count change for " + ident)
        axles[axle] += 1
        counts[count] += 1
        oem = published.get(ident, {})
        gears = oem.get("gears")
        if not gears or len(gears) != count:
            continue
        if oem.get("gearset_reduction") is not None:
            # The measured quantity is combined wheel-to-engine reduction.
            # With multiple final drives, normalizing the gearset alone is invalid.
            separate_reductions.append(ident)
            continue
        model = relative_gears(count, low, high, bias)
        guessed = relative_gears(count, 0.8, 3.5, 0)
        target = [x / gears[0] for x in gears]
        controls[ident] = {
            "native_worst_relative_error": worst_relative_error(model, target),
            "generic_worst_relative_error": worst_relative_error(guessed, target),
        }
        if oem.get("reverse_ratio", 0) > 0:
            controls[ident]["native_reverse_relative_error"] = round(
                abs((low / reverse) / (oem["reverse_ratio"] / gears[0]) - 1), 8
            )
    metrics = {}
    for field in ("native_worst_relative_error", "generic_worst_relative_error", "native_reverse_relative_error"):
        values = [row[field] for row in controls.values() if field in row]
        metrics[field] = {"n": len(values), "mean": mean(values), "median": median(values), "max": max(values)}
    return {
        "axle_codes": dict(axles), "forward_counts": dict(counts), "controls": controls,
        "metrics": metrics, "excluded_multi_reduction": sorted(separate_reductions),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", type=Path, help="also verify captured words from the original ISO")
    parser.add_argument("--carmodels", type=Path, help="sibling carmodels checkout for original ISO replay")
    args = parser.parse_args()
    if bool(args.iso) != bool(args.carmodels):
        parser.error("--iso and --carmodels must be provided together")

    receipt = load(RECEIPT)
    cars = {
        car["id"]: car for car in load(ROOT / "assets/cars/catalog.json")["cars"]
        if car["game"] == GAME
    }
    if receipt["image_sha256"] != IMAGE_SHA256 or receipt["word_order"] != WORDS:
        raise ValueError("Capture has a different executable identity or field layout")
    if args.iso:
        extracted = {}

        def inspect(car, _code, data, decoded):
            extracted[car["id"]] = owner_words(data, decoded)

        extract(args.iso, args.carmodels, cars.values(), on_owner=inspect)
        if extracted != receipt["records"]:
            mismatches = sorted(key for key in extracted if extracted[key] != receipt["records"].get(key))
            raise ValueError(f"Transmission words differ from the original ISO for {mismatches}")

    published = load(ROOT / "assets/vehicle_specs.json")
    print(json.dumps(cohort(receipt["records"], cars, published), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

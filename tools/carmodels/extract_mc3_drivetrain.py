#!/usr/bin/env python3
"""Extract MC3 Remix native manufacturer and driven-axle classifications."""

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GAME = "midnight-club-3-remix"
ISO_SHA256 = "de199f7e7f57b7cb603a129217f7482d50644fd66558450dfeb5612857b732f9"
VEHICLE_LIST = "tune/vehicle/vehicle.lst"
CAR_SIM_SLOTS = (0x34, 0x38)
DRIVETRAIN_TYPE_OFFSET = 0x50
TWO_WHEEL_DRIVEN_AXLES = {0: "rear", 1: "front"}
NATIVE_CATEGORIES = {0, 1, 2, 3}


def checked_bytes(base, record):
    path = base / record["file"]
    data = path.read_bytes()
    if len(data) != record["bytes"] or hashlib.sha256(data).hexdigest() != record["sha256"]:
        raise ValueError(f"Native source bytes do not match the extraction index: {path}")
    return data


def manufacturer_labels(data):
    manufacturers = {}
    for block in re.split(r"(?m)^Vehicle\s*\{", data.decode("ascii"))[1:]:
        names = re.findall(r"(?m)^\s*Name[ \t]+(\S+)", block)
        labels = re.findall(r"(?m)^\s*Manufacturer[ \t]+(\S+)", block)
        if len(names) != 1 or len(labels) != 1:
            raise ValueError("Ambiguous MC3 vehicle-list entry")
        code = names[0].lower()
        if code in manufacturers:
            raise ValueError(f"Duplicate vehicle-list code: {code}")
        manufacturers[code] = labels[0]
    return manufacturers


def drive_categories(pck):
    return tuple(
        pck.u32(pck.pointer(pck.u32(0x80 + slot), DRIVETRAIN_TYPE_OFFSET + 4) + DRIVETRAIN_TYPE_OFFSET)
        for slot in CAR_SIM_SLOTS
    )


def extract(carmodels, catalog):
    sys.path.insert(0, str(carmodels.resolve() / "tools"))
    from mc3_pck import Pck

    base = carmodels / "games" / GAME / "cars"
    index = json.loads((base / "index.json").read_text())
    if index["source"]["sha256"] != ISO_SHA256:
        raise ValueError("Unexpected MC3 Remix source disc")
    files = {entry["file"]: entry for entry in index["files"]}
    lists = [entry for entry in files.values() if entry.get("source", {}).get("name") == VEHICLE_LIST]
    if len(lists) != 2:
        raise ValueError("Expected both retained vehicle-list occurrences")
    first, second = (checked_bytes(base, entry) for entry in lists)
    if first != second:
        raise ValueError("Vehicle-list duplicates disagree")
    manufacturers = manufacturer_labels(first)
    manifests = {vehicle["id"]: vehicle["manifest"] for vehicle in index["vehicles"]}
    roster = {entry["code"].lower().removeprefix("mc3_"): entry["id"]
              for entry in catalog["cars"] if entry["game"] == GAME}
    if roster.keys() != manifests.keys() or roster.keys() != manufacturers.keys():
        raise ValueError("MC3 catalog, archive and manufacturer identifiers differ")

    profiles = {}
    for code, car_id in sorted(roster.items()):
        manifest = json.loads((base / manifests[code]).read_text())
        exact_path = f"resources/vehicle/{code}/{code}.pck"
        members = [member for member in manifest["members"] if member["source"]["name"] == exact_path]
        if manifest["id"] != code or len(members) != 1:
            raise ValueError(f"Ambiguous base PCK ownership: {code}")
        member = members[0]
        if files[member["file"]]["sha256"] != member["sha256"]:
            raise ValueError(f"PCK manifest and extraction index disagree: {code}")
        stock, full = drive_categories(Pck(checked_bytes(base, member), member["file"]))
        if stock != full or stock not in NATIVE_CATEGORIES:
            raise ValueError(f"Unknown or mismatched DrivetrainType: {code}: {stock}, {full}")
        profile = {
            "native_manufacturer": manufacturers[code],
            "native_drivetrain_type": stock,
        }
        if stock in TWO_WHEEL_DRIVEN_AXLES:
            profile["driven_axles"] = TWO_WHEEL_DRIVEN_AXLES[stock]
            profile["front_drive_fraction"] = float(stock)
        elif stock in (2, 3):
            profile["driven_axles"] = "all"
            profile["front_drive_fraction"] = 0.4
            profile["front_drive_fraction_estimated"] = True
        profiles[car_id] = profile
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--catalog", type=Path, default=ROOT / "assets/cars/catalog.json")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    profiles = extract(args.carmodels, json.loads(args.catalog.read_text()))
    rows = [f"  {json.dumps(key)}: {json.dumps(values)}" for key, values in profiles.items()]
    args.output.write_text("{\n" + ",\n".join(rows) + "\n}\n")
    print(f"Extracted {len(profiles)} MC3 native drivetrain records")


if __name__ == "__main__":
    main()

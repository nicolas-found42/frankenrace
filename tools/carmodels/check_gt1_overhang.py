#!/usr/bin/env python3
"""Qualify GT1 body overhang fractions against source and exterior dimensions."""

import argparse
import json
import statistics
import sys
from pathlib import Path

from gt1_overhang import CAR_SHA256, DISC_SHA256, asset_digest, compatible

ROOT = Path(__file__).resolve().parents[2]
CONTROL_FILE = ROOT / "evidence/vehicle-sources/gt1-overhang/oem-controls.json"
THRESHOLDS_MM = (25, 50, 75)
AXES = ("front", "rear")


def factory_mm(row):
    scale = {"mm": 1, "in": 25.4}[row["unit"]]
    values = {axis: row[axis] * scale for axis in (*AXES, "length", "wheelbase")}
    if abs(values["front"] + values["rear"] + values["wheelbase"] - values["length"]) > 1:
        raise ValueError(f"Manufacturer dimensions do not close for {row['raw_id']}")
    return values


def compare_extents(mesh, ref):
    front, rear = (1000 * mesh["geometry"][axis + "_m"] for axis in AXES)
    reference_overhang = ref["length"] - ref["wheelbase"]
    fraction = front / (front + rear)
    return {
        "raw": [round(front - ref["front"], 9), round(rear - ref["rear"], 9)],
        "equal": [round(reference_overhang / 2 - ref[axis], 9) for axis in AXES],
        "normalized": [round(reference_overhang * share - ref[axis], 9)
                       for axis, share in zip(AXES, (fraction, 1 - fraction), strict=True)],
        "swapped": [round(rear - ref["front"], 9), round(front - ref["rear"], 9)],
    }


def errors(cases):
    return {method: round(statistics.mean(abs(error) for case in cases for error in case[method]), 6)
            for method in ("raw", "equal", "normalized", "swapped")} if cases else {}


def passes(row, tolerance_mm):
    return row["day_night_equal"] and compatible(row["active_length_m"], row["active_wheelbase_m"],
                                                  row["geometry"], tolerance_mm / 1000)


def compare_panel(meshes, controls):
    refs = {row["raw_id"]: factory_mm(row) for row in controls["valid"]}
    all_codes = [row["raw_id"] for group in controls.values() for row in group]
    if len(set(all_codes)) != len(all_codes):
        raise ValueError("Independent, negative and repeated panels overlap")
    groups = {}
    for key, panel in controls.items():
        results = {}
        for source in panel:
            code = source["raw_id"]
            mesh = meshes[code]
            if "label" in source and (mesh["name"], mesh["year"]) != (source["label"], source["year"]):
                raise ValueError(f"Independent OEM control no longer matches {code}")
            if not mesh["day_night_equal"]:
                raise ValueError(f"Original day/night disagreement in {code}")
            factory = refs[source["compared_to"]] if "compared_to" in source else factory_mm(source)
            geometry = mesh["geometry"]
            native_share = geometry["front_m"] / (geometry["front_m"] + geometry["rear_m"])
            factory_share = factory["front"] / (factory["front"] + factory["rear"])
            active_total = mesh["active_length_m"] - mesh["active_wheelbase_m"]
            results[code] = {
                "catalog_id": mesh["id"],
                "original": mesh["geometry"],
                "active_differences_mm": mesh["active_differences_mm"],
                "factory_mm": factory,
                "extent_error_mm": compare_extents(mesh, factory),
                "identity_qualified": key == "valid",
                "alias_front_shift_from_exact_render_mm": round(1000 * active_total * (factory_share - native_share), 6),
                "active_closure_passes_mm": [limit for limit in THRESHOLDS_MM if passes(mesh, limit)],
            }
        groups[key] = results
    distinct = {tuple(row["original"][axis + "_m"] for axis in (*AXES, "length", "wheelbase"))
                for row in groups["valid"].values()}
    if len(distinct) != len(refs):
        raise ValueError("Independent panel counts identical body geometry twice")
    return groups


def verify_original_disc(disc, carmodels, rows):
    sys.path.insert(0, str(carmodels / "tools"))
    from gt_archive import Disc, archive_entries, file_digest

    if file_digest(disc) != DISC_SHA256:
        raise ValueError("Original disc does not match GT1 US Rev 1")
    source = Disc(disc)
    try:
        entry = next(row for row in source.entries if row["path"] == "/CAR.DAT;1")
        data = source.read(entry)
    finally:
        source.close()
    if asset_digest(data) != CAR_SHA256:
        raise ValueError("Original CAR.DAT digest differs")
    archive = archive_entries(data)
    for row in rows.values():
        for key in ("day_asset", "night_asset"):
            payload = row[key]
            source = archive[payload["index"]]
            if any(source[field] != payload[field] for field in ("sha256", "stored_sha256")):
                raise ValueError(f"Original CAR.DAT asset differs at {payload['index']}")
    return 2 * len(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--disc", type=Path)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    args = parser.parse_args()
    receipt = args.receipt.read_bytes()
    source = CONTROL_FILE.read_bytes()
    meshes = json.loads(receipt)
    groups = compare_panel(meshes, json.loads(source))
    thresholds = {}
    for threshold in THRESHOLDS_MM:
        positive = [row for row in groups["valid"].values() if threshold in row["active_closure_passes_mm"]]
        negative = [code for code, row in groups["negative"].items() if threshold in row["active_closure_passes_mm"]]
        thresholds[threshold] = {
            "fleet_donor_rows": sum(passes(row, threshold) for row in meshes.values()),
            "independent_positive_rows": len(positive),
            "independent_positive_extent_mae_mm": errors([row["extent_error_mm"] for row in positive]),
            "identity_negative_geometry_gate_pass_ids": negative,
            "identity_negative_alias_approved": sum(groups["negative"][code]["identity_qualified"] for code in negative),
        }
    result = {
        "source": {"disc_sha256": DISC_SHA256, "car_archive_sha256": CAR_SHA256,
                   "generated_full_receipt_sha256": asset_digest(receipt),
                   "oem_controls_sha256": asset_digest(source)},
        "fleet_bodies": len(meshes),
        "day_night_agree": sum(row["day_night_equal"] for row in meshes.values()),
        "max_coarser_lod_endpoint_shift_mm": round(1000 * max(
            abs(value - base)
            for row in meshes.values() for pair in row["geometry"]["lod_endpoints_m"][1:]
            for value, base in zip(pair, row["geometry"]["lod_endpoints_m"][0], strict=True)), 6),
        "production_gate_rejections_mm": {code: row["active_differences_mm"]
                                          for code, row in meshes.items() if not row["eligible"]},
        "thresholds_mm": thresholds,
        "positive_extent_mae_mm": errors([row["extent_error_mm"] for row in groups["valid"].values()]),
        "panel": groups,
    }
    if args.disc:
        result["original_disc_payloads_verified"] = verify_original_disc(args.disc, args.carmodels, meshes)
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

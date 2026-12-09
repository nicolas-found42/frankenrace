#!/usr/bin/env python3
"""Replay exact GT1 and GT4 exterior-height source rows against the stock asset."""

import json
import re
import struct
import sys
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from pathlib import Path
from statistics import mean, median

from gt1_race_body import race_body_candidates, read_tables

ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "evidence/vehicle-sources/gt-height/receipt.json"
GT1_SOURCE = "GT1 original native SPEC exterior height"
GT4_SOURCE = "GT4 original default CHASSIS exterior height"


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def extract(carmodels, with_render_bounds):
    from gt4_specdb import Table, car_specs
    from gt_metadata import load_database

    c = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
    out = {}
    omissions = {}
    duplicate_heights = Counter()
    gt1 = carmodels / "games/gran-turismo/cars/_metadata"
    source = load_database(gt1)
    gt1rows = (gt1 / "sections/13.bin").read_bytes()
    gt1alt = race_body_candidates(*read_tables(gt1))
    gt4 = carmodels / "games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560"
    generic = Table(gt4, "GENERIC_CAR").by_label()
    parts = Table(gt4, "DEFAULT_PARTS").by_id()
    chassis = Table(gt4, "CHASSIS")
    physical_chassis = chassis.by_id()
    spec4 = car_specs(gt4)
    glb_folder = carmodels / "dealership/public/gran-turismo-4"
    glb_index_path = glb_folder / "index.json"
    glb_index = (
        {r["code"]: r for r in json.loads(glb_index_path.read_text())["cars"]}
        if with_render_bounds
        else {}
    )
    for item in c:
        id, code, game = (item[k] for k in ("id", "code", "game"))
        if game == "gran-turismo":
            token = code.removeprefix("GT_SIMULATION__").lower().replace("_", "-")
            assert id == "gran-turismo/gt_simulation_" + token.replace("-", "_"), (
                id,
                token,
            )
            if token not in source["specs"]:
                omissions[id] = {
                    "code": token,
                    "reason": "No exact original SPEC height for this body",
                    "equipment_paths": len(gt1alt.get(token, [])),
                }
                continue
            data = source["specs"][token]
            position = 24 + 424 * data["spec_index"]
            assert gt1rows[position : position + 6] == token.encode() + b"\0"
            (height,) = struct.unpack_from("<H", gt1rows, position + 14)
            assert height == data["specifications"]["height_mm"]
            out[id] = {
                "name": item["name"],
                "code": token,
                "height_mm": height,
                "source": "GT1 original US Rev 1 SPEC",
                "spec_row": data["spec_index"],
                "section_byte_offset": position + 14,
            }
        if game == "gran-turismo-4":
            token = code.removeprefix("GT4_").lower()
            assert id == "gran-turismo-4/gt4_" + re.sub("_+", "_", token)
            label = spec4[token]["label"]
            g = generic[label]
            default_id = struct.unpack_from("<i", g)[0]
            matching = [
                part
                for part, table in struct.iter_unpack("<ii", parts[default_id])
                if table == chassis.table_id
            ]
            (ch,) = matching
            raw = physical_chassis[ch]
            height = struct.unpack_from("<h", raw, 2)[0]
            display = struct.unpack_from("<h", raw, 10)[0]
            assert height == spec4[token]["height_mm"]
            duplicate_heights[height == display] += 1
            out[id] = {
                "name": item["name"],
                "code": token,
                "spec_label": label,
                "height_mm": height,
                "source": "GT4 original PAL SpecDB default CHASSIS",
                "default_parts_id": default_id,
                "chassis_row_id": ch,
                "display_height_mm": display,
                "variation_model_height_mm": spec4[token]["model_bounds_mm"][0],
                "front_and_rear_nominal_tires": [
                    spec4[token]["front_tire"],
                    spec4[token]["rear_tire"],
                ],
            }
            if with_render_bounds:
                out[id]["car4_collision_span_y_mm"] = collision_y(
                    glb_folder, glb_index[token], token, label
                )
    if (
        len(out) != 908
        or len(omissions) != 161
        or any(row["height_mm"] <= 0 for row in out.values())
    ):
        raise ValueError("GT native exterior height coverage differs")
    paths = (
        "CHASSIS",
        "DEFAULT_PARTS",
        "GENERIC_CAR",
        "CAR_VARIATION_british",
        "VARIATIONbritish",
        "british_StrDB",
    )
    manifest = {
        "catalog_sha256": digest(ROOT / "assets/cars/catalog.json"),
        "gt1_spec_sha256": digest(gt1 / "sections/13.bin"),
        "gt4_source_tables": {
            path.name: digest(path)
            for path in sorted(gt4.iterdir())
            if path.stem in paths
        },
        "gt4_display_height_equal": duplicate_heights[True],
        "gt4_display_height_differs": duplicate_heights[False],
        "omissions": omissions,
    }
    if with_render_bounds:
        manifest["gt4_preview_index_sha256"] = digest(glb_index_path)
    return out, manifest


def collision_y(folder, preview, code, label):
    raw = (folder / preview["file"]).read_bytes()
    if sha256(raw).hexdigest() != preview["sha256"]:
        raise ValueError(f"GT4 showroom preview digest differs: {code}")
    (size,) = struct.unpack_from("<I", raw, 12)
    document = json.loads(raw[20 : 20 + size])
    metadata = document["extras"]
    record = metadata["record"]
    expected_path = f"{code}/car/menu/{code}"
    if (
        metadata["car"] != code
        or record["source"]["spec_label"] != label
        or record["source"]["file"] != expected_path
    ):
        raise ValueError(f"GT4 showroom identity differs: {code}")
    bounds = record["collision_bounds"]
    return round((bounds[1][1] - bounds[0][1]) * 1000, 6)


def verify_stock(rows, stocks):
    actual = {
        id for id, row in stocks.items() if "height_m" in row or "height_source" in row
    }
    if set(rows) != actual:
        raise ValueError("GT stock exterior height ID set differs")
    for id, row in rows.items():
        stock = stocks[id]
        tag = GT1_SOURCE if id.startswith("gran-turismo/") else GT4_SOURCE
        if (
            stock.get("height_m") != row["height_mm"] / 1000
            or stock.get("height_source") != tag
        ):
            raise ValueError(f"GT stock exterior height differs: {id}")


def retained_rows(data):
    if data.get("schema") != 1 or len(data["rows"]) != 908:
        raise ValueError("Unexpected GT exterior height receipt")
    rows = {}
    counts = Counter()
    for id, (height, key, offset) in data["rows"].items():
        if (
            not all(
                type(value) is int and value >= 0 for value in (height, key, offset)
            )
            or height == 0
        ):
            raise ValueError(f"Invalid GT height source locator: {id}")
        game = id.split("/")[0]
        counts[game] += 1
        if game == "gran-turismo" and offset != 24 + 424 * key + 14:
            raise ValueError(f"Invalid GT1 SPEC byte locator: {id}")
        rows[id] = {"height_mm": height}
    if counts != {"gran-turismo": 178, "gran-turismo-4": 730}:
        raise ValueError("Unexpected GT exterior height receipt coverage")
    return rows


def compact_receipt(rows, sources):
    return {
        "schema": 1,
        "gt1_spec_sha256": sources["gt1_spec_sha256"],
        "gt4_source_tables": sources["gt4_source_tables"],
        "rows": {
            id: [row["height_mm"], row["spec_row"], row["section_byte_offset"]]
            if id.startswith("gran-turismo/")
            else [row["height_mm"], row["default_parts_id"], row["chassis_row_id"]]
            for id, row in rows.items()
        },
    }


def compare_controls(rows, controls):
    positives = controls["positive"]
    if not positives.keys() <= rows.keys():
        raise ValueError("Physical height panel includes an ID without native height")
    comparisons = {}
    for field in (
        "height_mm",
        "display_height_mm",
        "variation_model_height_mm",
        "car4_collision_span_y_mm",
    ):
        errors = {
            id: round(rows[id][field] - control["height_mm"], 6)
            for id, control in positives.items()
            if rows[id].get(field, 0) > 0
        }
        if not errors:
            continue
        absolute = list(map(abs, errors.values()))
        comparisons[field] = {
            "count": len(errors),
            "exact_count": absolute.count(0),
            "mean_absolute_mm": mean(absolute),
            "median_absolute_mm": median(absolute),
            "max_absolute_mm": max(absolute),
            "signed_errors_mm": errors,
        }
    return {
        "exact_body_groups": len({row["body_group"] for row in positives.values()}),
        "point_control_comparisons": comparisons,
        "interval_native_readings_mm": {
            id: rows[id]["height_mm"] for id in controls["intervals"] if id in rows
        },
    }


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--stock", type=Path, default=ROOT / "assets/gt_stock.json")
    parser.add_argument("--with-render-bounds", action="store_true")
    parser.add_argument(
        "--receipt-only",
        action="store_true",
        help="verify the stock asset offline without donor checkout",
    )
    parser.add_argument("--physical-controls", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    stocks = json.loads(args.stock.read_text())
    receipt = json.loads(RECEIPT.read_text())
    retained = retained_rows(receipt)
    if args.receipt_only:
        verify_stock(retained, stocks)
        print(
            f"Verified {len(retained)} original GT exterior heights against the retained receipt."
        )
        return
    sys.path.insert(0, str(args.carmodels.resolve() / "tools"))
    rows, sources = extract(args.carmodels, args.with_render_bounds)
    if compact_receipt(rows, sources) != receipt:
        raise ValueError("GT exterior height receipt differs from original sources")
    verify_stock(rows, stocks)
    report = {"rows": rows, "sources": sources}
    if args.physical_controls:
        report["physical_controls"] = compare_controls(
            rows, json.loads(args.physical_controls.read_text())
        )
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(
        f"Verified {len(rows)} original GT heights and {len(sources['omissions'])} unavailable GT1 bodies."
    )


if __name__ == "__main__":
    main()

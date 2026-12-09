"""Audit the normal GT4 clean-air coefficients from pinned factory rows."""

import argparse
import importlib.util
import json
import math
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent))
from check_gt4_original_gears import checked, digest, require
from gt4_generated_gears import _add, _divide, _multiply

TABLES = (
    "GENERIC_CAR",
    "DEFAULT_PARTS",
    "RACINGMODIFY",
    "VARIATIONbritish",
    "CAR_VARIATION_british",
)
M3_PREPARATION_SHA = "5c448abfa8239f3aa8eb4c01c72626186c0e2fc8a334476d1ef5e3c18ba9fd37"


def f32(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def force_coefficients(area, drag, front, rear, rho, dependent_drag):
    geom = math.trunc(_multiply(area, 10000))
    if not 0 < geom <= 32767:
        raise ValueError("Frontal area does not fit ordinary native signed short")
    geometry = _multiply(_divide(geom, 10000), _multiply(rho, 0.5))
    drag, front, rear = [
        _multiply(geometry, _multiply(c, f32(0x3C23D70A))) for c in (drag, front, rear)
    ]
    induced = _multiply(_multiply(dependent_drag, f32(0x3A83126E)), _add(front, rear))
    return geom, [_add(drag, induced), front, rear]


def observed_aero_cases(coefficients, globals_bytes, receipt):
    layout = [r["offset"] for r in receipt["output_layout"]]
    min_drag, min_downforce = struct.unpack_from("<2f", globals_bytes, 0x230C)
    cases = []
    for original in receipt["cases"]:
        frame = bytes.fromhex(original["input_car_hex"])
        captured_state = dict(
            zip(
                layout,
                (f32(int(bits, 16)) for bits in original["output_bits"]),
                strict=True,
            )
        )
        speed = struct.unpack_from("<f", frame, 0x640)[0]
        if speed == 0:
            continue
        draft = captured_state[0x6A4]
        velocity = struct.unpack_from("<3f", frame, 0x648)
        up = struct.unpack_from("<3f", frame, 0x128)
        vertical = sum(a * b for a, b in zip(velocity, up, strict=True))
        angle = abs(math.atan2(vertical, speed))
        square = speed**2
        drag_scale = 20 if frame[0x6C7] == 2 else 1 - draft * (1 - min_drag)
        down_scale = (1 - draft * (1 - min_downforce)) * max(
            0, min(1, 2 - angle / f32(0x3DB2B8C1))
        )
        modeled = [
            -math.copysign(coefficients[0] * drag_scale * square, speed),
            coefficients[1] * down_scale * square,
            coefficients[2] * down_scale * square,
        ]
        captured = [captured_state[at] for at in (0x6A8, 0x6AC, 0x6B0)]
        require(
            all(math.isfinite(force) for force in (*modeled, *captured)),
            "non-finite original or modeled aerodynamic force",
        )
        error = max(abs(a - b) for a, b in zip(modeled, captured, strict=True))
        cases.append(
            {
                "speed_mps": speed,
                "vertical_angle_degrees": math.degrees(angle),
                "draft_state": draft,
                "drag_mode": frame[0x6C7],
                "native_n": captured,
                "approximated_n": modeled,
                "max_abs_error_n": error,
            }
        )
    return cases


def main(args):
    manifest = json.loads((HERE.parent / "gt4_original_gears_sources.json").read_text())
    decoder_spec = importlib.util.spec_from_file_location("gt4_specdb", args.decoder)
    checked(args.decoder, manifest["decoder_sha256"])
    decoder = importlib.util.module_from_spec(decoder_spec)
    decoder_spec.loader.exec_module(decoder)
    pin = manifest["specdb_files"] | {
        "RACINGMODIFY.dbt": "5900871707ebfe8689666b2f50d329f1f8e3715662317abcb5950bf7d0fc7c7d",
        "RACINGMODIFY.idi": "b26a5286ca6123065f19c258f932a1c58919746b0a9e6a045723564fd54c48e0",
    }
    hashes = {
        filename: digest(checked(args.specdb / filename, pin[filename]))
        for filename in (
            *(f"{n}.{suffix}" for n in TABLES for suffix in ("dbt", "idi")),
            "british_StrDB.sdb",
        )
    }
    tables = {n: decoder.Table(args.specdb, n) for n in TABLES}
    fixture = checked(args.m3_receipt, manifest["play_m3_receipt_sha256"])
    preparation = checked(args.m3_preparation, M3_PREPARATION_SHA)
    raw = json.loads(fixture)["outputs"]
    expanded = bytes.fromhex(raw["expanded"]["hex"])
    native = bytes.fromhex(raw["car_data"]["hex"])
    globals_bytes = bytes.fromhex(raw["global_parameters"]["hex"])
    rho = struct.unpack_from("<f", globals_bytes, 0x2308)[0]
    dependent_drag = globals_bytes[0x0CE2]
    cars = tables["GENERIC_CAR"].by_label()
    mapping = tables["CAR_VARIATION_british"].by_label()
    parts = tables["DEFAULT_PARTS"].by_id()
    aero = tables["RACINGMODIFY"].by_id()
    variations = defaultdict(set)
    for i in range(tables["VARIATIONbritish"].count):
        variant, row = tables["VARIATIONbritish"].row(i)
        model_index = struct.unpack_from("<I", row)[0]
        variations[variant].add((model_index, struct.unpack_from("<f", row, 32)[0]))
    model_text = decoder.strings(args.specdb / "british_StrDB.sdb")
    catalog = {
        c["code"].removeprefix("GT4_").lower(): c["id"]
        for c in json.loads(args.catalog.read_text())["cars"]
        if c["game"] == "gran-turismo-4"
    }
    require(len(catalog) == 730, "expected 730 GT4 catalog codes")
    rows = {}
    flags = Counter()
    special = {}
    seen = set()
    for label in sorted(cars):
        (variant,) = struct.unpack_from("<i", mapping[label])
        ((model_index, area),) = variations[variant]
        code = model_text[model_index]
        identifier = catalog[code]
        require(identifier not in seen, f"ambiguous variant for {identifier}")
        seen.add(identifier)
        (part_id,) = struct.unpack_from("<i", cars[label])
        links = {t: i for i, t in struct.iter_unpack("<ii", parts[part_id])}
        race_id = links[tables["RACINGMODIFY"].table_id]
        record = aero[race_id]
        flag = record[24]
        flags[flag] += 1
        front = min(record[14], max(record[13], record[15]))
        rear = min(record[17], max(record[16], record[18]))
        row = {
            "label": label,
            "variation_id": variant,
            "part_id": race_id,
            "raw": record.hex(),
            "raw_area_m2": area,
            "drag_percent": record[12],
            "front_percent": front,
            "rear_percent": rear,
            "aero_extension": flag,
        }
        if flag:
            special[identifier] = row
            continue
        effective_area, coefficients = force_coefficients(
            area, record[12], front, rear, rho, dependent_drag
        )
        row.update(
            quantized_area_m2=effective_area / 10000,
            coefficient_n_per_mps_squared=coefficients,
            equivalent_area_m2=[round(2 * value / rho, 8) for value in coefficients],
        )
        rows[identifier] = row
    require(
        len(rows) == 721 and len(special) == 9, "unexpected ordinary/extended count"
    )
    key = "gran-turismo-4/gt4_bmw_0003"
    m3 = rows[key]
    require(
        struct.pack(
            "<h3B",
            round(m3["quantized_area_m2"] * 10000),
            m3["drag_percent"],
            m3["front_percent"],
            m3["rear_percent"],
        )
        == expanded[0x40:0x45],
        "stock M3 GTR aerodynamic equipment bytes differ from the original constructor",
    )
    require(
        struct.pack("<3f", *m3["coefficient_n_per_mps_squared"])
        == native[0x1068:0x1074],
        "stock M3 GTR aerodynamic coefficients differ from the original constructor",
    )
    original_cases = observed_aero_cases(
        m3["coefficient_n_per_mps_squared"], globals_bytes, json.loads(preparation)
    )
    require(len(original_cases) == 27, "expected 27 original M3 GTR force cases")
    max_error = max(case["max_abs_error_n"] for case in original_cases)
    require(
        max_error < 0.0002, f"original M3 GTR aero force differs by {max_error:g} N"
    )
    output = {
        "source": "retail PAL GT4_EU2560 factory ordinary aerodynamic mode",
        "native_density_kg_m3": rho,
        "native_downforce_drag_factor": dependent_drag / 1000,
        "flags": flags,
        "ordinary": rows,
        "special": special,
        "m3_dynamic_oracle": original_cases,
        "fixture_hashes": {
            args.m3_receipt.name: digest(fixture),
            args.m3_preparation.name: digest(preparation),
        },
        "specdb_hashes": hashes,
    }
    args.output.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n")
    print(
        len(rows),
        len(special),
        "ordinary and extended configs; M3 constructor coefficients exact",
    )
    print(
        "Original dynamic cases",
        len(output["m3_dynamic_oracle"]),
        "max discrepancy N",
        max_error,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("specdb", "decoder", "m3-receipt", "m3-preparation", "output"):
        parser.add_argument(f"--{argument}", type=Path, required=True)
    parser.add_argument(
        "--catalog", type=Path, default=ROOT / "assets/cars/catalog.json"
    )
    main(parser.parse_args())

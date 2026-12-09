#!/usr/bin/env python3
"""Audit steering provenance from the two pinned local donor formats."""

import argparse
import json
import math
import struct
import sys
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace

from check_gt1_axle_load import load_original
from check_gt1_race_bodies import OUTPUT, Original
from check_gt1_race_powertrain import install_gte_leading_zero
from check_gt4_original_gears import ELF_SHA, EQ, OUT, STOP, Machine
from gt1_race_body import section, word

ROOT = Path(__file__).resolve().parents[2]
CATALOG = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
RECEIPT = ROOT / "evidence/vehicle-sources/gt-steering-check.json"
CAR, CTRL, RESULT = 0x80194000, 0x80196000, 0x80196040
BUILD, APPLY = 0x8004EFF8, 0x80065488
Q12 = 4096
SAMPLE_NATIVE_FORWARD_SPEED = [
    0,
    -4096,
    4096,
    16384,
    32768,
    65536,
    131072,
    196608,
    262144,
]


def gt1(main_image, carmodels):
    arg = SimpleNamespace(
        main_image=main_image, disc=None, unpacker=None, carmodels=carmodels
    )
    image, data, system = load_original(arg)
    cpu = Original(image, data, system)
    install_gte_leading_zero(cpu)
    codes = [
        system[0xB9C + i * 6 : 0xB9C + i * 6 + 5].decode()
        for i in range(word(system, 14))
    ]
    direct = section(data, 13, b"@(#)SPEC", 424)
    catalog = {
        r["code"].removeprefix("GT_SIMULATION__").lower().replace("_", "-"): r
        for r in CATALOG
        if r["game"] == "gran-turismo"
    }
    evidence = defaultdict(list)
    raw_configs = {}
    for group in range(13):
        for number, equip in enumerate(section(data, group, b"@(#)EQUIP", 108), 1):
            add_recipe(
                cpu,
                evidence,
                raw_configs,
                catalog,
                codes,
                equip,
                ["equipment", group, number],
            )
    showroom = section(data, 0, b"@(#)EQUIP", 108)
    for index, part in enumerate(section(data, 30, b"@(#)RACING", 32), 1):
        if part[16:20] == bytes(4):
            continue
        (base,) = [
            row for row in showroom if (word(row, 0) & 0xFFF) == word(part, 0x0E)
        ]
        edit = bytearray(base)
        struct.pack_into("<H", edit, 0x18, 0)
        struct.pack_into("<H", edit, 0x22, index)
        add_recipe(cpu, evidence, raw_configs, catalog, codes, edit, ["shop", index])
    direct_codes = {row[:5].decode() for row in direct}
    distributions = {
        key: dict(
            Counter(
                items[0]["lock_q12"][0]
                for code, items in evidence.items()
                if (code in direct_codes) == is_direct
            )
        )
        for key, is_direct in [("direct", True), ("body_only", False)]
    }
    curve_frequency = Counter(tuple(items[0]["curve"]) for items in evidence.values())
    viper = raw_configs["dvpgn"]
    edited = bytearray(viper)
    edited[0x4B] = 150
    edited_high = bytearray(viper)
    edited_high[0x4B + viper[0x44] - 1] = 100
    return {
        "input_sha256": {
            name: sha256(blob).hexdigest()
            for name, blob in zip(
                ("GTMAIN", "CARINF", "SYSTEM"), (image, data, system), strict=True
            )
        },
        "native_speed_samples": SAMPLE_NATIVE_FORWARD_SPEED,
        "forward_speed_mps": [v / Q12 for v in SAMPLE_NATIVE_FORWARD_SPEED],
        "stock_viper": simulate(cpu, viper),
        "viper_low_node_to_150": simulate(cpu, edited),
        "viper_high_node_to_100": simulate(cpu, edited_high),
        "distributions_q12": distributions,
        "first_seen_curve_counts": [
            [list(curve), count] for curve, count in sorted(curve_frequency.items())
        ],
        "observed_ids": len(evidence),
        "recipe_total": sum(len(values) for values in evidence.values()),
        "differ_across_same_body": [
            key
            for key, values in evidence.items()
            if len({tuple(row["curve"]) for row in values}) > 1
        ],
        "unresolved_catalog": sorted(set(catalog) - set(evidence)),
    }


def add_recipe(cpu, evidence, raw_configs, catalog, codes, equip, recipe):
    ordinal, spec = cpu.configured_spec(equip)
    code = codes[ordinal]
    if code not in catalog:
        return
    raw_configs.setdefault(code, spec)
    value = simulate(cpu, spec)
    value.pop("sample_inputs")
    evidence[code].append(value | {"recipe": recipe})


def simulate(cpu, spec):
    cpu.write(CAR, bytes(0x8C0))
    cpu.write(OUTPUT, spec)
    cpu.write(0x801FFF10, bytes(4))
    cfg_addr = CAR + 0x194
    cpu.call(BUILD, cfg_addr, OUTPUT, 0, 0, instruction_budget=250000)
    cfg = cpu.read(cfg_addr, 0x60)
    n = spec[0x44]
    assert n == word(cfg, 0x38)
    xs = struct.unpack_from(f"<{n}h", cfg, 0x44)
    ys = struct.unpack_from(f"<{n}h", cfg, 0x50)
    assert list(xs) == [raw << 7 for raw in spec[0x45 : 0x45 + n]]
    assert list(ys) == [raw * Q12 // 1800 for raw in spec[0x4B : 0x4B + n]]
    if not n:
        raise ValueError("zero-node native curve")
    result = []
    for speed in SAMPLE_NATIVE_FORWARD_SPEED:
        cpu.write(CAR + 0x6BC, struct.pack("<i", speed))
        cpu.write(CTRL, struct.pack("<Hh", 7, 4096) + bytes(12))
        cpu.call(APPLY, CAR, CTRL, RESULT, 0)
        (steer,) = struct.unpack("<h", cpu.read(CAR + 0x0E, 2))
        assert steer == word(cpu.read(CAR + 0x36, 2), 0)
        result.append(steer)
    assert result[0] == result[1] == ys[0]
    analog = []
    cpu.write(CAR + 0x6BC, bytes(4))
    for flags, ctrl in [(7, 4096), (7, -4096), (7, 2048), (15, 2048)]:
        cpu.write(CTRL, struct.pack("<Hh", flags, ctrl) + bytes(12))
        cpu.call(APPLY, CAR, CTRL, RESULT, 0)
        analog.append(struct.unpack("<h", cpu.read(CAR + 0x0E, 2))[0])
    return {
        "lock_q12": result,
        "static_deg": result[0] * 360 / Q12,
        "curve": [*xs, *ys],
        "sample_inputs": analog,
    }


def gt4(carmodels, core, fixture_path):
    sys.path.insert(0, str(carmodels / "tools"))
    from gt4_specdb import Table, car_specs

    folder = carmodels / "games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560"
    tables = {n: Table(folder, n) for n in ("GENERIC_CAR", "DEFAULT_PARTS", "STEER")}
    by_label = tables["GENERIC_CAR"].by_label()
    defaults = tables["DEFAULT_PARTS"].by_id()
    specs = car_specs(folder)
    steer = tables["STEER"]
    selected = Counter()
    special = []
    for car in CATALOG:
        if car["game"] != "gran-turismo-4":
            continue
        code = car["code"].removeprefix("GT4_").lower()
        label = specs[code]["label"]
        (setup_id,) = struct.unpack_from("<i", by_label[label])
        parts = {
            table_id: row
            for row, table_id in struct.iter_unpack("<ii", defaults[setup_id])
        }
        steer_id = parts[steer.table_id]
        steer_label = steer.labels[steer_id]
        selected[steer_label] += 1
        if steer_label != "n1":
            special.append([car["id"], car["name"], steer_label])
    elf = core.read_bytes()
    assert sha256(elf).hexdigest() == ELF_SHA
    machine = Machine(elf)
    native = {
        steer.labels[i]: gt4_native(machine, raw) for i, raw in steer.by_id().items()
    }
    fixture = json.loads(fixture_path.read_text())["outputs"]
    fixture_expanded = bytes.fromhex(fixture["expanded"]["hex"])
    fixture_car = bytes.fromhex(fixture["car_data"]["hex"])
    assert sha256(fixture_car).hexdigest() == fixture["car_data"]["sha256"]
    sampled_n1 = native["n1"]
    assert fixture_expanded[0x28] == 40
    assert struct.pack("<f", sampled_n1["cap_rad"]) == fixture_car[0x54:0x58]
    for off, v in zip([0x64, 0xA0, 0xDC], sampled_n1["curves"], strict=True):
        assert (
            struct.pack("<6f", *(x / 3.6 for x in v["x_kmh"]))
            == fixture_car[off : off + 24]
        )
        assert (
            struct.pack("<6f", *(math.radians(y) for y in v["angle_deg"]))
            == fixture_car[off + 24 : off + 48]
        )
    return {
        "elf_sha256": ELF_SHA,
        "m3_native_fixture_sha256": sha256(fixture_path.read_bytes()).hexdigest(),
        "n1_matches_fixture_37_floats_bit_for_bit": True,
        "executable_outputs": native,
        "input_sha256": {
            f"{table}.{ext}": sha256(
                (folder / f"{table}.{ext}").read_bytes()
            ).hexdigest()
            for table in tables
            for ext in ("dbt", "idi")
        },
        "selected": dict(selected),
        "special": special,
    }


def run_native_window(machine, pc, end):
    pending = None
    for _ in range(256):
        if pc == end:
            assert pending is None
            return
        outcome = machine.exec(pc, machine.get(pc, 4))
        machine.r[0] = 0
        if pending is not None:
            assert outcome is None
            pc, pending = pending, None
        else:
            pc += 4
            pending = outcome
    raise RuntimeError("native steering window did not finish")


def gt4_native(machine, raw):
    expanded = EQ + 0x200
    machine.mem[EQ : OUT + 0x200] = bytes(OUT + 0x200 - EQ)
    machine.mem[EQ : EQ + len(raw)] = raw
    machine.r, machine.f = [0] * 32, [0] * 32
    machine.r[5], machine.r[6], machine.r[31] = expanded, EQ, STOP
    machine.run(0x4419E0)
    assert machine.mem[expanded + 0x28] == raw[37]
    assert machine.mem[expanded + 0x180 : expanded + 0x183] == bytes([6] * 3)
    machine.r[17], machine.r[18] = OUT, expanded
    run_native_window(machine, 0x362688, 0x3626C8)
    (cap,) = struct.unpack_from("<f", machine.mem, OUT + 0x54)
    assert math.isclose(math.degrees(cap), raw[37], abs_tol=0.00001)
    curves = []
    for src, off in [(0x184, 0x64), (0x19C, 0xA0), (0x190, 0xDC)]:
        machine.r[7:13] = [
            6,
            expanded + src,
            expanded + src + 6,
            0,
            OUT + off,
            OUT + off + 24,
        ]
        run_native_window(machine, 0x360488, 0x3604FC)
        x, y = [struct.unpack_from("<6f", machine.mem, OUT + off + d) for d in (0, 24)]
        curves.append(
            {"x_kmh": [v * 3.6 for v in x], "angle_deg": [math.degrees(v) for v in y]}
        )
    return {"cap_rad": cap, "cap_deg": math.degrees(cap), "curves": curves}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gt1-main", type=Path, required=True)
    parser.add_argument("--gt4-core", type=Path, required=True)
    parser.add_argument("--gt4-m3-fixture", type=Path, required=True)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = {
        "gt1": gt1(args.gt1_main, args.carmodels),
        "gt4": gt4(args.carmodels, args.gt4_core, args.gt4_m3_fixture),
    }
    output = json.dumps(result, sort_keys=True, indent=2) + "\n"
    if args.check:
        if output != RECEIPT.read_text():
            raise SystemExit(f"Native steering receipt differs from {RECEIPT}")
    else:
        print(output, end="")


if __name__ == "__main__":
    main()

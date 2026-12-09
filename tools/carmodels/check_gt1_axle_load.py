#!/usr/bin/env python3
"""Replay original GT1 US Rev 1 stationary axle loads on resolved equipment."""

import argparse
import json
import struct
from collections import Counter, defaultdict
from pathlib import Path

from check_gt1_race_bodies import (
    MAIN_SHA256,
    OUTPUT,
    ROOT,
    Original,
    hash_bytes,
    original_inputs,
)
from check_gt1_race_powertrain import install_gte_leading_zero
from gt1_race_body import CARINF_SHA256, SYSTEM_SHA256, section, verify, word
from unicorn.mips_const import UC_MIPS_REG_PC, UC_MIPS_REG_S2, UC_MIPS_REG_S4

PARAM, BODY = 0x80194000, 0x80196000
BUILD_PHYSICS, INITIAL_LOADS, AFTER_LOADS = 0x8004EFF8, 0x80051664, 0x8005172C
Q12, G_Q12 = 4096, 40141
GSR_SOURCE = ROOT / "evidence/vehicle-sources/gt1-stock-gsr-axle.json"


def i32(v, off):
    return struct.unpack_from("<i", v, off)[0]


def replay(cpu, spec, mode=0):
    cpu.write(PARAM, bytes(0x700))
    cpu.write(OUTPUT, spec)
    cpu.write(0x801FFF10, bytes(4))  # fifth o32 argument, physics mode
    cpu.call(BUILD_PHYSICS, PARAM, OUTPUT, mode, 0, instruction_budget=250000)
    cfg = cpu.read(PARAM, 0x6A0)
    cpu.write(BODY, bytes(0x260))
    cpu.cpu.reg_write(UC_MIPS_REG_S2, PARAM)
    cpu.cpu.reg_write(UC_MIPS_REG_S4, BODY)
    cpu.cpu.emu_start(INITIAL_LOADS, AFTER_LOADS, count=128)
    verify(cpu.cpu.reg_read(UC_MIPS_REG_PC) == AFTER_LOADS, "wheel initialization stopped early")
    force = [i32(cpu.read(BODY + 0x84 + i*68, 68), 0x14) for i in range(4)]
    mass, unsprung_front, unsprung_rear, sprung_f, sprung_r, pre_f, pre_r = (
        i32(cfg, off) for off in (0x28, 0x168, 0x1b4, 0x4dc, 0x4e0, 0x16c, 0x1b8)
    )
    front = (spec[0x12] * Q12 // 100) if mode != 4 else 2048
    rear = Q12 - front
    weight_sprung = ((mass - 2*(unsprung_front + unsprung_rear)) * G_Q12) // Q12
    expected_sprung = [weight_sprung * share // Q12 for share in (front, rear)]
    verify(mass == word(spec, 0x5a)*4, "mass conversion")
    verify(unsprung_front == spec[0x71] and unsprung_rear == spec[0x7d], "unsprung mass")
    verify(pre_f == unsprung_front * G_Q12 // Q12 and pre_r == unsprung_rear * G_Q12 // Q12,
          "preload gravity conversion")
    verify([front, rear] == [word(cfg, 0x16), word(cfg, 0x14)], "spring load fractions")
    verify(expected_sprung == [sprung_f, sprung_r], "spring forces")
    verify(force == [sprung_f//2 + pre_f]*2 + [sprung_r//2 + pre_r]*2, "wheel loads")
    verify(0 <= i32(cfg, 0x4d8) - sum(force) <= 7, "static load closure")
    return {"source_percent": spec[0x12], "front_sprung_q12": front,
            "unsprung_per_wheel_game_units": [unsprung_front, unsprung_rear],
            "total_mass_kg": mass / 4, "force_game_units": force,
            "front_fraction": sum(force[:2])/sum(force)}


def load_original(args):
    if args.main_image is None:
        if args.disc is None or args.unpacker is None:
            raise ValueError("Provide --disc and --unpacker, or the pinned --main-image")
        return original_inputs(args)
    if args.disc is not None or args.unpacker is not None:
        raise ValueError("Choose a single original-input method")
    metadata = args.carmodels / "games/gran-turismo/cars/_metadata"
    files = (
        (args.main_image, MAIN_SHA256),
        (metadata / "CARINF.decoded.arc", CARINF_SHA256),
        (metadata / "SYSTEM.DAT", SYSTEM_SHA256),
    )
    contents = []
    for path, digest in files:
        data = path.read_bytes()
        hash_bytes(data, digest, path.name)
        contents.append(data)
    return contents


def verify_gsr_projection(native):
    source = json.loads(GSR_SOURCE.read_text())
    profile = json.loads((ROOT / "assets/vehicle_specs.json").read_text())[source["id"]]
    dimensions = ("length_mm", "wheelbase_mm", "curb_mass_kg")
    results = []
    for observed in source["manufacturer_observations"]:
        matches = [
            body for body in ("coupe", "sedan")
            if all(native[field] == observed[body][field] for field in dimensions)
        ]
        verify(matches == ["coupe"], f"GS-R body identity differs in {observed['year']}")
        verify(observed["coupe"]["front_percent"] / 100 == profile["front_weight"],
               f"GS-R axle distribution differs in {observed['year']}")
        results.append({"year": observed["year"], "body": matches[0],
                        "sedan_front_percent": observed["sedan"]["front_percent"]})
    for field in ("forward_ratios_x1000", "final_drive_x1000"):
        verify(native[field] == source[field], f"GS-R stock transmission differs at {field}")
    verify(profile["front_weight"] == source["accepted_front_weight"],
           "GS-R authored value differs from accepted source")
    verify(any(row["year"] == 1994 and row["sedan_front_percent"] == 62 for row in results),
           "GS-R negative sedan control is missing")
    return results


def audit(image, data, system, catalog_path):
    cpu = Original(image, data, system)
    install_gte_leading_zero(cpu)
    codes = [system[0xb9c+i*6:0xb9c+i*6+5].decode("ascii") for i in range(word(system, 14))]
    direct = section(data, 13, b"@(#)SPEC", 424)
    base_codes = [row[:5].decode("ascii") for row in direct]
    equip = {group: section(data, group, b"@(#)EQUIP", 108) for group in range(13)}
    catalog = {r["code"].removeprefix("GT_SIMULATION__").lower().replace("_", "-"): r["id"]
               for r in json.loads(catalog_path.read_text())["cars"]
               if r["game"] == "gran-turismo"}
    evidence = defaultdict(list)
    default = {}
    snapshots = {}
    counts = Counter()

    def analyze(row, recipe):
        spec_index, race_index = word(row, 0) & 0xfff, word(row, 0x22)
        ordinal, spec = cpu.configured_spec(row)
        archive = codes[ordinal]
        raw = direct[spec_index-1]
        prediction = base_codes[spec_index-1]
        candidate = prediction[:4] + "r"
        if race_index and candidate in codes:
            prediction = candidate
        verify(archive == prediction, f"body identity failed: {recipe}")
        values = replay(cpu, spec)
        values.update({"recipe": recipe, "spec": base_codes[spec_index-1],
                       "racing": race_index, "raw_direct_percent": raw[0x12]})
        verify(spec[0x12] == raw[0x12], f"active +0x12 differs from raw SPEC: {recipe}")
        evidence[archive].append(values)
        counts["shop" if recipe[0] == "shop" else "shipped_equipment"] += 1
        if recipe[0] == 0 and base_codes[spec_index-1] == archive:
            default[archive] = values
            snapshots[archive] = spec
        return values

    for group, rows in equip.items():
        for number, row in enumerate(rows, 1):
            analyze(row, [group, number])
    for index, part in enumerate(section(data, 30, b"@(#)RACING", 32), 1):
        if part[16:20] == bytes(4):
            continue
        base, = [row for row in equip[0] if (word(row, 0) & 0xfff) == word(part, 0x0e)]
        edited = bytearray(base)
        struct.pack_into("<H", edited, 0x18, 0)
        struct.pack_into("<H", edited, 0x22, index)
        analyze(edited, ["shop", index])

    stock = snapshots["dvpgn"]
    controls = {"stock_viper": replay(cpu, stock)}
    for name in ("geometric_overhangs", "front_sprung_share", "swap_unsprung_mass", "artificial_mode4"):
        edited = bytearray(stock)
        if name == "geometric_overhangs":
            struct.pack_into("<HH", edited, 0x08, 1500, 3200)
        elif name == "front_sprung_share":
            edited[0x12] += 10
        elif name == "swap_unsprung_mass":
            edited[0x71], edited[0x7d] = 250, 50
        controls[name] = replay(cpu, edited, 4 if name == "artificial_mode4" else 0)
    verify(controls["geometric_overhangs"] == controls["stock_viper"],
           "Body extents unexpectedly changed native static forces")
    verify(controls["front_sprung_share"]["front_fraction"] > controls["stock_viper"]["front_fraction"],
           "The controlled sprung-share edit did not redistribute axle forces")
    verify(controls["swap_unsprung_mass"]["front_fraction"] > controls["stock_viper"]["front_fraction"],
           "The controlled unsprung edit did not redistribute axle forces")
    verify(controls["artificial_mode4"]["front_fraction"] == 0.5,
           "Mode 4 no longer gives its separate even axle forces")

    selected = {}
    for archive, ident in catalog.items():
        samples = evidence[archive]
        unique = {(r["front_sprung_q12"], tuple(r["unsprung_per_wheel_game_units"]),
                   r["total_mass_kg"], tuple(r["force_game_units"])) for r in samples}
        distinct = {r["front_fraction"] for r in samples}
        selected[archive] = {"id": ident, "raw_direct": archive in base_codes,
                             "default": default.get(archive), "count_replayed": len(samples),
                             "distinct_native_force_parameter_sets": len(unique),
                             "variants": sorted(distinct), "examples": samples[:5]}
    verify(counts == {"shipped_equipment": 803, "shop": 158}, "Unexpected equipment coverage")
    verify(len(selected) == 339 and len(default) == 175, "Unexpected stock replay coverage")
    race_only = [row for row in selected.values() if not row["raw_direct"]]
    verify(sum(len(row["variants"]) == 1 for row in race_only) == 159
           and all(len(row["variants"]) <= 1 for row in race_only),
           "Body-only axle coverage or invariance changed")

    gsr = direct[base_codes.index("hinsn")]
    gsr_identity = {
        "default_equipment": default["hinsn"]["recipe"],
        "length_mm": word(gsr, 0x194),
        "wheelbase_mm": word(gsr, 0x10),
        "curb_mass_kg": word(gsr, 0x5A),
        "forward_ratios_x1000": list(struct.unpack_from("<5H", gsr, 0x1A)),
        "final_drive_x1000": word(gsr, 0x28),
    }
    return {"counts": counts, "mutations": controls, "selected": selected,
            "integra_gsr_identity": gsr_identity,
            "integra_gsr_factory_controls": verify_gsr_projection(gsr_identity)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--disc", type=Path, help="Owned US Rev 1 disc image")
    parser.add_argument("--unpacker", type=Path, help="Pinned executable unpacker")
    parser.add_argument("--main-image", type=Path, help="Already unpacked and pinned GTMAIN")
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--catalog", type=Path, default=ROOT / "assets/cars/catalog.json")
    args = parser.parse_args()
    print(json.dumps(audit(*load_original(args), args.catalog), indent=2))


if __name__ == "__main__":
    main()

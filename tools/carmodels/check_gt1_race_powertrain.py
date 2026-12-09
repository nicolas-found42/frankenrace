#!/usr/bin/env python3
"""Check GT1 race powertrain receipts against original disc routines."""

import argparse
import json
import struct
from collections import defaultdict
from pathlib import Path

from check_gt1_race_bodies import (
    MAIN_SHA256,
    MENU_SHA256,
    OUTPUT,
    ROOT,
    Original,
    original_inputs,
)
from gt1_race_body import (
    CARINF_SHA256,
    SYSTEM_SHA256,
    equipped_rows,
    read_tables,
    section,
    verify,
    word,
)
from gt1_race_powertrain import RECEIPT, read_race_powertrain

ENGINE, DYNO, TRANSMISSION, CAR = 0x80192000, 0x80193000, 0x80194000, 0x80196000
CFG = 0x194
NATIVE_ROLE = {
    "GTMAIN": (0x8005E97C, 0x8005ECBC, 0x80058BFC),
    "GTMENU": (0x8002E1B0, 0x8002E4F0, 0x8002DA50),
}


def signed_int(data, offset):
    return struct.unpack_from("<i", data, offset)[0]


def native_dyno(cpu, role, spec):
    build, dyno, evaluate = NATIVE_ROLE[role]
    cpu.write(OUTPUT, spec)
    cpu.write(ENGINE, bytes(176))
    cpu.write(DYNO, bytes(108))
    cpu.call(build, OUTPUT, ENGINE)
    cpu.call(dyno, ENGINE, DYNO, instruction_budget=250000)
    data = cpu.read(DYNO, 108)
    hp, power_rpm, max_torque, torque_rpm, _, count = struct.unpack_from("<6H", data)
    maximum, minimum = struct.unpack("<HH", cpu.read(ENGINE + 0x8C, 4))
    verify(2 <= count <= 16, "Invalid native GT1 dyno")
    plotted_rpm = struct.unpack_from("<16H", data, 12)[:count]
    plotted_power = struct.unpack_from("<16H", data, 44)[:count]
    plotted_torque = struct.unpack_from("<16H", data, 76)[:count]
    points = {}
    power = {}
    for rpm in sorted(set(plotted_rpm) | {minimum, 850, power_rpm, torque_rpm}):
        native = cpu.call(evaluate, ENGINE, (rpm << 12) // 60)
        points[rpm] = (native * 10 // 39) * 72329 // 10000
        # Reproduce the US fixed-point dyno path before converting hp to kW.
        torque_q12 = (native << 12) // 40141
        torque_rpm_product = (torque_q12 * rpm) >> 12
        power[rpm] = ((torque_rpm_product << 12) // 2864) * 1000 // 1014
    verify(
        tuple(points[rpm] for rpm in plotted_rpm) == plotted_torque
        and tuple(power[rpm] for rpm in plotted_rpm) == plotted_power
        and power[power_rpm] == hp
        and points[torque_rpm] == max_torque,
        "Native US dyno arithmetic differs",
    )
    return {
        "minimum_rpm": minimum,
        "limit_rpm": maximum,
        "peak_hp_at_rpm": [hp, power_rpm],
        "peak_lbft_x10_at_rpm": [max_torque, torque_rpm],
        "static_rpm_lbft_x10": [[rpm, torque] for rpm, torque in points.items()],
    }


def native_gears(cpu, spec):
    cpu.write(TRANSMISSION, bytes(176))
    cpu.call(0x80057F9C, OUTPUT, TRANSMISSION, ENGINE)
    gearbox = cpu.read(TRANSMISSION, 176)
    count = spec[0x2A]
    reverse, *gears = struct.unpack_from("<8h", spec, 0x18)
    final = word(spec, 0x28)
    combined_q12 = tuple(
        ratio * final * 4096 // 1_000_000 for ratio in [reverse, *gears[:count]]
    )
    verify(
        count == gearbox[2]
        and combined_q12 == struct.unpack_from("<8i", gearbox, 0x24)[: count + 1],
        "Native GT1 gear ratios disagree with active transmission",
    )
    return {
        "layout": spec[0x8A],
        "reverse_ratio_milli": reverse,
        "final_drive_milli": final,
        "forward_ratios_milli": gears[:count],
    }


def verify_offered_parts(
    cpu, directory, code, selection, owner, stock, gearkits, mufflers
):
    outcomes = defaultdict(list)
    for name, parts, owner_offset, price_offset, slot in (
        ("engine", mufflers, 0x10, 0x18, 0x1A),
        ("gearbox", gearkits, 0x32, 0x38, 0x14),
    ):
        for number, part in enumerate(parts, 1):
            if word(part, owner_offset) != owner or signed_int(part, price_offset) <= 0:
                continue
            changed = bytearray(selection)
            struct.pack_into("<H", changed, slot, number)
            if name == "gearbox":
                changed[0x2E:0x3E] = part[2:18]
            ordinal, spec = cpu.configured_spec(changed)
            verify(directory[ordinal] == code, f"GT1 shop part changes body for {code}")
            verify(
                spec[0x8A] == stock["layout"],
                f"GT1 shop part changes layout for {code}",
            )
            dyno = native_dyno(cpu, "GTMAIN", spec)
            reading = dyno if name == "engine" else native_gears(cpu, spec)
            outcomes[name].append(
                any(stock[key] != value for key, value in reading.items())
            )
    verify(
        all(
            len(outcomes[name]) == 3 and any(outcomes[name])
            for name in ("engine", "gearbox")
        ),
        f"GT1 purchasable tuning controls differ for {code}",
    )
    return sum(map(len, outcomes.values()))


def install_gte_leading_zero(cpu):
    from unicorn import UC_HOOK_CODE
    from unicorn import mips_const as mips

    cpu.cpu.mem_map(0x1F800000, 4096)
    check_address = 0x8006AFB4

    def leading_zero(registers, _address, _width, _user):
        magnitude = registers.reg_read(mips.UC_MIPS_REG_A0)
        verify(0 < magnitude < 0x80000000, "Unexpected native LZCS sqrt operand")
        registers.reg_write(mips.UC_MIPS_REG_V0, 32 - magnitude.bit_length())
        registers.reg_write(mips.UC_MIPS_REG_PC, 0x8006AFC4)

    cpu.cpu.hook_add(UC_HOOK_CODE, leading_zero, begin=check_address, end=check_address)


def verify_limit(cpu, spec, expected):
    # Native race-load builder followed by controlled input to the stock
    # torque path. A steady turbo spool eliminates transient setup effects.
    cpu.write(OUTPUT, spec)
    cpu.write(CAR, bytes(2048))
    cpu.write(0x801FFF10, bytes(4))
    cpu.call(0x8004EFF8, CAR + CFG, OUTPUT, 0, 0, instruction_budget=250000)
    limit = word(cpu.read(CAR + CFG + 0x100, 2), 0)
    verify(limit == expected, "Native race-loaded GT1 limiter differs")
    slope = signed_int(cpu.read(CAR + CFG + 0x104, 4), 0)
    results = []
    for rpm, cut in zip(
        (limit - 1, limit, limit + 1, limit - 500, limit - 501),
        (False, True, True, True, False),
        strict=True,
    ):
        rps = (rpm << 12) // 60
        torque = cpu.call(NATIVE_ROLE["GTMAIN"][2], CAR + CFG + 0x74, rps)
        drag = slope * rps // 4096
        cpu.write(CAR + 0x12, struct.pack("<h", 4096))
        cpu.write(CAR + 0x26, struct.pack("<h", rpm))
        cpu.write(CAR + 0x690, struct.pack("<ii", torque, drag))
        cpu.write(CAR + 0x7A4, struct.pack("<hh", rpm, rpm))
        actual = signed_int(struct.pack("<I", cpu.call(0x80067570, CAR)), 0)
        latched = cpu.read(CAR + 0x7AA, 1)[0]
        verify(
            latched == cut and (actual == -drag if cut else actual > 0),
            "Native GT1 torque cut differs",
        )
        results.append([rpm, actual, torque, drag, latched])
    return results


def run(args):
    image, database, system, menu_image = original_inputs(args, include_menu=True)
    gtmain, gtmenu = (
        Original(image, database, system),
        Original(menu_image, database, system),
    )
    install_gte_leading_zero(gtmain)
    metadata = args.carmodels / "games/gran-turismo/cars/_metadata"
    receipt = json.loads(RECEIPT.read_text())
    verify(
        receipt["input_sha256"]
        == {
            "CARINF.decoded.arc": CARINF_SHA256,
            "SYSTEM.DAT": SYSTEM_SHA256,
            "GTMAIN.EXE.img": MAIN_SHA256,
            "GTMENU.EXE.img": MENU_SHA256,
        },
        "GT1 selected powertrain source pins differ",
    )
    directory, _, race_parts, equipment = read_tables(metadata)
    recipes = dict(equipped_rows(equipment, race_parts))
    defaults = {word(row, 0) & 0xFFF: row for row in equipment[0]}
    gearkits = section(database, 23, b"@(#)GEAR", 68)
    mufflers = section(database, 26, b"@(#)MUFFLER", 36)
    stock_rows = json.loads(args.assets.read_text())
    projected = read_race_powertrain(metadata)
    cuts = {}
    counts = defaultdict(int)
    for code, row in receipt["rows"].items():
        key = "gran-turismo/gt_simulation_" + code.replace("-", "_")
        verify(
            all(
                stock_rows[key].get(field) == value
                for field, value in projected[code].items()
            ),
            f"GT1 compiled powertrain differs for {code}",
        )
        selected = tuple(row["recipe"])
        ordinal, spec = gtmain.configured_spec(recipes[selected])
        verify(
            directory[ordinal] == code, f"GT1 recipe loads a different body for {code}"
        )
        chart = native_dyno(gtmain, "GTMAIN", spec)
        verify(
            chart == native_dyno(gtmenu, "GTMENU", spec),
            f"Native GT1 draw curve differs for {code}",
        )
        original = chart | native_gears(gtmain, spec)
        verify(
            all(row[field] == value for field, value in original.items()),
            f"GT1 native receipt differs for {code}",
        )
        checks = verify_limit(gtmain, spec, row["limit_rpm"])
        counts["limiter_replays"] += 1
        if selected[0] == "shop":
            _, base = gtmain.configured_spec(defaults[row["base_spec_1based"]])
            base_chart = native_dyno(gtmain, "GTMAIN", base)
            verify(
                original == base_chart | native_gears(gtmain, base),
                f"GT1 RACING changed stock hardware for {code}",
            )
            counts["stock_racing_only"] += 1
            counts["offered_part_replays"] += verify_offered_parts(
                gtmain,
                directory,
                code,
                recipes[selected],
                row["base_spec_1based"],
                original,
                gearkits,
                mufflers,
            )
        else:
            counts["sole_shipped_equip"] += 1
        if code in {"dvpgr", "hinsr", "n-00r", "tceer", "tstlr"}:
            cuts[code] = checks
        if code == "dvpgr":
            modified = bytearray(spec)
            modified[0x32] = 62
            cuts["synthetic_dvpgr_6200"] = verify_limit(gtmain, modified, 6200)
        for alt in row.get("explicit_equip_alternatives", []):
            ordinal, other = gtmain.configured_spec(recipes[tuple(alt["recipe"])])
            verify(
                directory[ordinal] == code,
                f"Explicit GT1 alternative resolves to different body for {code}",
            )
            other_chart = native_dyno(gtmain, "GTMAIN", other)
            other_gears = native_gears(gtmain, other)
            verify(
                alt["peak_hp_at_rpm"] == other_chart["peak_hp_at_rpm"]
                and alt["forward_ratios_milli"] == other_gears["forward_ratios_milli"]
                and alt["final_drive_milli"] == other_gears["final_drive_milli"]
                and alt["engine_differs"] == (other_chart != chart)
                and alt["gearbox_differs"]
                == any(
                    original[field] != value for field, value in other_gears.items()
                ),
                f"Native GT1 alternative differs for {code}",
            )
            counts["shipped_alternatives"] += 1
    verify(
        cuts == receipt["torque_cut_controls"], "GT1 loaded torque-cut control differs"
    )
    return {"counts": dict(counts), "torque_cut_controls": cuts}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--disc", type=Path, required=True)
    parser.add_argument("--unpacker", type=Path, required=True)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--assets", type=Path, default=ROOT / "assets/gt_stock.json")
    print(json.dumps(run(parser.parse_args()), indent=2, sort_keys=True))

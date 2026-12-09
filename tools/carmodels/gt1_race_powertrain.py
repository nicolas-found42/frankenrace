"""Project re-executed GT1 dyno and gear readings for the selected race recipes."""

import itertools
import json
from collections import defaultdict
from pathlib import Path

from gt1_race_body import equipped_rows, read_tables, selected_body, verify, word

RECEIPT = (
    Path(__file__).resolve().parents[2]
    / "evidence/vehicle-sources/gt1-race-powertrain-check.json"
)
KW_PER_HP = 0.7456998715822702
NM_PER_TENTH_LBFT = 0.13558179483314005


def native_recipes(tables):
    directory, specs, race_parts, equipment = tables
    archive = set(directory)
    spec_codes = [row[:5].decode("ascii") for row in specs]
    direct_codes = set(spec_codes)
    by_body = defaultdict(dict)
    for locator, selection in equipped_rows(equipment, race_parts):
        base, part = word(selection, 0) & 0xFFF, word(selection, 0x22)
        code = selected_body(spec_codes[base - 1], part, archive)
        if part and code not in direct_codes:
            by_body[code][locator] = (base, part)
    return by_body


def project_row(code, row, recipes):
    recipe = tuple(row["recipe"])
    shop = [key for key in recipes if key[0] == "shop"]
    if shop:
        verify(shop == [recipe], f"Expected GT1 stock RACING purchase for {code}")
        source = "GT1 stock powertrain + Racing Modification"
    else:
        verify(list(recipes) == [recipe], f"Unqualified GT1 preset for {code}")
        source = "GT1 preset powertrain + Racing Modification"
    verify(
        recipes[recipe] == (row["base_spec_1based"], row["racing_part_1based"]),
        f"GT1 active SPEC or RACING part differs for {code}",
    )
    alternatives = [
        tuple(item["recipe"]) for item in row.get("explicit_equip_alternatives", [])
    ]
    verify(
        len(alternatives) == len(set(alternatives))
        and set(alternatives) == recipes.keys() - {recipe},
        f"GT1 recipe alternatives differ for {code}",
    )

    samples = row["static_rpm_lbft_x10"]
    hp, power_rpm = row["peak_hp_at_rpm"]
    torque, torque_rpm = row["peak_lbft_x10_at_rpm"]
    limit = row["limit_rpm"]
    rpms = [rpm for rpm, _ in samples]
    values = dict(samples)
    verify(
        2 <= len(samples) <= 20
        and rpms[0] == row["minimum_rpm"]
        and rpms[-1] == limit
        and 0 < rpms[0] < limit
        and all(b > a for a, b in itertools.pairwise(rpms))
        and min(values.values()) > 0
        and hp > 0
        and power_rpm in values
        and values.get(torque_rpm) == torque == max(values.values()),
        f"GT1 dyno points or native limit differ for {code}",
    )
    gears = row["forward_ratios_milli"]
    layout = row["layout"]
    verify(
        1 <= len(gears) <= 7
        and min(gears) > 0
        and row["final_drive_milli"] > 0
        and row["reverse_ratio_milli"] > 0
        and layout in (0, 1, 2, 3),
        f"GT1 driveline differs for {code}",
    )
    profile = {
        "source": source,
        "power_kw": round(hp * KW_PER_HP, 6),
        "power_rpm": power_rpm,
        "torque_nm": round(torque * NM_PER_TENTH_LBFT, 6),
        "torque_rpm": torque_rpm,
        "torque_curve": [
            [rpm, round(value * NM_PER_TENTH_LBFT, 6)] for rpm, value in samples
        ],
        "redline_rpm": limit,
        "gear_count": len(gears),
        "gears": [ratio / 1000 for ratio in gears],
        "final_drive": row["final_drive_milli"] / 1000,
        "reverse_ratio": row["reverse_ratio_milli"] / 1000,
        "front_drive_fraction": 0.5 if layout == 2 else float(layout == 1),
    }
    if layout == 2:
        profile["front_drive_fraction_estimated"] = True
    return profile


def read_race_powertrain(metadata, receipt=RECEIPT):
    rows = json.loads(receipt.read_text())["rows"]
    recipes = native_recipes(read_tables(metadata))
    verify(
        rows.keys() == recipes.keys(), "GT1 powertrain receipt body coverage differs"
    )
    return {code: project_row(code, row, recipes[code]) for code, row in rows.items()}

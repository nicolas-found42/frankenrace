"""Replay default GT1 Rev 1 transmissions and verify direct donor reverse ratios."""

import argparse
import hashlib
import json
import statistics
from pathlib import Path

from check_gt1_race_bodies import (
    DISC_SHA256,
    MAIN_SHA256,
    OUTPUT,
    ROOT,
    Original,
    original_inputs,
)
from check_gt1_race_powertrain import ENGINE, native_gears
from gt1_race_body import read_tables, verify, word

OEM_REVERSE = {"dvpgn": 2.900, "hinrn": 3.000, "tspnn": 3.280}


def run(args):
    cpu = Original(*original_inputs(args))
    metadata = args.carmodels / "games/gran-turismo/cars/_metadata"
    directory, specs, _, equipment = read_tables(metadata)
    asset = json.loads(args.assets.read_text())
    catalog = {
        row["code"].removeprefix("GT_SIMULATION__").lower().replace("_", "-"): row["id"]
        for row in json.loads(args.catalog.read_text())["cars"]
        if row["game"] == "gran-turismo"
    }
    defaults = {word(row, 0) & 0xFFF: row for row in equipment[0]}
    emitted = {}
    excluded = {}
    controls = {}
    for spec_id, base in enumerate(specs, 1):
        code = base[:5].decode("ascii")
        donor = asset[catalog[code]]
        setting = defaults.get(spec_id)
        if setting is None:
            excluded[code] = "no default EQUIP record"
        else:
            ordinal, active = cpu.configured_spec(setting)
            verify(directory[ordinal] == code, f"unexpected default body for {code}")
            cpu.write(ENGINE, bytes(176))
            cpu.call(0x8005E97C, OUTPUT, ENGINE)
            original = native_gears(cpu, active)
            ratios = [round(ratio * 1000) for ratio in donor["gears"]]
            final_milli = round(donor["final_drive"] * 1000)
            if (
                ratios == original["forward_ratios_milli"]
                and final_milli == original["final_drive_milli"]
            ):
                reverse = original["reverse_ratio_milli"] / 1000
                verify(
                    reverse > 0 and donor.get("reverse_ratio") == reverse,
                    f"wrong reverse ratio for {code}",
                )
                emitted[code] = reverse
                if code in OEM_REVERSE:
                    verify(
                        OEM_REVERSE[code] == reverse,
                        f"GT1 reverse differs from OEM for {code}",
                    )
                    controls[code] = {
                        "reference": OEM_REVERSE[code],
                        "native": reverse,
                        "prior_first_gear_fallback": donor["gears"][0],
                    }
            else:
                excluded[code] = (
                    "assembled forward ratios or final drive differ from direct donor"
                )
        if code in excluded:
            verify("reverse_ratio" not in donor, f"unqualified reverse for {code}")
    verify(
        len(emitted) == 167
        and len(excluded) == 11
        and controls.keys() == OEM_REVERSE.keys(),
        "unexpected direct reverse coverage",
    )
    return {
        "disc_sha256": DISC_SHA256,
        "gtmain_memory_image_sha256": MAIN_SHA256,
        "direct_catalog_ids": len(specs),
        "qualified_reverse_count": len(emitted),
        "excluded": excluded,
        "qualified_numeric_rows_sha256": hashlib.sha256(
            json.dumps(emitted, sort_keys=True).encode()
        ).hexdigest(),
        "oem_controls": controls,
        "oem_mae_prior_first_gear_fallback": round(
            statistics.mean(
                abs(row["prior_first_gear_fallback"] - row["reference"])
                for row in controls.values()
            ),
            6,
        ),
        "oem_mae_native": round(
            statistics.mean(
                abs(row["native"] - row["reference"]) for row in controls.values()
            ),
            6,
        ),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--disc", type=Path, required=True)
    parser.add_argument("--unpacker", type=Path, required=True)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument(
        "--catalog", type=Path, default=ROOT / "assets/cars/catalog.json"
    )
    parser.add_argument("--assets", type=Path, default=ROOT / "assets/gt_stock.json")
    print(json.dumps(run(parser.parse_args()), indent=2, sort_keys=True))

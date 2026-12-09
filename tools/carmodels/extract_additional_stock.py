#!/usr/bin/env python3
"""Generate additional stock profiles from the retained Ford Racing 2 game data."""

import argparse
import hashlib
import json
from pathlib import Path
import re

REPO = Path(__file__).resolve().parents[2]
FR2 = "ford-racing-2"
CONFIG = Path("games") / FR2 / "_shared" / "config"
KW_PER_BHP = 0.7456998715822702
INPUTS = {
    "CARDATA": ("CAR_TYPE", "610ff31dbbcd97a93d4abd4d2db7077800f3233b5a27d4021e6776ff10084366"),
    "CARSETUP": ("CAR_TYPE", "25c7d46c7784151192b6a65172475a691e301293dfc6639cd963c4b01956ce5b"),
    "BODYDATA": ("TYPE", "51697fdfba595316f19fa7020b6fa84cc6f3ff9d848ba6648bb3878727c3aa90"),
    "ENGDATA": ("TYPE", "0b71504d6b670221addf49d1c918788f50ffb1973d2cbbf65360cdcf95ea7287"),
    "GEARDATA": ("TYPE", "9fe08089f43e37335dd07f408d2bd7ad00157048a42f65611116bae0fe4fee2d"),
}
DRIVE_FRACTION = {"FRONT_WHEELS": 1.0, "REAR_WHEELS": 0.0, "ALL_WHEELS": 0.5}


def read_blocks(path, key, expected_hash):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected_hash:
        raise ValueError(f"Unexpected Ford Racing 2 configuration bytes in {path}")
    text = data.decode("latin-1")
    headers = list(re.finditer(rf"(?m)^:{key}[ \t]+(\w+)", text))
    blocks = {}
    for index, header in enumerate(headers):
        code = header[1]
        if code in blocks:
            raise ValueError(f"Duplicate {key} {code} in {path}")
        end = headers[index + 1].start() if index + 1 < len(headers) else len(text)
        blocks[code] = text[header.start():end]
    return blocks


def value(block, tag):
    match = re.search(rf"(?m)^:{tag}[ \t]+([^\r\n]+)", block)
    return match[1].strip() if match else None


def inherited(blocks, key, read):
    seen = set()
    while key is not None:
        if key in seen:
            raise ValueError(f"Cyclic Ford Racing 2 inheritance at {key}")
        seen.add(key)
        block = blocks[key]
        result = read(block)
        if result is not None:
            return result
        key = value(block, "INHERIT_TYPE")
    return None


def gearing(block):
    match = re.search(r"(?m)^:GEARING_ARRAY[ \t]+(\d+)[ \t]*\r?\n((?:[ \t]+-?\d+,[^\n]+\n)+)", block)
    if match is None:
        return None
    raw_pairs = [line.split(",") for line in match[2].splitlines()]
    pairs = [(int(index), float(ratio)) for index, ratio in raw_pairs]
    count = int(match[1])
    if len(pairs) != count or [index for index, _ in pairs] != list(range(-1, count - 1)):
        raise ValueError("Unexpected Ford Racing 2 gearing indices")
    if not (3 <= count <= 10 and pairs[0][1] < 0 and all(ratio > 0 for _, ratio in pairs[1:])):
        raise ValueError("Unexpected Ford Racing 2 gearing values")
    final_drive = pairs[1][1]
    return final_drive, [ratio for _, ratio in pairs[2:]]


def wheelbase(block):
    wheels = [tuple(map(float, row.split())) for row in re.findall(r"(?m)^:MASS[ \t]+WHEEL[ \t]+([^\r\n]+)", block)]
    if not wheels:
        return None
    axle_z = sorted(row[3] for row in wheels)
    if len(axle_z) != 4 or not (axle_z[0] == axle_z[1] < axle_z[2] == axle_z[3]):
        raise ValueError("Unexpected Ford Racing 2 wheel mass centers")
    return round(axle_z[3] - axle_z[0], 6)


def fr2_profiles(carmodels, cars):
    tables = {table: read_blocks(carmodels / CONFIG / f"{table}.DAT;1", header, digest)
              for table, (header, digest) in INPUTS.items()}
    profiles = {}
    for car in cars:
        code = car["code"]
        cardata = tables["CARDATA"][code]
        performance = dict(re.findall(r"(?m)^:CAR_PERFORMANCE[ \t]+(\w+)[ \t]+([\d.]+)", cardata))
        setup_type = value(cardata, "CAR_SETUP_TYPE")
        body_type = value(cardata, "CAR_BODY_TYPE")
        engine_type = value(cardata, "CAR_ENGINE_TYPE")
        gearbox = tables["GEARDATA"][value(cardata, "CAR_GEARBOX_TYPE")]
        drive = value(gearbox, "DRIVE_TYPE")
        final_drive, ratios = inherited(tables["CARSETUP"], setup_type, gearing)
        profile = {
            "source": "FR2 stock game data",
            "mass_kg": float(performance["WEIGHT_IN_KILOS"]),
            "power_kw": round(float(performance["BHP"]) * KW_PER_BHP, 6),
            "wheelbase_m": inherited(tables["BODYDATA"], body_type, wheelbase),
            "front_drive_fraction": DRIVE_FRACTION[drive],
            "gear_count": len(ratios),
            "gears": ratios,
            "final_drive": final_drive,
        }
        if drive == "ALL_WHEELS":
            profile["front_drive_fraction_estimated"] = True
        rpm = inherited(tables["ENGDATA"], engine_type, lambda block: value(block, "MAX_RPM"))
        if rpm is not None:
            profile["redline_rpm"] = int(float(rpm))
        if profile["wheelbase_m"] is None or car["id"] in profiles:
            raise ValueError(f"Incomplete or duplicate Ford Racing 2 record for {code}")
        profiles[car["id"]] = profile
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=REPO.parent / "carmodels")
    parser.add_argument("--catalog", type=Path, default=REPO / "assets/cars/catalog.json")
    parser.add_argument("--output", type=Path, default=REPO / "assets/additional_stock.json")
    args = parser.parse_args()
    cars = [car for car in json.loads(args.catalog.read_text())["cars"] if car["game"] == FR2]
    profiles = fr2_profiles(args.carmodels, cars)
    rows = [f"  {json.dumps(key)}: {json.dumps(row)}" for key, row in sorted(profiles.items())]
    args.output.write_text("{\n" + ",\n".join(rows) + "\n}\n", encoding="utf-8")


if __name__ == "__main__":
    main()

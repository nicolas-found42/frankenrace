"""Evaluate GT4 stock tire and brake predictors on held-out road-car families."""

import argparse
import hashlib
import json
import re
import statistics
import struct
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PREFIX = "gran-turismo-4/gt4_"
FAMILIES = {
    "asmt0004": "Vanquish",
    "chev0013": "Corvette",
    "dodg0003": "Neon",
    "ford0006": "Ford GT",
    "ford0015": "Ford GT",
    "ford0011": "Mustang",
    "ford0008": "Mustang",
    "pont0005": "GTO",
    "acra0003": "NSX",
    "dodg0005": "Viper",
    "bmw_0010": "BMW 3 Series",
}
EXACT = {"same_configuration", "same_road_model_donor_inputs"}
ADDITIONAL = [
    (
        "ford0006",
        60,
        109,
        "https://www.motortrend.com/reviews/2005-ford-gt-vs-ferrari-f430-comparison-test-review",
    ),
    (
        "ford0006",
        100,
        297,
        "https://www.motortrend.com/reviews/2005-ford-gt-vs-ferrari-f430-comparison-test-review",
    ),
    (
        "acra0003",
        70,
        157,
        "https://www.caranddriver.com/reviews/comparison-test/a28930414/2019-honda-civic-type-r-vs-1991-acura-nsx/",
    ),
]
GRAVITY = 9.80665


def read(path):
    return json.loads(path.read_text())


def stock_tires(carmodels):
    sys.path.insert(0, str(carmodels / "tools"))
    from gt4_specdb import Table, car_specs

    folder = carmodels / "games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560"
    names = (
        "GENERIC_CAR",
        "DEFAULT_PARTS",
        "FRONTTIRE",
        "REARTIRE",
        "TIRESIZE",
        "TIRECOMPOUND",
        "TIREFORCEVOL",
    )
    tables = {name: Table(folder, name) for name in names}
    cars = tables["GENERIC_CAR"].by_label()
    parts = tables["DEFAULT_PARTS"].by_id()
    specs = car_specs(folder)
    axles = [(name, tables[name].by_id()) for name in ("FRONTTIRE", "REARTIRE")]
    tires = {}
    for car in read(ROOT / "assets/cars/catalog.json")["cars"]:
        if car["game"] != "gran-turismo-4":
            continue
        native_code = car["code"].removeprefix("GT4_").lower()
        spec = specs[native_code]
        (stock_id,) = struct.unpack_from("<i", cars[spec["label"]])
        slots = {
            table: index for index, table in struct.iter_unpack("<ii", parts[stock_id])
        }
        compounds = []
        for name, rows in axles:
            record = rows[slots[tables[name].table_id]]
            for offset in (8, 16, 24, 32, 40, 48):
                index, table = struct.unpack_from("<ii", record, offset)
                kind = "TIRECOMPOUND" if offset < 32 else "TIREFORCEVOL"
                if table != tables[kind].table_id:
                    raise ValueError(f"Unexpected GT4 tire key in {native_code}")
                compounds.append(tables[kind].labels[index])
        widths = [spec[axle]["width_mm"] for axle in ("front_tire", "rear_tire")]
        tires[car["id"]] = (tuple(compounds), statistics.mean(widths))
    digests = {
        f"{name}.{ext}": hashlib.sha256(
            (folder / f"{name}.{ext}").read_bytes()
        ).hexdigest()
        for name in (*names, "BRAKE")
        for ext in ("dbt", "idi")
    }
    return tires, digests


def braking_cases(tires, simulation):
    stock = read(ROOT / "assets/gt_stock.json")
    observations = read(ROOT / "evidence/vehicle-performance-validation.json")[
        "observations"
    ]
    stats = {}
    for car, donor in stock.items():
        if car not in tires or "front_brake_torque_nm" not in donor:
            continue
        front = 2 * donor["front_brake_torque_nm"] / donor["front_tire_radius_m"]
        rear = 2 * donor["rear_brake_torque_nm"] / donor["rear_tire_radius_m"]
        combo, width = tires[car]
        stats[car] = (
            combo,
            (front + rear) / (donor["mass_kg"] * GRAVITY),
            front / (front + rear),
            width,
        )
    sim = {
        row["car_id"]: {item["name"]: item["value"] for item in row["metrics"]}
        for row in simulation
    }

    def make_case(ids, speed, feet, source):
        properties = {stats[car] for car in ids}
        values = [sim[car][f"{speed}–0 mph"] for car in ids]
        if len(properties) != 1 or max(values) - min(values) >= 0.02:
            raise ValueError(f"Duplicate benchmark cars have distinct inputs: {ids}")
        compound, authority, bias, width = properties.pop()
        scale = (speed * 0.44704) ** 2 / (2 * GRAVITY * 0.3048)
        return {
            "ids": ids,
            "family": FAMILIES[ids[0].removeprefix(PREFIX)],
            "source": source,
            "speed_mph": speed,
            "published_ft": feet,
            "scale": scale,
            "published": scale / feet,
            "simulated": scale / statistics.mean(values),
            "compound": compound,
            "authority": authority,
            "bias": bias,
            "width": width,
        }

    strict, proxies, viper = [], [], []
    for row in observations:
        match = re.fullmatch(r"(60|70|100)–0 mph", row["metric"])
        if not match:
            continue
        speed = int(match[1])
        ids = sorted(
            {
                c["car_id"]
                for c in row["comparisons"]
                if c["comparison_role"] == "independent_measurement"
            }
        )
        for mode, target in ((True, strict), (False, proxies)):
            group = [
                c["car_id"]
                for c in row["comparisons"]
                if c["car_id"] in ids
                and c["car_id"].removeprefix(PREFIX) in FAMILIES
                and (c["match_scope"] in EXACT) == mode
            ]
            if group:
                target.append(
                    make_case(group, speed, row["published_value"], row["source"])
                )
        if "midnight-club-3-remix/mc3_vp_viper_03" in ids:
            viper.append(
                make_case(
                    [PREFIX + "dodg0005"], speed, row["published_value"], row["source"]
                )
            )
    extra = [
        make_case([PREFIX + car], speed, feet, source)
        for car, speed, feet, source in ADDITIONAL
    ]
    proxies.append(
        make_case(
            [PREFIX + "bmw_0010"],
            70,
            155,
            "https://www.caranddriver.com/reviews/a73230934/2001-bmw-m3-vs-mercedes-benz-clk55-amg-archive-comparison-test/",
        )
    )
    return strict, extra, proxies, viper, [row[1] for row in stats.values()]


def family_mean(rows, values):
    sizes = Counter(row["family"] for row in rows)
    weights = [1 / sizes[row["family"]] for row in rows]
    return statistics.fmean(values, weights=weights)


def ridge_error(train, target, feature, offset):
    values = [row[feature] for row in train]
    mean = family_mean(train, values)
    variance = family_mean(train, [(x - mean) ** 2 for x in values])
    if variance <= 1e-24:
        return 0.0
    cov = family_mean(
        train,
        [
            (x - mean) * (row["published"] - row["simulated"] - offset)
            for x, row in zip(values, train, strict=True)
        ],
    )
    families = len({row["family"] for row in train})
    return (target[feature] - mean) * cov / variance * families / (families + 1)


def leave_out(cases):
    rows = []
    for row in cases:
        train = [other for other in cases if other["family"] != row["family"]]
        offset = family_mean(train, [r["published"] - r["simulated"] for r in train])
        adjusted = row["simulated"] + offset
        train_compound = [r for r in train if r["compound"] == row["compound"]]
        guesses = {
            "production": row["simulated"],
            "normalized_g": family_mean(train, [r["published"] for r in train]),
            "production_bias_only": adjusted,
        }
        if len({r["family"] for r in train_compound}) >= 2:
            guesses["exact_compound"] = row["simulated"] + family_mean(
                train_compound,
                [r["published"] - r["simulated"] for r in train_compound],
            )
        for key in ("authority", "bias", "width"):
            guesses[key] = adjusted + ridge_error(train, row, key, offset)
        rows.append(
            row
            | {
                "predicted_g": guesses,
                "predicted_ft": {
                    key: row["scale"] / value for key, value in guesses.items()
                },
            }
        )
    errors = {}
    for model in sorted({key for row in rows for key in row["predicted_g"]}):
        covered = [row for row in rows if model in row["predicted_g"]]
        errors[model] = {
            "covered": len(covered),
            "mae_g": family_mean(
                covered,
                [abs(r["predicted_g"][model] - r["published"]) for r in covered],
            ),
            "mae_ft": family_mean(
                covered,
                [abs(r["predicted_ft"][model] - r["published_ft"]) for r in covered],
            ),
        }
    return {
        "cases": rows,
        "families": len({r["family"] for r in rows}),
        "family_macro_errors": errors,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vehicle_test_json", type=Path)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    args = parser.parse_args()
    tires, digests = stock_tires(args.carmodels)
    strict, extra, proxies, viper, authority = braking_cases(
        tires, read(args.vehicle_test_json)
    )
    extended = strict + extra
    print(
        json.dumps(
            {
                "stock_slot_0_counts": Counter(
                    compound[0] for compound, _ in tires.values()
                ),
                "stock_brake_hardware_count": len(authority),
                "stock_brake_authority_vehicle_weights": [
                    min(authority),
                    max(authority),
                ],
                "input_sha256": digests,
                "strict": leave_out(strict),
                "extended": leave_out(extended),
                "only_70_mph": leave_out([r for r in extended if r["speed_mph"] == 70]),
                "year_proxies": leave_out(extended + proxies),
                "without_corvette_family": leave_out(
                    [r for r in extended if r["family"] != "Corvette"]
                ),
                "viper_cross_game_sensitivity": leave_out(extended + viper),
            },
            ensure_ascii=False,
            indent=2,
        )
    )

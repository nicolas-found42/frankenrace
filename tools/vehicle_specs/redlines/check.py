"""Reproduce the bounded stock GT1 tachometer-redline decisions from pinned facts."""

import hashlib
import json
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROJECTION = ROOT / "evidence/vehicle-sources/gt1-street-redline-sources.json"
PROJECTION_SHA256 = "58039aa470724387bd18a175c0871d19485fcea6cbf43d56ec7ff964da554b30"
PREFIX = "gran-turismo/gt_simulation_"
HP_TO_KW = 0.745699872
LBFT_TO_NM = 1.3558179483314
CORVETTE = (
    "Chevrolet",
    "Corvette",
    "LT4 6MT",
    1996,
    (2.64, 1.78, 1.30, 1.00, 0.74, 0.49),
    3.45,
)
CONTROLS = {
    "ccrcn": ("Corvette '96 COUPE", "1996", CORVETTE),
    "ccrvn": ("Corvette '96 GRAND SPORT", "1996", CORVETTE),
    "hinrn": (
        "INTEGRA Type-R",
        "",
        (
            "Acura",
            "Integra",
            "Type R",
            1997,
            (3.230, 2.105, 1.458, 1.107, 0.848),
            4.400,
        ),
    ),
    "hinsn": (
        "INTEGRA GS-R",
        "",
        ("Acura", "Integra", "GS-R", 1997, (3.230, 1.900, 1.360, 1.034, 0.787), 4.400),
    ),
}


def source_key(row, grade):
    return row["publisher"], row["model"], row["market"], row["year"], grade


def index_sources(rows):
    sources = {}
    for row in rows:
        for grade, values in row["applications"].items():
            key = source_key(row, grade)
            fields, urls = sources.setdefault(key, ({}, {}))
            for field, value in values.items():
                if field in fields or type(value) is not int or value <= 0:
                    raise ValueError(f"Duplicate or invalid value at {key}, {field}")
                fields[field] = value
                urls[field] = row["url"]
    return sources


def check_candidates(sources, catalog, stock):
    result = {}
    for code, (
        name,
        game_year,
        (make, model, grade, year, gears, final),
    ) in CONTROLS.items():
        key = PREFIX + code
        car, donor = catalog[key], stock[key]
        source_key = make, model, "US", year, grade
        source, refs = sources[source_key]
        if (
            car["name"] != name
            or car["year"] != game_year
            or donor["source"] != "GT1 stock game data"
        ):
            raise ValueError(f"Unqualified stock identity: {key}")
        if tuple(donor["gears"]) != gears or donor["final_drive"] != final:
            raise ValueError(f"Wrong transmission or final drive: {key}")
        if (
            abs(donor["power_kw"] - source["peak_power_hp"] * HP_TO_KW) > 1
            or abs(donor["torque_nm"] - source["peak_torque_lbft"] * LBFT_TO_NM) > 1
            or donor["power_rpm"] != source["peak_power_rpm"]
            or donor["torque_rpm"] != source["peak_torque_rpm"]
        ):
            raise ValueError(f"Unqualified SAE power or torque rating: {key}")
        tach = source["tach_redline_rpm"]
        cutoff = source.get(
            "fuel_cutoff_rpm", source.get("approximate_fuel_cutoff_rpm")
        )
        if not source["peak_power_rpm"] < tach < cutoff:
            raise ValueError(f"Conflicting peak, redline and shutoff labels: {key}")
        result[key] = (tach, refs["tach_redline_rpm"])
    return result


def check_controls(sources):
    def read(make, model, year, grade, market="US"):
        fields, _ = sources[make, model, market, year, grade]
        return tuple(
            fields.get(f)
            for f in ("tach_redline_rpm", "fuel_cutoff_rpm", "peak_power_rpm")
        )

    for year in (1994, 1995, 1996, 1997, 1998, 2000):
        if read("Acura", "Integra", year, "GS-R") != (8000, 8100, 7600):
            raise ValueError(f"GS-R {year} agreement failed")
        if read("Acura", "Integra", year, "non-GS-R") != (6800, 7000, 6300):
            raise ValueError(f"Non-GS-R {year} exclusion failed")
    for year in (1997, 1998, 2001):
        if read("Acura", "Integra", year, "Type R") != (8400, 8500, 8000):
            raise ValueError(f"Type R {year} agreement failed")
    if (
        read("Honda", "Integra", 1996, "JDM Type R | 96 spec.R | B18C", "JP")
        != (None, None, 8000)
        or read("Acura", "NSX", 1991, "5-speed") != (8000, 8300, 7100)
        or read("Acura", "NSX", 1991, "Automatic") != (7500, 7800, 6600)
        or read("Chevrolet", "Corvette", 1996, "LT1 4AT") != (5700, None, 5000)
        or read("Dodge", "Viper", 1997, "GTS Coupe") != (6000, 6200, 5200)
        or ("Dodge", "Viper", "US", 1997, "RT Roadster") in sources
    ):
        raise ValueError(
            "An engine, market, grade or transmission control lost its distinct labels"
        )


def check_corruptions(sources, catalog, stock):
    key = PREFIX + "hinrn"
    type_r = "Acura", "Integra", "US", 1997, "Type R"
    for mutate in (
        lambda s, c, d: d[key].update(gears=[3.23, 1.9, 1.36, 1.034, 0.787]),
        lambda s, c, d: d[key].update(power_kw=200 * 0.73549875),
        lambda s, c, d: c[key].update(year="1998"),
        lambda s, c, d: s[type_r][0].update(tach_redline_rpm=8500),
        lambda s, c, d: s[type_r][0].update(tach_redline_rpm=8000),
        lambda s, c, d: s.update(
            {type_r: s["Honda", "Integra", "JP", 1996, "JDM Type R | 96 spec.R | B18C"]}
        ),
    ):
        copies = tuple(map(deepcopy, (sources, catalog, stock)))
        mutate(*copies)
        try:
            check_candidates(*copies)
        except (KeyError, ValueError):
            continue
        raise ValueError("An intentionally corrupted match qualified")


def main():
    raw = PROJECTION.read_bytes()
    if hashlib.sha256(raw).hexdigest() != PROJECTION_SHA256:
        raise ValueError("Unexpected source projection bytes")
    sources = index_sources(json.loads(raw))
    catalog = {
        car["id"]: car
        for car in json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
        if car["id"].startswith(PREFIX)
    }
    stock = json.loads((ROOT / "assets/gt_stock.json").read_text())
    vehicle_specs = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
    check_controls(sources)
    check_corruptions(sources, catalog, stock)
    candidates = check_candidates(sources, catalog, stock)
    for key, (tach, url) in candidates.items():
        profile = vehicle_specs[key]
        if (
            profile["redline_rpm"] != tach
            or profile["evidence"]["field_sources"]["redline_rpm"] != url
            or profile["evidence"]["field_source_types"]["redline_rpm"]
            != "manufacturer_document"
        ):
            raise ValueError(
                f"Production tachometer reference differs from source: {key}"
            )
    for code in ("dvprn", "dvpgn", "hnsrn", "hnsxn"):
        if "redline_rpm" in vehicle_specs.get(PREFIX + code, {}):
            raise ValueError(f"Unqualified case was promoted: {code}")
    print(
        f"{len(candidates)} stock GT1 tach references, {len(sources)} source/grade keys"
    )


if __name__ == "__main__":
    main()

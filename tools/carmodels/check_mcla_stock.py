#!/usr/bin/env python3
"""Check an MCLA Complete Edition stock-mass receipt and compare it with published masses."""
import argparse
import json
from pathlib import Path
import re
import statistics
import struct

if __package__:
    from .extract_mcla_stock import GAME, IMAGE_SHA256, INDEX_SHA256, MASS_BYTES, XEX_SHA256, eligibility
else:
    from extract_mcla_stock import GAME, IMAGE_SHA256, INDEX_SHA256, MASS_BYTES, XEX_SHA256, eligibility

ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "evidence/vehicle-sources/mcla-mass/receipt.json"
MASS_SOURCE = "MCLA original Xbox 360 vehSim base mass"


def load(path):
    return json.loads(path.read_text())


def fallback_class(car):
    # Mirrors the runtime's current MC3 class-prior default for this roster.
    if car["class"] != "stock":
        raise ValueError("Unexpected passenger fallback class")
    length = car["length_m"]
    name = car["name"].lower()
    if length > 5.25:
        return "SUV"
    if re.search(r"787b|gtr|gt40|viper|corvette|vantage|saleen|ford gt", name):
        return "PERFORMANCE"
    if re.search(r"cobra|mustang|camaro|charger|chevelle|gto|challenger", name):
        return "MUSCLE"
    return "LUXURY" if length > 4.85 else "CULTURE"


def holdout_errors(rows, cars, published, class_defaults):
    cases = []
    for identifier, row in rows.items():
        car = cars[identifier]
        published_mass = published.get(identifier, {}).get("mass_kg")
        if row["qualification"] != "passenger_base" or published_mass is None:
            continue
        mass = row["base"]["mass_kg"]
        baseline = class_defaults[fallback_class(car)]["mass_kg"]
        length_factor = max(0.75, min(car["length_m"] / 4.45, 1.35))
        fallback = round(max(850, min(baseline * (0.72 + 0.28 * length_factor), 3800)), 1)
        cases.append({
            "id": identifier,
            "published_mass_kg": published_mass,
            "native_mass_kg": mass,
            "class_estimate_mass_kg": fallback,
            "native_absolute_error_kg": abs(mass - published_mass),
            "class_absolute_error_kg": abs(fallback - published_mass),
        })
    metrics = {}
    for category in ("native", "class"):
        errors = [case[f"{category}_absolute_error_kg"] for case in cases]
        metrics[category] = {
            "mean_absolute_error_kg": round(statistics.mean(errors), 4),
            "median_absolute_error_kg": round(statistics.median(errors), 4),
        }
    return {"count": len(cases), "metrics": metrics, "rows": cases}


def compile_masses(receipt, cars, published, bulk):
    registration = receipt["mass_registration"]
    if (
        receipt["index_sha256"] != INDEX_SHA256
        or registration["property"] != "Mass"
        or registration["type"] != "float32_be"
        or registration["relative_offset"] != MASS_BYTES
        or registration["xex_sha256"] != XEX_SHA256
        or registration["decrypted_image_sha256"] != IMAGE_SHA256
    ):
        raise ValueError("Wrong native index or mass field offset")
    records = receipt["records"]
    if records.keys() != cars.keys():
        raise ValueError("Native receipt does not match the catalog's MCLA entries")
    mass_inputs = {}
    for identifier, row in records.items():
        car = cars[identifier]
        code = car["code"].removeprefix("MCLA_").lower()
        if row["qualification"] != eligibility(car, code):
            raise ValueError("Unexpected qualification for " + identifier)
        if row["archive_path"] != f"resources/vehicle/{code}/{code}.xct":
            raise ValueError("Wrong native tune for " + identifier)
        for variant in ("base", "mods"):
            claim = row[variant]
            raw = bytes.fromhex(claim["word_be"])
            value, = struct.unpack(">f", raw)
            if not 100 <= value <= 4000 or value != claim["mass_kg"] or claim["owner"].lower() != f"{code}_{variant}":
                raise ValueError("Wrong native mass reading for " + identifier)
        if row["qualification"] != "passenger_base":
            continue
        higher_precedence = (published.get(identifier, {}), bulk.get(identifier, {}))
        if any("mass_kg" in row or "mass_kg" in row.get("estimated", {}) for row in higher_precedence):
            continue
        mass_inputs[identifier] = {
            "mass_kg": row["base"]["mass_kg"],
            "mass_kg_source": MASS_SOURCE,
        }
    return mass_inputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", nargs="?", type=Path, default=RECEIPT)
    parser.add_argument("--benchmark", action="store_true")
    args = parser.parse_args()
    assets = ROOT / "assets"
    cars = {c["id"]: c for c in load(assets / "cars/catalog.json")["cars"] if c["game"] == GAME}
    receipt = load(args.receipt)
    published = load(assets / "vehicle_specs.json")
    bulk = load(assets / "bulk_vehicle_specs.json")
    qualified = compile_masses(receipt, cars, published, bulk)
    if args.benchmark:
        result = holdout_errors(receipt["records"], cars, published, load(assets / "mc3_handling.json")["class_defaults"])
    else:
        result = qualified
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

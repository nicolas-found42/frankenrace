#!/usr/bin/env python3
"""Audit driven axles and stepped gear counts in US fuel-economy model-year families."""
import argparse
import csv
import json
import re
import unicodedata
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha256
from io import TextIOWrapper
from pathlib import Path
from urllib.parse import urlsplit
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
DATA_URL = "https://www.fueleconomy.gov/feg/epadata/vehicles.csv.zip"
DOCUMENTATION = "https://www.fueleconomy.gov/feg/ws/index.shtml"
TRANSMISSION_DOCUMENTATION = "https://www.fueleconomy.gov/feg/findacarhelp.shtml#trany"
MAX_GEARS = 8  # RunningGear's forward ratio slots.
NON_ROAD_CLASSES = {"bike", "chopper", "copbike", "concept", "racecar", "copcar"}
NON_STOCK = re.compile(
    r"\b(?:race(?:r|car)?|racing|rally|concept|prototype|drift|pace car|nascar|"
    r"police|jgtc|dtm|wrc|super gt|lm edition|dub|tuned|modified|custom)\b", re.IGNORECASE,
)
OTHER_MARKET = re.compile(
    r"\(\s*(?:j|jp|jdm|eu|euro|uk|gb|au|ca)\s*\)"
    r"|\b(?:jdm|eudm|ukdm|japan(?:ese)?|european?|uk|australian?|canadian?|swiss|"
    r"german|french|italian|china|chinese|south african)\b[ -]*(?:market|spec(?:ification)?|domestic|launch)"
    r"|\b(?:market|specification) (?:in|for) (?:japan|europe|canada|australia|the uk)\b", re.IGNORECASE,
)
EXPLICIT_STEPPED = re.compile(r"(?:Manual|Automatic) ([1-9][0-9]*)-spd")
CODED_STEPPED = re.compile(r"Automatic \((?:A|L|S|AM|AM-S)([1-9][0-9]*)\)")
NON_STEPPED = re.compile(r"\b(?:CVT\w*|AV(?:-S[0-9]+)?|VLKUP|VMODE|variable)\b", re.IGNORECASE)


@dataclass(frozen=True)
class Configuration:
    id: int
    drive: str
    transmission: str
    transmission_descriptor: str
    fuel_type: str
    fuel_type_1: str

    def gears(self):
        fuel = key(self.fuel_type + " " + self.fuel_type_1)
        if not fuel or "electricity" in fuel or "hydrogen" in fuel:
            return None
        if NON_STEPPED.search(f"{self.transmission} {self.transmission_descriptor}"):
            return None
        match = EXPLICIT_STEPPED.fullmatch(self.transmission) or CODED_STEPPED.fullmatch(self.transmission)
        return int(match[1]) if match else None

# A release can change in place; fail clearly rather than comparing different releases.
RELEASE_SHA256 = "5aedc6ba26b38ffbfa7c5995a3c686b51af7151b7becc63e350a4d94ca4e25b4"


def key(label):
    return re.sub(r"[^a-z0-9]", "", label.casefold())


def words(label):
    ascii_label = unicodedata.normalize("NFKD", label).encode("ascii", "ignore").decode()
    return tuple(re.findall(r"[a-z0-9]+", ascii_label.casefold()))


def axle(label):
    if label == "Front-Wheel Drive":
        return "front"
    if label == "Rear-Wheel Drive":
        return "rear"
    if label in ("4-Wheel Drive", "All-Wheel Drive", "4-Wheel or All-Wheel Drive", "Part-time 4-Wheel Drive"):
        return "four"
    return "unspecified"


def runtime_axle(fraction):
    return "front" if fraction == 1.0 else "rear" if fraction == 0.0 else "four"


def names(car):
    year = car["year"]
    if not re.fullmatch(r"[0-9]{4}", year):
        return None
    name = re.sub(rf"(^|\s){year}(?=\s|$)", " ", car["name"])
    return key(re.sub(rf"'({year[-2:]})\b", "", name))


def read_index(path):
    digest = sha256(path.read_bytes()).hexdigest()
    if digest != RELEASE_SHA256:
        raise ValueError(f"unexpected FuelEconomy release digest {digest}")
    by_title = defaultdict(set)
    by_family_prefix = defaultdict(set)
    configurations = defaultdict(list)
    with ZipFile(path) as archive, archive.open("vehicles.csv") as zipped:
        reader = csv.DictReader(TextIOWrapper(zipped, encoding="utf-8-sig"))
        ids = set()
        for row in reader:
            ident = int(row["id"])
            if ident in ids:
                raise ValueError(f"repeated fuel-economy vehicle ID {ident}")
            ids.add(ident)
            make, model, family = row["make"], row["model"], row["baseModel"]
            # No baseModel means a broad contiguous family cannot be established.
            if not family or not make:
                continue
            group = (row["year"], make, family)
            configurations[group].append(Configuration(
                ident, row["drive"], row["trany"], row["trans_dscr"], row["fuelType"], row["fuelType1"],
            ))
            family_title = words(f"{make} {family}")
            by_family_prefix[(row["year"], family_title)].add(group)
            for title in (model, family):
                by_title[(row["year"], key(make + " " + title), True)].add(group)
                by_title[(row["year"], key(title), False)].add(group)
    return len(ids), by_title, by_family_prefix, configurations


def us_reference(profile):
    identity = profile.get("variant") or profile.get("evidence", {}).get("identity_note") or ""
    identity = identity or profile.get("epa_test", {}).get("matched_reference_profile", "")
    # Only a statement assigning the US configuration to this catalog ID qualifies.
    # "US brochure also lists ..." in a source discussion is insufficient.
    starts_us = re.match(r"^(?:US|U\.S\.|United States)(?=[ -])", identity)
    specified_us = re.search(r"\bUS (?:specification|market)\b", identity)
    references = profile.get("references", [])
    independent = any(
        host != "fueleconomy.gov" and not host.endswith(".fueleconomy.gov")
        for url in references
        if (host := urlsplit(url).hostname)
    )
    return identity if (starts_us or specified_us) and independent else None


def road_profile(car, market):
    if not market:
        return False
    identity = f"{car['name']} {market}"
    return (car["class"] not in NON_ROAD_CLASSES
            and not NON_STOCK.search(identity) and not OTHER_MARKET.search(identity))


def prefix_families(car, table):
    year = car["year"]
    if not re.fullmatch(r"[0-9]{4}", year):
        return set()
    title = car["name"].replace("’", "'")
    years = re.findall(r"(?<![A-Za-z0-9])((?:19|20)[0-9]{2})(?![A-Za-z0-9])", title)
    short_years = re.findall(r"'([0-9]{2})\b", title)
    if any(printed != year for printed in years) or any(printed != year[-2:] for printed in short_years):
        return set()
    title = re.sub(rf"(?<![A-Za-z0-9]){year}(?![A-Za-z0-9])|'{year[-2:]}\b", " ", title)
    title = re.sub(r"\s*\(\s*(?:us|usa|u\.s\.)\s*\)\s*$", "", title, flags=re.IGNORECASE)
    tokens = words(title)
    matches = set()
    # Check every leading model family, without picking the longest on a collision.
    for end in range(2, len(tokens) + 1):
        matches.update(table.get((year, tokens[:end]), ()))
    # A prefix retrieval needs additional trim/body text. Full exact retrieval is
    # independent, but an exact family still counts as a competing prefix here.
    return matches if any(tokens != words(f"{make} {family}") for _, make, family in matches) else set()


def field_basis(group, records, market, method, column, values):
    return {
        "vehicle_ids": sorted(record.id for record in records),
        "family": list(group),
        "catalog_market_reference": market,
        "match_method": method,
        "source_column": column,
        "configuration_values": dict(sorted(values.items(), key=lambda item: int(item[0]))),
        "release_sha256": RELEASE_SHA256,
    }


def existing_counts(profile):
    entries = (profile, profile.get("estimated", {}))
    counts = {entry["gear_count"] for entry in entries if "gear_count" in entry}
    for entry in entries:
        if "gears" in entry:
            counts.add(len(entry["gears"]))
    return counts


def qualified_fields(group, records, profile, donor, runtime, market, method):
    fields = {}
    bases = {}
    estimated = profile.get("estimated", {})
    source_axles = {axle(record.drive) for record in records}
    if source_axles in ({"front"}, {"rear"}):
        fraction = 1.0 if source_axles == {"front"} else 0.0
        original = donor.get("front_drive_fraction")
        if ("front_drive_fraction" not in profile and "front_drive_fraction" not in estimated
                and (original is None or original == fraction)):
            fields["front_drive_fraction"] = fraction
            bases["front_drive_fraction"] = field_basis(
                group, records, market, method, "drive",
                {str(record.id): record.drive for record in records},
            )

    gear_counts = {record.gears() for record in records}
    authored_transmission = any(field in profile or field in estimated for field in ("gear_count", "gears"))
    if len(gear_counts) == 1 and None not in gear_counts and not authored_transmission:
        count = next(iter(gear_counts))
        prior = existing_counts(donor)
        variable_or_electric = runtime.get("cvt") or runtime.get("electric_drive") or runtime.get("hybrid")
        active_ratios = [ratio for ratio in runtime.get("gears", []) if ratio > 0]
        runtime_compatible = (
            runtime.get("gear_count") in (None, count)
            and (not active_ratios or len(active_ratios) == count)
        )
        if (1 <= count <= MAX_GEARS and not variable_or_electric
                and prior <= {count} and runtime_compatible):
            fields["gear_count"] = count
            bases["gear_count"] = field_basis(
                group, records, market, method, "trany",
                {str(record.id): record.transmission for record in records},
            )
            bases["gear_count"]["configuration_qualifiers"] = {
                str(record.id): {
                    "trans_dscr": record.transmission_descriptor,
                    "fuelType": record.fuel_type,
                    "fuelType1": record.fuel_type_1,
                }
                for record in sorted(records, key=lambda record: record.id)
            }
    if not fields:
        return {}
    references = {DATA_URL, DOCUMENTATION, *profile["references"]}
    if "gear_count" in fields:
        references.add(TRANSMISSION_DOCUMENTATION)
    return {**fields, "source": "US federal fuel economy model-year family",
            "references": sorted(references), "field_sources": bases}


def crosscheck(catalog, runtime, published, donor, path):
    size, by_title, by_family_prefix, configurations = read_index(path)
    counts = Counter()
    comparisons = []
    accepted = {}
    accepted_by_method = Counter()
    fields_by_method = defaultdict(Counter)
    standalone_by_method = defaultdict(Counter)
    retrieval = Counter()
    missing_year = 0
    for car in catalog:
        title = names(car)
        ident = car["id"]
        profile = published.get(ident, {})
        market = us_reference(profile)
        is_road = road_profile(car, market)
        matches = by_title.get((car["year"], title, True), set())
        explicit_make = bool(matches)
        if not matches:
            matches = by_title.get((car["year"], title, False), set())
        prefix = prefix_families(car, by_family_prefix) if is_road else set()
        retrieval["stock US-assigned catalog profiles"] += int(is_road)
        retrieval["unique exact-label candidates"] += int(len(matches) == 1)
        retrieval["unique explicit-make exact candidates"] += int(len(matches) == 1 and explicit_make)
        retrieval["unique stock US exact candidates"] += int(len(matches) == 1 and explicit_make and is_road)
        retrieval["unique stock US prefix candidates"] += int(len(prefix) == 1)
        retrieval["ambiguous stock US prefix candidates"] += int(len(prefix) > 1)
        retrieval["stock US prefix-only candidates"] += int(len(prefix) == 1 and not matches)
        missing_year += int(title is None)

        by_method = {}
        for route, candidates in (
            ("exact_label", matches if explicit_make and is_road else set()),
            ("family_prefix", prefix),
        ):
            if len(candidates) != 1:
                continue
            family = next(iter(candidates))
            fields = qualified_fields(
                family, configurations[family], profile, donor.get(ident, {}),
                runtime[ident], market, route,
            )
            by_method[route] = fields
            if fields:
                standalone_by_method[route]["catalog_ids"] += 1
                standalone_by_method[route].update(fields["field_sources"].keys())

        method = None
        if len(matches) == 1 and explicit_make and is_road:
            if prefix - matches:
                counts["conflicting or competing exact and prefix families"] += 1
                continue
            method = "exact_label"
        elif len(prefix) == 1 and not matches:
            method = "family_prefix"
        selected = prefix if method == "family_prefix" else matches
        if len(selected) != 1:
            counts["multiple families" if (selected or len(prefix) > 1) else "no candidate"] += 1
            continue
        group = next(iter(selected))
        records = configurations[group]
        axles = {axle(record.drive) for record in records}
        actual = runtime_axle(runtime[ident]["front_drive_fraction"])
        if len(axles) != 1 or "unspecified" in axles:
            status = "source variants disagree or include an unspecified drivetrain"
        elif not explicit_make and method != "family_prefix":
            status = "candidate only: catalog make not explicit"
        elif actual in axles:
            status = "agrees with all US family configurations"
        else:
            status = "conflicts with all US family configurations"
        counts[status] += 1
        comparisons.append({
            "car_id": ident, "annual_us_family": list(group),
            "epa_ids": sorted(record.id for record in records),
            "source_axles": sorted(axles), "runtime_axle": actual, "status": status,
            "source_gear_counts": sorted({count for record in records if (count := record.gears()) is not None}),
            "unknown_or_nonstepped_configuration": any(record.gears() is None for record in records),
            "match_method": method,
            "source_configurations": [
                {
                    "id": record.id, "drive": record.drive, "trany": record.transmission,
                    "trans_dscr": record.transmission_descriptor, "fuelType": record.fuel_type,
                    "fuelType1": record.fuel_type_1,
                }
                for record in sorted(records, key=lambda record: record.id)
            ],
        })
        if method and (fields := by_method[method]):
            accepted[ident] = fields
            accepted_by_method[method] += 1
            fields_by_method[method].update(fields["field_sources"].keys())

    return {"source_url": DATA_URL, "documentation": DOCUMENTATION,
            "transmission_documentation": TRANSMISSION_DOCUMENTATION,
            "sha256": RELEASE_SHA256, "source_rows": size, "catalog_rows": len(catalog),
            "candidates": len(comparisons), "counts": dict(sorted(counts.items())),
            "retrieval": dict(sorted(retrieval.items())),
            "standalone_qualified_fields_by_method": {k: dict(v) for k, v in sorted(standalone_by_method.items())},
            "accepted_ids_by_method": dict(sorted(accepted_by_method.items())),
            "accepted_fields_by_method": {k: dict(v) for k, v in sorted(fields_by_method.items())},
            "catalog_rows_missing_year": missing_year,
            "comparisons": comparisons}, accepted

def load_inputs(runtime_path):
    catalog = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
    runtime = json.loads(runtime_path.read_text())
    if {car["id"] for car in catalog} != runtime.keys():
        raise ValueError("runtime IDs do not match catalog")
    published = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
    donor = {key: value for filename in ("gt_stock.json", "additional_stock.json")
             for key, value in json.loads((ROOT / "assets" / filename).read_text()).items()}
    return catalog, runtime, published, donor


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_zip", type=Path)
    parser.add_argument("runtime_json", type=Path, help="output from the vehicle_inputs example")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--accepted", type=Path, required=True)
    args = parser.parse_args()
    catalog, runtime, published, donor = load_inputs(args.runtime_json)
    result, accepted = crosscheck(catalog, runtime, published, donor, args.source_zip)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    args.accepted.write_text(json.dumps(accepted, indent=2, sort_keys=True) + "\n")
    print(json.dumps({k: v for k, v in result.items() if k != "comparisons"}, indent=2))


if __name__ == "__main__":
    main()

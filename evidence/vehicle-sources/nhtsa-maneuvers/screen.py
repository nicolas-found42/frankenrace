#!/usr/bin/env python3
"""Screen a local NCAP ratings CSV and optionally replay saved NHTSA inventories."""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import re
import unicodedata


EVIDENCE = Path(__file__).resolve().parent
ERA = set(range(2000, 2010))
ALIASES = {"VW": "VOLKSWAGEN", "CHEVY": "CHEVROLET", "MERCEDES": "MERCEDESBENZ"}
EXCLUDED_CLASSES = {"racecar", "concept", "copcar", "bike", "copbike", "chopper"}
EXCLUDED_NAMES = re.compile(
    r"\b(prototype|concept|race car|rally car|wrc|nascar|police|dtm|jgtc|touring car|lm edition)\b",
    re.I,
)
MANEUVER = re.compile(
    r"fish.?hook|sine.{0,15}dwell|rollover|slowly increasing steer|j.turn|steer|"
    r"stability|avoidance|lane.change|handling|roll.propensity|spin.?out",
    re.I,
)


def tokens(value):
    ascii_value = unicodedata.normalize("NFKD", value).encode("ascii", "ignore").decode()
    return re.findall(r"[A-Z0-9]+", ascii_value.upper())


def normalized(value):
    return "".join(tokens(value))


def source_year(car):
    if car["year"]:
        return int(car["year"])
    year = re.search(r"^(20\d{2})\b|['’](0[0-9])\b", car["name"])
    return int(year[1] or "20" + year[2]) if year else None


def family_rows(car, year, makes, models):
    name_parts = tokens(re.sub(r"['’][0-9]{2}\b", "", car["name"]))
    if name_parts and name_parts[0] == str(year):
        name_parts = name_parts[1:]
    name = "".join(name_parts)
    detected_make = next(
        (make for make in makes if name.startswith(make) and len(name) > len(make) + 1),
        "",
    )
    label = name[len(detected_make):]
    best_length = 0
    best_models = []
    for (make, model), rows in models.items():
        if detected_make and normalized(make) != ALIASES.get(detected_make, detected_make):
            continue
        family = normalized(model)
        if len(family) < (2 if detected_make else 4):
            continue
        if family != label and not (len(family) >= 3 and label.startswith(family)):
            continue
        if len(family) > best_length:
            best_models = []
            best_length = len(family)
        if len(family) == best_length:
            best_models.append(rows)
    return best_models[0] if len(best_models) == 1 else []


def ratings_screen(catalog_path, ratings_path, include_all):
    cars = json.loads(catalog_path.read_bytes())["cars"]
    with ratings_path.open(encoding="utf-8-sig", errors="replace", newline="") as source:
        reader = csv.DictReader(source)
        fields = ("MAKE", "MODEL", "MODEL_YR", "BODY_STYLE", "DRIVE_TRAIN", "TIP")
        missing = set(fields).difference(reader.fieldnames or [])
        if missing:
            raise ValueError(f"Missing ratings columns: {', '.join(sorted(missing))}")
        ratings = list(reader)
    makes = {normalized(row["MAKE"]) for row in ratings if row["MAKE"]}
    makes = sorted(makes | ALIASES.keys(), key=lambda value: (-len(value), value))
    by_year = {year: defaultdict(list) for year in ERA}
    era_labels = {str(year) for year in ERA}
    for row in ratings:
        if row["MODEL_YR"] in era_labels:
            by_year[int(row["MODEL_YR"])][row["MAKE"], row["MODEL"]].append(row)
    counts = Counter(
        row["TIP"] for models in by_year.values() for rows in models.values() for row in rows
    )

    in_era = from_name = excluded = matched = 0
    tips = []
    for car in cars:
        year = source_year(car)
        if year not in ERA:
            continue
        in_era += 1
        from_name += not car["year"]
        if car["class"] in EXCLUDED_CLASSES or EXCLUDED_NAMES.search(car["name"]):
            excluded += 1
            continue
        rows = family_rows(car, year, makes, by_year[year])
        matched += bool(rows)
        selected = [{key: row[key] for key in fields} for row in rows if include_all or row["TIP"]]
        if selected:
            tips.append({"id": car["id"], "title": car["name"], "rows": selected})

    return {
        "ratings_sha256": hashlib.sha256(ratings_path.read_bytes()).hexdigest(),
        "catalog_sha256": hashlib.sha256(catalog_path.read_bytes()).hexdigest(),
        "catalog_in_era": in_era,
        "catalog_year_from_name": from_name,
        "catalog_excluded_by_class_or_name": excluded,
        "ratings_rows_in_era": sum(counts.values()),
        "ratings_tip_counts": dict(counts),
        "catalog_family_leads": matched,
        "catalog_family_leads_with_tip": sum(any(row["TIP"] for row in lead["rows"]) for lead in tips),
        "family_leads" if include_all else "family_leads_with_tip": tips,
    }


def archive_screen(directory):
    def read(name):
        return json.loads((directory / (name + ".json")).read_bytes())

    def total(page):
        return page["meta"]["pagination"]["total"]

    pages = [read(f"veh-era-{part}") for part in ("first", "second", "third")]
    rows = [row for page in pages for row in page["results"]]
    candidates = {
        row["testNo"]
        for row in rows
        if MANEUVER.search(
            " ".join(
                str(row.get(key) or "")
                for key in ("contractorStudyTitle", "testType", "testConfiguration")
            )
        )
    }
    return {
        "cadb_direct_inventory_rows": len(read("cadb-list")),
        "cadb_search_counts": {
            name: total(read(name))
            for name in ("cadb-2000-09", "cadb-fishhook", "cadb-direct-dro", "cadb-sample", "cadb-page-one")
        },
        "legacy_page_totals": [total(page) for page in pages],
        "legacy_rows": len(rows),
        "legacy_test_numbers": len({row["testNo"] for row in rows}),
        "legacy_maneuver_keyword_candidate_test_numbers": sorted(candidates),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ratings", type=Path, metavar="SAFERCAR_CSV")
    parser.add_argument("--catalog", type=Path, default=EVIDENCE.parents[2] / "assets/cars/catalog.json")
    parser.add_argument("--archive", type=Path, help="directory holding raw NHTSA JSON responses")
    parser.add_argument("--all-family-leads", action="store_true", help="include leads without TIP rows")
    args = parser.parse_args()
    result = {"ratings": ratings_screen(args.catalog, args.ratings, args.all_family_leads)}
    if args.archive:
        result["archived_inventories"] = archive_screen(args.archive)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()

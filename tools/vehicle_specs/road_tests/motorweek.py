#!/usr/bin/env python3
"""Discover whole-roster MotorWeek leads and replay independently qualified panels."""

import gzip
import json
import re
import sys
from argparse import ArgumentParser
from collections import defaultdict
from html import unescape
from pathlib import Path

from fleet_candidates import load_roster, make_spans, norm

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = ROOT / "evidence/vehicle-sources/motorweek"
MODEL_YEAR = re.compile(r"(?:19|20)\d\d")
PROGRAM = re.compile(r"(?:\(?round \d+\)?)?\s*program\s*#?\s*\d+\s*$", re.IGNORECASE)
US = re.compile(r"^\s*u\.?s\.?[ -]|\b(?:united states|u\.s\. market)\b", re.IGNORECASE)
DATED_VARIANT = re.compile(r"^u\.?s\.? +(?:model[- ]year +)?(?:19|20)\d\d +([^,]+)", re.IGNORECASE)
SPEEDS = {"four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10}
GEAR = re.compile(
    r"\b(\d|four|five|six|seven|eight|nine|ten)[- ]speed(?:[- ][a-z]+){0,2}?[- ](manual|automatic)\b",
    re.IGNORECASE,
)
RATING_RE = re.compile(r"\b(\d{2,4})\s+horsepower\b", re.IGNORECASE)
METRICS = {
    "0-60 mph": ("0–60 mph", r"(\d+(?:\.\d+)?)\s*seconds?", "s"),
    "1/4 mile": (
        "quarter-mile elapsed",
        r"(\d+(?:\.\d+)?)\s*seconds?\s*@\s*(\d+(?:\.\d+)?)\s*mph",
        "s",
    ),
    "60-0 mph": ("60–0 mph", r"(\d+(?:\.\d+)?)\s*(?:feet|ft\.?)(?:\s+average)?", "ft"),
}


def load_json(path):
    loader = gzip.open if path.suffix == ".gz" else Path.open
    with loader(path, "rt", encoding="utf-8") as source:
        return json.load(source)


def write_json(path, value, *, pretty=True):
    raw = json.dumps(
        value,
        ensure_ascii=False,
        indent=2 if pretty else None,
        separators=None if pretty else (",", ":"),
    ).encode() + b"\n"
    path.write_bytes(gzip.compress(raw, mtime=0) if path.suffix == ".gz" else raw)


def tested_gear(phrase):
    match = GEAR.search(phrase)
    if match is None:
        return None
    number, kind = match.groups()
    return [int(number) if number.isdigit() else SPEEDS[number.lower()], kind.lower()]


def vehicle_variant(spec):
    scope = (
        spec.get("evidence", {}).get("variant")
        or spec.get("variant")
        or spec.get("epa_test", {}).get("matched_reference_profile")
    )
    return scope if isinstance(scope, str) else ""


def discovery(catalog, specs, index):
    word_index = defaultdict(list)
    for post, date, url, raw_title in index:
        title = PROGRAM.sub("", unescape(raw_title)).strip()
        words = norm(title)
        spans = make_spans(words)
        years = [int(word) for word in words if MODEL_YEAR.fullmatch(word)]
        for word in set(words):
            word_index[word].append((post, words, spans, years))
    family = set()
    title = set()
    identity = set()
    for car in load_roster(catalog, specs):
        car_id = car["id"]
        variant = vehicle_variant(specs.get(car_id, {}))
        maker = car["make"]
        official = DATED_VARIANT.match(variant)
        if official:
            spans = make_spans(norm(official.group(1)))
            if len(spans) == 1 and spans[0][0] == 0:
                maker = spans[0][2]
        forms = {
            form[1:] if form[0] == maker and len(form) > 1 else form
            for form in car["forms"]
        }
        exact_us_gear = bool(
            US.search(variant)
            and tested_gear(variant)
            and (not car["region"] or "us" in car["region"])
        )
        for form in forms:
            for post, words, spans, years in word_index[form[0]]:
                for start, end, post_maker in spans:
                    if post_maker != maker or words[end : end + 1] != form[:1]:
                        continue
                    pair = (car_id, post)
                    family.add(pair)
                    model = tuple(word for word in words[end:] if not MODEL_YEAR.fullmatch(word))
                    exact = (
                        not car["nonroad"]
                        and MODEL_YEAR.fullmatch(words[0])
                        and start == 1
                        and len(spans) == 1
                        and years == [car["year"]]
                        and model == form
                    )
                    if exact:
                        title.add(pair)
                        if exact_us_gear:
                            identity.add(pair)
    return {
        stage: [list(pair) for pair in sorted(pairs)]
        for stage, pairs in (("family", family), ("exact_title", title), ("curated_identity", identity))
    }


def measurements(cells):
    output = []
    trap = None
    for label, (metric, pattern, unit) in METRICS.items():
        values = cells.get(label, [])
        if len(values) != 1 or not (match := re.fullmatch(pattern, values[0], re.IGNORECASE)):
            continue
        output.append({"metric": metric, "unit": unit, "value": float(match.group(1))})
        if len(match.groups()) == 2:
            trap = float(match.group(2))
    return output, trap


def project(index, specs, qualified_pairs, pages):
    posts = {post: (date, url, title) for post, date, url, title in index}
    panels = []
    receipts = []
    for car_id, post in qualified_pairs:
        if str(post) not in pages:
            continue
        page = pages[str(post)]
        date, url, title = posts[post]
        spec = specs[car_id]
        variant = vehicle_variant(spec)
        gearbox = tested_gear(variant)
        power_kw = spec.get("power_kw")
        hp = page.get("rated_hp")
        endpoints, trap = measurements(page["cells"])
        if (
            not gearbox
            or page["source"] != url
            or not re.fullmatch(r"[0-9a-f]{64}", page["sha256"])
            or page["tested_gears"] != [gearbox]
            or not page["narrative_launch"]
            or not page["narrative_quarter"]
            or not page["narrative_average_stop"]
            or spec.get("gear_count") != gearbox[0]
            or not page["epa_mileage"]
            or not power_kw
            or not hp
            or abs(round(power_kw / 0.7456998715822702) - hp) > 1
            or len(endpoints) != len(METRICS)
        ):
            continue
        gear_source = spec.get("evidence", {}).get("field_sources", {}).get("gear_count")
        donor = isinstance(gear_source, dict) and gear_source.get("identity_basis") == "donor_gearset"
        match = (
            "Official US road-test title and EPA economy context, tested gearbox and production "
            "engine-rating witness agree with the authored catalog profile."
        )
        if donor:
            match += (
                " Catalog transmission selection was inferred from the original game "
                "ratio count and distinct factory alternatives."
            )
        panels.append({
            "car_id": car_id,
            "source_test_id": f"motorweek:{post}",
            "source": url,
            "source_region": "US",
            "test_model_year": int(title[:4]),
            "test_gear_count": gearbox[0],
            "transmission": f"{gearbox[0]}-speed {gearbox[1]}",
            "model_match": match,
            "match_scope": "same_road_model_donor_inputs" if donor else "same_configuration",
            "configuration": variant.split(". The selection")[0],
            "published": f"MotorWeek, {title} (archive date {date})",
            "protocol": (
                "Original measured road test. Launch clock and rollout are unspecified. "
                "The 60 mph stop distance is a measured average. Actual occupied load, "
                "tires and run conditions are unspecified."
            ),
            "timing": "unspecified",
            "independent": True,
            "endpoints": endpoints,
        })
        receipts.append({
            "id": post,
            "source": url,
            "sha256": page["sha256"],
            "trap_mph_withheld": trap,
            "trap_reason": "Publisher did not define trap speed measurement window.",
        })
    return {"schema": 1, "panels": panels}, receipts


def replay(data_dir=EVIDENCE):
    catalog = load_json(ROOT / "assets/cars/catalog.json")["cars"]
    specs = load_json(ROOT / "assets/vehicle_specs.json")
    index = load_json(data_dir / "archive-index.json.gz")
    pages = load_json(data_dir / "sampled-pages.json")
    found = discovery(catalog, specs, index)
    projected, omitted = project(index, specs, found["curated_identity"], pages)
    return found, projected, omitted


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=EVIDENCE)
    parser.add_argument("--check", action="store_true", help="check tracked receipts without network")
    args = parser.parse_args()
    found, projected, omitted = replay(args.data)
    if args.check:
        for name, actual in (
            ("candidates.json.gz", found),
            ("accepted.json", projected),
            ("withheld.json", omitted),
        ):
            if load_json(args.data / name) != actual:
                raise SystemExit(f"MotorWeek receipt differs: {name}")
    else:
        print(json.dumps(projected, ensure_ascii=False, indent=2))
    print(
        f"MotorWeek leads: {len(found['family'])} family, {len(found['exact_title'])} exact title, "
        f"{len(projected['panels'])} qualified panels.",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()

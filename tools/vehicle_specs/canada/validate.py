#!/usr/bin/env python3
"""Independently check CVS representation offsets and the no-promotion rules."""

import argparse
import re
import zipfile
from collections import Counter
from pathlib import Path

from adapter import (
    EVIDENCE,
    candidate_kind,
    descriptor,
    geometry_check,
    make_name,
    read,
    source_rows,
    write,
)

TXT_ROW = re.compile(r"<R><MA>(.*?)</MA><MO>(.*?)</MO><DA>(.*?)</DA></R>")
TXT_OFFSETS = {"OL": 21, "OW": 24, "OH": 27, "WB": 30, "TWF": 33, "TWR": 36}


def model_key(make, model):
    return make_name(make), " ".join(model.upper().split())


def check_layout(archive_path, projection):
    # Compare the separate distribution's fixed-block metric representation
    # against named DBF/CSV fields. Compare each make/model key that is unique
    # within both formats; the oldest years genuinely omit some axle fields.
    years = {int(y) for y in projection["members"]}
    original, manifest = source_rows(archive_path, years)
    if manifest != {int(year): row for year, row in projection["members"].items()}:
        raise ValueError("CVS archive member versions differ from projection")
    results = {}
    with zipfile.ZipFile(archive_path) as archive:
        for year in sorted(years):
            name = f"SP{year}.TXT"
            raw = archive.read(name)
            text = raw.decode("cp1252", errors="replace")
            rows = {}
            frequency = Counter()
            for make, model, block in TXT_ROW.findall(text):
                key = model_key(make, model)
                rows[key] = block
                frequency[key] += 1
            primary = Counter(model_key(row["make"], row["model"]) for row in original[year])
            matches, differences = Counter(), Counter()
            for row in original[year]:
                key = model_key(row["make"], row["model"])
                if primary[key] != 1 or frequency[key] != 1:
                    continue
                for field, offset in TXT_OFFSETS.items():
                    token = rows[key][offset:offset+3].strip()
                    actual = row["values"].get(field)
                    if token.isdecimal() and actual is not None:
                        (matches if int(token) == actual else differences)[field] += 1
            results[year] = {"agrees": dict(matches), "differs": dict(differences)}
    return results


def check_rules():
    # Fixtures exercise generic identity and units, independently of car IDs
    # or archived makes. No fixture is used by the qualification adapter.
    for left, right, expected in [
        ("Example 2DR Roadster", "Example 2 DR Coupe", "contradicted"),
        ("Example 3.0L", "Example 2.0L", "contradicted"),
        ("Example 2DR Coupe", "Example 4DR Coupe", "contradicted"),
        ("Example 2DR Coupe", "Example 2DR Coupe GT", "family"),
    ]:
        if candidate_kind(descriptor(left), descriptor(right)) != expected:
            raise ValueError(f"CVS identity control failed for {left!r} and {right!r}")
    row = {"values": {"OL": 420, "OW": 173, "WB": 246}}
    inputs = {"length_m": {"game": 4.20}, "width_m": {"game": 1.73}, "wheelbase_m": {"game": 2.46}}
    for comparison, expected in [
        (inputs, "pass"),
        ({"width_m": {"game": 1.73}}, "unsupported"),
        ({**inputs, "wheelbase_m": {"game": 2.46, "cited": 2.52}}, "conflict"),
    ]:
        if geometry_check(row, comparison) != expected:
            raise ValueError(f"CVS geometry control failed for {expected}")
    if read(EVIDENCE / "accepted.json") != {}:
        raise ValueError("CVS projection has no proven Canadian market assignments")
    print("Verified body, doors, engine, dimension controls and empty market-qualified output.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Optional ZIP for the independent format-level comparison")
    args = parser.parse_args()
    check_rules()
    if args.archive:
        projection = read(EVIDENCE / "projection.json")
        rows = check_layout(args.archive, projection)
        matches, differences = Counter(), Counter()
        for row in rows.values():
            matches.update(row["agrees"])
            differences.update(row["differs"])
        if not matches or differences:
            raise ValueError(f"CVS formats disagree or have zero comparable fields: {dict(differences)}")
        write(EVIDENCE / "layout-crosscheck.json", {
            "matching_values": dict(matches), "different_values": dict(differences), "by_model_year": rows,
        })
        print(f"Parallel archive encoding: {sum(matches.values())} field matches and {sum(differences.values())} differences.")


if __name__ == "__main__":
    main()

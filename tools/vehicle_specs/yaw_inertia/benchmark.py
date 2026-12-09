#!/usr/bin/env python3
"""Compare yaw inertia estimators on blocked NHTSA tests and CVS geometry joins."""

import argparse
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
from statistics import mean, median
from tempfile import TemporaryDirectory
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nhtsa_inertia"))
from audit import CATALOG, clean, original_identity, sae

CVS_SHA = "80a283a8e9197664721cfe6f9b17c00edee0dfc4eb95c16dea3fb98a1a7837ec"
NHTSA_SHA = "e9b99c1b2b5eaa5551d490264bf796945cbd94e50405b2588b88671dbcdf286b"
G = 9.80665
CARS = {"2C", "2S", "2H", "3H", "4S", "5H", "SW"}
MAKE_ALIASES = {"chevy": "chevrolet", "mercedes": "mercedes benz"}


def percentile(xs, p):
    values = sorted(xs)
    i = (len(values) - 1) * p
    j = int(i)
    return values[j] + (values[min(j + 1, len(values) - 1)] - values[j]) * (i - j)


def canonical_make(value):
    name = clean(value)
    return MAKE_ALIASES.get(name, name)


def family(row):
    model = re.sub(r"(?<=[a-z])-+(?=\d)", "", row["model"].lower())
    first = clean(model).split()[0]
    make = canonical_make(row["make"])
    # First nameplate token retains trim and body repeats within one block.
    return make, first


def compact_model(value):
    value = re.sub(r"(?<=[a-z])-+(?=\d)", "", value.lower())
    return clean(value)


def cvs_by_makeyear(path):
    out = defaultdict(list)
    with ZipFile(path) as archive:
        for year in range(1971, 1999):
            entry = f"SP{year}.TXT"
            for line_no, line in enumerate(
                archive.read(entry).decode("cp1252").splitlines(), 1
            ):
                match = re.fullmatch(
                    r"<R><MA>(.*?)</MA><MO>(.*?)</MO><DA>(.*?)</DA></R>", line
                )
                if not match:
                    continue
                make, model, data = match.groups()
                fields = [data[i : i + 3].strip() for i in range(21, 39, 3)]
                if not all(field.isdecimal() for field in fields[:4]):
                    continue
                length, width, roof, wheelbase = (
                    int(field) / 100 for field in fields[:4]
                )
                tracks = [
                    int(field) / 100 if field.isdecimal() else None
                    for field in fields[4:6]
                ]
                if not (
                    2.5 < length < 7
                    and 1.2 < width < 2.7
                    and 1.0 < roof < 3
                    and 1.5 < wheelbase < length
                    and all(t is None or 1 < t < width for t in tracks)
                ):
                    continue
                out[year, canonical_make(make)].append(
                    {
                        "model": compact_model(model),
                        "length": length,
                        "width": width,
                        "roof": roof,
                        "wheelbase": wheelbase,
                        "front_track": tracks[0],
                        "rear_track": tracks[1],
                        "measurement_ref": f"{entry}:{line_no}",
                        "label": model,
                    }
                )
    return out


def vehicle_geometry(test, cvs):
    name = compact_model(test["model"])
    # Match a complete model or a token-delimited full name prefix when the
    # original test gave fewer trim/body words than the CVS label.
    choices = [
        r
        for r in cvs.get((test["year"], canonical_make(test["make"])), ())
        if r["model"] == name or r["model"].startswith(name + " ")
    ]
    if not choices:
        return "no-name", None
    filtered = [
        r
        for r in choices
        if abs(r["wheelbase"] - test["wheelbase"]) <= 0.025
        and all(
            r[k] is None or abs(r[k] - test[k]) <= 0.04
            for k in ("front_track", "rear_track")
        )
        and abs(r["roof"] - test["roof"])
        <= (0.025 if r["front_track"] is None and r["rear_track"] is None else 0.04)
    ]
    if not filtered:
        return "geometry-disagrees", None
    geometry = {(r["length"], r["width"]) for r in filtered}
    if len(geometry) != 1:
        return "ambiguous-length-or-width", None
    return "exact-year-compatible", {
        "length": filtered[0]["length"],
        "width": filtered[0]["width"],
        "matches": filtered,
    }


def block_train(rows):
    by_family = defaultdict(list)
    for row in rows:
        by_family[family(row)].append(row["k_observed"])
    return median(median(ks) for ks in by_family.values())


def evaluate(scored, fn):
    if not scored:
        return None
    paired = [(fn(row), row) for row in scored]
    percent = [100 * (p / r["yaw"] - 1) for p, r in paired]
    fraction = [abs(e) for e in percent]
    abs_si = [abs(p - r["yaw"]) for p, r in paired]
    worst = max(zip(fraction, paired), key=lambda pair: pair[0])
    _, (p, r) = worst
    return {
        "n": len(scored),
        "families": len({family(r) for r in scored}),
        "bias_pct": mean(percent),
        "p05_pct": percentile(fraction, 0.05),
        "p50_pct": percentile(fraction, 0.5),
        "p90_pct": percentile(fraction, 0.9),
        "p95_pct": percentile(fraction, 0.95),
        "max_pct": max(fraction),
        "p50_kgm2": percentile(abs_si, 0.5),
        "p95_kgm2": percentile(abs_si, 0.95),
        "max_kgm2": max(abs_si),
        "worst": {k: r[k] for k in ("make", "model", "year", "test", "pages")}
        | {"signed_error_pct": 100 * (p / r["yaw"] - 1)},
    }


def both_models(rows, k_fn):
    return {
        "all_wheelbase_model": evaluate(rows, lambda r: r["mwb2"] * k_fn(r)),
        "paired_wheelbase_model": evaluate(
            [r for r in rows if r["geometry"]], lambda r: r["mwb2"] * k_fn(r)
        ),
        "paired_rectangle_model": evaluate(
            [r for r in rows if r["geometry"]],
            lambda r: (
                r["mass_kg"]
                * (r["geometry"]["length"] ** 2 + r["geometry"]["width"] ** 2)
                / 12
            ),
        ),
    }


def paired_body_controls(rows):
    groups = {family(r) for r in rows}
    coefficients = {g: block_train([r for r in rows if family(r) != g]) for g in groups}
    controls = {}
    for label, selected in (
        (
            "rear_drive_four_door_sedan",
            [r for r in rows if r["drive"] == "R" and r["body"] == "4S"],
        ),
        (
            "rear_drive_two_door",
            [r for r in rows if r["drive"] == "R" and r["body"] in ("2C", "2S")],
        ),
    ):
        controls[label] = dict(
            years=[min(r["year"] for r in selected), max(r["year"] for r in selected)],
            mass_kg=[
                min(r["mass_kg"] for r in selected),
                max(r["mass_kg"] for r in selected),
            ],
            wheelbase_m=[
                min(r["wheelbase"] for r in selected),
                max(r["wheelbase"] for r in selected),
            ],
            **both_models(selected, lambda r: coefficients[family(r)]),
        )
    return controls


def diagnostics(rows):
    by_family = {family(row) for row in rows}
    # Grouped out-of-fold prediction and independent whole-make sensitivity.
    by_fold = {
        g: int(sha256(("|".join(g)).encode()).hexdigest(), 16) % 5 for g in by_family
    }
    fold_k = {
        i: block_train([r for r in rows if by_fold[family(r)] != i]) for i in range(5)
    }
    makes = {g[0] for g in by_family}
    make_k = {
        make: block_train([r for r in rows if family(r)[0] != make]) for make in makes
    }
    # Later-era holdout, with every repeated model family excluded from training.
    future = [r for r in rows if r["year"] >= 1991]
    future_families = {family(r) for r in future}
    past = [r for r in rows if r["year"] < 1991 and family(r) not in future_families]
    if {family(r) for r in past} & future_families:
        raise ValueError("A held-out family leaked into the training split")
    future_k = block_train(past)
    return {
        "rows": len(rows),
        "families": len(by_family),
        "fixes": {
            "all_k": block_train(rows),
            "grouped_fold_k": fold_k,
            "holdout_k": future_k,
            "holdout_train_rows": len(past),
            "holdout_train_families": len({family(r) for r in past}),
        },
        "grouped": both_models(rows, lambda r: fold_k[by_fold[family(r)]]),
        "leave_make_out": both_models(rows, lambda r: make_k[family(r)[0]]),
        "later_year_family_holdout": both_models(future, lambda _: future_k),
        "k_p05": percentile([row["k_observed"] for row in rows], 0.05),
        "k_p95": percentile([row["k_observed"] for row in rows], 0.95),
    }


def standard(row):
    return (
        row["occupants"] in ("0", "1")
        and row["ballast"] in ("0", "0.0")
        and row["fuel"] == "F"
        and not row["setup"]
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cvs-zip", type=Path, required=True)
    parser.add_argument("--nhtsa-pdf", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    for path, digest in ((args.cvs_zip, CVS_SHA), (args.nhtsa_pdf, NHTSA_SHA)):
        if sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"Unrecognized source snapshot: {path}")
    cvs = cvs_by_makeyear(args.cvs_zip)
    with TemporaryDirectory() as directory:
        source_dir = Path(directory)
        subprocess.run(
            [
                "pdftotext",
                "-layout",
                str(args.nhtsa_pdf),
                str(source_dir / "sae1999-01-1336.txt"),
            ],
            check=True,
        )
        rows = sae(source_dir)
    scored = []
    for r in rows:
        if not all(
            r[k] and r[k] > 0
            for k in (
                "loaded_weight_n",
                "wheelbase",
                "yaw",
                "roof",
                "front_track",
                "rear_track",
            )
        ):
            continue
        ms = r["loaded_weight_n"] / G
        status, geometry = vehicle_geometry(r, cvs)
        scored.append(
            r
            | {
                "mass_kg": ms,
                "mwb2": ms * r["wheelbase"] ** 2,
                "geometry_status": status,
                "geometry": geometry,
                "k_observed": r["yaw"] / (ms * r["wheelbase"] ** 2),
            }
        )
    cars = [r for r in scored if r["body"] in CARS and standard(r)]
    standard_light = [r for r in scored if standard(r)]
    catalog = json.loads(CATALOG.read_text())["cars"]
    literals = defaultdict(list)
    for r in scored:
        literals[r["year"], f"{canonical_make(r['make'])} {clean(r['model'])}"].append(
            r
        )
    literal_rows = []
    for car in catalog:
        year, name, conflict = original_identity(car)
        if not conflict and (year, name) in literals:
            matches = literals[year, name]
            literal_rows.append(
                {
                    "id": car["id"],
                    "nhtsa_tests": [r["test"] for r in matches],
                    "cvs_geometry_matches": sum(
                        r["geometry"] is not None for r in matches
                    ),
                    "model_confirmed": False,
                }
            )
    out = {
        "cvs_sha256": CVS_SHA,
        "nhtsa_sha256": NHTSA_SHA,
        "cvs_complete_1971_to_1998": sum(map(len, cvs.values())),
        "inertial_tables_rows": len(rows),
        "usable_yaw_and_geometry_rows": len(scored),
        "catalog_rows": len(catalog),
        "all_geometry_join_status": dict(Counter(r["geometry_status"] for r in scored)),
        "standard_passenger_join_status": dict(
            Counter(r["geometry_status"] for r in cars)
        ),
        "catalog_literal_candidates": literal_rows,
        "all_configurations": diagnostics(scored),
        "standard_light_vehicle": diagnostics(standard_light),
        "standard_passenger_cars": diagnostics(cars),
        "paired_body_controls": paired_body_controls(cars),
    }
    args.output.write_text(json.dumps(out, indent=2, sort_keys=True) + "\n")
    print("CVS complete historical rows:", out["cvs_complete_1971_to_1998"])
    print("Inertial rows and eligible:", len(rows), len(scored))
    print("Catalog exact textual overlaps (UNCONFIRMED identities):", len(literal_rows))
    print("Passenger joins:", out["standard_passenger_join_status"])
    for cohort in (
        "all_configurations",
        "standard_light_vehicle",
        "standard_passenger_cars",
    ):
        data = out[cohort]
        print(cohort, data["rows"], data["families"], data["fixes"])
        for mode in ("grouped", "leave_make_out", "later_year_family_holdout"):
            print(
                mode,
                [
                    (
                        t,
                        v["n"],
                        *(
                            round(v[k], 2)
                            for k in ("p50_pct", "p90_pct", "p95_pct", "max_pct")
                        ),
                    )
                    for t, v in data[mode].items()
                    if v
                ],
            )


if __name__ == "__main__":
    main()

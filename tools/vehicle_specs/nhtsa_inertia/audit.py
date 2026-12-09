"""Audit bulk NHTSA source tables without accepting a nameplate as a physics identity."""

import argparse
import csv
import hashlib
import json
import re
import subprocess
import tempfile
from collections import Counter, defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
CATALOG = REPO / "assets/cars/catalog.json"
MANIFEST = REPO / "evidence/vehicle-sources/nhtsa-inertia/source-manifest.json"
YEAR = re.compile(r"(?:18|19|20)\d{2}")
SAE_ROW = re.compile(r"^\s*((?:19|20)\d\d)\s{2,}[A-Za-z].*")
NCAP_ROW = re.compile(
    r"^\s*(\d+)\s+(20\d{2})\s+(.+?)\s{2,}(.+?)\s+(AWD|FWD|RWD|2WD|4WD|4X2|4X4|4x2|4x4)\s+(.*)$"
)
SSF_ROW = re.compile(
    r"^\s*([A-Z0-9][A-Z0-9 .&/'-]+?)\s{2,}(.+?)\s{2,}(20\d{2})\s{2,}(.+?)\s{2,}(\d\.\d{2})\s{2,}([NY])\s*$"
)
IDENTITY = (
    "year",
    "make",
    "model",
    "body",
    "trim",
    "market",
    "drive",
    "powertrain",
    "setup",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def exact_physics_match(catalog_identity, measurement_identity):
    """Apply positive evidence only. Unknown identity, market or load remains unknown."""
    return all(
        catalog_identity.get(key) is not None
        and measurement_identity.get(key) == catalog_identity[key]
        for key in IDENTITY
    )


def identity_controls():
    positive = {
        "year": 1986,
        "make": "Example Motors",
        "model": "Example",
        "body": "4-door sedan",
        "trim": "GT",
        "market": "US",
        "drive": "RWD",
        "powertrain": "2.0 L 5MT",
        "setup": "driver-only; full fuel",
    }
    require(
        exact_physics_match(positive, positive), "exact identity control was rejected"
    )
    rejected = 0
    for key in IDENTITY:
        unknown = {**positive, key: None}
        controls = (
            ("missing measurement", positive, unknown),
            ("different measurement", positive, {**positive, key: "different"}),
            ("missing on both sides", unknown, unknown),
        )
        for label, catalog_identity, measurement_identity in controls:
            require(
                not exact_physics_match(catalog_identity, measurement_identity),
                f"identity control accepted {key!r} {label}",
            )
            rejected += 1
    return rejected


def file_digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def prepare_sources(source_dir, manifest, restore):
    source_dir.mkdir(parents=True, exist_ok=True)
    for entry in manifest["sources"]:
        source = source_dir / entry["filename"]
        if not source.is_file() and restore:
            with tempfile.NamedTemporaryFile(dir=source_dir) as downloaded:
                subprocess.run(
                    [
                        "curl",
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--location",
                        "--retry",
                        "2",
                        "--max-time",
                        "50",
                        "--output",
                        downloaded.name,
                        entry["url"],
                    ],
                    check=True,
                )
                if file_digest(Path(downloaded.name)) != entry["sha256"]:
                    raise ValueError(f"download hash changed: {source.name}")
                source.write_bytes(Path(downloaded.name).read_bytes())
        if file_digest(source) != entry["sha256"]:
            raise ValueError(f"source hash changed: {source.name}")
        if source.suffix == ".pdf":
            subprocess.run(
                ["pdftotext", "-layout", str(source), str(source.with_suffix(".txt"))],
                check=True,
            )


def pages(source_dir, name):
    return (source_dir / f"{name}.txt").read_text(encoding="utf-8").split("\f")


def clean(value):
    return " ".join(re.findall(r"[a-z0-9]+", value.lower()))


def number(value):
    return None if value in ("", "N/A") else float(value)


def sae(source_dir):
    document = pages(source_dir, "sae1999-01-1336")
    tables = []
    for nums in (range(7, 16), range(16, 25), range(25, 34)):
        rows = []
        for n in nums:
            page = document[n - 1]
            rows.extend(
                (n, re.split(r"\s{2,}", line.strip()))
                for line in page.splitlines()
                if SAE_ROW.fullmatch(line)
            )
        tables.append(rows)
    counts = [len(rows) for rows in tables]
    require(
        counts == [495] * 3, f"SAE 1999: expected 495 rows in each part, got {counts}"
    )
    output = []
    for (page, a), (inertia_page, b), (metadata_page, c) in zip(*tables, strict=True):
        require(
            a[:9] == b[:9] == c[:9],
            f"SAE 1999: identity mismatch across pages {page}, {inertia_page}, {metadata_page}",
        )
        require(
            len(a) in (14, 15, 16) and len(b) in (11, 16, 17),
            f"SAE 1999: unexpected row widths on pages {page} and {inertia_page}",
        )
        require(
            len(b) != 11 or b[9] == "N/A",
            f"SAE 1999: missing-value marker on page {inertia_page}",
        )
        y, make, model, test, rig, body, occupants, ballast, drive = a[:9]
        wb, front_track, rear_track, roof, weight = map(number, a[9:14])
        xcg, hcg, pitch, roll, yaw = (
            map(number, b[9:14]) if len(b) > 11 else (None,) * 5
        )
        output.append(
            {
                "year": int(y),
                "make": make,
                "model": model,
                "test": test,
                "revision": rig,
                "body": body,
                "occupants": occupants,
                "ballast": ballast,
                "drive": drive,
                "wheelbase": wb,
                "front_track": front_track,
                "rear_track": rear_track,
                "roof": roof,
                "loaded_weight_n": weight,
                "long_cg": xcg,
                "height_cg": hcg,
                "pitch": pitch,
                "roll": roll,
                "yaw": yaw,
                "fuel": a[14] if len(a) > 14 else None,
                "setup": a[15] if len(a) > 15 else "",
                "market": None,
                "pages": [page, inertia_page, metadata_page],
            }
        )
    return output


def ncap(source_dir):
    document = pages(source_dir, "ncap-2020")
    tables = []
    for nums in ((14, 18), (16, 20), (17, 21)):
        rows = {}
        for n in nums:
            for line in document[n - 1].splitlines():
                if not re.match(r"^\s*\d+\s+20\d{2}\s", line):
                    continue
                parts = NCAP_ROW.fullmatch(line)
                require(
                    parts is not None,
                    f"NCAP 2020: malformed row on page {n}: {line[:76]}",
                )
                seq = int(parts[1])
                require(
                    seq not in rows, f"NCAP 2020: duplicate sequence {seq} on page {n}"
                )
                rows[seq] = parts.groups()[1:]
        require(
            len(rows) == 53,
            f"NCAP 2020: expected 53 rows on pages {nums}, got {len(rows)}",
        )
        tables.append(rows)
    configurations, geometry, measurements = tables
    require(
        configurations.keys() == geometry.keys() == measurements.keys(),
        "NCAP 2020: sequence IDs differ across configuration, geometry, and measurement tables",
    )
    wheel_loads = {}
    for page_number, page in enumerate(document, 1):
        if "LEFT FRONT WEIGHT" not in page:
            continue
        test_ids = re.findall(r"VIMF TEST NO\.:\s*(\d+)", page)
        require(
            len(test_ids) == 1,
            f"NCAP 2020: expected one VIMF test ID on page {page_number}",
        )
        test = int(test_ids[0])
        entries = re.findall(
            r"(LEFT|RIGHT)\s+(FRONT|REAR)\s+WEIGHT:?\s+([\d,.]+)", page
        )
        corners = {
            f"{side.lower()}_{axle.lower()}": float(load.replace(",", ""))
            for side, axle, load in entries
        }
        require(
            len(corners) == len(entries) == 4,
            f"NCAP 2020: incomplete or duplicate wheel weights for test {test}",
        )
        require(
            test not in wheel_loads,
            f"NCAP 2020: duplicate wheel weight sheet for VIMF test {test}",
        )
        wheel_loads[test] = corners
    require(
        len(wheel_loads) == 53,
        f"NCAP 2020: expected 53 wheel load sheets, got {len(wheel_loads)}",
    )
    output = []
    joined_tests = set()
    for seq, config in configurations.items():
        year, make, model, drive, config_tail = config
        geo_tail, load_tail = geometry[seq][-1], measurements[seq][-1]
        require(
            config[:4] == geometry[seq][:4] == measurements[seq][:4],
            f"NCAP 2020: year, make, model, or drive differs across tables for sequence {seq}",
        )
        body = re.split(r"\s{2,}", config_tail)[0]
        _pressure, track_front, track_rear, track_mean, wheelbase = map(
            number, geo_tail.split()[-5:]
        )
        (
            _gvwr,
            _gawrf,
            _gawrr,
            setup,
            _date,
            test,
            _roof,
            weight,
            long_cg,
            _lat_cg,
            height_cg,
            ssf,
        ) = load_tail.split()
        test = int(test)
        require(
            setup == "Driver",
            f"NCAP 2020: unexpected loading condition for VIMF test {test}",
        )
        require(
            test in wheel_loads,
            f"NCAP 2020: missing wheel load sheet for VIMF test {test}",
        )
        require(
            test not in joined_tests,
            f"NCAP 2020: VIMF test {test} was joined more than once",
        )
        joined_tests.add(test)
        corner_weights = wheel_loads[test]
        require(
            all(w > 0 for w in corner_weights.values()),
            f"NCAP 2020: invalid wheel weight for VIMF test {test}",
        )
        require(
            abs(sum(corner_weights.values()) - float(weight)) <= 0.21,
            f"NCAP 2020: wheel weights do not sum to the test weight for VIMF test {test}",
        )
        measured_front = corner_weights["left_front"] + corner_weights["right_front"]
        expected_long_cg = wheelbase * (1.0 - measured_front / float(weight))
        require(
            abs(expected_long_cg - float(long_cg)) < 0.12,
            f"NCAP 2020: longitudinal CG fails the wheel weights check for VIMF test {test}",
        )
        require(
            abs(track_mean / (2 * float(height_cg)) - float(ssf)) < 0.005,
            f"NCAP 2020: CG height and track do not reproduce SSF for VIMF test {test}",
        )
        output.append(
            {
                "year": int(year),
                "make": make,
                "model": model,
                "seq": seq,
                "test": test,
                "body": body,
                "drive": drive,
                "wheelbase_in": wheelbase,
                "front_track_in": track_front,
                "rear_track_in": track_rear,
                "loaded_weight_lb": float(weight),
                "long_cg_in": float(long_cg),
                "height_cg_in": float(height_cg),
                "ssf": float(ssf),
                "setup": "163 lb driver dummy; full fuel",
                "market": None,
                "corners_lb": corner_weights,
                "front_weight_lb": measured_front,
            }
        )
    return output


def ssf(source_dir):
    rows = []
    for n, page in enumerate(pages(source_dir, "dot-hs-812444"), 1):
        if "TIP-UP" not in page or "Description" not in page:
            continue
        for line in page.split("TIP-UP", 1)[1].splitlines():
            match = SSF_ROW.fullmatch(line)
            if match:
                make, model, year, desc, ssf, tip = match.groups()
                rows.append(
                    {
                        "year": int(year),
                        "make": make,
                        "model": model,
                        "description": desc,
                        "ssf": float(ssf),
                        "tip_up": tip,
                        "page": n,
                        "market": None,
                    }
                )
            elif not re.match(r"^\s*A\.\d+ SSF ", line) and re.match(
                r"^\s*[A-Z].+\s20\d{2}\s", line
            ):
                raise ValueError((n, line))
    require(
        len(rows) == 2762, f"DOT HS 812444: expected 2,762 SSF rows, got {len(rows)}"
    )
    return rows


def safercar(source_dir):
    path = source_dir / "safercar.csv"
    with path.open(encoding="utf-8-sig", newline="") as file:
        reader = csv.DictReader(file)
        headers = reader.fieldnames or []
        require(
            len(headers) == len(set(headers)) == 128,
            "Safercar: expected 128 distinct columns",
        )
        csv_rows = list(reader)
    require(
        len(csv_rows) == 17313, f"Safercar: expected 17,313 rows, got {len(csv_rows)}"
    )
    load_rows = []
    ssf_rows = []
    frontal_variants = defaultdict(set)
    for row_number, r in enumerate(csv_rows, 1):
        require(
            None not in r and None not in r.values(),
            f"Safercar: unexpected width on data row {row_number}",
        )
        identity = {
            "year": int(r["MODEL_YR"]),
            "make": r["MAKE"],
            "model": r["MODEL"],
            "body": r["BODY_STYLE"],
            "drive": r["DRIVE_TRAIN"],
            "market": None,
        }
        test, vin = r["FRNT_TEST_NO"].strip(), r["FRNT_VIN"].strip()
        weight = number(r["CURB_WEIGHT"].strip())
        ssf = number(r["STATIC_STABI_FACTOR"].strip())
        if weight is not None and weight > 0:
            load_rows.append(
                dict(
                    identity,
                    curb_weight_lb=weight,
                    frontal_test=test,
                    vin_present=bool(vin),
                )
            )
        if ssf is not None and ssf > 0:
            ssf_rows.append(dict(identity, ssf=ssf))
        if test and test != "0":
            frontal_variants[test].add(
                (
                    identity["year"],
                    identity["make"],
                    identity["model"],
                    identity["body"],
                    identity["drive"],
                )
            )
    test_anchored_mass = sum(
        bool(r["frontal_test"] not in ("", "0") and r["vin_present"]) for r in load_rows
    )
    return (
        {
            "records": len(csv_rows),
            "distinct_columns": len(csv_rows[0]),
            "positive_curb_weight": len(load_rows),
            "positive_ssf": len(ssf_rows),
            "positive_curb_weight_with_frontal_test_id_and_vin": test_anchored_mass,
            "frontal_test_ids": len(frontal_variants),
            "frontal_test_ids_reused_by_different_identity_keys": sum(
                len(v) > 1 for v in frontal_variants.values()
            ),
        },
        load_rows,
        ssf_rows,
    )


def original_identity(car):
    name = car["name"]
    year = car["year"]
    prefix = re.match(r"^(?P<year>(?:18|19|20)\d{2})\s+", name)
    full = prefix["year"] if prefix else None
    short = re.findall(r"['’](\d{2})\s*$", name)
    if not year and full:
        year = full
    if not year and len(set(short)) == 1:
        value = int(short[0])
        year = str(1900 + value if value >= 50 else 2000 + value)
    if not YEAR.fullmatch(year):
        return None, clean(name), False
    conflicts = (full is not None and full != year) or (
        short and any(y != year[-2:] for y in short)
    )
    # Remove only explicit year forms. All residual make/model/trim words remain.
    if prefix:
        name = name[prefix.end() :]
    name = re.sub(r"['’]\d{2}\s*$", "", name)
    return int(year), clean(name), bool(conflicts)


def overlap(catalog, rows):
    by_year = defaultdict(set)
    distinct = {(r["year"], clean(r["make"]), clean(r["model"])) for r in rows}
    for year, make, model in distinct:
        by_year[year].add((make, model))
    year_covered = set()
    strict = []
    loose = []
    trusted = []
    for car in catalog:
        year, name, conflicts = original_identity(car)
        if conflicts or year not in by_year:
            continue
        year_covered.add(car["id"])
        names = [f"{make} {model}" for make, model in sorted(by_year[year])]
        same = [candidate for candidate in names if name == candidate]
        if same:
            strict.append([car["id"], same[0]])
        partial = [
            f"{make} {model}"
            for make, model in sorted(by_year[year])
            if (f" {model} " in f" {name} " and len(model) >= 3)
            or (len(name) >= 3 and (model.startswith(name + " ") or model == name))
        ]
        if partial:
            loose.append([car["id"], partial])
        exact_label_rows = (
            [
                r
                for r in rows
                if r["year"] == year and name == clean(r["make"] + " " + r["model"])
            ]
            if same
            else []
        )
        structured_identity = car.get("verified_test_identity", {"year": year})
        if any(
            exact_physics_match(structured_identity, row) for row in exact_label_rows
        ):
            trusted.append(car["id"])
    return {
        "source_distinct_year_make_model": len(distinct),
        "catalog_year_overlap": len(year_covered),
        "literal_year_make_model": len(strict),
        "loose_year_nameplate": len(loose),
        "verified_roster_profiles": len(trusted),
    }


def report(source_dir, catalog_path):
    blocked_controls = identity_controls()
    catalog = json.loads(catalog_path.read_text(encoding="utf-8"))["cars"]
    require(
        len(catalog) == len({x["id"] for x in catalog}) == 1262,
        "catalog: expected 1,262 distinct IDs",
    )
    measurements = sae(source_dir)
    current = ncap(source_dir)
    ratings = ssf(source_dir)
    csv_info, csv_loads, csv_ssf = safercar(source_dir)
    fields = (
        "loaded_weight_n",
        "wheelbase",
        "front_track",
        "rear_track",
        "long_cg",
        "height_cg",
        "yaw",
        "pitch",
        "roll",
    )
    field_counts = {
        field: sum(row[field] is not None for row in measurements) for field in fields
    }
    full = [
        row for row in measurements if all(row[field] is not None for field in fields)
    ]
    no_occupants = [
        r
        for r in full
        if r["occupants"] == "0"
        and r["ballast"] in ("0", "0.0")
        and r["fuel"] == "F"
        and r["setup"] == ""
    ]
    for row in full:
        require(
            all(row[field] > 0 for field in ("pitch", "roll", "yaw"))
            and 0 < row["long_cg"] < row["wheelbase"]
            and row["height_cg"] > 0
            and (row["roof"] is None or row["height_cg"] < row["roof"]),
            f"SAE 1999: implausible CG or inertia for test {row['test']} on pages {row['pages']}",
        )
    return {
        "catalog_count": len(catalog),
        "safercar_csv": {
            **csv_info,
            "curb_weight_overlap": overlap(catalog, csv_loads),
            "ssf_overlap": overlap(catalog, csv_ssf),
        },
        "identity_controls": {
            "exact_positive": 1,
            "rejected_negative": blocked_controls,
        },
        "catalog_known_year": sum(
            y is not None and not conflict
            for y, _, conflict in map(original_identity, catalog)
        ),
        "catalog_year_conflicts": sum(
            conflict for _, _, conflict in map(original_identity, catalog)
        ),
        "sae1999": {
            "parsed_configurations": len(measurements),
            "abstract_count": 496,
            "years": [
                min(r["year"] for r in measurements),
                max(r["year"] for r in measurements),
            ],
            "present_fields": dict(field_counts),
            "all_listed_physics_fields": len(full),
            "zero_occupants_zero_ballast_full_fuel_no_comment_complete_records": len(
                no_occupants
            ),
            "literal_zero_occupant_complete_overlap": overlap(catalog, no_occupants)[
                "literal_year_make_model"
            ],
            "with_direct_axle_load": 0,
            **overlap(catalog, measurements),
        },
        "ncap2020": {
            "parsed_configurations": len(current),
            "by_model_year": dict(sorted(Counter(r["year"] for r in current).items())),
            "matching_53_config_geometry_load_rows_and_ssf_invariants": len(current),
            "with_direct_four_wheel_loads": len(current),
            **overlap(catalog, current),
        },
        "ncap_summary": {
            "parsed_configurations": len(ratings),
            "years": sorted({r["year"] for r in ratings}),
            **overlap(catalog, ratings),
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "source_dir", type=Path, help="scratch directory for the pinned source files"
    )
    parser.add_argument(
        "--catalog", type=Path, default=CATALOG, help="roster catalog JSON"
    )
    parser.add_argument(
        "--restore", action="store_true", help="download missing pinned source files"
    )
    args = parser.parse_args()
    try:
        manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
        prepare_sources(args.source_dir, manifest, args.restore)
        print(json.dumps(report(args.source_dir, args.catalog), indent=2))
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()

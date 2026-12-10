#!/usr/bin/env python3
"""Compare independent references with three catalog-wide input methods."""

import argparse
import hashlib
import json
import math
import re
import unicodedata
from collections import Counter, defaultdict
from difflib import SequenceMatcher
from pathlib import Path
from statistics import mean, median
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
FILES = (
    "assets/cars/catalog.json",
    "assets/vehicle_specs.json",
    "assets/gt_stock.json",
    "assets/additional_stock.json",
    "assets/mc3_handling.json",
)
LENGTH = (0.005, 0.020, 0.050)
RATIO = (0.001, 0.010, 0.100)
RPM = (50, 250, 500)
ABS_TOL = {
    "length_m": LENGTH,
    "width_m": LENGTH,
    "width_with_mirrors_m": LENGTH,
    "wheelbase_m": LENGTH,
    "front_track_m": LENGTH,
    "rear_track_m": LENGTH,
    "mass_kg": (1, 10, 50),
    "power_kw": (1, 5, 15),
    "power_rpm": RPM,
    "torque_nm": (2, 10, 30),
    "torque_rpm": RPM,
    "redline_rpm": RPM,
    "front_weight": (0.005, 0.020, 0.050),
    "driven_axles": (0,),
    "gear_count": (0, 1),
    "gears": RATIO,
    "final_drive": RATIO,
    "reverse_ratio": RATIO,
    "governed_speed_mps": (0.10, 0.45, 2.24),
    "steering_lock_rad": (0.005, 0.02, 0.05),
}
REL_TOL = (0.01, 0.03, 0.10)
METHODS = ("class_fallback", "exact_donor_id", "held_out_name_neighbor")
TYPE_PRIMARY = {
    "primary",
    "manufacturer_document",
    "manufacturer_test",
    "instrumented_test",
}
HP_KW = 0.745699872
# Source-wide rules for pre-field-typed records. Fields absent from these rules
# stay unscored unless independently labeled at field level.
LEGACY_HERITAGE_FIELDS = {
    "length_m",
    "width_m",
    "wheelbase_m",
    "front_track_m",
    "rear_track_m",
    "mass_kg",
    "power_kw",
    "power_rpm",
    "torque_nm",
    "torque_rpm",
}
LEGACY_CHEVROLET_FIELDS = {"length_m", "width_m", "wheelbase_m"}
LEGACY_FACTORY_DOMAINS = {
    "audi.com",
    "audi.de",
    "audi-mediacenter.com",
    "autech.com",
    "nissan-global.com",
    "nissan.co.jp",
    "nissannews.com",
    "nissanusa.com",
    "nismo.co.jp",
    "nhtsa.gov",
    "volkswagen.es",
    "volkswagen-group.com",
    "volkswagen-newsroom.com",
    "volkswagen-press.jp",
    "seat-cupra-mediacenter.com",
    "seat-cupra-mediacenter.es",
}
STRICT_MATCHES = {
    "same_year_and_grade",
    "same_year_and_race_model",
    "same_year_and_grade_partial",
    "same_year_and_body",
}
DONOR_WORDS = re.compile(
    r"gran.turismo|geemu|carmodels|frankenrace|kudosprime|gtdb|gtplanet", re.IGNORECASE
)
ADJACENT = re.compile(
    r"adjacent|representative|next_year|proxy|year_unspecified", re.IGNORECASE
)
DONOR_SELECTION = re.compile(
    r"(?:donor|GT[14])[^.\n]{0,100}\b(?:match(?:es|ed)?|select(?:s|ed)?|points to|"
    r"consistent with|used to choose|agrees? on)\b",
    re.IGNORECASE,
)
ALIASES = (
    ("mercedes benz", "mercedes"),
    ("chevy", "chevrolet"),
    ("vw", "volkswagen"),
    ("acura", "honda"),
    ("datsun", "nissan"),
    ("nismo", "nissan"),
    ("eunos", "mazda"),
    ("mazdaspeed", "mazda"),
    ("lexus", "toyota"),
    ("infiniti", "nissan"),
    ("chrysler", "dodge"),
    ("alfa romeo", "alfa"),
    ("aston martin", "aston"),
    ("land rover", "landrover"),
)
MAKES = {
    "ac",
    "alfa",
    "alpine",
    "aston",
    "audi",
    "autounion",
    "bentley",
    "bmw",
    "bugatti",
    "buick",
    "cadillac",
    "caterham",
    "chaparral",
    "chevrolet",
    "citroen",
    "daihatsu",
    "delorean",
    "detomaso",
    "dodge",
    "ducati",
    "fiat",
    "ford",
    "gillet",
    "ginetta",
    "gmc",
    "holden",
    "honda",
    "hummer",
    "hyundai",
    "isuzu",
    "jaguar",
    "jeep",
    "jensen",
    "kawasaki",
    "lancia",
    "landrover",
    "lister",
    "lotus",
    "marcos",
    "mazda",
    "mclaren",
    "mercedes",
    "mercury",
    "mg",
    "mini",
    "mitsubishi",
    "nissan",
    "opel",
    "pagani",
    "panoz",
    "peugeot",
    "plymouth",
    "pontiac",
    "renault",
    "ruf",
    "saleen",
    "scion",
    "seat",
    "shelby",
    "spyker",
    "subaru",
    "suzuki",
    "toyota",
    "triumph",
    "tvr",
    "vauxhall",
    "volkswagen",
    "volvo",
    "yamaha",
}
GT1_MAKES = dict(
    zip(
        "achlmnstdv",
        (
            "mazda",
            "chevrolet",
            "honda",
            "aston",
            "mitsubishi",
            "nissan",
            "subaru",
            "toyota",
            "dodge",
            "tvr",
        ),
        strict=True,
    )
)
# Trim and model-year tokens do not count as independent similarity evidence.
TRIM = {
    "type",
    "spec",
    "turbo",
    "coupe",
    "sedan",
    "racing",
    "race",
    "edition",
    "special",
    "model",
    "concept",
    "roadster",
    "gt",
    "sport",
    "sports",
    "rs",
    "r",
}
NAME_THRESHOLD = 0.38


def scalar(value):
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(value)
    )


def valid(field, value):
    if field == "gears":
        return (
            isinstance(value, list)
            and bool(value)
            and all(scalar(v) and v > 0 for v in value)
        )
    if not scalar(value):
        return False
    if field == "driven_axles":
        return value in (0, 1, 2)
    if field == "reverse_ratio":
        return value >= 0  # Zero is the documented absence of powered reverse.
    return value > 0


def reference_keys(row):
    basis = row.get("evidence", {})
    fields = {**basis.get("field_sources", {}), **row.get("field_sources", {})}
    kinds = {**basis.get("field_source_types", {}), **row.get("field_source_types", {})}
    return basis, fields, kinds


def factory_url(url):
    host = urlsplit(url).hostname or ""
    return any(
        host == root or host.endswith("." + root) for root in LEGACY_FACTORY_DOMAINS
    )


def references_for(row):
    basis, urls, kinds = reference_keys(row)
    identity = str(basis.get("match", "")) + " " + str(row.get("variant", ""))
    has_explicit_adjacent = bool(ADJACENT.search(identity))
    refs = tuple(url for url in row.get("references", []) if isinstance(url, str))
    legacy_heritage = (
        basis.get("match") in STRICT_MATCHES
        and row["source"] == "Nissan reference + estimates"
        and bool(refs)
        and all(
            urlsplit(url).netloc in {"www.nissan-global.com", "www.nissan.co.jp"}
            for url in refs
        )
    )
    legacy_chevrolet = (
        row["source"].startswith("Chevrolet")
        and "restoration kit" in row["source"]
        and bool(refs)
        and all(urlsplit(url).netloc == "www.gm.com" for url in refs)
    )
    legacy_factory = bool(
        row.get("variant")
        and row["source"].endswith(" reference")
        and refs
        and all(map(factory_url, refs))
    )
    epa = row.get("epa_test", {})
    for field in ABS_TOL:
        value = row.get(field)
        source_key = field
        if field == "driven_axles":
            source_key = (
                "driven_wheels" if "driven_wheels" in kinds else "front_drive_fraction"
            )
            value = row.get("front_drive_fraction")
            if value not in (0, 1):
                fitted = row.get("estimated", {}).get("front_drive_fraction")
                # The assembler emits this estimated split for the OEM AWD label.
                value = 2 if source_key == "driven_wheels" and fitted == 0.5 else None
        elif field == "gears" and "gear_ratios" in kinds:
            source_key = "gear_ratios"
        elif field == "gear_count" and "gears" in kinds and "gear_count" not in kinds:
            source_key = "gears"
        grade = kinds.get(source_key)
        field_receipt = urls.get(source_key)
        if grade in TYPE_PRIMARY:
            source = field_receipt.get("source_url") if isinstance(field_receipt, dict) else field_receipt
            proven = [source] if isinstance(source, str) else list(refs)
        elif legacy_heritage and field in LEGACY_HERITAGE_FIELDS:
            proven, grade = list(refs), "legacy_exact_nissan_heritage"
        elif legacy_chevrolet and field in LEGACY_CHEVROLET_FIELDS:
            proven, grade = list(refs), "legacy_chevrolet_restoration_dimension"
        elif legacy_factory and field in LEGACY_HERITAGE_FIELDS:
            proven, grade = list(refs), "legacy_unmixed_factory_reference"
        elif (
            field == "power_kw"
            and scalar(value)
            and scalar(epa.get("tested_rated_hp"))
            and abs(value - epa["tested_rated_hp"] * HP_KW) < 0.1
            and urlsplit(epa.get("source_url", "")).netloc == "www.epa.gov"
        ):
            proven, grade = [epa["source_url"]], "epa_reported_rated_power"
        else:
            proven = []
        if not valid(field, value):
            continue
        if not proven:
            yield (
                field,
                value,
                [],
                None,
                "secondary" if grade else "untyped_or_no_independent_field_source",
            )
            continue
        if any(
            urlsplit(url).scheme not in {"http", "https"}
            or DONOR_WORDS.search(urlsplit(url).netloc + urlsplit(url).path)
            for url in proven
        ):
            yield field, value, proven, grade, "potential_donor_source_overlap"
            continue
        if has_explicit_adjacent:
            yield field, value, proven, grade, "adjacent_or_representative_identity"
            continue
        note = " ".join(
            str(text) for text in (basis.get("identity_note", ""), row.get("notes", ""))
        )
        if field in {"power_rpm", "torque_rpm"}:
            role = field.removesuffix("_rpm")
            if basis.get(f"{field}_range") or re.search(
                rf"\b{role} (?:spans|ranges?)\b", note, re.IGNORECASE
            ):
                yield field, value, proven, grade, "published_operating_interval"
                continue
        used_donor_gearset = isinstance(field_receipt, dict) and field_receipt.get("identity_basis") == "donor_gearset"
        if used_donor_gearset or DONOR_SELECTION.search(note):
            yield field, value, proven, grade, "donor_informed_identity"
            continue
        yield field, value, proven, grade, "primary_point"


def published_bounds(row):
    basis, urls, grades = reference_keys(row)
    for field, bound_key, qualifier_key in (
        ("mass_kg", "chassis_mass_kg_lower_bound", "mass_qualifier"),
        ("power_kw", "power_kw_lower_bound", "power_qualifier"),
        ("torque_nm", None, "torque_qualifier"),
    ):
        if (
            bound_key
            and grades.get(bound_key) in TYPE_PRIMARY
            and scalar(basis.get(bound_key))
        ):
            yield field, basis[bound_key], ">=", urls.get(bound_key)
        qualifier = basis.get(qualifier_key)
        if (
            qualifier in {"greater_than", "at_least"}
            and scalar(basis.get(f"{field}_bound"))
            and row["source"] == "Nissan reference + estimates"
            and basis.get("match") in STRICT_MATCHES
        ):
            yield (
                field,
                basis[f"{field}_bound"],
                ">" if qualifier == "greater_than" else ">=",
                row["references"][0],
            )


def exact_donors(cars, gt, additional, mc3):
    native = {r["code"]: r for r in mc3["vehicles"]}
    result = {}
    for identifier, car in cars.items():
        stock = {**gt.get(identifier, {}), **additional.get(identifier, {})}
        origin = stock.get("source")
        flags = set()
        if origin and "peak estimates" in origin:
            flags |= {"power_kw", "power_rpm", "torque_nm", "torque_rpm"}
        if origin and "zero-speed torque estimate" in origin:
            flags |= {"torque_nm", "torque_rpm"}
        values = {
            k: stock.get(k)
            for k in ABS_TOL
            if k not in flags
            and not stock.get(k + "_estimated")
            and valid(k, stock.get(k))
        }
        drive = stock.get("front_drive_fraction")
        if scalar(drive) and 0 <= drive <= 1:
            values["driven_axles"] = drive if drive in (0, 1) else 2
        if car["game"] == "midnight-club-3-remix":
            r = native.get(car["code"].lower().removeprefix("mc3_"))
            if r:
                values.update(
                    mass_kg=r["mass_kg"],
                    power_kw=r["hp_base"] * HP_KW,
                    redline_rpm=r["max_rpm"],
                    gear_count=r["num_gears"],
                )
                origin = "MC3 stock game handling" if origin is None else origin
        result[identifier] = origin, values
    return result


def fallback(car, averages):
    length, width = car["length_m"], car["width_m"]
    category, name = car["class"].lower(), car["name"].lower()
    bike = category in {"bike", "chopper", "copbike"}
    if bike:
        label = "CHOPPER" if length > 2.35 else "SPORTBIKE"
    elif any(s in category for s in ("suv", "truck", "pickup")) or length > 5.25:
        label = "SUV"
    elif any(s in category for s in ("race", "lm", "gt", "exotic", "super")) or any(
        s in name
        for s in (
            "787b",
            "gtr",
            "gt40",
            "viper",
            "corvette",
            "vantage",
            "saleen",
            "ford gt",
        )
    ):
        label = "PERFORMANCE"
    elif "muscle" in category or any(
        s in name
        for s in (
            "cobra",
            "mustang",
            "camaro",
            "charger",
            "chevelle",
            "gto",
            "challenger",
        )
    ):
        label = "MUSCLE"
    elif "luxury" in category or "sedan" in category or length > 4.85:
        label = "LUXURY"
    else:
        label = "CULTURE"
    avg = averages[label]
    scale = min(1.35, max(0.75, length / 4.45))
    mass = (
        avg["mass_kg"]
        if bike
        else min(3800, max(850, avg["mass_kg"] * (0.72 + 0.28 * scale)))
    )
    mass = math.floor(mass * 10 + 0.5) / 10
    power = avg["hp_base"] * HP_KW
    rpm = max(avg["opt_rpm"], 1500)
    count = min(8, max(1, avg["num_gears"]))
    fields = {
        "length_m": length,
        "width_m": width,
        "wheelbase_m": length * 0.60,
        "mass_kg": mass,
        "power_kw": power,
        "power_rpm": rpm,
        "torque_nm": 1.12 * power * 30_000 / math.pi / rpm,
        "torque_rpm": 0.72 * rpm,
        "redline_rpm": 1.08 * rpm,
        "front_weight": 0.52,
        "driven_axles": 0,
        "gear_count": count,
        "gears": [3.5 * (0.80 / 3.5) ** (i / max(count - 1, 1)) for i in range(count)],
        "final_drive": 3.70,
        "reverse_ratio": 0.0 if bike else 3.5,
        "steering_lock_rad": 0.46,
    }
    if not bike:
        fields["rear_track_m"] = 0.86 * width
    return label, fields


def name_info(car):
    label = unicodedata.normalize("NFKD", car["name"]).casefold()
    label = re.sub(r"\b(?:19|20)\d{2}\b|['’]\d{2}\b", " ", label)
    label = re.sub(r"\b(?:r3[0-5]|r2\d|r34)(?=skyline\b)", " ", label)
    label = re.sub(r"\b([a-z]{1,4})-(?=\d)", r"\1", label)
    label = " ".join(re.findall(r"[a-z0-9]+", label))
    for alias, canonical in ALIASES:
        if label == alias or label.startswith(alias + " "):
            label = canonical + label[len(alias) :]
            break
    first, _, rest = label.partition(" ")
    maker = first if first in MAKES else None
    model = rest if maker else label
    if not maker and car["game"] == "ford-racing-2":
        maker = "ford"
    if not maker and car["game"] == "gran-turismo":
        maker = GT1_MAKES.get(car["code"].removeprefix("GT_SIMULATION__")[0].lower())
    if maker == "mazda" and model.startswith(("roadster", "miata", "mx5")):
        model = re.sub(r"^(roadster|miata|mx5)", "mx5", model)
    if maker == "nissan" and re.search(
        r"\b(?:fairlady\s*z|[234][0-9]{2}z[x]?)\b", model
    ):
        model = re.sub(r"\b(?:fairlady\s*z|[234][0-9]{2}z[x]?)\b", "zseries", model)
    # Group across brands by model anchor as an extra holdout for renamed or
    # uncertain catalog entries.
    tokens = tuple(t for t in model.split() if not t.isdigit() and t not in TRIM)
    anchor = tokens[0] if tokens else ""
    if len(tokens) > 1 and re.fullmatch(r"(?:[rs]\d{2}|s1[345]|fd\d?s?)", anchor):
        anchor = tokens[1] if tokens[1] in {"skyline", "silvia", "rx"} else anchor
    family = (maker or "unknown", anchor or model)
    return maker, family, model, frozenset(tokens)


def similarity(left, right, minimum):
    x, y = left[3], right[3]
    shared = len(x & y)
    token_score = 0.4 * (shared / max(len(x) + len(y) - shared, 1))
    left_model, right_model = left[2], right[2]
    total = len(left_model) + len(right_model)
    # Both bounds can reject a candidate without computing matching blocks.
    length_bound = 2.0 * min(len(left_model), len(right_model)) / total if total else 1.0
    if 0.6 * length_bound + token_score < minimum:
        return 0.0
    matcher = SequenceMatcher(None, left_model, right_model, autojunk=False)
    if 0.6 * matcher.quick_ratio() + token_score < minimum:
        return 0.0
    return 0.6 * matcher.ratio() + token_score


def nearest(identifier, cars, names, donor):
    target = cars[identifier]
    name = names[identifier]
    eligible = []
    top = NAME_THRESHOLD
    for candidate, (_, values) in donor.items():
        other = names[candidate]
        if (
            not values
            or cars[candidate]["game"] == target["game"]
            or other[1] == name[1]
            or other[1][1] == name[1][1]
            or other[2] == name[2]
            or name[0] is not None
            and other[0] is not None
            and name[0] != other[0]
        ):
            continue
        # Models with unrelated years/roles may share brief names. Require at
        # least one actual model token or a character-similarity gate.
        score = similarity(name, other, max(NAME_THRESHOLD, top - 1e-12))
        if score >= NAME_THRESHOLD:
            eligible.append((score, candidate))
            top = max(top, score)
    if not eligible:
        return "no_cross_game_cross_family_name_candidate", {}, []
    peers = sorted(c for score, c in eligible if abs(score - top) < 1e-12)
    fields = {}
    for field in ABS_TOL:
        vals = [donor[c][1].get(field) for c in peers]
        if vals[0] is not None and all(v == vals[0] for v in vals):
            fields[field] = vals[0]
    return f"{top:.6f}", fields, peers


def evaluate(field, ref, prediction):
    if prediction is None:
        return None
    if field == "driven_axles":
        return {"absolute": int(prediction != ref), "relative": None}
    if isinstance(ref, list):
        if len(ref) != len(prediction):
            return {"shape_mismatch": True}
        errors = [actual - known for actual, known in zip(prediction, ref, strict=True)]
        return {
            "absolute": max(map(abs, errors)),
            "relative": max(abs(e) / r for e, r in zip(errors, ref, strict=True)),
        }
    signed = prediction - ref
    return {
        "signed": signed,
        "absolute": abs(signed),
        "relative": abs(signed / ref) if ref != 0 else None,
    }


def canonical_reference(url):
    parts = urlsplit(url)
    return (parts.netloc.casefold(), parts.path.rstrip("/"), parts.query)


def report_group(rows, method, field):
    scores = [r["errors"][method] for r in rows]
    numbers = [v for v in scores if v is not None and "absolute" in v]
    count_ok = sum(v is not None for v in scores)
    result = {
        "n": len(rows),
        "predicted": count_ok,
        "abstain": len(rows) - count_ok,
        "shape_mismatch": count_ok - len(numbers),
        "coverage": round(count_ok / len(rows), 6),
    }

    def tolerance_counts(metric, levels):
        return {
            str(level): sum(
                v.get(metric) is not None and v[metric] <= level + 1e-12
                for v in numbers
            )
            for level in levels
        }

    result["absolute_hits"] = tolerance_counts("absolute", ABS_TOL[field])
    result["absolute_precision_predicted"] = {
        level: round(hits / count_ok, 6) if count_ok else None
        for level, hits in result["absolute_hits"].items()
    }
    result["absolute_hit_rate_all"] = {
        level: round(hits / len(rows), 6)
        for level, hits in result["absolute_hits"].items()
    }
    result["relative_hits"] = tolerance_counts("relative", REL_TOL)
    result["relative_error_eligible"] = sum(
        v.get("relative") is not None for v in numbers
    )
    if numbers:
        absolute = sorted(v["absolute"] for v in numbers)
        signed = [v["signed"] for v in numbers if "signed" in v]
        result.update(
            mae=round(mean(absolute), 8),
            median_abs=round(median(absolute), 8),
            p90_abs=round(absolute[math.ceil(0.90 * len(absolute)) - 1], 8),
            signed_bias=round(mean(signed), 8) if signed else None,
        )
    # Weight reference clusters, not duplicate game assets, equally. Keep every
    # physically different prediction visible inside its independent cluster.
    clusters = defaultdict(dict)
    for row in rows:
        key = (
            row["family"],
            tuple(sorted(canonical_reference(u) for u in row["urls"])),
            json.dumps(row["reference"]),
        )
        clusters[key][json.dumps(row["predictions"][method])] = row["errors"][method]
    result["reference_clusters"] = len(clusters)
    result["distinct_reference_and_prediction_pairs"] = sum(map(len, clusters.values()))
    result["duplicate_reference_prediction_rows"] = len(rows) - sum(
        map(len, clusters.values())
    )
    result["cluster_weighted_absolute_rate_all"] = {
        str(level): round(
            mean(
                sum(
                    v is not None and v.get("absolute", math.inf) <= level + 1e-12
                    for v in vals.values()
                )
                / len(vals)
                for vals in clusters.values()
            ),
            6,
        )
        for level in ABS_TOL[field]
    }
    return result


def compact_case(row):
    return {
        k: row[k]
        for k in (
            "id",
            "name",
            "game",
            "family",
            "reference",
            "urls",
            "provenance",
            "predictions",
            "errors",
            "class_group",
            "donor_source",
            "nearest_score_or_status",
            "nearest_ids",
            "nearest_names",
        )
    }


def field_summary(rows, field):
    metrics = {method: report_group(rows, method, field) for method in METHODS}
    paired = {}
    for method in METHODS[1:]:
        shared = [
            r
            for r in rows
            if r["errors"][method] is not None and r["errors"][METHODS[0]] is not None
        ]
        if shared:
            paired[method] = {
                candidate: report_group(shared, candidate, field)
                for candidate in (METHODS[0], method)
            }
    sample = sorted(
        rows, key=lambda row: hashlib.sha256(row["id"].encode()).hexdigest()
    )[:3]
    extremes = {}
    for method in METHODS:
        numeric = [
            row
            for row in rows
            if row["errors"][method] and "absolute" in row["errors"][method]
        ]
        if numeric:
            extremes[method] = compact_case(
                max(numeric, key=lambda row: row["errors"][method]["absolute"])
            )
    common = [row for row in rows if all(row["errors"][m] is not None for m in METHODS)]
    return {
        "metrics": metrics,
        "same_support_vs_class": paired,
        "common_support_all_methods": {
            method: report_group(common, method, field) for method in METHODS
        }
        if common
        else {},
        "sample": [compact_case(row) for row in sample],
        "largest_numeric_error": extremes,
    }


def benchmark(root):
    raw = [(root / path).read_bytes() for path in FILES]
    catalog, published, gt, additional, mc3 = map(json.loads, raw)
    cars = {car["id"]: car for car in catalog["cars"]}
    if (
        len(cars) != len(catalog["cars"])
        or (published.keys() | gt.keys() | additional.keys()) - cars.keys()
    ):
        raise ValueError("Catalog and source IDs do not agree")
    donor = exact_donors(cars, gt, additional, mc3)
    names = {identifier: name_info(car) for identifier, car in cars.items()}
    neighbors_by_id = {
        identifier: nearest(identifier, cars, names, donor) for identifier in cars
    }
    points = defaultdict(list)
    counts = Counter()
    sources = Counter()
    tested = set()
    bounds = []
    donor_informed = defaultdict(list)
    for identifier, row in sorted(published.items()):
        car = cars[identifier]
        eligible = []
        for field, value, urls, kind, status in references_for(row):
            counts[status] += 1
            if status in {"primary_point", "donor_informed_identity"}:
                eligible.append((field, value, urls, kind, status))
        counts["profile_specific_estimates_excluded"] += sum(
            valid(field, value)
            for field, value in row.get("estimated", {}).items()
            if field in ABS_TOL
        )
        row_bounds = list(published_bounds(row))
        if not (eligible or row_bounds):
            continue
        class_group, baseline = fallback(car, mc3["class_defaults"])
        donor_source, exact = donor[identifier]
        name_status, neighbors, candidate_ids = neighbors_by_id[identifier]
        predict = dict(zip(METHODS, (baseline, exact, neighbors), strict=True))
        details = {
            "id": identifier,
            "name": car["name"],
            "game": car["game"],
            "family": names[identifier][1],
            "class_group": class_group,
            "donor_source": donor_source,
            "nearest_score_or_status": name_status,
            "nearest_ids": candidate_ids,
            "nearest_names": [cars[candidate]["name"] for candidate in candidate_ids],
        }
        for field, value, urls, kind, status in eligible:
            output = donor_informed if status == "donor_informed_identity" else points
            if status == "primary_point":
                tested.add(identifier)
                sources[kind] += 1
            predictions = {
                method: fields.get(field) for method, fields in predict.items()
            }
            errors = {
                method: evaluate(field, value, candidate)
                for method, candidate in predictions.items()
            }
            output[field].append(
                {
                    **details,
                    "reference": value,
                    "urls": urls,
                    "provenance": kind,
                    "predictions": predictions,
                    "errors": errors,
                }
            )
        for field, value, op, url in row_bounds:
            predictions = {
                method: fields.get(field) for method, fields in predict.items()
            }
            below = {
                method: None if p is None else p < value or (op == ">" and p == value)
                for method, p in predictions.items()
            }
            bounds.append(
                {
                    **details,
                    "field": field,
                    "bound": value,
                    "operator": op,
                    "url": url,
                    "predictions": predictions,
                    "violates_bound": below,
                }
            )

    summary = {}
    for field, rows in sorted(points.items()):
        by_game = defaultdict(list)
        for row in rows:
            by_game[row["game"]].append(row)
        summary[field] = field_summary(rows, field)
        summary[field]["by_game"] = {
            game: {method: report_group(r, method, field) for method in METHODS}
            for game, r in sorted(by_game.items())
        }

    roster = {
        "class_fallback": Counter(),
        "exact_donor_id": Counter(),
        "held_out_name_neighbor": Counter(),
    }
    for identifier, car in cars.items():
        roster["class_fallback"].update(fallback(car, mc3["class_defaults"])[1].keys())
        roster["exact_donor_id"].update(donor[identifier][1].keys())
        roster["held_out_name_neighbor"].update(neighbors_by_id[identifier][1].keys())

    bound_summary = {
        method: {
            "predicted": sum(
                row["violates_bound"][method] is not None for row in bounds
            ),
            "violations": sum(row["violates_bound"][method] is True for row in bounds),
            "abstain": sum(row["violates_bound"][method] is None for row in bounds),
        }
        for method in METHODS
    }
    return {
        "schema": 1,
        "meaning": (
            "Agreement with independent published points for the selected configuration. "
            "This is neither ground truth for each asset nor a validation of simulated driving behavior."
        ),
        "input_sha256": {
            p: hashlib.sha256(b).hexdigest() for p, b in zip(FILES, raw, strict=True)
        },
        "catalog_entries": len(cars),
        "published_profile_entries": len(published),
        "primary_point_vehicle_ids": len(tested),
        "primary_point_pairs": sum(map(len, points.values())),
        "test_vehicles_by_game": dict(
            Counter(cars[identifier]["game"] for identifier in sorted(tested))
        ),
        "reference_field_filter_counts": dict(sorted(counts.items())),
        "primary_field_provenance_counts": dict(sorted(sources.items())),
        "absolute_tolerances_si": ABS_TOL,
        "relative_tolerances": REL_TOL,
        "categorical_fields": {
            "driven_axles": {
                "0": "rear drive",
                "1": "front drive",
                "2": "all-wheel drive",
            }
        },
        "method_notes": {
            "class_fallback": (
                "Production geometric/class defaults with the exact per-car donor and published "
                "overlays withheld. Length and visible width come from donor-render mesh bounds "
                "rather than a real body-width determination. Fixed MC3 class averages can reflect "
                "the MC3 target population, and the game horsepower scale can greatly exceed physical ratings."
            ),
            "exact_donor_id": (
                "Same-catalog-ID stock game fields and separately labeled render-derived wheelbase. "
                "Excluded inferred engine-map peaks. The categorical axle metric uses AWD status "
                "rather than an estimated torque split. No OEM overlay."
            ),
            "held_out_name_neighbor": (
                "No fit to the reference data. Per target, exclude the whole native game and "
                "any row sharing either normalized model label or leading family token. "
                "Enforce maker agreement when both are known. Name similarity is 60% "
                "character sequence and 40% model-token Jaccard. Take the closest "
                f"remaining row at score >= {NAME_THRESHOLD}. Equal top-score duplicates transfer a "
                "field only when all values agree."
            ),
            "reference_filters": (
                "Field-level primary provenance and documented bolt-on legacy source groups. "
                "Reject explicit adjacent and representative identity labels, potential "
                "donor-derived URL hosts, secondary fields, midpoint/RPM ranges and estimated "
                "profile layers. Row-level reference lists used with explicit per-field primary "
                "types when no individual URL is recorded. Historical power basis, tax/curb "
                "mass conventions, and race configurations can still differ. Documented donor-assisted "
                "variant selections appear separately. Unreported selection dependencies remain possible. "
                "Independent transcription paths can reproduce the same underlying manufacturer figures."
            ),
            "denominators": (
                "Each identified vehicle-field value is one point. Count abstentions separately. "
                "Tolerance hit counts use n as the total opportunity count and predicted as the "
                "conditional denominator. Gear vectors with different lengths miss all tolerances. "
                "Relative error is unavailable when the reference is zero. Same-support tables compare "
                "both methods on exactly the cases where both produced predictions."
            ),
            "duplicates": (
                "A secondary tolerance rate weights normalized family, source document URL and "
                "identical reference value clusters equally. Identical predictions within a reference "
                "cluster appear once in the weighted calculation. Correlated assets stay visible "
                "in raw counts. Lexical model-family inference is intentionally conservative but "
                "cannot identify every badge-engineered sibling."
            ),
        },
        "catalog_prediction_coverage_without_reference_accuracy": roster,
        "point_fields": summary,
        "donor_informed_identity_sensitivity": {
            field: field_summary(rows, field)
            for field, rows in sorted(donor_informed.items())
        },
        "lower_bound_summary": bound_summary,
        "lower_bound_checks": bounds,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root", type=Path, default=ROOT, help="checkout containing the source assets"
    )
    parser.add_argument(
        "--output", type=Path, default=ROOT / "evidence/vehicle-source-comparison.json"
    )
    args = parser.parse_args()
    args.output.write_text(
        json.dumps(benchmark(args.root), indent=2, sort_keys=True, allow_nan=False)
        + "\n"
    )

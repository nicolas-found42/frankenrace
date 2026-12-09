"""Bounded comparison of Dutch registrations and EC passenger type approval."""
import argparse
from collections import Counter
from datetime import date
import hashlib
import json
from pathlib import Path
from statistics import mean
import re
import time
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = ROOT / "evidence/vehicle-sources/rdw"
FAMILIES = {
    "m3": ("bmw", r"\bM3\b"),
    "z4": ("bmw", r"\bZ4\b"),
    "focus": ("ford", r"\bFOCUS\b"),
    "s2000": ("honda", r"\bS2000\b"),
    "rx8": ("mazda", r"\bRX[- ]?8\b"),
    "350z": ("nissan", r"\b350[- ]?Z\b"),
}
DIMS = ("lengte", "breedte", "wielbasis")
FIELDS = dict(zip(DIMS, ("length_m", "width_m", "wheelbase_m"), strict=True))
# Cross-reference codes, with no tested dimensions or weights in the selection.
# Each constraint is (approval root, inclusive extensions, variant, version).
# Global engine and drivetrain compatibility is not inferred from these geometry cohorts.
CONTROLS = {
    "gt4_fdeu0005": ("focus", [("e11*2001/116*0194", 0, 0, "HMDA1", "5TDHMX")]),
    "gt4_fdeu0007": ("focus", [
        ("e13*98/14*0081", 0, 3, "ALDA1", "5SHGMM"),
        ("e13*98/14*0082", 0, 3, "ALDA1", "5SHGMJ"),
    ]),
    "gt4_niss0004": ("350z", [("e1*2001/116*0235", 0, 3, "A", "A01")]),
    "gt4_bmw_0010": ("m3", [
        ("e1*98/14*0150", 0, 3, "BL91", "00"),
        ("e1*98/14*0150", 4, 4, "BL91", "01"),
        ("e1*2001/116*0150", 5, 6, "BL91", "01"),
    ]),
    "gt4_bmw_0011": ("m3", [
        ("e1*2001/116*0150", 5, 5, "BL95", "01"),
        ("e1*2001/116*0150", 5, 5, "BL95", "02"),
    ]),
}


def load(path):
    return json.loads(path.read_bytes())


def read_pinned(source, cache, fetch):
    path = cache / (source["name"] + ".response.json")
    if fetch and not path.exists():
        time.sleep(0.6)
        request = Request(source["url"], headers={"User-Agent": "Frankenrace bounded approval study"})
        with urlopen(request, timeout=100) as response:
            path.write_bytes(response.read())
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != source["sha256"]:
        raise ValueError(f"Unrecognized snapshot for {source['name']}. Public data can change.")
    return json.loads(data)


def dimensions(row, divisors, exact):
    out = {}
    for dim, divisor in zip(DIMS, divisors, strict=True):
        if exact:
            interval = bounds(row, dim)
            if interval and interval[0] == interval[1]:
                out[FIELDS[dim]] = interval[0] / divisor
        elif int(row.get(dim) or 0) > 0:
            out[FIELDS[dim]] = int(row[dim]) / divisor
    return out


def bounds(row, stem):
    low = int(row.get(stem + "ondergrens") or 0)
    high = int(row.get(stem + "bovengrens") or 0)
    return (low, high) if 0 < low <= high else None


def approval_key(row, registered=False):
    variant, version = ("variant", "uitvoering") if registered else ("codevarianttgk", "codeuitvoeringtgk")
    key = tuple(row.get(field, "").strip().upper() for field in ("typegoedkeuringsnummer", variant, version))
    return key if all(key) and re.fullmatch(r"E\d+\*[^*]+\*\d+\*\d{2}", key[0]) else None


def eligible_approval(row, constraints, model_year):
    key = approval_key(row)
    if not key or row.get("voertuigcategorie") != "M1":
        return False
    approval, variant, version = key
    prefix, extension = approval.rsplit("*", 1)
    started = row.get("begindatumrevisieuitvoering")
    if not started or date.fromisoformat(started[:10]) > date(model_year, 12, 31):
        return False
    return any((prefix, variant, version) == (root.upper(), var, ver) and lo <= int(extension) <= hi
               for root, lo, hi, var, ver in constraints)


def single_points(rows):
    if not rows:
        return {}
    result = dimensions(rows[0], (1000,) * 3, exact=True)
    for row in rows[1:]:
        values = dimensions(row, (1000,) * 3, exact=True)
        result = {key: value for key, value in result.items() if values.get(key) == value}
    return result


def mass_intervals(rows):
    return sorted({pair for row in rows if (pair := bounds(row, "massarijklaar"))})


def mode(counter):
    ranked = counter.most_common(2)
    if ranked and (len(ranked) == 1 or ranked[0][1] > ranked[1][1]):
        return ranked[0][0]
    return None


def registration_modes(rows):
    values = {field: Counter() for field in FIELDS.values()}
    for row in rows:
        for key, value in dimensions(row, (100,) * 3, exact=False).items():
            values[key][value] += int(row["registrations"])
    return {key: selected for key, counter in values.items() if (selected := mode(counter)) is not None}


def family_candidates(catalog):
    result = {family: [] for family in FAMILIES}
    for car in catalog:
        for family, (_, pattern) in FAMILIES.items():
            if re.search(pattern, car["name"], re.IGNORECASE):
                result[family].append(car["id"])
    return result


def absolute_errors(guesses, ref):
    return {key: round(1000 * abs(value - ref[key]), 4) for key, value in guesses.items() if key in ref}


def extra_swiss_controls(raw, approvals, catalog, authored, bulk):
    """Probe other already-qualified catalog grades using exact stated codes only."""
    projection = load(ROOT / "evidence/vehicle-sources/registry/projection.json")
    result = {}
    for car_id, entry in projection["qualified_european_approval_families"].items():
        if car_id.rsplit("/", 1)[-1] in CONTROLS:
            continue
        constraints = []
        for swiss_key in entry["approval_keys"]:
            code, revision = swiss_key.split(":")
            record = next(row for row in raw["swiss-" + code]
                          if row["languageCode"] == "de" and str(row["versionNo"]) == revision)
            root = (record.get("typeApprovalNumber") or "").replace("70/156-", "")
            variant = (record.get("variant") or "").strip()
            version = (record.get("version") or "").strip()
            lo, hi = record.get("typeApprovalNumberExtFrom"), record.get("typeApprovalNumberExtTo")
            if not (root and lo and hi and re.fullmatch(r"[A-Z0-9]+", variant)):
                continue
            if not re.fullmatch(r"\d{2}(?:, -/\d{2})?(?:\s+\([A-Za-z.]+\))?", version):
                continue
            for number in re.findall(r"\d{2}", version):
                constraints.append((root, int(lo), int(hi), variant, number))
        if not constraints or len({(c[0], c[3]) for c in constraints}) != 1:
            result[car_id] = {"status": "missing exact comparable variant/version constraints"}
            continue
        rows = [row for row in approvals if eligible_approval(row, constraints, int(catalog[car_id]["year"]))]
        if not rows:
            result[car_id] = {"status": "no Dutch row for exact codes by model year", "constraints": constraints}
            continue
        current = bulk.get(car_id, {}) | authored.get(car_id, {})
        ref = {field: current[field] for field in FIELDS.values() if field in current}
        geometry = single_points(rows)
        result[car_id] = {
            "status": "exact comparable version",
            "keys": sorted({approval_key(row) for row in rows}),
            "ref_m": ref,
            "tgk_exact_m": geometry,
            "tgk_absolute_errors_mm": absolute_errors(geometry, ref),
            "tgk_running_order_kg": mass_intervals(rows),
            "point_fields_absent_from_profiles": sorted(geometry.keys() - ref.keys()),
        }
    return result


def geometry_scores(cases):
    methods = ("family", "linked", "tgk")
    all_points = {method: [] for method in methods}
    shared_points = {method: [] for method in methods}
    for case in cases.values():
        errors = {method: case[method + "_absolute_errors_mm"] for method in methods}
        common = set.intersection(*(set(values) for values in errors.values()))
        for method, values in errors.items():
            all_points[method].extend(values.values())
            shared_points[method].extend(values[key] for key in sorted(common))
    rows = {}
    for cohort, points in (("all_available", all_points), ("shared", shared_points)):
        rows[cohort] = {method: {"n": len(values), "mae_mm": round(mean(values), 6) if values else None}
                        for method, values in points.items()}
    return rows


def evaluate(raw):
    catalog = load(ROOT / "assets/cars/catalog.json")["cars"]
    by_id = {item["id"]: item for item in catalog}
    authored = load(ROOT / "assets/vehicle_specs.json")
    bulk = load(ROOT / "assets/bulk_vehicle_specs.json")
    families = family_candidates(catalog)
    registrations = {family: [row for row in raw[make + "-registrations"]
                              if re.search(pattern, row["handelsbenaming"], re.IGNORECASE)]
                     for family, (make, pattern) in FAMILIES.items()}
    approvals = [row for name, rows in raw.items() if name.startswith(("tgk-", "approval-")) or name.endswith("-approvals")
                 for row in rows]
    full_keys = {approval_key(row) for row in approvals}
    full_keys.discard(None)
    cases = {}
    for id_tail, (family, constraints) in CONTROLS.items():
        car_id = "gran-turismo-4/" + id_tail
        rows = [row for row in approvals if eligible_approval(row, constraints, int(by_id[car_id]["year"]))]
        keys = {approval_key(row) for row in rows}
        linked = [row for row in registrations[family] if approval_key(row, registered=True) in keys]
        geometry = single_points(rows)
        current = bulk.get(car_id, {}) | authored.get(car_id, {})
        ref = {f: current[f] for f in FIELDS.values() if f in current}
        baseline = registration_modes(registrations[family])
        linked_modes = registration_modes(linked)
        cases[car_id] = {
            "keys": sorted(keys), "ref_m": ref,
            "tgk_exact_m": geometry, "tgk_absolute_errors_mm": absolute_errors(geometry, ref),
            "tgk_non_point_mm": {field: sorted({pair for row in rows if (pair := bounds(row, dim)) and pair[0] != pair[1]})
                                 for dim, field in FIELDS.items()},
            "family_registration_m": baseline, "family_absolute_errors_mm": absolute_errors(baseline, ref),
            "linked_registration_m": linked_modes, "linked_absolute_errors_mm": absolute_errors(linked_modes, ref),
            "linked_registration_count": sum(int(row["registrations"]) for row in linked),
            "tgk_running_order_kg": mass_intervals(rows),
            "linked_registered_kg_pairs": sorted({(int(row["massa_ledig_voertuig"]), int(row["massa_rijklaar"]))
                                                   for row in linked
                                                   if row.get("massa_ledig_voertuig") and row.get("massa_rijklaar")}),
        }
    return {
        "catalog_size": len(catalog), "family_candidates": families,
        "family_counts": {family: {"groups": len(rows), "registrations": sum(int(r["registrations"]) for r in rows),
                                   "full_approval_key_join": sum(int(r["registrations"]) for r in rows
                                                                 if approval_key(r, registered=True) in full_keys)}
                          for family, rows in registrations.items()},
        "cases": cases,
        "scores": geometry_scores(cases),
        "additional_swiss_controls": extra_swiss_controls(raw, approvals, by_id, authored, bulk),
        "accepted_runtime_fields": {},
    }


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--cache", type=Path, required=True)
    cli.add_argument("--fetch", action="store_true")
    args = cli.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    sources = load(EVIDENCE / "queries.json")
    raw = {entry["name"]: read_pinned(entry, args.cache, args.fetch) for entry in sources}
    print(json.dumps(evaluate(raw), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

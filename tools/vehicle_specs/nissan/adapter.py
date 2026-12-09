#!/usr/bin/env python3
"""Build Nissan Heritage geometry evidence and missing-field candidates offline."""

import argparse
import json
import re
import unicodedata
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
EVIDENCE = REPO / "evidence/vehicle-sources/nissan"
CHASSIS = r"(?:[A-Z]{0,5}\d{2,3}(?:[A-Z]|-\d)?|[A-Z]{2,5}\d{2,3}[A-Z]?[-/]\d)"
PAREN_CHASSIS = re.compile(rf"\(({CHASSIS})\)", re.IGNORECASE)
TITLE_YEAR = re.compile(r"(?<![A-Za-z0-9])['’]\d{2}(?![A-Za-z0-9])")
COMPETITION = re.compile(r"\b(?:race|racing|rally|jg(tc)?|pace\s*car|cup\s*car|group\s*[abc]|r[38]\d[\dcp]+)\b", re.IGNORECASE)
PROTOTYPE = re.compile(r"\b(?:concept|prototype|edition|option wheel)\b", re.IGNORECASE)
METRIC = r"(\d+(?:\.\d+)?)"
SOURCES = ("length_mm", "width_mm", "wheelbase_mm", "mass_kg", "power_kw", "power_rpm", "torque_nm", "torque_rpm", "front_track_mm", "rear_track_mm")
TOLERANCE = {"length_mm": 25, "width_mm": 20, "wheelbase_mm": 10, "mass_kg": 15, "power_kw": 2, "power_rpm": 100, "torque_nm": 5, "torque_rpm": 100, "front_track_mm": 10, "rear_track_mm": 10}


def save(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False, sort_keys=True) + "\n")


def parse_title(text):
    # Only move leading or parenthesized type codes. Never discard race,
    # market, livery, body, equipment, or trim words to promote an identity.
    text = TITLE_YEAR.sub(" ", text)
    codes = {item.upper() for item in PAREN_CHASSIS.findall(text)}
    text = PAREN_CHASSIS.sub(" ", text)
    match = re.match(r"^(R\d\d|S\d\d)\s*(?=SKYLINE|SILVIA)", text.strip(), re.IGNORECASE)
    if match:
        codes.add(match[0].strip().upper())
        text = text.strip()[match.end():]
    text = re.sub(r"^\s*NISSAN\b", "", text, flags=re.IGNORECASE)
    # Preserve '#' as a model character on Nissan March grades.
    ascii_text = unicodedata.normalize("NFKD", text.replace("#", " sharp "))
    folded = "".join(c for c in ascii_text.casefold() if not unicodedata.combining(c))
    key = re.sub("[^a-z0-9]", "", folded)
    return key, sorted(codes)


def eligible(car):
    return (
        bool(re.match(r"^(?:Nissan|Nismo|Datsun)\b", car["name"], re.IGNORECASE))
        or bool(re.match(r"^(?:GT4_(?:NISS|NISM)|GT_SIMULATION_+N)", car["code"], re.IGNORECASE))
        or bool(re.fullmatch(r"MC(?:3|LA)_VP_(?:NSN_)?(?:350Z|SKYLINE)_\d{2}", car["code"], re.IGNORECASE))
    )


def title_status(car, exhibit, codes):
    if car.get("year") != exhibit["year"]:
        return "year_mismatch"
    if exhibit.get("identity_conflict") or exhibit.get("capture_error"):
        return "source_identity_conflict"
    source_type = exhibit["type_code"].upper()
    if codes and not all(source_type == code or source_type.endswith(code) for code in codes):
        return "type_code_mismatch"
    game_competition = bool(COMPETITION.search(car["name"])) or bool(
        re.match(r"GT_SIMULATION_+N[0-9A-Z_]*R$", car["code"], re.IGNORECASE)
    )
    if game_competition != exhibit["competition"] or (not game_competition and exhibit["race_spec_signal"]):
        return "competition_status_mismatch"
    if bool(PROTOTYPE.search(car["name"])) != exhibit["prototype"]:
        return "prototype_or_equipment_mismatch"
    return "exact"


def native_report(profile, exhibit):
    native = {field: profile.get(field) for field in SOURCES}
    for name in ("length", "width", "wheelbase", "front_track", "rear_track"):
        if (value := profile.get(name + "_m")) is not None:
            native[name + "_mm"] = round(value * 1000, 6)
    residuals = {
        field: round(value - native[field], 6)
        for field, value in exhibit.get("values", {}).items()
        if native.get(field) is not None
    }
    return {
        "residuals_oem_minus_game": residuals,
        "within_tolerance": {key: abs(error) <= TOLERANCE[key] for key, error in residuals.items()},
    }


def benchmark(catalog, exhibits, native):
    by_key = defaultdict(list)
    for serial, row in exhibits.items():
        key, _ = parse_title(row["title"])
        if key:
            by_key[key].append((serial, row))
    outcomes = {}
    for car in filter(eligible, catalog):
        key, codes = parse_title(car["name"])
        statuses = {serial: title_status(car, row, codes) for serial, row in by_key.get(key, [])}
        accepted = [serial for serial, status in statuses.items() if status == "exact"]
        result = {
            "name": car["name"],
            "game_year": car.get("year"),
            "type_constraints": codes,
            "candidates": statuses,
            "name_only_choice": next(iter(sorted(statuses, key=int)), None),
            "name_year_only_choice": next(iter(sorted(
                (serial for serial, status in statuses.items() if status != "year_mismatch"),
                key=int,
            )), None),
        }
        if not car.get("year"):
            result["abstention"] = "game_year_missing"
        elif "source_identity_conflict" in statuses.values():
            result["abstention"] = "source_identity_conflict"
        elif len(accepted) == 1:
            serial = accepted[0]
            exhibit = exhibits[serial]
            checks = native_report(native.get(car["id"], {}), exhibit)
            result.update(collection_id=serial, native_control=checks)
            geometry = ("length_mm", "width_mm", "wheelbase_mm")
            result["geometry_pass"] = all(checks["within_tolerance"].get(field) for field in geometry)
            result["production_geometry_candidate"] = result["geometry_pass"] and not (
                exhibit["competition"] or exhibit["prototype"] or exhibit["race_spec_signal"]
            )
            result["physical_candidate_fields"] = (
                [field for field in geometry if field in exhibit["values"]]
                if result["production_geometry_candidate"] else []
            )
        elif len(accepted) > 1:
            result["abstention"] = "multiple_exact_candidates"
            exact_exhibits = [exhibits[serial] for serial in accepted]
            geometry = ("length_mm", "width_mm", "wheelbase_mm")
            representative = exact_exhibits[0]
            complete_search = "source_identity_conflict" not in statuses.values()
            agreed_fields = all(
                representative["values"].get(field) is not None
                and all(row["values"].get(field) == representative["values"][field] for row in exact_exhibits)
                for field in geometry
            )
            production_bodies = all(
                not (row["competition"] or row["prototype"] or row["race_spec_signal"])
                for row in exact_exhibits
            )
            same_type = all(row["type_code"] == representative["type_code"] for row in exact_exhibits)
            if complete_search and agreed_fields and same_type and production_bodies:
                controls = native_report(native.get(car["id"], {}), representative)
                if all(controls["within_tolerance"].get(field) for field in geometry):
                    result["geometry_consensus_ids"] = accepted
                    result["geometry_consensus_native_control"] = {
                        key: {field: check[field] for field in geometry}
                        for key, check in controls.items()
                    }
        else:
            result["abstention"] = "no_exact_candidate"
        outcomes[car["id"]] = result
    return outcomes



GEOMETRY = ("length_m", "width_m", "wheelbase_m")
TRACK = ("front_track_m", "rear_track_m")


def geometry_candidates(exhibits, outcomes, native):
    candidates = {}
    for car, result in outcomes.items():
        if result.get("production_geometry_candidate"):
            serials = [result["collection_id"]]
        elif consensus := result.get("geometry_consensus_ids"):
            serials = consensus
        else:
            continue
        row = exhibits[serials[0]]
        fields = list(GEOMETRY)
        native_fields = native_report(native.get(car, {}), row)["within_tolerance"]
        for track in TRACK:
            mm = track.removesuffix("_m") + "_mm"
            if native_fields.get(mm) and all(
                exhibits[serial]["values"].get(mm) == row["values"][mm] for serial in serials
            ):
                fields.append(track)
        candidates[car] = {
            "source": "Nissan Heritage Collection",
            "references": [exhibits[serial]["url"] for serial in serials],
            "field_sources": {field: ", ".join(serials) for field in fields},
            **{field: row["values"][field.removesuffix("_m") + "_mm"] / 1000 for field in fields},
        }
    return candidates


def missing_fields(candidates, published):
    """Earlier independently sourced values have field-level priority."""
    accepted = {}
    for car, row in candidates.items():
        prior = published.get(car, {})
        nested = [prior.get("values", {}), prior.get("estimated", {})]
        fields = {
            field: row[field] for field in row["field_sources"]
            if prior.get(field) is None and all(
                not isinstance(layer, dict) or layer.get(field) is None
                for layer in nested
            )
        }
        if fields:
            accepted[car] = {
                "source": row["source"],
                "references": row["references"],
                "field_sources": {field: row["field_sources"][field] for field in fields},
                **fields,
            }
    return accepted


def load(path):
    return json.loads(path.read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=EVIDENCE / "archive-projection.json")
    parser.add_argument("--catalog", type=Path, default=REPO / "assets/cars/catalog.json")
    parser.add_argument("--native", type=Path, default=REPO / "assets/gt_stock.json")
    parser.add_argument("--published", type=Path, default=REPO / "assets/vehicle_specs.json")
    parser.add_argument("--output", type=Path, default=EVIDENCE)
    args = parser.parse_args()
    exhibits = load(args.source)["exhibits"]
    native = load(args.native)
    outcomes = benchmark(load(args.catalog)["cars"], exhibits, native)
    candidates = geometry_candidates(exhibits, outcomes, native)
    accepted = missing_fields(candidates, load(args.published))
    args.output.mkdir(parents=True, exist_ok=True)
    save(args.output / "decisions.json", outcomes)
    save(args.output / "corroborated-geometry.json", candidates)
    save(args.output / "accepted.json", accepted)
    print(f"{len(outcomes)} catalog entries, {len(candidates)} geometry controls, {len(accepted)} missing-field rows")


if __name__ == "__main__":
    main()

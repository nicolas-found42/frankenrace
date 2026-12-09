#!/usr/bin/env python3
"""Compare deterministic matching modes against stock dimensions and held-out identities."""

import hashlib
from collections import Counter

from adapter import EVIDENCE, REPO, load, native_report, save

MODES = {
    "strict": "collection_id",
    "name_only": "name_only_choice",
    "name_and_year": "name_year_only_choice",
}
GEOMETRY = ("length_mm", "width_mm", "wheelbase_mm")


def geometry_score(decision, mode, exhibits, native):
    choice = decision.get(MODES[mode])
    if choice is None:
        return "abstained"
    checks = native_report(native, exhibits[choice])["within_tolerance"]
    if not all(field in checks for field in GEOMETRY):
        return "unsupported"
    return "pass" if all(checks[field] for field in GEOMETRY) else "conflict"


def specimen_score(choice, expected):
    if choice is None:
        return "abstained"
    return "exact" if choice in expected else "different_specimen"


def main():
    projection_path = EVIDENCE / "archive-projection.json"
    decisions_path = EVIDENCE / "decisions.json"
    controls_path = EVIDENCE / "controls.json"
    catalog_path = REPO / "assets/cars/catalog.json"
    native_path = REPO / "assets/gt_stock.json"
    published_path = REPO / "assets/vehicle_specs.json"
    exhibits = load(projection_path)["exhibits"]
    decisions = load(decisions_path)
    fixtures = load(controls_path)
    native = load(native_path)

    controls = {}
    for car, fixture in fixtures["known"].items():
        expected = fixture["expected_collection_ids"]
        controls[car] = {
            **fixture,
            "reference_in_feed": bool(exhibits.keys() & set(expected)),
            **{
                mode: specimen_score(decisions[car].get(field), expected)
                for mode, field in MODES.items()
            },
        }

    negatives = {}
    for car, fixture in fixtures["hard_negatives"].items():
        negatives[car] = {
            **fixture,
            "choices": {mode: decisions[car].get(field) for mode, field in MODES.items()},
        }
        assert negatives[car]["choices"]["strict"] is None, f"Hard negative accepted: {car}"

    results = {}
    for mode, field in MODES.items():
        values = {
            car: {
                "collection_id": decision.get(field),
                "geometry": geometry_score(decision, mode, exhibits, native.get(car, {})),
            }
            for car, decision in decisions.items()
        }
        results[mode] = {
            "attempts": sum(row["collection_id"] is not None for row in values.values()),
            "geometry": dict(Counter(row["geometry"] for row in values.values())),
            "specimen_controls": dict(Counter(row[mode] for row in controls.values())),
            "hard_negative_false_accepts": sum(
                row["choices"][mode] in row["prohibited_ids"] for row in negatives.values()
            ),
            "decisions": values,
        }
    summary = {
        "scope": {
            "exhibits": len(exhibits),
            "eligible_catalog_rows": len(decisions),
            "eligible_with_year": sum(bool(row["game_year"]) for row in decisions.values()),
            "strict_abstentions": dict(Counter(
                row["abstention"] for row in decisions.values() if "abstention" in row
            )),
            "geometry_control_rows": len(load(EVIDENCE / "corroborated-geometry.json")),
            "accepted_missing_field_rows": len(load(EVIDENCE / "accepted.json")),
        },
        "input_hashes": {
            str(path.relative_to(REPO)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in (
                projection_path, decisions_path, controls_path, catalog_path, native_path, published_path
            )
        },
        "specimen_controls": controls,
        "hard_negatives": negatives,
        "methods": results,
    }
    save(EVIDENCE / "benchmark.json", summary)
    for mode, row in results.items():
        print(mode, row["attempts"], row["geometry"], row["specimen_controls"], row["hard_negative_false_accepts"])


if __name__ == "__main__":
    main()

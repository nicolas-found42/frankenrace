"""Reproduce the photo comparison offline, using saved Jev ratings.

    python3 tools/carmodels/car_photo_audit.py
    python3 tools/carmodels/car_photo_audit.py --updates reports/gt1-surface-ratings.csv
    python3 tools/carmodels/car_photo_audit.py --updates reports/gt4-material-ratings.csv
    python3 tools/carmodels/car_photo_audit.py --updates reports/gt4-material-ratings.csv --updates reports/gt4-wheel-ratings.csv
    python3 tools/carmodels/car_photo_audit.py --questions body
    python3 tools/carmodels/car_photo_audit.py --questions wheel

No network or API key is required. The four-view body and undistorted wheel
panels are separate inputs. Each score has an independent visibility question.
"""

import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path
from statistics import mean, median

REPORTS = Path(__file__).resolve().parents[2] / "reports"
VISIBILITY = 0.70


def read_csv(path):
    with path.open(encoding="utf-8", newline="") as stream:
        return list(csv.DictReader(stream))


def questions(rules, kind):
    if kind not in ("body", "wheel"):
        raise ValueError("expected body or wheel")
    result = {}
    for rule in rules:
        if (rule["region"] == "AXLES") != (kind == "wheel"):
            continue
        key = rule["key"]
        if key in result:
            raise ValueError(f"duplicate key {key}")
        where = (
            "in the foreground wheel views in `sheet`"
            if kind == "wheel"
            else f"on the foreground vehicle in the {rule['region']} panel of `sheet`"
        )
        item = f"{rule['subject']} {where}"
        result[key] = {
            "type": "score",
            "instructions": f"Rate the {item}.",
            "criteria": [rule[k] for k in ("poor", "partial", "strong")],
        }
        result["visible_" + key] = {
            "type": "noul",
            "instructions": f"Is the {item} visible enough to assess?",
            "criteria": {
                "true": "The feature can be located even if its detail is crude or blurred.",
                "false": "The design lacks this feature or the view hides it.",
            },
        }
    return result


def observed(row, keys):
    """Suppress hidden features before aggregation, retaining zero scores."""
    result = {}
    for key in keys:
        value = float(row[key])
        probability = float(row["visible_" + key])
        if not (0 <= value <= 2 and 0 <= probability <= 1):
            raise ValueError(f"invalid rating for {key}")
        if probability >= VISIBILITY:
            result[key] = value
    return result


def reference(rows, keys):
    """Give each physical vehicle one vote per feature regardless of photo count."""
    groups = defaultdict(list)
    seen = set()
    for row in rows:
        identity = row["gallery"], row["panel"]
        if identity in seen:
            raise ValueError(f"duplicate reference {identity}")
        seen.add(identity)
        for key, score in observed(row, keys).items():
            groups[row["gallery"], key].append(score)
    targets = {}
    for key in keys:
        values = [
            median(scores) for (_, feature), scores in groups.items() if feature == key
        ]
        if not values:
            raise ValueError(f"no visible reference for {key}")
        targets[key] = median(values)
    return targets


def compare(scores, targets):
    """Each shortfall costs 50 points per level before averaging across visible features."""
    if not scores:
        raise ValueError("no observable criteria")
    gaps = {k: max(0.0, targets[k] - score) for k, score in scores.items()}
    return {
        "observed": len(scores),
        "raw": round(50 * mean(scores.values()), 2),
        "photo": round(100 - 50 * mean(gaps.values()), 2),
        "met": sum(v == 0 for v in gaps.values()),
        "largest_gap": max(gaps, key=gaps.get) if any(gaps.values()) else "",
    }


def rerank(rows, updates, keys, targets):
    """Replace measured vehicles once, preserving the untouched fleet for comparison."""
    current = {row["car_id"]: row for row in rows}
    if len(current) != len(rows):
        raise ValueError("duplicate baseline car")
    seen = set()
    changes = []
    for row in updates:
        identity = row["car_id"]
        if identity not in current or identity in seen:
            raise ValueError(f"unknown or repeated update for {identity}")
        seen.add(identity)
        before = observed(current[identity], keys)
        after = observed(row, keys)
        common = before.keys() & after.keys()
        if not common:
            raise ValueError(f"no comparable criteria for {identity}")
        old, new = [compare({k: values[k] for k in common}, targets)["photo"]
                    for values in (before, after)]
        changes.append(new - old)
        current[identity] = row
    return sorted(current.values(), key=lambda r: (float(r["photo"]), r["car_id"])), changes


def verified_scores(rows, keys, targets, all_views):
    """Validate every stage, including rows superseded by a later capture."""
    results = {}
    for row in rows:
        identity = row["car_id"]
        if identity in results:
            raise ValueError(f"duplicate car {identity}")
        values = observed(row, keys)
        result = compare(values, targets)
        result["all_views"] = compare(values, all_views)["photo"]
        for field, value in result.items():
            if str(value) != row[field]:
                raise ValueError(f"{identity} disagrees on {field}")
        results[identity] = result
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--questions", choices=["body", "wheel"])
    parser.add_argument("--updates", type=Path, action="append", default=[],
                        help="Rerank with fresh ratings. Repeat in capture order.")
    args = parser.parse_args()
    rules = read_csv(REPORTS / "car-criteria.csv")
    if args.questions:
        print(json.dumps(questions(rules, args.questions), indent=2))
        return
    keys = [r["key"] for r in rules]
    controls = read_csv(REPORTS / "photo-panels.csv")
    targets = reference(controls, keys)
    all_views = reference(read_csv(REPORTS / "photo-views.csv"), keys)
    rows = read_csv(REPORTS / "car-ratings.csv")
    results = verified_scores(rows, keys, targets, all_views)
    for path in args.updates:
        rows, changes = rerank(rows, read_csv(path), keys, targets)
        if not changes:
            parser.error(f"no updates in {path}")
        results = verified_scores(rows, keys, targets, all_views)
        print(f"{path.name} · {len(changes)} cars measured again, mean change on common criteria {mean(changes):+.2f}")
    print(
        f"{len(results)} vehicles, {len(controls)} reference panels, {len(keys)} criteria"
    )
    print(f"Raw mean {mean(r['raw'] for r in results.values()):.2f}")
    print(f"Photo comparison mean {mean(r['photo'] for r in results.values()):.2f}")
    print(
        f"Individual photo comparison mean {mean(r['all_views'] for r in results.values()):.2f}"
    )
    if args.updates:
        print(f"{sum(r['photo'] == 100 for r in results.values())} at 100. Lowest ten")
        for identity, result in list(results.items())[:10]:
            print(identity, result["photo"], result["observed"], result["largest_gap"])
    for key, target in targets.items():
        values = [r[key] for row in rows if key in (r := observed(row, [key]))]
        if values:
            print(
                f"{key:20s} {len(values):4d} visible  {mean(values):.3f} fleet  {target:.3f} reference"
            )


if __name__ == "__main__":
    main()

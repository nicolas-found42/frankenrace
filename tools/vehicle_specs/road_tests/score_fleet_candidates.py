#!/usr/bin/env python3
"""Score a frozen set of independently reviewed publisher search controls."""

import hashlib
import json
from argparse import ArgumentParser
from collections import Counter, defaultdict
from pathlib import Path

CONTROLS = Path(__file__).with_name("fleet_publisher_controls.json")
METHODS = ("naive@5", "naive@8", "conservative@5", "conservative@12", "strong")


def selected(row, method):
    if method == "strong":
        return [hit for hit in row["conservative"] if hit["strong"]]
    method, budget = method.split("@")
    return row[method][: int(budget)]


def count_scores(rows):
    tally = Counter((truth, any(hits)) for truth, hits in rows)
    tp, fp = tally[True, True], tally[False, True]
    fn, tn = tally[True, False], tally[False, False]
    return {
        "tp": tp,
        "fp": fp,
        "fn": fn,
        "tn": tn,
        "precision": tp / (tp + fp) if tp + fp else None,
        "recall": tp / (tp + fn) if tp + fn else None,
    }


def grouped_scores(controls, candidate_keys):
    originals = defaultdict(list)
    pairs = []
    for item in controls:
        exact = item["exact"]
        key = item["id"], item["source"]
        picked = key in candidate_keys
        pairs.append((exact, [picked]))
        # Cross-game duplicates are one observation within the same eligibility decision.
        originals[item["family"], item["source"], exact].append(picked)
    return {
        "pairs": count_scores(pairs),
        "observations": count_scores(
            [(key[2], picked) for key, picked in originals.items()]
        ),
    }


def describe_coverage(rows):
    by_game = defaultdict(Counter)
    for row in rows.values():
        identity = row["identity"]
        counts = by_game[identity["game"]]
        counts["catalog_ids"] += 1
        counts["recognizable_make"] += identity["make"] is not None
        counts["known_year"] += identity["year"] is not None
        counts["excluded_from_conservative"] += identity["nonroad"]
        counts["has_conservative_candidate"] += bool(row["conservative"])
        counts["has_strong_title_candidate"] += any(
            hit["strong"] for hit in row["conservative"]
        )
        counts["has_naive_candidate"] += bool(row["naive"])
    return dict(by_game)


def score(data, labels):
    rows = data["results"]
    controls = labels["controls"]
    if len(rows) != data["roster_size"]:
        raise ValueError("fleet results disagree with declared roster size")
    control_keys = {(item["id"], item["source"]) for item in controls}
    if len(control_keys) != len(controls) or any(
        item["id"] not in rows for item in controls
    ):
        raise ValueError("duplicate or unknown ID in publisher controls")

    # Assign whole families by stable hash order, without looking at outcomes.
    families = sorted(
        {c["family"] for c in controls},
        key=lambda name: hashlib.sha256(name.encode()).digest(),
    )
    folds = [families[i::4] for i in range(4)]
    methods = {}
    for method in METHODS:
        candidate_keys = {
            (asset_id, hit["source"])
            for asset_id, row in rows.items()
            for hit in selected(row, method)
        }
        methods[method] = {
            "candidate_pairs": len(candidate_keys),
            "candidate_assets": len({key[0] for key in candidate_keys}),
            "distinct_candidate_urls": len({key[1] for key in candidate_keys}),
            "unlabeled_candidate_pairs": len(candidate_keys - control_keys),
            "all_known_controls": grouped_scores(controls, candidate_keys),
            "family_folds": [
                {
                    "families": fold,
                    **grouped_scores(
                        [item for item in controls if item["family"] in fold],
                        candidate_keys,
                    ),
                }
                for fold in folds
            ],
        }
    return {
        "roster_size": data["roster_size"],
        "rankable_publisher_articles": data["urls_scored"],
        "hashes": data["hashes"],
        "coverage": describe_coverage(rows),
        "labeled_pairs": len(controls),
        "exact_labeled_pairs": sum(item["exact"] for item in controls),
        "known_controls_outside_sitemap": len(labels["outside_sitemap"]),
        "methods": methods,
    }


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("fleet_results", type=Path)
    args = parser.parse_args()
    print(
        json.dumps(
            score(
                json.loads(args.fleet_results.read_text()),
                json.loads(CONTROLS.read_text()),
            ),
            ensure_ascii=False,
            indent=2,
        )
    )

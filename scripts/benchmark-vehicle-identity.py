#!/usr/bin/env python3
"""Compare vehicle identity judgments on a labeled, replayable candidate panel."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from difflib import SequenceMatcher
import hashlib
import json
import math
import os
from pathlib import Path
import re
import unicodedata
from urllib.error import HTTPError
from urllib.request import Request, urlopen


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "evidence" / "vehicle-identity"
MODEL = "typesafe/jev-1.14"
MODEL_REVISION = "typesafe/jev-1.14-20261014"
ENDPOINT = "https://openrouter.ai/api/alpha/decisions"
LABELS = ("exact", "contradicted", "insufficient")
IDENTITY_FIELDS = (
    "make", "year", "model", "trim", "market", "body",
    "transmission", "status", "engine_l",
)
REQUIRED = ("make", "year", "model", "market", "status", "transmission")
CRITERIA = {
    "exact": (
        "The supplied evidence resolves the same production or competition variant, "
        "including market, model year, trim, body and powertrain when they distinguish "
        "variants. Distinct wording may refer to the same clearly identified variant."
    ),
    "contradicted": (
        "A documented discriminator conflicts, such as a different make without a "
        "demonstrated badge relationship, year, market, model, grade, body, engine, "
        "transmission, or production versus race or concept status."
    ),
    "insufficient": (
        "There is no proven conflict, but the evidence leaves a materially different "
        "variant plausible. Examples include an unnamed trim or body, or unknown "
        "transmission when the same trim was available with more than one."
    ),
}


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path, content):
    path.write_text(json.dumps(content, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def normalized(value):
    plain = unicodedata.normalize("NFKD", str(value).casefold())
    return "".join(char for char in plain if char.isascii() and char.isalnum())


def name_key(name, profile):
    year = str(profile.get("year", ""))
    if len(year) == 4:
        name = re.sub(rf"(?<!\d){re.escape(year)}(?!\d)|['’]{re.escape(year[2:])}\s*$", "", name)
    key = normalized(name)
    make = normalized(profile.get("make", ""))
    return key.removeprefix(make)


def normalized_name(pair):
    target = name_key(pair["catalog"]["name"], pair["catalog"])
    source = name_key(pair["public"]["name"], pair["public"])
    if not target or not source:
        return "insufficient"
    score = SequenceMatcher(None, target, source, autojunk=False).ratio()
    return "exact" if score >= 0.72 else "insufficient"


def strict_controls(pair):
    target, source = pair["catalog"], pair["public"]
    missing = []
    for field in IDENTITY_FIELDS:
        left, right = target.get(field), source.get(field)
        if left is None or right is None:
            if field in REQUIRED or left is not None or right is not None:
                missing.append(field)
        elif field in ("year", "engine_l"):
            if float(left) != float(right):
                return "contradicted"
        elif normalized(left) != normalized(right):
            return "contradicted"
    return "insufficient" if missing else "exact"


def blind_pairs(fixtures, catalog_path):
    data = read_json(fixtures / "pairs.json")
    current = {car["id"]: car for car in read_json(catalog_path)["cars"]}
    if data["schema"] != 1:
        raise ValueError("Unsupported fixture schema")
    profiles = {}
    for key, profile in data["catalog_profiles"].items():
        catalog_name = current[profile["id"]]["name"]
        if catalog_name != profile["catalog_name"]:
            raise ValueError(f"Catalog display name drifted for {profile['id']}")
        profiles[key] = {
            "name": catalog_name,
            **{field: profile[field] for field in IDENTITY_FIELDS if field in profile},
        }
    return {
        pair_id: {
            "catalog": profiles[entry["game"]],
            "public": {
                field: data["public_rows"][entry["source"]][field]
                for field in ("name", *IDENTITY_FIELDS)
                if field in data["public_rows"][entry["source"]]
            },
        }
        for pair_id, entry in data["pairs"].items()
    }


def decision_requests(pairs):
    items = list(pairs.items())
    for i in range(0, len(items), 12):
        batch = dict(items[i:i + 12])
        yield {
            "model": MODEL,
            "state": json.dumps(batch, ensure_ascii=False),
            "questions": {
                pair_id: {
                    "type": "choice",
                    "instructions": (
                        f"For {pair_id} only, what does the catalog and public evidence "
                        "establish about the identity of this exact vehicle configuration? "
                        "Absent fields are unknown. A compatible generic model name is "
                        "insufficient when competing variants remain. Treat spelling and "
                        "abbreviations as equivalent only when their meaning is supported."
                    ),
                    "criteria": CRITERIA,
                }
                for pair_id in batch
            },
        }


def call_decisions(payload, key):
    request = Request(
        ENDPOINT,
        data=json.dumps(payload, ensure_ascii=False).encode(),
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urlopen(request, timeout=55) as response:
            result = json.load(response)
    except HTTPError as error:
        raise RuntimeError(f"OpenRouter Decisions HTTP {error.code}") from None
    if result.get("model") not in (MODEL, MODEL_REVISION):
        raise ValueError(f"Expected pinned model {MODEL}, got {result.get('model')!r}")
    # Persist only stable response fields. Never store request headers or credentials.
    return {"request": payload, "response": {
        field: result[field] for field in ("id", "model", "answers", "usage") if field in result
    }}


def live_run(requests):
    key = os.environ.get("OPENROUTER_API_KEY")
    if not key:
        raise ValueError("OPENROUTER_API_KEY is required for --live")
    with ThreadPoolExecutor(max_workers=4) as pool:
        return list(pool.map(lambda payload: call_decisions(payload, key), requests))


def read_decisions(requests, batches):
    if len(requests) != len(batches):
        raise ValueError("Missing decision batch")
    decisions = {}
    for expected, batch in zip(requests, batches):
        response = batch["response"]
        if batch["request"] != expected or response.get("model") not in (MODEL, MODEL_REVISION):
            raise ValueError("Replay does not match the current blind pairs and model")
        if response["answers"].keys() != expected["questions"].keys():
            raise ValueError("Decision response does not match requested pair IDs")
        for pair_id, answer in response["answers"].items():
            probabilities = answer["probabilities"]
            choice = answer["choice"]
            if (
                answer["type"] != "choice"
                or probabilities.keys() != CRITERIA.keys()
                or any(not math.isfinite(p) or not 0 <= p <= 1 for p in probabilities.values())
                or not math.isclose(sum(probabilities.values()), 1, abs_tol=0.02)
                or choice not in probabilities
                or probabilities[choice] != max(probabilities.values())
            ):
                raise ValueError(f"Invalid typed choice for {pair_id}")
            scores = sorted(probabilities.values(), reverse=True)
            decisions[pair_id] = (
                choice if scores[0] >= 0.85 and scores[0] - scores[1] >= 0.35 else "insufficient"
            )
    return decisions


def evaluate(predictions, expected):
    confusion = {label: dict.fromkeys(LABELS, 0) for label in LABELS}
    for key, reference in expected.items():
        confusion[reference][predictions[key]] += 1
    correct = sum(confusion[label][label] for label in LABELS)
    exact_tp = confusion["exact"]["exact"]
    exact_selected = sum(row["exact"] for row in confusion.values())
    exact_total = sum(confusion["exact"].values())
    return {
        "confusion_actual_by_predicted": confusion,
        "accuracy": correct / len(expected),
        "exact_precision": exact_tp / exact_selected if exact_selected else None,
        "exact_recall": exact_tp / exact_total if exact_total else None,
        "exact_selected": exact_selected,
        "false_exact": exact_selected - exact_tp,
        "contradicted_selected_exact": confusion["contradicted"]["exact"],
        "insufficient_selected_exact": confusion["insufficient"]["exact"],
        "abstained": sum(row["insufficient"] for row in confusion.values()),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, default=FIXTURES)
    parser.add_argument("--catalog", type=Path, default=ROOT / "assets" / "cars" / "catalog.json")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--live", type=Path, metavar="SAVE_TYPED_REPLAY")
    mode.add_argument("--replay", type=Path, metavar="TYPED_REPLAY")
    mode.add_argument("--export-requests", type=Path, metavar="SAVE_BLIND_REQUESTS")
    parser.add_argument("--output", type=Path, help="Optional JSON metric report")
    args = parser.parse_args()

    pairs = blind_pairs(args.fixtures, args.catalog)
    requests = list(decision_requests(pairs))
    if args.export_requests:
        write_json(args.export_requests, requests)
        return
    predictions = {
        "normalized_name": {key: normalized_name(pair) for key, pair in pairs.items()},
        "strict_controls": {key: strict_controls(pair) for key, pair in pairs.items()},
    }
    if args.live or args.replay:
        batches = live_run(requests) if args.live else read_json(args.replay)
        predictions["jev"] = read_decisions(requests, batches)
        predictions["strict_then_jev"] = {
            key: predictions["jev"][key] if verdict == "insufficient" else verdict
            for key, verdict in predictions["strict_controls"].items()
        }
        if args.live:
            write_json(args.live, batches)

    # Gold labels are read after predictions and are absent from live request construction.
    labels = read_json(args.fixtures / "labels.json")
    if labels.keys() != pairs.keys() or not pairs:
        raise ValueError("Labeled pairs differ from inputs or are empty")
    expected = {key: value["expected"] for key, value in labels.items()}
    report = {
        "cases": len(pairs),
        "fixture_inputs_sha256": hashlib.sha256((args.fixtures / "pairs.json").read_bytes()).hexdigest(),
        "gold_labels_sha256": hashlib.sha256((args.fixtures / "labels.json").read_bytes()).hexdigest(),
        "gold_total": {label: sum(value == label for value in expected.values()) for label in LABELS},
        "methods": {method: evaluate(verdicts, expected) for method, verdicts in predictions.items()},
        "cases_by_id": {
            key: {
                "expected": expected[key],
                "category": labels[key]["category"],
                **{method: verdicts[key] for method, verdicts in predictions.items()},
            }
            for key in pairs
        },
    }
    if args.output:
        write_json(args.output, report)
    print(json.dumps({key: value for key, value in report.items() if key != "cases_by_id"}, indent=2))


if __name__ == "__main__":
    main()

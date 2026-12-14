"""Grade full racing screens using Jev. Run from repo root with local image paths."""

import argparse
import base64
import csv
import hashlib
import json
import os
import subprocess
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

MODEL = "typesafe/jev-1.14"
REVISION = "typesafe/jev-1.14-20261014"


def load_rubric(version):
    filename = "racing-ui-rubric-v1.json" if version == 1 else "racing-ui-rubric.json"
    rubric = json.loads(Path(__file__).with_name(filename).read_text())
    keys = [key for group in rubric.values() for key in group]
    if keys != [f"{i:02}" for i in range(1, 101)]:
        raise ValueError("Expected exactly 100 sequential criteria")
    return rubric


RUBRIC = load_rubric(2)
SCREENS = ("shared", "hud", "menu")
REVIEW = {
    k: section
    for section, group in RUBRIC.items()
    if section not in SCREENS
    for k in group
}
FIELDS = ["id", "section", "question", "case", "score", "evidence"]


def review_sheet(path):
    with path.open("x", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(FIELDS)
        for key, section in REVIEW.items():
            writer.writerow([key, section, RUBRIC[section][key], "", "", ""])


def summary(rows, review=None):
    values = {k: [] for group in RUBRIC.values() for k in group}
    images = set()
    for row in rows:
        if (
            row["version"] != 2
            or row["view"] not in ("hud", "menu")
            or row["scores"].keys() != questions_for(row["view"]).keys()
        ):
            raise ValueError("Incompatible screenshot scores")
        if row["sha256"] in images:
            raise ValueError("Duplicate screenshot")
        images.add(row["sha256"])
        for key, value in row["scores"].items():
            if value not in (0, 0.5, 1):
                raise ValueError(f"Invalid score for {key}")
            values[key].append(value)
    seen = set()
    pending = set()
    if review:
        with review.open(newline="") as stream:
            for r in csv.DictReader(stream):
                k = r["id"].zfill(2)
                if (
                    k not in REVIEW
                    or r["section"] != REVIEW[k]
                    or r["question"] != RUBRIC[REVIEW[k]][k]
                ):
                    raise ValueError(f"Unexpected criterion {k}")
                if not r["score"].strip():
                    pending.add(k)
                    continue
                case = r["case"].strip()
                v = float(r["score"])
                if (
                    not case
                    or (k, case) in seen
                    or not r["evidence"].strip()
                    or v not in (0, 0.5, 1)
                ):
                    raise ValueError(f"Invalid or duplicate evidence for {k}")
                seen.add((k, case))
                values[k].append(v)
    scores = {
        k: mean(v)
        if k not in pending and len(v) >= (5 if REVIEW.get(k) == "player" else 1)
        else None
        for k, v in values.items()
    }
    incomplete = [k for k, v in scores.items() if v is None]
    # Shared criteria need both views for an overall grade.
    if len({r["view"] for r in rows}) < 2:
        for key in RUBRIC["shared"]:
            scores[key] = None
        incomplete = [k for k, v in scores.items() if v is None]
    return {
        "version": 2,
        "scores": scores,
        "missing": incomplete,
        "below_target": [k for k, v in scores.items() if v is not None and v < 0.8],
        "points": sum(v for v in scores.values() if v is not None),
        "total": None if incomplete else sum(scores.values()),
    }


def questions_for(view, version=2):
    rubric = RUBRIC if version == 2 else load_rubric(version)
    return {
        key: {"type": "noul", "instructions": question}
        for section in ("shared", view)
        for key, question in rubric[section].items()
    }


def grade(result, questions):
    answers = result["answers"]
    if result["model"] not in (MODEL, REVISION) or answers.keys() != questions.keys():
        raise ValueError("Unexpected model or question set")
    scores = {}
    for key, answer in answers.items():
        if answer["type"] != "noul" or not 0 <= answer["noul"] <= 1:
            raise ValueError(f"Invalid answer for {key}")
        probability = answer["noul"]
        scores[key] = 1 if probability >= 0.7 else 0 if probability <= 0.3 else 0.5
    return scores


def evaluate(item, out, notes, version):
    view, image = item
    questions = questions_for(view, version)
    data = subprocess.check_output(
        ["magick", image, "-auto-orient", "-resize", "1360x1360>", "-strip", "png:-"]
    )
    payload = {
        "model": MODEL,
        "state": [
            {
                "type": "text",
                "text": "Evaluate the visible game interface in this racing screenshot. Judge the UI itself, excluding the quality of the 3D scenery. If visual evidence for a feature is absent, answer no.",
            },
            {
                "type": "image_url",
                "image_url": {
                    "url": "data:image/png;base64," + base64.b64encode(data).decode()
                },
            },
        ],
        "questions": questions,
    }
    if notes:
        payload["state"].append(
            {"type": "text", "text": "Screen inventory: " + notes[image.name]}
        )
    body = json.dumps(payload).encode()
    prefix = out / (image.stem + "-" + hashlib.sha256(body).hexdigest()[:16])
    response = prefix.with_suffix(".response.json")
    if response.exists():
        result = json.loads(response.read_text())
    else:
        prefix.with_suffix(".request.json").write_bytes(body)
        request = urllib.request.Request(
            "https://openrouter.ai/api/alpha/decisions",
            data=body,
            headers={
                "Authorization": "Bearer " + os.environ["OPENROUTER_API_KEY"],
                "Content-Type": "application/json",
                "TypeSafe-Danger-Zone-Images": "true",
            },
        )
        with urllib.request.urlopen(request, timeout=90) as stream:
            result = json.load(stream)
        response.write_text(json.dumps(result))
    scores = grade(result, questions)
    print(
        image.name,
        sum(scores.values()),
        [k for k, v in result["answers"].items() if v["noul"] < 0.7],
        flush=True,
    )
    return {
        "version": version,
        "screen": image.name,
        "view": view,
        "sha256": hashlib.sha256(data).hexdigest(),
        "id": result["id"],
        "model": result["model"],
        "usage": result["usage"],
        "scores": scores,
        "probabilities": {k: v["noul"] for k, v in result["answers"].items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--version", type=int, choices=(1, 2), default=2)
    parser.add_argument(
        "--review", type=Path, help="Completed v2 review sheet, read locally only"
    )
    for view in ("hud", "menu"):
        parser.add_argument("--" + view, nargs="+", type=Path, default=[])
    parser.add_argument(
        "--inventory",
        type=Path,
        help="Optional JSON with per-screen observations. Keep this diagnostic separate from blind scores.",
    )
    args = parser.parse_args()
    if args.review and (args.version != 2 or args.inventory):
        parser.error("--review requires blind v2 screens")
    notes = json.loads(args.inventory.read_text()) if args.inventory else {}
    args.out.mkdir(parents=True, exist_ok=True)
    items = [("hud", p) for p in args.hud] + [("menu", p) for p in args.menu]
    if not items:
        parser.error("Supply screenshots with --hud or --menu")
    with ThreadPoolExecutor(4) as pool:
        rows = list(
            pool.map(lambda item: evaluate(item, args.out, notes, args.version), items)
        )
    (args.out / "grades.json").write_text(json.dumps(rows, indent=2) + "\n")

    if args.version == 2 and not args.inventory:
        result = summary(rows, args.review)
        (args.out / "summary.json").write_text(json.dumps(result, indent=2) + "\n")
        sheet = args.out / "review.csv"
        if not sheet.exists():
            review_sheet(sheet)
        print(
            f"{result['points']:.2f} points across {100 - len(result['missing'])} scored criteria. Overall",
            result["total"] if result["total"] is not None else "pending",
        )


if __name__ == "__main__":
    main()

"""Grade full racing screens using Jev. Run from repo root with local image paths."""

import argparse
import base64
import hashlib
import json
import os
import subprocess
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

MODEL = "typesafe/jev-1.14"
REVISION = "typesafe/jev-1.14-20261014"
RUBRIC = json.loads(Path(__file__).with_name("racing-ui-rubric.json").read_text())


def questions_for(view):
    return {
        key: {"type": "noul", "instructions": question}
        for section in ("shared", view)
        for key, question in RUBRIC[section].items()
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


def evaluate(item, out, notes):
    view, image = item
    questions = questions_for(view)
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
    for view in ("hud", "menu"):
        parser.add_argument("--" + view, nargs="+", type=Path, default=[])
    parser.add_argument(
        "--inventory",
        type=Path,
        help="Optional JSON with per-screen observations. Keep this diagnostic separate from blind scores.",
    )
    args = parser.parse_args()
    notes = json.loads(args.inventory.read_text()) if args.inventory else {}
    args.out.mkdir(parents=True, exist_ok=True)
    items = [("hud", p) for p in args.hud] + [("menu", p) for p in args.menu]
    if not items:
        parser.error("Supply screenshots with --hud or --menu")
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(lambda item: evaluate(item, args.out, notes), items))
    (args.out / "grades.json").write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    main()

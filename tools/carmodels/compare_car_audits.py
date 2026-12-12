#!/usr/bin/env python3
"""Compare two matched deep Jev audits, preserving the input scores and evidence.

    python3 tools/carmodels/compare_car_audits.py before.json after.json -o changes.csv
    # A smaller follow-up must explicitly opt in to a subset.
    python3 tools/carmodels/compare_car_audits.py before.json panel.json --subset -o panel.csv

Optional --flip-dir uses flip-evaluator to localize differences in the largest
score changes. Perceptual difference measures amount of change, not preference.
"""

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
from statistics import mean

from PIL import Image


def load_rows(path):
    rows = {}
    for row in json.loads(path.read_text())["results"]:
        key = row["car_id"]
        if key in rows:
            raise ValueError(f"duplicate car {key} in {path}")
        if not 0 <= row["composite_100"] <= 100:
            raise ValueError(f"invalid score for {key}")
        rows[key] = row
    if not rows:
        raise ValueError(f"no results in {path}")
    return rows


def compare(before, after, subset=False):
    missing = before.keys() - after.keys()
    extra = after.keys() - before.keys()
    if extra or (missing and not subset):
        raise ValueError(f"unmatched populations, {len(missing)} missing and {len(extra)} new")
    changes = []
    for key, new in after.items():
        old = before[key]
        if old["model"] != new["model"]:
            raise ValueError(f"evaluator revision changed for {key}")
        a, b = old["composite_100"], new["composite_100"]
        change = dict(car_id=key, game=new["game"], donor=new["visual_donor_id"],
                      before=a, after=b, delta=round(b - a, 2))
        appeared, cleared = [], []
        for group, limit in (("scores", 3), ("nouls", 1)):
            if old[group].keys() != new[group].keys():
                raise ValueError(f"questions changed for {key}")
            for field, value in new[group].items():
                prev = old[group][field]
                if not (0 <= prev <= limit and 0 <= value <= limit):
                    raise ValueError(f"invalid {field} for {key}")
                change[f"delta_{field}"] = round(value - prev, 4)
                if group == "nouls" and field.startswith("has_"):
                    if prev <= 0.5 < value:
                        appeared.append(field)
                    elif value <= 0.5 < prev:
                        cleared.append(field)
        change.update(new_penalties=" ".join(appeared), cleared_penalties=" ".join(cleared))
        paths = [Path(r["sheet"]) for r in (old, new)]
        if paths[0].samefile(paths[1]):
            raise ValueError(f"shared screenshot path for {key}, use separate audit directories")
        hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p in paths]
        change.update(identical_png=hashes[0] == hashes[1], before_png=str(paths[0]),
                      after_png=str(paths[1]), before_sha256=hashes[0], after_sha256=hashes[1])
        changes.append(change)
    return sorted(changes, key=lambda c: (c["delta"], c["car_id"]))


def localize(change, destination):
    import flip_evaluator as flip
    import numpy as np

    with Image.open(change["before_png"]) as a, Image.open(change["after_png"]) as b:
        if a.size != (1280, 720) or a.size != b.size:
            raise ValueError("expected aligned deep audit sheets at 1280 by 720")
    errors, _, params = flip.evaluate(change["before_png"], change["after_png"], "LDR", applyMagma=False)
    if not np.isfinite(errors).all() or not math.isfinite(params["ppd"]):
        raise ValueError("non-finite FLIP measurement")
    panels = errors.reshape(2, 360, 2, 640).transpose(0, 2, 1, 3).reshape(4, -1)
    # Compare aligned quadrants, including their backgrounds. Roof, lamp and
    # sticker changes may be lost in a whole-sheet mean.
    scores = np.percentile(panels, 99, axis=1)
    view = ("front", "side", "rear", "wheel")[int(scores.argmax())]
    image = destination / (change["before_sha256"] + "-" + change["after_sha256"] + ".png")
    Image.fromarray((errors[:, :, 0].clip(0, 1) * 255).astype("uint8")).save(image)
    return dict(peak_view=view, peak_p99=round(float(scores.max()), 5),
                pixels_per_degree=params["ppd"], difference_map=str(image))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("-o", "--output", type=Path, required=True)
    parser.add_argument("--subset", action="store_true")
    parser.add_argument("--flip-dir", type=Path)
    parser.add_argument("--limit", type=int, default=12)
    args = parser.parse_args()
    if args.limit < 1:
        parser.error("--limit must be positive")
    rows = compare(load_rows(args.before), load_rows(args.after), args.subset)
    if args.flip_dir:
        args.flip_dir.mkdir(parents=True, exist_ok=True)
        # Reserve half the budget for regressions even when the largest
        # absolute differences are mostly improvements.
        changed = [r for r in rows if not r["identical_png"]]
        losses = [r for r in changed if r["delta"] < 0][:args.limit // 2]
        ordered = losses + sorted(changed[len(losses):], key=lambda r: -abs(r["delta"]))
        for row in ordered[:args.limit]:
            row.update(localize(row, args.flip_dir))
    for game in sorted({r["game"] for r in rows}) + [None]:
        group = [r for r in rows if game is None or r["game"] == game]
        print(f"{game or 'Fleet'} n={len(group)} mean {mean(r['before'] for r in group):.2f}"
              f" -> {mean(r['after'] for r in group):.2f}, {sum(r['delta'] < 0 for r in group)} lower,"
              f" {sum(r['identical_png'] for r in group)} identical PNGs,"
              f" {sum(r['after'] == 100 for r in group)} perfect")
    with args.output.open("x", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for r in rows for k in r)))
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()

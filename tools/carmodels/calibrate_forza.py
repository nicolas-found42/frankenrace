"""Bounded offline calibration. The solver never reads the target summaries."""

import argparse
import copy
import csv
import json
import math
import os
import subprocess
import tempfile
from pathlib import Path


def corrections(row, base, errors):
    """Adjust losses and tire force scales, leaving stock gearing and torque intact."""

    def adjust(target, origin, name, factor, limit):
        target[name] = min(
            origin[name] * (1 + limit),
            max(origin[name] * (1 - limit), target[name] * factor),
        )

    fields, ref = row["fields"], base["fields"]
    # Acceleration changes affect terminal velocity too. Balance approximate
    # power-limited v**3 drag equilibrium against the last measured speed.
    drive = errors["trap_mps"] ** -1.8
    adjust(row, base, "efficiency", drive, 0.12)
    adjust(fields, ref, "drag_area_m2", errors["top_mps"] ** 2.3 * drive, 0.20)
    # Torque-limited starts respond to clutch take-up, traction-limited starts
    # to compound grip. Keep both within a narrow range of the initial setup.
    row["clutch"] = min(1.0, max(0.5, row["clutch"] * errors["t60"] ** 2.4))
    adjust(fields, ref, "tire_mu", errors["t60"] ** 0.72, 0.15)
    adjust(fields, ref, "service_brake_mu", errors["stop60_m"] ** 1.05, 0.18)
    adjust(fields, ref, "lateral_mu", errors["g60"] ** -0.9, 0.15)


def fit(pack, binary, work, passes):
    original = copy.deepcopy(pack["profiles"])
    best = {}
    for iteration in range(passes + 1):
        (work / "forza-4.json").write_text(json.dumps(pack, allow_nan=False))
        result = subprocess.run(
            [binary],
            check=True,
            text=True,
            stdout=subprocess.PIPE,
            env=dict(os.environ, FRANKENRACE_ASSETS3D_DIR=str(work)),
        )
        errors = {}
        for r in csv.DictReader(result.stdout.splitlines()):
            key = str(pack["identities"][r["car"]])
            ratio = (
                float(r["measured"]) / float(r["reference"]) if r["measured"] else None
            )
            errors.setdefault(key, {})[r["metric"]] = ratio
        for key, row in pack["profiles"].items():
            e = errors[key]
            if not all(e.values()):
                if key not in best:
                    raise ValueError(f"Missing baseline results for {key}")
                pack["profiles"][key] = copy.deepcopy(best[key][1])
                continue
            # Retain the best measured combination per car. Leave quarter-mile
            # time, 100 mph acceleration/braking and 120 mph cornering out of the loss.
            loss = sum(
                math.log(e[k]) ** 2
                for k in ("t60", "trap_mps", "top_mps", "stop60_m", "g60")
            )
            if key not in best or loss < best[key][0]:
                best[key] = loss, copy.deepcopy(row)
            if iteration < passes:
                corrections(row, original[key], e)
    pack["profiles"] = {k: v[1] for k, v in best.items()}
    pack["calibration_passes"] = passes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, default=Path("assets3d"))
    parser.add_argument(
        "--binary", type=Path, default=Path("target/release/examples/forza_compare")
    )
    parser.add_argument("--passes", type=int, default=6)
    args = parser.parse_args()
    path = args.assets / "forza-4.json"
    pack = json.loads(path.read_text())
    if pack.get("calibration_passes") or args.passes < 1:
        parser.error("Start from a fresh import and specify at least one pass")
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / "cars").symlink_to(
            (args.assets / "cars").resolve(), target_is_directory=True
        )
        fit(pack, args.binary.resolve(), Path(tmp), args.passes)
    candidate = path.with_suffix(".fitted")
    candidate.write_text(json.dumps(pack, allow_nan=False, separators=(",", ":")))
    candidate.replace(path)


if __name__ == "__main__":
    main()

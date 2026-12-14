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


def corrections(row, base, errors, refine_launch=False):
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
    # Once the clutch fully engages, estimate first-gear losses separately
    # from the high-gear fit. Never deliver more than the engine produces.
    if (
        refine_launch
        and (row["clutch"] == 1.0 or "first_efficiency" in row)
        and len(fields["gears"]) > 1
        and not fields.get("cvt")
    ):
        first = row.get("first_efficiency", row["efficiency"])
        row["first_efficiency"] = min(
            0.98,
            base["efficiency"] * 1.25,
            max(row["efficiency"], first * errors["t60"] ** 0.90),
        )
    if "stop100_m" in errors:
        # The longer stop includes the shorter interval. Compare the extra
        # distance separately to avoid applying a low-speed error twice.
        d60, d100 = base["targets"][4:6]
        if not 0 < d60 < d100:
            raise ValueError("Expected strictly increasing stop distances")
        ratio = (errors["stop100_m"] * d100 - errors["stop60_m"] * d60) / (d100 - d60)
        if not math.isfinite(ratio) or ratio <= 0:
            raise ValueError("Invalid high-speed braking interval")
        low = errors["stop60_m"]
        # Smooth blending couples both intervals. Compensate for overlap.
        initial = ref["service_brake_mu"]
        high = row.get("high_speed_brake_mu", initial)
        row["high_speed_brake_mu"] = min(
            1.35 * initial, max(0.65 * initial, high * ratio**1.1 / low**0.1)
        )
        adjust(fields, ref, "service_brake_mu", low**1.2 / ratio**0.2, 0.68)
    else:
        adjust(fields, ref, "service_brake_mu", errors["stop60_m"] ** 1.05, 0.18)
    adjust(fields, ref, "lateral_mu", errors["g60"] ** -0.9, 0.15)


def fit(pack, binary, work, passes, single_brake=False):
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
            if single_brake:
                e.pop("stop100_m", None)
            if not all(e.values()):
                if key not in best:
                    raise ValueError(f"Missing baseline results for {key}")
                pack["profiles"][key] = copy.deepcopy(best[key][1])
                continue
            # Retain the best measured combination per car. Leave quarter-mile
            # time, 100 mph acceleration and 120 mph cornering out of the loss.
            loss = sum(
                math.log(e[k]) ** 2
                for k in ("t60", "trap_mps", "top_mps", "stop60_m", "g60")
            )
            if "stop100_m" in e:
                loss += math.log(e["stop100_m"]) ** 2
            if key not in best or loss < best[key][0]:
                best[key] = loss, copy.deepcopy(row)
            if iteration < passes:
                corrections(row, original[key], e, refine_launch=iteration >= 6)
    pack["profiles"] = {k: v[1] for k, v in best.items()}
    pack["calibration_passes"] = passes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, default=Path("assets3d"))
    parser.add_argument(
        "--binary", type=Path, default=Path("target/release/examples/forza_compare")
    )
    parser.add_argument(
        "--passes",
        type=int,
        default=10,
        help="Total calibration passes. Passes after six also refine first-gear losses.",
    )
    parser.add_argument(
        "--single-brake",
        action="store_true",
        help="Hold out 100 mph braking and fit one coefficient per car",
    )
    args = parser.parse_args()
    path = args.assets / "forza-4.json"
    pack = json.loads(path.read_text())
    if pack.get("calibration_passes") or args.passes < 1:
        parser.error("Start from a fresh import and specify at least one pass")
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / "cars").symlink_to(
            (args.assets / "cars").resolve(), target_is_directory=True
        )
        fit(pack, args.binary.resolve(), Path(tmp), args.passes, args.single_brake)
    candidate = path.with_suffix(".fitted")
    candidate.write_text(json.dumps(pack, allow_nan=False, separators=(",", ":")))
    candidate.replace(path)


if __name__ == "__main__":
    main()

"""Recompute the km77 comparisons from recorded speed, position, gear and pedal samples."""

import argparse
import csv
import itertools
import json
import math
import subprocess
import tempfile
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PANELS = ROOT / "evidence/vehicle-sources/km77/accepted.json"


def crossing(rows, speed, column, rising):
    for first, second in itertools.pairwise(rows):
        a, b = first["speed_mps"], second["speed_mps"]
        crossed = a < speed <= b if rising else a > speed >= b
        if crossed:
            part = (speed - a) / (b - a)
            return first[column] + (second[column] - first[column]) * part
    raise ValueError(f"trace does not cross {speed} m/s")


def read_traces(path):
    events = defaultdict(list)
    with path.open(newline="") as csv_file:
        for row in csv.DictReader(csv_file):
            scenario = row["scenario"]
            if scenario == "brake" and float(row["target_speed_mps"]) == 37.5:
                scenario = "prebrake"
            elif scenario != "launch" and not scenario.startswith(
                "80–120 km/h from gear "
            ):
                continue
            events[row["car_id"], scenario].append(
                {
                    k: float(row[k])
                    for k in ("time_s", "x_m", "speed_mps", "gear", "throttle", "brake")
                }
            )
    return events


def replay(binary, rate):
    panels = json.loads(PANELS.read_text())["panels"]
    selection = [arg for p in panels for arg in ("--car", p["car_id"])]
    with tempfile.TemporaryDirectory() as directory:
        trace = Path(directory) / "samples.csv"
        raw = subprocess.check_output(
            [binary, *selection, "--dt", str(1 / rate), "--trace-csv", trace]
        )
        results = {row["car_id"]: row for row in json.loads(raw)}
        events = read_traces(trace)

    checked = []
    for p in panels:
        car = p["car_id"]
        metrics = {m["name"]: m for m in results[car]["metrics"]}
        for endpoint in p["endpoints"]:
            name = endpoint["metric"]
            if name == "120–0 km/h":
                rows = events[car, "prebrake"]
                if (
                    not rows
                    or rows[0]["speed_mps"] != 37.5
                    or any(r["throttle"] != 0 or r["brake"] != 1 for r in rows)
                ):
                    raise ValueError(f"{car}: missing full braking from 135 km/h")
                value = crossing(rows, 0.1, "x_m", False) - crossing(
                    rows, 120 / 3.6, "x_m", False
                )
            else:
                recovery = name.startswith("80–120 km/h from gear ")
                if not recovery and name != "80–120 km/h":
                    raise ValueError(f"{car}: unsupported rolling metric {name}")
                rows = events[car, name if recovery else "launch"]
                if (
                    not rows
                    or rows[0]["speed_mps"] >= 80 / 3.6
                    or any(r["throttle"] != 1 or r["brake"] != 0 for r in rows)
                ):
                    raise ValueError(
                        f"{car}: full throttle must precede the lower speed gate"
                    )
                if recovery and (
                    rows[0]["gear"] != int(name.split()[-1])
                    or any(b["gear"] < a["gear"] for a, b in itertools.pairwise(rows))
                ):
                    raise ValueError(
                        f"{car}: wrong starting gear or downshift in {name}"
                    )
                value = crossing(rows, 120 / 3.6, "time_s", True) - crossing(
                    rows, 80 / 3.6, "time_s", True
                )
            metric = metrics[name]
            references = [metric["reference"]]
            references.extend(
                item["reference"] for item in metric.get("additional_references", [])
            )
            matching = [
                r
                for r in references
                if r and r.get("source_test_id") == p["source_test_id"]
            ]
            if (
                len(matching) != 1
                or matching[0]["value"] != endpoint["value"]
                or metric["unit"] != endpoint["unit"]
            ):
                raise ValueError(f"{car}: source value or unit mismatch for {name}")
            # The recorder prints six fractional digits for time, distance and speed.
            if not math.isclose(value, metric["value"], rel_tol=0, abs_tol=1e-5):
                raise ValueError(
                    f"{car}: {name} differs from independently interpolated trace"
                )
            checked.append(
                {
                    "car_id": car,
                    "metric": name,
                    "unit": metric["unit"],
                    "observed": endpoint["value"],
                    "simulated": metric["value"],
                    "from_trace": value,
                }
            )
    return checked


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    print(
        json.dumps(
            {rate: replay(args.binary.resolve(), rate) for rate in (120, 240)}, indent=2
        )
    )

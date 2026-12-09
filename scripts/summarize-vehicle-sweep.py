#!/usr/bin/env python3
"""Export a complete vehicle_test --all --top-speed sweep to CSV."""
import argparse
import csv
import json
import math
from pathlib import Path

CATALOG = Path(__file__).resolve().parents[1] / "assets" / "cars" / "catalog.json"
EXPECTED_VEHICLES = 1262

# These are the published JSON metric names and units, followed by their CSV labels.
METRICS = (
    ("0–60 mph", "s", "zero_to_60_mph_s"),
    ("0–100 km/h", "s", "zero_to_100_kmh_s"),
    ("0–100 mph", "s", "zero_to_100_mph_s"),
    ("quarter-mile elapsed", "s", "quarter_mile_s"),
    ("quarter-mile exit speed", "mph", "quarter_mile_exit_mph"),
    ("quarter-mile final 66-ft average", "mph", "quarter_mile_final_66_ft_mph"),
    ("60–0 mph", "ft", "brake_60_to_0_mph_ft"),
    ("70–0 mph", "ft", "brake_70_to_0_mph_ft"),
    ("100–0 mph", "ft", "brake_100_to_0_mph_ft"),
    ("200-ft skidpad", "g", "skidpad_200_ft_g"),
    ("top speed", "mph", "terminal_speed_mph"),
)
COLUMNS = (
    "car_id", "car_name", "asset_source", "physical_profile", "dt_s",
    *(column for _, _, column in METRICS),
    "terminal_stop_reason",
)


def sweep_rows(catalog, reports):
    cars = catalog["cars"]
    if catalog["total_cars"] != EXPECTED_VEHICLES or len(cars) != EXPECTED_VEHICLES:
        raise ValueError(f"expected a catalog of exactly {EXPECTED_VEHICLES:,} cars")
    if not isinstance(reports, list) or len(reports) != EXPECTED_VEHICLES:
        raise ValueError(f"expected exactly {EXPECTED_VEHICLES:,} benchmark reports")

    car_ids = [car["id"] for car in cars]
    report_ids = [report["car_id"] for report in reports]
    if len(set(car_ids)) != EXPECTED_VEHICLES:
        raise ValueError("duplicate vehicle ID in the catalog")
    if len(set(report_ids)) != EXPECTED_VEHICLES:
        raise ValueError("duplicate vehicle ID in the benchmark reports")
    for line, (expected, actual) in enumerate(zip(car_ids, report_ids), start=1):
        if actual != expected:
            raise ValueError(f"report {line}: expected catalog ID {expected!r}, got {actual!r}")

    for car, report in zip(cars, reports):
        car_id = car["id"]
        metrics = report["metrics"]
        by_name = {metric["name"]: metric for metric in metrics}
        if len(by_name) != len(metrics):
            raise ValueError(f"{car_id}: duplicate benchmark metric")
        row = {
            "car_id": car_id,
            "car_name": car["name"],
            "asset_source": car["game"],
            "physical_profile": report["physical_profile"],
            "dt_s": report["dt_s"],
        }
        for name, unit, column in METRICS:
            metric = by_name.get(name)
            if metric is None or metric.get("unit") != unit or "value" not in metric:
                raise ValueError(f"{car_id}: expected benchmark metric {name!r} in {unit}")
            value = metric["value"]
            if value is not None and (type(value) not in (int, float) or not math.isfinite(value)):
                raise ValueError(f"{car_id}: nonnumeric value for benchmark metric {name!r}")
            row[column] = value

        terminal = report.get("top_speed")
        stop = terminal.get("stop") if isinstance(terminal, dict) else None
        if stop not in ("stable_window", "time_limit"):
            raise ValueError(f"{car_id}: missing or invalid terminal result; use --top-speed")
        if (stop == "stable_window") != (row["terminal_speed_mph"] is not None):
            raise ValueError(f"{car_id}: terminal speed disagrees with stop reason {stop!r}")
        row["terminal_stop_reason"] = stop
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("benchmark_json", type=Path, help="JSON from vehicle_test --all --top-speed")
    parser.add_argument("output_csv", type=Path, help="destination CSV")
    parser.add_argument("--catalog", type=Path, default=CATALOG, help="catalog JSON to match")
    args = parser.parse_args()

    try:
        if args.output_csv.resolve() in (args.catalog.resolve(), args.benchmark_json.resolve()):
            raise ValueError("CSV destination must differ from the JSON input paths")
        catalog = json.loads(args.catalog.read_text(encoding="utf-8"))
        reports = json.loads(args.benchmark_json.read_text(encoding="utf-8"))
        rows = list(sweep_rows(catalog, reports))
        with args.output_csv.open("w", encoding="utf-8", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=COLUMNS, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    except (OSError, KeyError, TypeError, ValueError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

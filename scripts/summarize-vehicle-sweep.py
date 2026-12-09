#!/usr/bin/env python3
"""Export a complete vehicle_test --all --top-speed sweep and reference coverage."""
import argparse
import csv
import json
import math
from collections import Counter, defaultdict
from pathlib import Path
from statistics import mean

CATALOG = Path(__file__).resolve().parents[1] / "assets" / "cars" / "catalog.json"

# These are the published JSON metric names and units, followed by their CSV labels.
METRICS = (
    ("0–60 mph", "s", "zero_to_60_mph_s"),
    ("0–100 km/h", "s", "zero_to_100_kmh_s"),
    ("80–120 km/h", "s", "rolling_80_to_120_kmh_s"),
    ("0–100 mph", "s", "zero_to_100_mph_s"),
    ("standing 400 m", "s", "standing_400_m_s"),
    ("quarter-mile elapsed", "s", "quarter_mile_s"),
    ("quarter-mile exit speed", "mph", "quarter_mile_exit_mph"),
    ("quarter-mile final 66-ft average", "mph", "quarter_mile_final_66_ft_mph"),
    ("60–0 mph", "ft", "brake_60_to_0_mph_ft"),
    ("70–0 mph", "ft", "brake_70_to_0_mph_ft"),
    ("100–0 mph", "ft", "brake_100_to_0_mph_ft"),
    ("120–0 km/h", "m", "brake_120_to_0_kmh_m"),
    ("200-ft skidpad", "g", "skidpad_200_ft_g"),
    ("top speed", "mph", "terminal_speed_mph"),
)
COLUMNS = (
    "car_id", "car_name", "asset_source", "physical_profile", "dt_s",
    *(column for _, _, column in METRICS),
    "terminal_stop_reason",
)
ROUND_OFF_ABS_TOL = 1e-8
SIMULATED_CSV_FIELDS = {column for _, _, column in METRICS}
SIMULATED_COMPARISON_FIELDS = {"simulated_value", "delta", "simulated_governor_mph"}
SIMULATED_AGGREGATE_FIELDS = {"mean_signed_error", "mean_absolute_error", "largest_asset_absolute_error"}

# Source kind and independence are separate. In particular, one instrumented
# result informed the current lateral tire model, while the other endpoints
# from the same MotorTrend test were held out of that fit.
REFERENCE_ROLES = {
    "instrumented": "independent_measurement",
    "manufacturer test": "independent_measurement",
    "manufacturer claim": "published_claim",
    "publication estimate": "published_estimate",
    "publisher-reported figure": "published_origin_unspecified",
    "electronic governor setting": "shared_model_input",
}
CALIBRATION_TARGETS = {
    (
        "midnight-club-3-remix/mc3_vp_350z_04", "200-ft skidpad",
        "https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison",
    ):
        "The 0.87 g MotorTrend result was used to set the 350Z lateral grip coefficient.",
    (
        "midnight-club-3-remix/mc3_vp_viper_03", "70–0 mph",
        "https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/",
    ):
        "This 153-ft stop was used to set the Viper's effective service-braking coefficient.",
    (
        "midnight-club-los-angeles/mcla_vp_chv_corvettez06_07", "70–0 mph",
        "https://www.caranddriver.com/reviews/comparison-test/a15389157/2007-chevrolet-corvette-z06-vs-2007-lotus-exige-s-2007-porsche-911-gt3-comparison-tests/",
    ):
        "This 153-ft stop was used to set the Z06's effective service-braking coefficient.",
}
# These nine observations were consulted when choosing between the incumbent
# engine, native GT1 torque and a peak-scaled GT1 shape.
ENGINE_SELECTION_ENDPOINTS = {
    ("gran-turismo/gt_simulation_ccrvn",
     "https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/"):
        {"0–60 mph", "0–100 mph", "quarter-mile elapsed", "top speed"},
    ("gran-turismo/gt_simulation_ld7cn",
     "https://www.motortrend.com/reviews/aston-martin-db7-and-db7-volante"):
        {"0–60 mph", "quarter-mile elapsed"},
    ("gran-turismo/gt_simulation_dvpgn",
     "https://www.motortrend.com/reviews/1997-dodge-viper-gts"):
        {"0–60 mph", "quarter-mile elapsed", "top speed"},
}
MODEL_SCOPES = {
    "1994 US five-speed GS-R coupe represents the year-unspecified GT1 GS-R": "representative_configuration",
    "US 1997 coupe acceleration proxy; GT1 ratings and gears match the US engine, while SPEC dimensions differ":
        "partial_configuration_match",
    "same model year, Grand Sport coupe and LT4 six-speed; test car has optional Z51":
        "partial_configuration_match",
    "1997 US production GTS coupe represents the year-unspecified GT1 GTS with matching powertrain":
        "representative_configuration",
    "US launch coupe with matching supercharged six and five-speed manual represents the year-unspecified GT1 DB7":
        "representative_configuration",
    "exact model year, trim and transmission": "same_configuration",
    "exact Japanese-market 1990 Honda NSX five-speed coupe": "same_configuration",
    "same US model year, Northstar 4.6 L and five-speed automatic": "same_configuration",
    "same model year, LS7 Z06 trim and six-speed manual": "same_configuration",
    "same US model year and powertrain configuration": "same_configuration",
    "exact road-car model with donor-game physical inputs": "same_road_model_donor_inputs",
    "same model year and body": "partial_configuration_match",
    "same model year, 4.3 L engine and roadster body": "partial_configuration_match",
    "standard 460 bhp Vanquish matched to asset; calendar-year 2004 also saw the separately badged S":
        "representative_configuration",
    "representative trim for asset": "representative_configuration",
    "same trim with optional limited-slip package unconfirmed for asset": "representative_configuration",
    "representative production model for asset labeled 2004": "representative_configuration",
    "same launch period, 1.4 L engine and CVT; representative trim": "representative_configuration",
    "same generation and model year, US test of a Japanese-market asset": "market_proxy",
    "same model year and supercharged grade, UK claim for North American profile": "market_proxy",
    "US AP1 launch model proxy for the 1999 Japanese S2000": "year_and_market_proxy",
    "same generation, US model year 2004 proxy for Japanese-market 2003 Touring": "year_and_market_proxy",
    "same generation, US specimen of unspecified model year for Japanese-market 2002 Prius G":
        "year_and_market_proxy",
    "US model year 2001 ZE1 five-speed proxy for Japanese-market 1999 Insight": "year_and_market_proxy",
    "earlier model-year proxy for 2004 Vanquish": "model_year_proxy",
    "June 2002 European CVT launch specification for the same grade with a 2001 game label":
        "model_year_proxy",
    "same standard road variant and R230 body": "same_configuration",
    "same CLK 63 AMG Black Series, sold as MY2008 in the US": "same_configuration",
}


SUPPLEMENTAL_SCOPES = {
    "same_configuration", "same_road_model_donor_inputs", "market_proxy",
    "model_year_proxy", "year_and_market_proxy",
}


def source_match_scope(reference, observation, location):
    if "source_test_id" not in reference:
        model_match = reference["model_match"]
        if model_match not in MODEL_SCOPES:
            raise ValueError(f"{location}: unknown published configuration scope {model_match!r}")
        return MODEL_SCOPES[model_match]

    scope = reference.get("match_scope")
    if (scope not in SUPPLEMENTAL_SCOPES or reference.get("independent") is not True
            or reference["kind"] != "instrumented"):
        raise ValueError(f"{location}: invalid supplemental scope or independence")
    for field in ("source_test_id", "source_metric", "source_region", "transmission"):
        value = reference.get(field)
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"{location}: missing supplemental {field}")
        observation[field] = value
    for field in ("test_model_year", "test_gear_count"):
        value = reference.get(field)
        if type(value) is not int or value <= 0:
            raise ValueError(f"{location}: invalid supplemental {field}")
        observation[field] = value
    if "source_timing" in reference:
        observation["source_timing"] = reference["source_timing"]
    return scope


def sweep_rows(catalog, reports):
    cars = catalog["cars"]
    expected_count = catalog["total_cars"]
    if expected_count <= 0 or len(cars) != expected_count:
        raise ValueError("catalog size disagrees with its declared total")
    if not isinstance(reports, list) or len(reports) != expected_count:
        raise ValueError(f"expected exactly {expected_count:,} benchmark reports")

    car_ids = [car["id"] for car in cars]
    report_ids = [report["car_id"] for report in reports]
    if len(set(car_ids)) != expected_count:
        raise ValueError("duplicate vehicle ID in the catalog")
    if len(set(report_ids)) != expected_count:
        raise ValueError("duplicate vehicle ID in the benchmark reports")
    for line, (expected, actual) in enumerate(zip(car_ids, report_ids), start=1):
        if actual != expected:
            raise ValueError(f"report {line}: expected catalog ID {expected!r}, got {actual!r}")

    for car, report in zip(cars, reports):
        car_id = car["id"]
        if report.get("added_payload_kg", 0.0) != 0.0 or report.get("test_load") is not None:
            raise ValueError(f"{car_id}: canonical fleet export requires the catalog operating mass")
        if report.get("lateral_mu_override") is not None:
            raise ValueError(f"{car_id}: canonical fleet export requires the catalog tire grip")
        if report.get("skidpad_start", "chained") != "chained":
            raise ValueError(f"{car_id}: canonical fleet export requires the chained skidpad start")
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


def finite_number(value):
    return type(value) in (int, float) and math.isfinite(value)


def same_sign(actual, expected):
    return (actual == 0) == (expected == 0) and math.copysign(1, actual) == math.copysign(1, expected)


def reference_match(report, metric, simulation_protocol, result):
    reference = result.get("reference")
    reported_delta = result.get("delta")
    car_id, name = report["car_id"], metric["name"]
    location = f"{car_id}: {name}"
    if reference is None:
        if reported_delta is not None:
            raise ValueError(f"{location}: reported delta without a reference")
        return None
    if not isinstance(reference, dict):
        raise TypeError(f"{location}: invalid reference metadata")

    for field in ("kind", "model_match", "configuration", "published", "source", "protocol"):
        if not isinstance(reference.get(field), str) or not reference[field].strip():
            raise ValueError(f"{location}: missing reference {field}")
    original = reference["value"]
    if not finite_number(original):
        raise ValueError(f"{location}: nonnumeric reference value")
    value = metric["value"]
    delta = None if value is None else value - original
    if delta is None:
        if reported_delta is not None:
            raise ValueError(f"{location}: reported delta for an unavailable simulation")
    elif (
        not finite_number(reported_delta)
        or not same_sign(reported_delta, delta)
        or not math.isclose(reported_delta, delta, rel_tol=1e-12, abs_tol=1e-12)
    ):
        raise ValueError(f"{location}: reported delta disagrees with simulated minus published")

    observation = {
        "metric": name,
        "unit": metric["unit"],
        "reference_kind": reference["kind"],
        "published_value": original,
        "configuration": reference["configuration"],
        "published": reference["published"],
        "source": reference["source"],
        "reference_protocol": reference["protocol"],
    }
    if "note" in reference:
        observation["reference_note"] = reference["note"]
    calibration = CALIBRATION_TARGETS.get((car_id, name, reference["source"]))
    model_match = reference["model_match"]
    scope = source_match_scope(reference, observation, location)
    if reference["kind"] not in REFERENCE_ROLES:
        raise ValueError(f"{location}: unknown published evidence kind {reference['kind']!r}")
    comparison = {
        "car_id": car_id,
        "physical_profile": report["physical_profile"],
        "simulation_protocol": simulation_protocol,
        "model_match": model_match,
        "match_scope": scope,
        "comparison_role": "calibration_target" if calibration else REFERENCE_ROLES[reference["kind"]],
        "simulated_value": value,
        "delta": delta,
    }
    if calibration:
        comparison["calibration_note"] = calibration
    elif name in ENGINE_SELECTION_ENDPOINTS.get((car_id, reference["source"]), ()):
        comparison["comparison_role"] = "model_selection_control"
        comparison["selection_note"] = "This observed endpoint informed the GT1 stock engine method comparison."
    if reference["kind"] == "electronic governor setting":
        comparison["simulated_governor_mph"] = report["top_speed"].get("vehicle_governor_mph")
    return observation, comparison


def reference_coverage(observations, classifier):
    by_label = defaultdict(list)
    for index, observation in enumerate(observations):
        for comparison in observation["comparisons"]:
            by_label[classifier(observation, comparison)].append((index, observation, comparison))
    return {
        label: {
            "catalog_ids": len({comparison["car_id"] for _, _, comparison in entries}),
            "sources": len({observation["source"] for _, observation, _ in entries}),
            "published_observations": len({index for index, _, _ in entries}),
            "comparisons": len(entries),
            "scored_comparisons": sum(comparison["delta"] is not None for _, _, comparison in entries),
        }
        for label, entries in sorted(by_label.items())
    }


def measured_errors(observations):
    """Weight each measured endpoint once even when several game assets share it."""
    groups = defaultdict(list)
    for observation in observations:
        scopes = defaultdict(list)
        for case in observation["comparisons"]:
            if case["comparison_role"] == "independent_measurement" and case["delta"] is not None:
                scopes[case["match_scope"]].append(case)
        for scope, cases in scopes.items():
            groups[scope, observation["metric"], observation["unit"]].append(cases)

    errors = defaultdict(dict)
    for (scope, metric, unit), endpoints in sorted(groups.items()):
        cases = [case for endpoint in endpoints for case in endpoint]
        errors[scope][metric] = {
            "unit": unit,
            "published_observations": len(endpoints),
            "catalog_ids": len({case["car_id"] for case in cases}),
            "asset_comparisons": len(cases),
            "mean_signed_error": mean(mean(c["delta"] for c in e) for e in endpoints),
            "mean_absolute_error": mean(mean(abs(c["delta"]) for c in e) for e in endpoints),
            "largest_asset_absolute_error": max(abs(c["delta"]) for c in cases),
        }
    return dict(errors)


def reference_report(reports):
    rows_by_metric = defaultdict(Counter)
    metric_units = {}
    protocols = {}
    observations = {}
    for report in reports:
        protocol = report["protocol"]
        if not isinstance(protocol, str) or not protocol.strip():
            raise ValueError(f"{report['car_id']}: missing simulation protocol")
        if not finite_number(report["dt_s"]) or report["dt_s"] <= 0:
            raise ValueError(f"{report['car_id']}: invalid timestep")
        protocol_index = protocols.setdefault(protocol, len(protocols))
        for metric in report["metrics"]:
            name, unit, value = metric["name"], metric["unit"], metric["value"]
            if not isinstance(unit, str) or not unit.strip():
                raise ValueError(f"{report['car_id']}: missing units for {name!r}")
            if value is not None and not finite_number(value):
                raise ValueError(f"{report['car_id']}: nonnumeric value for benchmark metric {name!r}")
            if metric_units.setdefault(name, unit) != unit:
                raise ValueError(f"{report['car_id']}: inconsistent units for {name!r}")
            counts = rows_by_metric[name]
            counts["run"] += 1
            counts["available"] += value is not None
            additional = metric.get("additional_references", [])
            if not isinstance(additional, list):
                raise TypeError(f"{report['car_id']}: invalid additional references for {name!r}")
            metric_sources = set()
            for result in [metric, *additional]:
                if not isinstance(result, dict):
                    raise TypeError(f"{report['car_id']}: invalid reference for {name!r}")
                match = reference_match(report, metric, protocol_index, result)
                if match is None:
                    if result is not metric:
                        raise ValueError(f"{report['car_id']}: missing additional reference for {name!r}")
                    continue
                observation, comparison = match
                # One published endpoint can be attached to several game assets.
                source_id = observation.get("source_test_id")
                if source_id is None:
                    key = ("curated", observation["source"], observation["configuration"], name, unit)
                else:
                    key = ("supplemental", source_id, observation["configuration"],
                           observation["source_metric"], unit)
                if key in metric_sources:
                    raise ValueError(f"{report['car_id']}: duplicate published observation for {name!r}")
                metric_sources.add(key)
                original, comparisons = observations.setdefault(key, (observation, []))
                if original != observation:
                    raise ValueError(f"{report['car_id']}: inconsistent published observation for {name!r}")
                comparisons.append(comparison)
            counts["with_reference"] += bool(metric_sources)

    reference_rows = [observation | {"comparisons": comparisons}
                      for observation, comparisons in observations.values()]
    all_ids = {c["car_id"] for r in reference_rows for c in r["comparisons"]}
    return {
        "schema": 1,
        "catalog_ids": len(reports),
        "catalog_ids_with_references": len(all_ids),
        "catalog_ids_without_references": len(reports) - len(all_ids),
        "sources": len({r["source"] for r in reference_rows}),
        "published_observations": len(reference_rows),
        "dt_s_counts": {str(dt): count for dt, count in sorted(Counter(r["dt_s"] for r in reports).items())},
        "terminal_stop_counts": dict(sorted(Counter(r["top_speed"]["stop"] for r in reports).items())),
        "metrics": {name: {"unit": metric_units[name], "run": counts["run"],
                           "available": counts["available"], "unavailable": counts["run"] - counts["available"],
                           "with_reference": counts["with_reference"]}
                    for name, counts in rows_by_metric.items()},
        "reference_kinds": reference_coverage(reference_rows, lambda r, _: r["reference_kind"]),
        "comparison_roles": reference_coverage(reference_rows, lambda _, c: c["comparison_role"]),
        "match_scopes": reference_coverage(reference_rows, lambda _, c: c["match_scope"]),
        "independent_errors_by_match_scope": measured_errors(reference_rows),
        "simulation_protocols": list(protocols),
        "observations": reference_rows,
    }


def simulated_value_matches(actual, expected):
    if actual is None or expected is None:
        return actual is expected
    return (
        finite_number(actual)
        and finite_number(expected)
        and same_sign(actual, expected)
        and math.isclose(actual, expected, rel_tol=0.0, abs_tol=ROUND_OFF_ABS_TOL)
    )


def check_csv(path, rows):
    with path.open(encoding="utf-8", newline="") as source:
        reader = csv.reader(source)
        if tuple(next(reader, [])) != COLUMNS:
            raise ValueError(f"{path}: unexpected CSV columns")
        for line, row in enumerate(rows, start=2):
            expected_fields = next(reader, [])
            if len(expected_fields) != len(COLUMNS):
                raise ValueError(f"{path}:{line}: missing row or invalid field count for {row['car_id']}")
            for field, expected in zip(COLUMNS, expected_fields, strict=True):
                actual = row[field]
                if field in SIMULATED_CSV_FIELDS:
                    try:
                        expected = None if expected == "" else float(expected)
                    except ValueError as exc:
                        raise ValueError(f"{path}:{line}: invalid numeric field {field}: {expected!r}") from exc
                    matches = simulated_value_matches(actual, expected)
                else:
                    matches = str(actual) == expected
                if not matches:
                    raise ValueError(
                        f"{path}:{line}: {row['car_id']} {field}: tracked {expected!r}, replay {actual!r}"
                    )
        if next(reader, None) is not None:
            raise ValueError(f"{path}: surplus CSV rows after the catalog")


def simulated_report_field(path):
    return (
        len(path) == 5
        and path[0] == "observations"
        and path[2] == "comparisons"
        and path[-1] in SIMULATED_COMPARISON_FIELDS
    ) or (
        len(path) == 4
        and path[0] == "independent_errors_by_match_scope"
        and path[-1] in SIMULATED_AGGREGATE_FIELDS
    )


def check_report(actual, expected, path=()):
    location = ".".join(map(str, path)) or "report"
    if type(actual) is type(expected):
        if isinstance(actual, dict):
            if actual.keys() != expected.keys():
                raise ValueError(f"{location}: tracked and replay report keys differ")
            for key in actual:
                check_report(actual[key], expected[key], (*path, key))
            return
        if isinstance(actual, list):
            if len(actual) != len(expected):
                raise ValueError(f"{location}: tracked {len(expected)} items, replay {len(actual)} items")
            for index, (left, right) in enumerate(zip(actual, expected, strict=True)):
                check_report(left, right, (*path, index))
            return
    if simulated_report_field(path):
        matches = simulated_value_matches(actual, expected)
    else:
        matches = type(actual) is type(expected) and actual == expected
    if not matches:
        raise ValueError(f"{location}: tracked {expected!r}, replay {actual!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("benchmark_json", type=Path, help="JSON from vehicle_test --all --top-speed")
    parser.add_argument("output_csv", type=Path, help="destination CSV, or tracked CSV with --check")
    parser.add_argument("--catalog", type=Path, default=CATALOG, help="catalog JSON to match")
    parser.add_argument("--reference-report", type=Path, help="published coverage and deltas JSON, required for --check")
    parser.add_argument("--check", action="store_true", help="verify both tracked exports without writing")
    args = parser.parse_args()

    try:
        inputs = {args.catalog.resolve(), args.benchmark_json.resolve()}
        if args.output_csv.resolve() in inputs:
            raise ValueError("CSV destination must differ from the JSON input paths")
        if args.reference_report and args.reference_report.resolve() in inputs | {args.output_csv.resolve()}:
            raise ValueError("reference report destination must differ from the CSV and JSON input paths")
        catalog = json.loads(args.catalog.read_text(encoding="utf-8"))
        reports = json.loads(args.benchmark_json.read_text(encoding="utf-8"))
        rows = list(sweep_rows(catalog, reports))
        coverage = reference_report(reports) if args.reference_report else None
        if args.check:
            if not args.reference_report:
                raise ValueError("--check requires --reference-report")
            check_csv(args.output_csv, rows)
            check_report(coverage, json.loads(args.reference_report.read_text(encoding="utf-8")))
            print(f"Verified {len(rows):,} fleet rows and {coverage['published_observations']} reference observations")
            return
        with args.output_csv.open("w", encoding="utf-8", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=COLUMNS, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        if args.reference_report:
            data = json.dumps(coverage, ensure_ascii=False, indent=2, allow_nan=False)
            args.reference_report.write_text(data + "\n", encoding="utf-8")
    except (OSError, KeyError, TypeError, ValueError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

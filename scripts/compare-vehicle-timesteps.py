#!/usr/bin/env python3
"""Audit numerical agreement between two full vehicle_test sweeps."""
import argparse
import hashlib
import json
import math
from collections import Counter, defaultdict
from pathlib import Path


def read(path):
    def reject_constant(value):
        raise ValueError(f"{path}: invalid JSON numeric constant {value}")

    return json.loads(path.read_bytes(), parse_constant=reject_constant)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def is_number(value):
    return type(value) in (int, float) and math.isfinite(value)


def summary(values):
    """Nearest-rank absolute differences. The ID breaks ties deterministically."""
    if not values:
        return {}
    ranked = sorted((abs(delta), identity, delta) for identity, delta in values)
    n = len(ranked)
    return {
        "paired": n,
        "exact": sum(delta == 0 for _, _, delta in ranked),
        **{
            label: ranked[math.ceil(probability * n) - 1][0]
            for label, probability in (
                ("p50_abs_delta", 0.5),
                ("p95_abs_delta", 0.95),
                ("p99_abs_delta", 0.99),
            )
        },
        "largest": [
            {"id": identity, "fine_minus_coarse": delta}
            for _, identity, delta in reversed(ranked[-5:])
        ],
    }


def metrics(report):
    items = report["metrics"]
    data = {item["name"]: item for item in items}
    require(len(data) == len(items), f"{report['car_id']}: duplicate metric names")
    return data


def compare(catalog, coarse, fine, coarse_hz, fine_hz):
    ids = [item["id"] for item in catalog["cars"]]
    n = len(ids)
    require(n == catalog["total_cars"] == len(set(ids)), "catalog IDs must be unique")
    for rows, hz in ((coarse, coarse_hz), (fine, fine_hz)):
        require([row["car_id"] for row in rows] == ids, f"{hz} Hz catalog ID/order mismatch")
        require(all(row["dt_s"] == 1.0 / hz for row in rows), f"{hz} Hz timestep mismatch")

    differences = defaultdict(list)
    extras = defaultdict(list)
    flips = defaultdict(list)
    both_null = Counter()
    units = {}
    terminal_stops = Counter()
    terminal_gear_changes = []
    terminal_timeouts = []
    skidpad_target_changes = []
    for a, b in zip(coarse, fine, strict=True):
        identity = a["car_id"]
        require(a.get("skidpad_start", "chained") == b.get("skidpad_start", "chained"),
                f"{identity}: skidpad start differs")
        for field in (
            "physical_profile", "steering_lock_rad", "rpm_source", "protocol",
            "added_payload_kg", "test_load", "operating_mass_kg", "longitudinal_mu", "lateral_mu",
            "cvt_forward_ratio",
        ):
            require(a.get(field) == b.get(field), f"{identity}: {field} differs")
        left, right = metrics(a), metrics(b)
        require(list(left) == list(right), f"{identity}: compared metric names/order differ")
        for name, x in left.items():
            y = right[name]
            require(x["unit"] == y["unit"] == units.setdefault(name, x["unit"]),
                    f"{identity}: mismatched unit for {name}")
            require(x["reference"] == y["reference"], f"{identity}: mismatched reference for {name}")
            extra_references = [
                [entry["reference"] for entry in metric.get("additional_references", [])]
                for metric in (x, y)
            ]
            require(extra_references[0] == extra_references[1],
                    f"{identity}: mismatched additional references for {name}")
            one, two = x["value"], y["value"]
            require(all(value is None or is_number(value) for value in (one, two)),
                    f"{identity}: nonfinite or invalid metric {name}")
            if one is None and two is None:
                both_null[name] += 1
            elif one is None or two is None:
                flips[name].append({"id": identity, "coarse": one, "fine": two})
            else:
                differences[name].append((identity, two - one))

        t0, t1 = a["top_speed"], b["top_speed"]
        terminal_stops[f"{t0['stop']} → {t1['stop']}"] += 1
        if "time_limit" in (t0["stop"], t1["stop"]):
            terminal_timeouts.append({
                "id": identity,
                "coarse": t0["stop"],
                "fine": t1["stop"],
                "coarse_window_mean_mph": t0["window"]["mean_mph"],
                "fine_window_mean_mph": t1["window"]["mean_mph"],
            })
        for report, terminal in ((a, t0), (b, t1)):
            stable = terminal["stop"] == "stable_window"
            require(terminal["stop"] in {"stable_window", "time_limit"},
                    f"{identity}: invalid terminal reason")
            require((metrics(report)["top speed"]["value"] is not None) == stable,
                    f"{identity}: terminal stop/value mismatch")
        for field in ("elapsed_s", "peak_observed_mph"):
            extras[f"terminal.{field}"].append((identity, t1[field] - t0[field]))
        w0, w1 = t0["window"], t1["window"]
        for field in ("mean_mph", "minimum_mph", "maximum_mph", "mean_change_mph"):
            extras[f"terminal.window.{field}"].append((identity, w1[field] - w0[field]))
        gears = [(w["lowest_gear"], w["highest_gear"]) for w in (w0, w1)]
        if gears[0] != gears[1]:
            terminal_gear_changes.append({"id": identity, "coarse": gears[0], "fine": gears[1]})
        if a["skidpad"] and b["skidpad"]:
            s0, s1 = a["skidpad"], b["skidpad"]
            v0, v1 = s0["target_speed_mps"], s1["target_speed_mps"]
            for field in ("target_speed_mps", "mean_radius_m", "lap_time_s", "timed_lap_g"):
                extras[f"skidpad.{field}"].append((identity, s1[field] - s0[field]))
            if v0 != v1:
                skidpad_target_changes.append({"id": identity, "coarse": v0, "fine": v1})
            else:
                extras["skidpad.same_target.lateral_g"].append(
                    (identity, s1["lateral_g"] - s0["lateral_g"])
                )
    return {
        "catalog_count": n,
        "coarse_hz": coarse_hz,
        "fine_hz": fine_hz,
        "metrics": {
            name: {
                "unit": unit,
                "both_null": both_null[name],
                "resolved_flips": flips[name],
                **summary(differences[name]),
            }
            for name, unit in units.items()
        },
        "additional_checks": {name: summary(values) for name, values in extras.items()},
        "skidpad_target_changes": skidpad_target_changes,
        "terminal_stop_transitions": dict(terminal_stops),
        "terminal_gear_changes": terminal_gear_changes,
        "terminal_timeouts": terminal_timeouts,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("coarse", type=Path)
    parser.add_argument("fine", type=Path)
    parser.add_argument("--coarse-repeat", type=Path)
    parser.add_argument("--fine-repeat", type=Path)
    parser.add_argument("--coarse-hz", default=120, type=int)
    parser.add_argument("--fine-hz", default=240, type=int)
    args = parser.parse_args()
    require(0 < args.coarse_hz < args.fine_hz, "expected 0 < coarse Hz < fine Hz")
    files = {
        key: path for key in ("catalog", "coarse", "fine", "coarse_repeat", "fine_repeat")
        if (path := getattr(args, key)) is not None
    }
    hashes = {key: digest(path) for key, path in files.items()}
    verified = {}
    for key in ("coarse", "fine"):
        repeated = f"{key}_repeat"
        if repeated in hashes:
            require(hashes[key] == hashes[repeated], f"{key} rate repeat differs")
        verified[key] = repeated in hashes
    report = compare(
        *(read(files[key]) for key in ("catalog", "coarse", "fine")), args.coarse_hz, args.fine_hz
    )
    report["byte_for_byte_repeat_verified"] = verified
    report["sha256"] = hashes
    print(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()

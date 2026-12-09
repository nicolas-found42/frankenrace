"""Run the controlled dry vehicle benchmark for the baseline and two aero transfers."""

import argparse
import json
import math
import os
import statistics
import subprocess
from pathlib import Path

IDS = [
    "gran-turismo-4/gt4_" + code
    for code in (
        "acra0003",
        "bmw_0010",
        "bmw_0011",
        "bmw_0014",
        "bmw_0009",
        "mazd0013",
        "ford0006",
        "bmw_0003",
        "niss0004",
        "hond0031",
        "hond0064",
        "dodg0002",
        "niss0021",
        "lotu0010",
        "chev0010",
        "mbnz0018",
        "mazd0008",
        "mits0027",
    )
]
MODES = ("baseline", "drag", "split")
RESULTS = (
    "0–60 mph",
    "0–100 mph",
    "quarter-mile elapsed",
    "top speed",
    "70–0 mph",
    "200-ft skidpad",
    "300-ft skidpad",
)
ROAD_CDA = {
    "gt4_bmw_0010": (0.660, 0.7018),
    "gt4_bmw_0011": (0.683, 0.7073),
    "gt4_bmw_0014": (0.701, 0.7359),
    "gt4_bmw_0009": (0.6685, 0.6970333333333334),
    "gt4_acra0003": (0.570, 0.7267333333333333),
}
ROAD_TOP_MPH = {"gt4_ford0006": 205, "gt4_bmw_0009": 152, "gt4_acra0003": 163}


def unique_object(pairs):
    """Reject repeated keys before JSON decoding can discard a profile."""
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def check_ids(actual_ids, expected, scope):
    actual = set(actual_ids)
    if len(actual) != len(actual_ids) or actual != expected:
        raise ValueError(
            f"{scope} vehicle IDs differ: duplicates={len(actual_ids) - len(actual)}, "
            f"missing={sorted(expected - actual)}, unexpected={sorted(actual - expected)}"
        )


def run(root, stock):
    output = {}
    all_inputs = {}
    cohort = set(IDS)
    vehicles = [word for key in IDS for word in ("--car", key)]
    for mode in MODES:
        env = dict(os.environ, AERO_PROBE=mode)
        inputs = json.loads(
            subprocess.check_output([root / "vehicle_inputs"], env=env),
            object_pairs_hook=unique_object,
        )
        if mode == "baseline":
            missing_inputs = cohort - inputs.keys()
            if missing_inputs:
                raise ValueError(
                    f"baseline input profiles missing {sorted(missing_inputs)}"
                )
        else:
            check_ids(inputs.keys(), set(all_inputs["baseline"]), f"{mode} input")
        all_inputs[mode] = inputs
        metrics = json.loads(
            subprocess.check_output(
                [root / "vehicle_test", *vehicles, "--top-speed"], env=env
            )
        )
        check_ids([row["car_id"] for row in metrics], cohort, f"{mode} benchmark")
        output[mode] = {
            row["car_id"]: {
                "inputs": {
                    field: inputs[row["car_id"]][field]
                    for field in (
                        "drag_area_m2",
                        "lift_area_m2",
                        "probe_front_aero_share",
                        "road_load",
                        "front_weight",
                    )
                },
                "metrics": {
                    m["name"]: {k: m[k] for k in ("value", "reference")}
                    for m in row["metrics"]
                    if m["name"] in RESULTS or "skidpad" in m["name"]
                },
            }
            for row in metrics
        }
    protect = [
        car_id
        for car_id, profile in all_inputs["baseline"].items()
        if car_id.startswith("gran-turismo-4/") and profile["road_load"] is not None
    ]
    if len(protect) != 3:
        raise ValueError(
            f"expected three measured GT4 coastdown profiles, got {protect}"
        )
    for method in MODES[1:]:
        for car_id in protect:
            if all_inputs[method][car_id] != all_inputs["baseline"][car_id]:
                raise ValueError(
                    f"{method} changed measured coastdown profile {car_id}"
                )
    paired = {}
    for method in MODES[1:]:
        compare = {}
        for key in RESULTS:
            deltas = []
            reference_mae = []
            for car_id in IDS:
                old = output["baseline"][car_id]["metrics"].get(key, {})
                new = output[method][car_id]["metrics"].get(key, {})
                if old.get("value") is None or new.get("value") is None:
                    continue
                delta = new["value"] - old["value"]
                if not math.isfinite(delta):
                    raise ValueError(
                        f"{method} has non-finite {key} delta for {car_id}"
                    )
                deltas.append(delta)
                reference = old.get("reference")
                if reference:
                    error_before, error_after = [
                        abs(v["value"] - reference["value"]) for v in (old, new)
                    ]
                    reference_mae.append(
                        (car_id, reference["model_match"], error_before, error_after)
                    )
            if deltas:
                compare[key] = {
                    "count": len(deltas),
                    "min_median_max": [
                        min(deltas),
                        statistics.median(deltas),
                        max(deltas),
                    ],
                    "independent_reference_agreement": reference_mae,
                }
        paired[method] = compare
    prefix = "gran-turismo-4/"
    road_cda = {}
    for code, (reference, theory) in ROAD_CDA.items():
        car_id = prefix + code
        native = stock["ordinary"][car_id]
        prediction = {
            "effective_incumbent": output["baseline"][car_id]["inputs"]["drag_area_m2"],
            "width_default": theory,
            "native_area": native["equivalent_area_m2"][0],
            "force_preserving_area": 2
            * native["coefficient_n_per_mps_squared"][0]
            / 1.225,
        }
        road_cda[code] = {
            "reference_m2": reference,
            "predicted_m2": prediction,
            "absolute_error_m2": {
                method: abs(val - reference) for method, val in prediction.items()
            },
        }
    road_top = {}
    for code, reference in ROAD_TOP_MPH.items():
        prediction = {
            mode: output[mode][prefix + code]["metrics"]["top speed"]["value"]
            for mode in MODES
        }
        road_top[code] = {
            "reference_mph": reference,
            "predicted_mph": prediction,
            "absolute_error_mph": {
                method: abs(val - reference) for method, val in prediction.items()
            },
        }
    print(
        json.dumps(
            {
                "population": len(IDS),
                "paired": paired,
                "coastdown_profiles_preserved": sorted(protect),
                "physical_road_cda_controls": road_cda,
                "physical_road_cda_mae_m2": {
                    method: statistics.mean(
                        row["absolute_error_m2"][method] for row in road_cda.values()
                    )
                    for method in next(iter(road_cda.values()))["absolute_error_m2"]
                },
                "physical_road_top_speed_controls": road_top,
                "inputs_and_metrics": output,
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--binary-dir", type=Path, required=True)
    cli.add_argument("--stock-aero", type=Path, required=True)
    args = cli.parse_args()
    run(args.binary_dir, json.loads(args.stock_aero.read_text()))

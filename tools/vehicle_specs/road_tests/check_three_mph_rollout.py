#!/usr/bin/env python3
"""Verify the Acura CL 3-mph rollout receipt against two publisher captures."""
import argparse
import json
import math
from pathlib import Path

from screen import extract_candidates, parse_html, verified_capture

RECEIPT = Path(__file__).with_name("three_mph_rollout.json")
ROOT = RECEIPT.parents[3]
METRIC_SUFFIX = " (3-mph rollout)"


def check_captures(receipt, directory):
    expected = {
        observation["name"].removesuffix(METRIC_SUFFIX): observation
        for observation in receipt["observations"]
    }
    for kind in ("original_test", "exact_results_timing_footnote"):
        source = receipt["sources"][kind]
        data = verified_capture(directory / source["capture"], source["html_sha256"])
        candidates = extract_candidates(data, source["url"])
        matches = [
            panel for panel in candidates
            if (panel["vehicle"], panel["node_id"]) == (source["panel_label"], source["node_id"])
        ]
        if len(matches) != 1:
            raise ValueError(f"{kind}: expected exactly one CL panel")
        fields = matches[0]["acceleration"]["fields"]
        for metric, observation in expected.items():
            field = fields.get(metric, {})
            if field.get("value") != observation["value_s"]:
                raise ValueError(f"{kind}: wrong value for {metric}")
            if kind == "original_test" and field.get("row") != observation["original_row"]:
                raise ValueError(f"{kind}: wrong original row for {metric}")
        if kind == "exact_results_timing_footnote":
            verify_retro_note(data, source["node_id"])


def verify_retro_note(data, node_id):
    panels = [panel for panel in parse_html(data).panels if panel["node_id"] == node_id]
    fragments = (
        "Acura 3.2CL Type S test results from C/D , July 2002",
        "All test results adhere to our old procedure of using a 3-mph rollout",
    )
    if not any(all(fragment in " ".join(panel["parts"]) for fragment in fragments) for panel in panels):
        raise ValueError("The matching retrospective panel lacks its named July 2002 timing footnote")


def check_donor_identity(receipt):
    donor = json.loads((ROOT / "assets/gt_stock.json").read_bytes())[receipt["car_id"]]
    match = (
        donor["gear_count"] == 6
        and donor["gears"] == receipt["stock_donor_gears"]
        and donor["final_drive"] == receipt["stock_donor_final_drive"]
        and donor["reverse_ratio"] == receipt["stock_donor_reverse_ratio"]
    )
    if not match:
        raise ValueError("The GT4 stock gearbox no longer identifies the tested six-speed manual")


def check_benchmark(receipt, path):
    reports = json.loads(path.read_bytes())
    exact = [report for report in reports if report["car_id"] == receipt["car_id"]]
    if len(exact) != 1:
        raise ValueError("Expected exactly one CL Type-S benchmark row")
    for report in reports:
        names = {metric["name"] for metric in report["metrics"]}
        if report["car_id"] != receipt["car_id"] and any(name.endswith(METRIC_SUFFIX) for name in names):
            raise ValueError(f"Unverified 3-mph comparison for {report['car_id']}")
    report = exact[0]
    t3 = report["time_to_three_mph_s"]
    if t3 is None or not math.isfinite(t3) or t3 <= 0:
        raise ValueError("CL Type-S benchmark did not reach the 3 mph trigger")
    metrics = {row["name"]: row for row in report["metrics"]}
    for observation in receipt["observations"]:
        name, published = observation["name"], observation["value_s"]
        metric = metrics[name]
        reference = metric["reference"]
        standing = metrics[name.removesuffix(METRIC_SUFFIX)]
        if standing["reference"] is not None:
            raise ValueError(f"Duplicate zero-rollout reference for {name}")
        if reference["value"] != published or reference["source"] != receipt["sources"]["original_test"]["url"]:
            raise ValueError(f"Wrong CL publisher reference for {name}")
        if not math.isclose(metric["value"], standing["value"] - t3, rel_tol=0, abs_tol=1e-12):
            raise ValueError(f"Wrong timing origin for {name}")
        if not math.isclose(metric["delta"], metric["value"] - published, rel_tol=0, abs_tol=1e-12):
            raise ValueError(f"Wrong benchmark delta for {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captures", type=Path)
    parser.add_argument("--benchmark-json", type=Path)
    args = parser.parse_args()
    receipt = json.loads(RECEIPT.read_bytes())
    check_captures(receipt, args.captures)
    check_donor_identity(receipt)
    if args.benchmark_json:
        check_benchmark(receipt, args.benchmark_json)
    print("Verified the Acura CL original and 3-mph-tagged retrospective panels and six-speed donor")


if __name__ == "__main__":
    main()

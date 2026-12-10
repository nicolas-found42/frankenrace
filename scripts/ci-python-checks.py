#!/usr/bin/env python3
"""Run vehicle-spec checks in a duration-ordered worker pool.

Each tracked tools/**/test*.py runs in its own process unless it needs a
local-only fixture. Workers pull the longest remaining task, and their results
are merged into one report. Use --timings --report PATH to refresh weights.
"""

import argparse
import glob
import json
import os
import shlex
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# (name, seconds measured serially on an Apple-silicon laptop, command).
# The seconds only decide queue order. Refresh them with --timings when a check
# changes cost noticeably.
CHECKS = [
    (
        "source_comparison",
        0.775,
        (
            "python3 scripts/benchmark-vehicle-sources.py --output {tmp}/source-comparison.json"
            " && diff -u evidence/vehicle-source-comparison.json {tmp}/source-comparison.json"
        ),
    ),
    (
        "japan_grades",
        0.153,
        "python3 tools/vehicle_specs/japan_grades/probe.py --check",
    ),
    ("redlines", 0.131, "python3 tools/vehicle_specs/redlines/check.py"),
    (
        "compile_profiles",
        0.076,
        "python3 tools/vehicle_specs/compile_profiles.py --check",
    ),
    (
        "identity_benchmark",
        0.055,
        (
            "python3 scripts/benchmark-vehicle-identity.py --replay evidence/vehicle-identity/jev-replay.json"
            " --output {tmp}/identity-metrics.json"
            " && diff -u evidence/vehicle-identity/metrics.json {tmp}/identity-metrics.json"
        ),
    ),
    (
        "federal_receipts",
        0.055,
        "python3 tools/vehicle_specs/check_federal_receipts.py",
    ),
    (
        "height_sources",
        0.040,
        "python3 -B tools/vehicle_specs/height_sources.py --check",
    ),
    ("nsx_check", 0.042, "python3 -B tools/vehicle_specs/nsx.py --check"),
    (
        "mcla_mass_benchmark",
        0.042,
        (
            "python3 tools/carmodels/check_mcla_stock.py --benchmark > {tmp}/mcla-mass-benchmark.json"
            " && diff -u evidence/vehicle-sources/mcla-mass/benchmark.json {tmp}/mcla-mass-benchmark.json"
        ),
    ),
    (
        "gt_height",
        0.043,
        "python3 -B tools/carmodels/check_gt_height.py --receipt-only",
    ),
    (
        "mlit_audit",
        0.037,
        "python3 tools/vehicle_specs/japan_mlit/audit.py --check > {tmp}/mlit-candidates.json",
    ),
    (
        "screen_receipt",
        0.034,
        "python3 tools/vehicle_specs/road_tests/screen.py check-receipt evidence/vehicle-performance-validation.json",
    ),
    (
        "publisher_trial_default",
        0.034,
        (
            "python3 tools/vehicle_specs/road_tests/check_publisher_trial.py receipt"
            " evidence/vehicle-performance-validation.json"
        ),
    ),
    (
        "publisher_trial_fleet",
        0.033,
        (
            "python3 tools/vehicle_specs/road_tests/check_publisher_trial.py receipt"
            " evidence/vehicle-performance-validation.json"
            " --manifest tools/vehicle_specs/road_tests/fleet_publisher_new_tests.json"
        ),
    ),
    (
        "registry_receipts",
        0.021,
        "python3 tools/vehicle_specs/registry/check_receipts.py",
    ),
]

# Measured subprocess wall times, including interpreter startup and discovery.
# A new file uses the median weight until it has a measurement.
TEST_SECONDS = {
    "tools/carmodels/test_bake_cars.py": 0.058,
    "tools/carmodels/test_export_cars_3d.py": 0.366,
    "tools/carmodels/test_gt1_overhang.py": 0.062,
    "tools/carmodels/test_gt1_race_body.py": 0.051,
    "tools/carmodels/test_gt1_race_powertrain.py": 0.053,
    "tools/carmodels/test_gt4_generated_gears.py": 0.061,
    "tools/carmodels/test_gt4_iso.py": 0.136,
    "tools/carmodels/test_gt4_overhang.py": 0.075,
    "tools/carmodels/test_gt_height.py": 0.065,
    "tools/carmodels/test_mc3_overhang.py": 0.058,
    "tools/carmodels/test_mcla_drivetrain.py": 0.058,
    "tools/carmodels/test_mcla_stock.py": 0.059,
    "tools/carmodels/test_midnight_track.py": 0.051,
    "tools/carmodels/test_stock_replay_receipts.py": 0.072,
    "tools/vehicle_specs/japan_grades/test_probe.py": 0.189,
    "tools/vehicle_specs/oem_engine/test_adapter.py": 0.056,
    "tools/vehicle_specs/rdw/test_compare.py": 0.063,
    "tools/vehicle_specs/registry/test_check_receipts.py": 0.049,
    "tools/vehicle_specs/registry/test_roster.py": 0.061,
    "tools/vehicle_specs/road_tests/test_check_test_loads.py": 0.096,
    "tools/vehicle_specs/road_tests/test_km77_archive.py": 0.096,
    "tools/vehicle_specs/road_tests/test_measured_errors.py": 0.067,
    "tools/vehicle_specs/road_tests/test_motorweek.py": 0.126,
    "tools/vehicle_specs/road_tests/test_screen.py": 0.058,
    "tools/vehicle_specs/test_compilation.py": 0.092,
    "tools/vehicle_specs/test_gt4_oem_overhangs.py": 0.064,
    "tools/vehicle_specs/test_height_sources.py": 0.084,
    "tools/vehicle_specs/test_japan_steering.py": 0.080,
    "tools/vehicle_specs/test_reverse_overrides.py": 0.063,
    "tools/vehicle_specs/toyota/test_lineage.py": 0.134,
}

# External archives downloaded by epa/fetch.py are absent in a fresh checkout.
LOCAL_ONLY = {
    "tools/vehicle_specs/epa/test_ingest.py": "requires gitignored EPA archives in epa/raw/",
}


def test_files():
    tracked = (
        subprocess.check_output(["git", "ls-files", "-z", "--", "tools"], cwd=ROOT)
        .decode()
        .split("\0")
    )
    files = {path for path in tracked if Path(path).match("test*.py")}
    stale = LOCAL_ONLY.keys() - files
    if stale:
        raise SystemExit(
            f"Local-only test files missing from checkout: {sorted(stale)}"
        )
    files = sorted(files - LOCAL_ONLY.keys())
    if not files:
        raise SystemExit("No Python test files found")
    return files


class TestResult(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.started = []

    def startTest(self, test):
        super().startTest(test)
        self.started.append(test.id())


def test_ids(suite):
    for test in suite:
        if isinstance(test, unittest.TestSuite):
            yield from test_ids(test)
        else:
            yield test.id()


def run_test_file(path, report):
    # Match `python -m unittest` so package imports can resolve from the root.
    sys.path.insert(0, str(ROOT))
    suite = unittest.defaultTestLoader.discover(
        str(path.parent), pattern=glob.escape(path.name)
    )
    expected = sorted(test_ids(suite))
    result = unittest.TextTestRunner(resultclass=TestResult, verbosity=2).run(suite)
    executed = sorted(result.started)
    temporary_report = report.with_suffix(".tmp")
    temporary_report.write_text(
        json.dumps({"discovered": expected, "executed": executed})
    )
    temporary_report.replace(report)
    if not expected or len(set(expected)) != len(expected) or expected != executed:
        print(f"Test inventory mismatch for {path}", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


def run_command(command, timeout):
    with subprocess.Popen(
        command,
        shell=isinstance(command, str),
        cwd=ROOT,
        start_new_session=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
    ) as proc:
        try:
            stdout, stderr = proc.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            # A shell's children can retain its pipes and keep writing after it exits.
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            stdout, stderr = proc.communicate()
            return "timeout", stdout, f"{stderr}\nTimed out after {timeout}s"
        return proc.returncode, stdout, stderr


def run_task(name, seconds, command, case_report, started_at):
    started = time.monotonic()
    rc, stdout, stderr = run_command(command, timeout=30 if case_report else 60)
    result = {
        "name": name,
        "worker": threading.current_thread().name,
        "started_seconds": started - started_at,
        "seconds": time.monotonic() - started,
        "estimated_seconds": seconds,
        "exit_code": rc,
    }
    if case_report is not None:
        result.update(discovered=[], executed=[])
        if case_report.is_file():
            result.update(json.loads(case_report.read_text()))
    if rc != 0:
        result.update(stdout=stdout, stderr=stderr)
    return result


def run_checks(files, workers):
    results = []
    with tempfile.TemporaryDirectory(prefix="ci-python-checks-") as directory:
        tmp = Path(directory)
        queue = [
            (name, seconds, command.format(tmp=shlex.quote(directory)), None)
            for name, seconds, command in CHECKS
        ]
        default_seconds = statistics.median(TEST_SECONDS.values())
        for index, path in enumerate(files):
            report = tmp / f"{index}.json"
            command = [
                sys.executable,
                __file__,
                "--test-file",
                path,
                "--report",
                str(report),
            ]
            queue.append(
                (path, TEST_SECONDS.get(path, default_seconds), command, report)
            )
        queue.sort(key=lambda task: (-task[1], task[0]))

        started = time.monotonic()
        with ThreadPoolExecutor(
            max_workers=workers, thread_name_prefix="worker"
        ) as pool:
            pending = [pool.submit(run_task, *task, started) for task in queue]
            for future in as_completed(pending):
                result = future.result()
                results.append(result)
                rc = result["exit_code"]
                status = "ok" if rc == 0 else f"FAIL ({rc})"
                print(
                    f"[{status}] {result['name']} ({result['seconds']:.3f}s)",
                    flush=True,
                )
        return time.monotonic() - started, results


def summarize(wall, results, files, workers):
    discovered = sum(len(task.get("discovered", ())) for task in results)
    executed = Counter(case for task in results for case in task.get("executed", ()))
    duplicates = sorted(case for case, count in executed.items() if count > 1)
    # Verify file identities, including failed tasks that did not produce a report.
    reported_files = Counter(task["name"] for task in results if "executed" in task)
    parity = (
        not duplicates
        and reported_files == Counter(files)
        and all(
            task["discovered"] and task["discovered"] == task["executed"]
            for task in results
            if "executed" in task
        )
    )
    worker_tasks = defaultdict(list)
    for task in results:
        worker_tasks[task["worker"]].append(task)
    worker_seconds = {
        worker: max(t["started_seconds"] + t["seconds"] for t in tasks)
        - min(t["started_seconds"] for t in tasks)
        for worker, tasks in sorted(worker_tasks.items())
    }
    return {
        "wall_seconds": wall,
        "worker_count": workers,
        "worker_seconds": worker_seconds,
        "max_worker_seconds": max(worker_seconds.values()),
        "worker_wall_variance_seconds_squared": statistics.pvariance(
            worker_seconds.values()
        ),
        "test_file_count": len(files),
        "discovered_count": discovered,
        "executed_count": sum(executed.values()),
        "duplicate_test_ids": duplicates,
        "inventory_matches": parity,
        "failed_tasks": sum(task["exit_code"] != 0 for task in results),
        "local_only": LOCAL_ONLY,
        "tasks": sorted(results, key=lambda task: task["name"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--workers", type=int, default=min(8, os.cpu_count() or 4))
    parser.add_argument(
        "--timings", action="store_true", help="run every task serially"
    )
    parser.add_argument("--report", type=Path, help="write the merged JSON report")
    parser.add_argument("--test-file", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.test_file is not None:
        if args.report is None:
            parser.error("--test-file requires --report")
        return run_test_file(args.test_file, args.report)
    if args.workers < 1:
        parser.error("--workers must be positive")

    for path, reason in sorted(LOCAL_ONLY.items()):
        print(f"[local-only] {path}: {reason}", flush=True)
    files = test_files()
    workers = 1 if args.timings else args.workers
    wall, results = run_checks(files, workers)
    report = summarize(wall, results, files, workers)
    if args.report:
        args.report.write_text(json.dumps(report, indent=2) + "\n")
    for task in report["tasks"]:
        if task["exit_code"] != 0:
            print(f"\n=== {task['name']} ===", file=sys.stderr)
            print(task["stdout"], task["stderr"], sep="\n", file=sys.stderr)
    if not report["inventory_matches"]:
        print("Python test discovery and execution inventories differ", file=sys.stderr)
    print(
        f"{len(results)} tasks, {report['executed_count']}/{report['discovered_count']} unittest cases, "
        f"{workers} workers, {wall:.3f}s wall, {report['failed_tasks']} failed"
    )
    print(
        f"Slowest worker {report['max_worker_seconds']:.3f}s, "
        f"worker wall-time variance {report['worker_wall_variance_seconds_squared']:.6f}s²"
    )
    return int(report["failed_tasks"] > 0 or not report["inventory_matches"])


if __name__ == "__main__":
    sys.exit(main())

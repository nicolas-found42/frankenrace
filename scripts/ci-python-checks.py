#!/usr/bin/env python3
"""Run the vehicle-spec Python checks and receipt replays on a dynamic worker pool.

CI runs this from .github/workflows/desktop.yml; it also runs locally from the
repository root. Tasks are queued longest-first (by measured seconds) so the
slowest check never starts last and holds the pool open alone. Every task has
its own timeout, so a hang names the task instead of tripping the job timeout.

Before running anything, the script checks that every tracked ``test_*.py``
under tools/ belongs to some unittest task or is listed in LOCAL_ONLY with a
reason. A new test file that no task discovers fails the job instead of being
skipped. After the run it prints the
total unittest count so runs can be compared.
"""

import argparse
import fnmatch
import os
import re
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TASK_TIMEOUT_S = 180

# (name, seconds measured serially on an Apple-silicon laptop, command).
# The seconds only decide queue order. Refresh them with --timings when a check
# changes cost noticeably.
CHECKS = [
    ("source_comparison", 2.33,
     'python3 scripts/benchmark-vehicle-sources.py --output "{tmp}/source-comparison.json"'
     ' && diff -u evidence/vehicle-source-comparison.json "{tmp}/source-comparison.json"'),
    ("japan_grades", 0.91,
     "python3 tools/vehicle_specs/japan_grades/probe.py"
     " && python3 -m unittest discover -s tools/vehicle_specs/japan_grades -p test_probe.py"
     " && git diff --exit-code -- evidence/vehicle-sources/japan-grades"),
    ("redlines", 0.13, "python3 tools/vehicle_specs/redlines/check.py"),
    ("compile_profiles", 0.09, "python3 tools/vehicle_specs/compile_profiles.py --check"),
    ("identity_benchmark", 0.06,
     'python3 scripts/benchmark-vehicle-identity.py --replay evidence/vehicle-identity/jev-replay.json'
     ' --output "{tmp}/identity-metrics.json"'
     ' && diff -u evidence/vehicle-identity/metrics.json "{tmp}/identity-metrics.json"'),
    ("federal_receipts", 0.06, "python3 tools/vehicle_specs/check_federal_receipts.py"),
    ("height_sources", 0.04, "python3 -B tools/vehicle_specs/height_sources.py --check"),
    ("nsx_check", 0.04, "python3 -B tools/vehicle_specs/nsx.py --check"),
    ("mcla_mass_benchmark", 0.04,
     'python3 tools/carmodels/check_mcla_stock.py --benchmark > "{tmp}/mcla-mass-benchmark.json"'
     ' && diff -u evidence/vehicle-sources/mcla-mass/benchmark.json "{tmp}/mcla-mass-benchmark.json"'),
    ("gt_height", 0.04, "python3 -B tools/carmodels/check_gt_height.py --receipt-only"),
    ("mlit_audit", 0.04, 'python3 tools/vehicle_specs/japan_mlit/audit.py --check > "{tmp}/mlit-candidates.json"'),
    ("screen_receipt", 0.03,
     "python3 tools/vehicle_specs/road_tests/screen.py check-receipt evidence/vehicle-performance-validation.json"),
    ("publisher_trial_default", 0.03,
     "python3 tools/vehicle_specs/road_tests/check_publisher_trial.py receipt"
     " evidence/vehicle-performance-validation.json"),
    ("publisher_trial_fleet", 0.03,
     "python3 tools/vehicle_specs/road_tests/check_publisher_trial.py receipt"
     " evidence/vehicle-performance-validation.json"
     " --manifest tools/vehicle_specs/road_tests/fleet_publisher_new_tests.json"),
    ("registry_receipts", 0.02, "python3 tools/vehicle_specs/registry/check_receipts.py"),
]

# (name, seconds, discovery directory, file pattern). unittest discovery is not
# recursive here (tools/ has no packages), so the directory and pattern decide
# exactly which test files run.
UNITTESTS = [
    ("carmodels_tests", 0.62, "tools/carmodels", "test*.py"),
    ("road_tests_unit", 0.23, "tools/vehicle_specs/road_tests", "test*.py"),
    ("test_toyota_lineage", 0.13, "tools/vehicle_specs/toyota", "test_lineage.py"),
    ("test_compilation", 0.09, "tools/vehicle_specs", "test_compilation.py"),
    ("test_height_sources", 0.08, "tools/vehicle_specs", "test_height_sources.py"),
    ("test_japan_steering", 0.07, "tools/vehicle_specs", "test_japan_steering.py"),
    ("test_reverse_overrides", 0.06, "tools/vehicle_specs", "test_reverse_overrides.py"),
    ("test_gt4_oem_overhangs", 0.06, "tools/vehicle_specs", "test_gt4_oem_overhangs.py"),
    ("registry_tests", 0.05, "tools/vehicle_specs/registry", "test*.py"),
    ("rdw_tests", 0.05, "tools/vehicle_specs/rdw", "test*.py"),
    ("test_oem_engine", 0.05, "tools/vehicle_specs/oem_engine", "test_adapter.py"),
]

# Test files run by a CHECKS command rather than a UNITTESTS entry.
COVERED_BY_CHECKS = {"tools/vehicle_specs/japan_grades/test_probe.py"}

# Test files that cannot run on a fresh checkout, and why. Listing one here is a
# deliberate decision; an unlisted, undiscovered test file fails the job.
LOCAL_ONLY = {
    "tools/vehicle_specs/epa/test_ingest.py":
        "reads EPA archives that epa/fetch.py downloads into the gitignored epa/raw/",
}

RAN = re.compile(r"^Ran (\d+) tests? in ", re.M)


def tasks(tmp):
    out = [(name, est, cmd.format(tmp=tmp)) for name, est, cmd in CHECKS]
    out += [
        (name, est, f"python3 -m unittest discover -s {folder} -p {pattern}")
        for name, est, folder, pattern in UNITTESTS
    ]
    # Longest processing time first: the pool pulls from the front of the list.
    out.sort(key=lambda task: -task[1])
    return out


def orphaned_test_files():
    tracked = subprocess.run(
        ["git", "ls-files", "tools"], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.split()
    test_files = {p for p in tracked if fnmatch.fnmatch(Path(p).name, "test_*.py")}
    covered = set(COVERED_BY_CHECKS) | set(LOCAL_ONLY)
    for _, _, folder, pattern in UNITTESTS:
        covered |= {p for p in test_files if str(Path(p).parent) == folder
                    and fnmatch.fnmatch(Path(p).name, pattern)}
    return sorted(test_files - covered)


def run_task(task):
    name, _, cmd = task
    t0 = time.monotonic()
    try:
        proc = subprocess.run(cmd, shell=True, cwd=ROOT, capture_output=True, text=True,
                              timeout=TASK_TIMEOUT_S)
        rc, out, err = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as exc:
        rc = "timeout"
        out = exc.stdout.decode() if isinstance(exc.stdout, bytes) else (exc.stdout or "")
        err = (exc.stderr.decode() if isinstance(exc.stderr, bytes) else (exc.stderr or ""))
        err += f"\nTimed out after {TASK_TIMEOUT_S}s"
    return name, time.monotonic() - t0, rc, out, err


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--workers", type=int, default=min(8, os.cpu_count() or 4))
    parser.add_argument("--timings", action="store_true",
                        help="run every task serially and print measured seconds")
    args = parser.parse_args()

    orphans = orphaned_test_files()
    if orphans:
        print("Test files that no task runs (add them to UNITTESTS):", file=sys.stderr)
        for path in orphans:
            print(f"  {path}", file=sys.stderr)
        sys.exit(1)
    for path, reason in sorted(LOCAL_ONLY.items()):
        print(f"[local-only] {path}: {reason}")

    tmp = os.environ.get("RUNNER_TEMP") or tempfile.mkdtemp(prefix="ci-python-checks-")
    queue = tasks(tmp)
    workers = 1 if args.timings else max(1, args.workers)

    t_start = time.monotonic()
    failures = []
    unittest_count = 0
    with ThreadPoolExecutor(max_workers=workers) as pool:
        for fut in as_completed([pool.submit(run_task, task) for task in queue]):
            name, dt, rc, out, err = fut.result()
            unittest_count += sum(int(n) for n in RAN.findall(err))
            status = "ok" if rc == 0 else f"FAIL ({rc})"
            print(f"[{status}] {name} ({dt:.2f}s)", flush=True)
            if rc != 0:
                failures.append((name, out, err))
    wall = time.monotonic() - t_start

    for name, out, err in failures:
        print(f"\n=== {name} ===", file=sys.stderr)
        if out:
            print(out, file=sys.stderr)
        if err:
            print(err, file=sys.stderr)
    print(f"{len(queue)} tasks, {unittest_count} unittest cases, {workers} workers, "
          f"{wall:.2f}s wall, {len(failures)} failed")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()

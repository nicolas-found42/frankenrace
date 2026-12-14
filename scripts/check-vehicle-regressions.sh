#!/usr/bin/env bash
set -euo pipefail

REPORT_DIR="$1"
test -d "$REPORT_DIR"
# The published receipts describe the bundled fleet. Keep local model packs
# out of this comparison even when launched from a populated checkout.
export FRANKENRACE_ASSETS3D_DIR="$REPORT_DIR/bundled-assets"
mkdir -p "$FRANKENRACE_ASSETS3D_DIR"

target/release/examples/vehicle_inputs | python3 -c '
import json, sys
rows = json.load(sys.stdin)
assert isinstance(rows, dict) and len(rows) == 1262, f"expected 1262 entries, got {len(rows)}"
print(f"Verified {len(rows)} vehicle_inputs entries")
'
python3 -O tools/vehicle_specs/road_tests/check_test_loads.py target/release/examples/vehicle_test --include-estimated > "$REPORT_DIR/road-test-loads.json" &
loads_pid=$!
python3 -O tools/vehicle_specs/road_tests/check_rolling_traces.py target/release/examples/vehicle_test > "$REPORT_DIR/rolling-road-tests.json" &
traces_pid=$!
status=0
wait "$loads_pid" || status=1
wait "$traces_pid" || status=1
if [[ "$status" != 0 ]]; then
  exit "$status"
fi

if [[ "${FRANKEN_SKIP_SWEEP:-0}" == "1" ]]; then
  echo "Skipping 120 Hz vehicle sweep (FRANKEN_SKIP_SWEEP=1)."
  exit 0
fi

target/release/examples/vehicle_test --all --top-speed --dt 0.008333333333333333 > "$REPORT_DIR/vehicle-sweep.json"
python3 -O scripts/summarize-vehicle-sweep.py "$REPORT_DIR/vehicle-sweep.json" evidence/vehicle-performance.csv \
  --reference-report evidence/vehicle-performance-validation.json --check

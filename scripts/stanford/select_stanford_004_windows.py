#!/usr/bin/env python3
"""Freeze independent chassis-004 window selection using controls and track location."""

import argparse
import csv
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = Path(__file__).with_name("stanford-004-calibration-windows.json")
SOURCE_URL = "https://stacks.stanford.edu/file/druid:tt103jr6546/"
HEADER = ("20130811_01_01_01_grandsport.csv", 0, 4095)
SOURCE_SIZES = {
    "20130811_02_01_01_grandsport.csv": 768118705,
    "20130811_01_01_01_grandsport.csv": 494260824,
    "20130815_01_01_02_grandsport.csv": 630189916,
}
BLOBS = {
    "session02-pre": ("20130811_02_01_01_grandsport.csv", 380000000, 399999999),
    "session02-post": ("20130811_02_01_01_grandsport.csv", 405000000, 424999999),
    "session01-pre": ("20130811_01_01_01_grandsport.csv", 282000000, 299999999),
    "session01-post": ("20130811_01_01_01_grandsport.csv", 307000000, 326999999),
    "session15-post": ("20130815_01_01_02_grandsport.csv", 417000000, 436999999),
}

HOLDOUTS = tuple(
    ROOT / "evidence/fixtures" / name
    for name in (
        "stanford-grandsport.json",
        "stanford-grandsport-same-turn-holdout.json",
    )
)
SELECTION = (
    "time",
    "handwheelAngle",
    "throttle",
    "brake",
    "clutch",
    "engineSpeed",
    "latitude",
    "longitude",
    "gpsPosMode",
)
WINDOW_MS = 2500


def fetch_sources(source):
    source.mkdir(parents=True, exist_ok=True)
    digests = json.loads(MANIFEST.read_text())["source_sha256"]
    for stem, (filename, lo, hi) in (BLOBS | {"other-a-header": HEADER}).items():
        name = stem + ".csv"
        path = source / name
        size = hi - lo + 1
        if (
            path.is_file()
            and path.stat().st_size == size
            and hashlib.sha256(path.read_bytes()).hexdigest() == digests[name]
        ):
            continue
        with tempfile.TemporaryDirectory(dir=source) as tmp:
            download = Path(tmp) / name
            response = subprocess.run(
                [
                    "curl",
                    "--silent",
                    "--show-error",
                    "--fail",
                    "--location",
                    "--proto",
                    "=https",
                    "--max-time",
                    "60",
                    "--range",
                    f"{lo}-{hi}",
                    "--max-filesize",
                    str(size),
                    "--output",
                    str(download),
                    "--write-out",
                    "%{http_code}\n%header{content-range}",
                    SOURCE_URL + filename,
                ],
                check=True,
                capture_output=True,
                text=True,
            ).stdout
            if response.splitlines() != [
                "206",
                f"bytes {lo}-{hi}/{SOURCE_SIZES[filename]}",
            ]:
                raise ValueError(f"Incorrect source range for {name}: {response!r}")
            if (
                download.stat().st_size != size
                or hashlib.sha256(download.read_bytes()).hexdigest() != digests[name]
            ):
                raise ValueError(f"Changed independent source bytes for {name}")
            download.replace(path)


def rows(path, names, keys):
    ix = [names.index(key) for key in keys]
    with path.open(encoding="latin1", newline="") as stream:
        return np.asarray(
            [
                [float(row[i]) for i in ix]
                for row in csv.reader(stream)
                if len(row) == len(names)
                and row[0].replace(".", "", 1).isdigit()
                and row[-1] != ""
            ]
        )


def xy(lat, lon):
    return np.column_stack(
        ((np.asarray(lon) + 121.75) * 88500, (np.asarray(lat) - 36.58) * 111000)
    )


def select(source, manifest_out):
    template = json.loads(HOLDOUTS[0].read_text())
    held_xy = np.vstack(
        [
            xy(
                [r["latitude"] for r in fix["samples"]],
                [r["longitude"] for r in fix["samples"]],
            )
            for fix in (json.loads(path.read_text()) for path in HOLDOUTS)
        ]
    )
    tree = cKDTree(held_xy)
    with (source / "other-a-header.csv").open(encoding="latin1") as file:
        names = next(
            next(csv.reader([line])) for line in file if line.startswith("time,")
        )
    selected = []
    covered = {}
    for stem, (filename, lo, hi) in BLOBS.items():
        path = source / (stem + ".csv")
        data = rows(path, names, SELECTION)
        times = np.rint(data[:, 0] * 1000).astype(int)
        last_end = -1
        for start in range(
            ((times[0] + 249) // 250) * 250, times[-1] - WINDOW_MS + 1, 250
        ):
            if start <= last_end:
                continue
            i = np.searchsorted(times, start)
            window = data[i : i + WINDOW_MS + 1]
            if len(window) != WINDOW_MS + 1 or not np.array_equal(
                times[i : i + len(window)], np.arange(start, start + len(window))
            ):
                continue
            _, angle, throttle, brake, clutch, rpm, lat, lon, mode = window.T
            if not (np.isfinite(window).all() and np.isin(mode, (4, 6)).all()):
                continue
            if (
                np.min(rpm) < 1800
                or np.max(throttle) > 65
                or np.max(brake) > 0.2
                or np.max(clutch) > 1
                or np.max(np.abs(angle)) > 150
                or np.ptp(angle) < 20
                or abs(np.mean(angle)) < 15
            ):
                continue
            positions = xy(lat[::25], lon[::25])
            distance = tree.query(positions)[0].min()
            if distance < 45 or np.linalg.norm(positions[0] - positions[-1]) < 30:
                continue
            midpoint = positions[len(positions) // 2]
            previous = covered.setdefault(filename, [])
            if any(np.linalg.norm(midpoint - prior) < 45 for prior in previous):
                continue
            previous.append(midpoint)
            last_end = start + WINDOW_MS
            selected.append(
                {
                    "blob": path.name,
                    "source_csv": filename,
                    "source_range": [lo, hi],
                    "start_ms": start,
                    "end_ms": last_end,
                    "metadata": {
                        "mean_handwheel_deg": float(np.mean(angle)),
                        "steering_excursion_deg": float(np.ptp(angle)),
                        "minimum_separation_from_fixtures_m": float(distance),
                        "max_brake_pct": float(np.max(brake)),
                        "max_clutch_pct": float(np.max(clutch)),
                    },
                }
            )
    if not selected:
        raise ValueError("No eligible calibration windows")
    manifest = {
        "schema": 1,
        "attribution": template["attribution"],
        "license": template["license"],
        "dataset": template["dataset"],
        "selection": "First eligible 2.5 s per 250 ms scan, per outing at least 45 m between selected midpoints. Positions sampled every 25 ms stay at least 45 m from both frozen measured paths. Use RPM, pedals, steering and GNSS position/fix only.",
        "source_sha256": {
            stem + ".csv": hashlib.sha256(
                (source / (stem + ".csv")).read_bytes()
            ).hexdigest()
            for stem in BLOBS | {"other-a-header": HEADER}
        },
        "excludes_fixtures": [p.name for p in HOLDOUTS],
        "windows": selected,
    }
    manifest_out.write_text(json.dumps(manifest, indent=2) + "\n")
    for window in selected:
        print(window["blob"], window["start_ms"], window["end_ms"], window["metadata"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--fetch",
        action="store_true",
        help="retrieve and verify the bounded Stanford byte ranges",
    )
    args = parser.parse_args()
    if args.fetch:
        fetch_sources(args.source)
    select(args.source, args.output)

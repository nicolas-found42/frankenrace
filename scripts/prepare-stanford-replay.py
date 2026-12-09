#!/usr/bin/env python3
"""Extract the pinned Corvette replay window from the Stanford Digital Repository."""
import argparse
import csv
import hashlib
import json
import math
from dataclasses import dataclass
from pathlib import Path
from urllib.request import Request, urlopen

BASE = "https://stacks.stanford.edu/file/druid:tt103jr6546/"
SAMPLE_MS = 10
HEADER_RANGE = (0, 4095)
ATTRIBUTION = (
    "Kegelman, John C., Lene K. Harbott, and J. Christian Gerdes (2016). "
    "2013 Monterey Motorsports Reunion. Stanford Digital Repository."
)
RECORD = "https://purl.stanford.edu/tt103jr6546"
LICENSE = "https://opendatacommons.org/licenses/by/1-0/"
CHASSIS_FIELDS = (
    "wheelbase", "mass", "massFront", "massRear", "trackFront", "trackRear",
    "rollingCircumferenceRL", "rollingCircumferenceRR", "diffRatio",
    "gearRatio1", "gearRatio2", "gearRatio3", "gearRatio4",
)


@dataclass(frozen=True)
class Window:
    filename: str
    source_size: int
    start_ms: int
    end_ms: int
    byte_range: tuple[int, int]
    header_sha256: str
    samples_sha256: str


WINDOWS = {
    "original": Window(
        "20130811_02_01_01_grandsport.csv", 768118705, 1245500, 1247500,
        (401907782, 402568029),
        "f69e98b467acf66b3c81a8dfe7fbda000ec27db404c8d7778e01b98b22483e6c",
        "6f0b6e26b77f0cdb03a6b0c28257c7030c277ad76ec88803b74b069eb5adf3be",
    ),
    "same-turn-holdout": Window(
        "20130811_01_01_01_grandsport.csv", 494260824, 993500, 995500,
        (303224691, 303883477),
        "c9886e5736bfa7690fd23d41ca83d469445626e79a6fd8794cd8c510ff3a7f79",
        "7645810d8f32bd8c988e25bd21bd496635dee0d9379d6120cb0b9753aff26664",
    ),
}


def fetch(name, expected_hash, byte_range=None, source_size=None):
    headers = {"Accept-Encoding": "identity"}
    if byte_range:
        first, last = byte_range
        headers["Range"] = f"bytes={first}-{last}"
    request = Request(BASE + name, headers=headers)
    with urlopen(request, timeout=20) as response:
        if byte_range:
            expected_range = f"bytes {first}-{last}/{source_size}"
            if response.status != 206 or response.headers.get("Content-Range") != expected_range:
                raise ValueError(f"unexpected HTTP range reply for {name}")
            limit = last - first + 1
        else:
            limit = 855
        data = response.read(limit + 1)
    if len(data) != limit or hashlib.sha256(data).hexdigest() != expected_hash:
        raise ValueError(f"checksum or length mismatch for {name}: {byte_range}")
    return data.decode("latin1").splitlines()


def prepare(window):
    header = fetch(
        window.filename, window.header_sha256, HEADER_RANGE, window.source_size
    )
    fieldnames = next(next(csv.reader([line])) for line in header if line.startswith("time,"))
    trace = fetch(
        window.filename, window.samples_sha256, window.byte_range, window.source_size
    )
    setup = fetch(
        "grandsport.csv", "0a3b41a10b7bc35bc64700136a3c8883531f688028fafbe3c96ec58d824e24e5"
    )
    setup_rows = list(csv.DictReader(setup))
    channels = (
        "handwheelAngle", "throttle", "brake", "clutch", "engineSpeed",
        "vxCG", "vyCG", "axCG", "ayCG", "yawAngle", "yawRate", "latitude",
        "longitude", "vNorth", "vEast", "pitchAngle", "rollAngle",
    )
    steering = [[float(row[key]) for key in ("handwheelAngle", "roadWheelAngleFL", "roadWheelAngleFR")]
                for row in setup_rows[1:]]
    chassis = {key: float(setup_rows[1][key]) for key in CHASSIS_FIELDS}
    samples = []
    count = 0
    for offset, row in enumerate(csv.DictReader(trace, fieldnames=fieldnames)):
        count += 1
        time_ms = int(row["time"].replace(".", ""))
        if time_ms != window.start_ms + offset or time_ms > window.end_ms:
            raise ValueError(f"unexpected logging timestamp {row['time']}")
        if float(row["brake"]) or float(row["clutch"]):
            raise ValueError(f"pedal engaged at {row['time']}")
        if offset % SAMPLE_MS:
            continue
        sample = [float(row[key]) for key in channels]
        if not all(map(math.isfinite, sample)):
            raise ValueError(f"invalid measurement at {row['time']}")
        samples.append(dict(zip(channels, sample)))
    if count != window.end_ms - window.start_ms + 1:
        raise ValueError(f"incomplete sample slice, got {count} native rows")
    return {
        "attribution": ATTRIBUTION,
        "dataset": RECORD,
        "license": LICENSE,
        "source_csv": BASE + window.filename,
        "start_ms": window.start_ms,
        "end_ms": window.end_ms,
        "sample_ms": SAMPLE_MS,
        "chassis": chassis,
        "steering_handwheel_left_right_deg": steering,
        "samples": samples,
    }


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("output", type=Path, help="Path for the prepared JSON trace")
    cli.add_argument("--window", choices=WINDOWS, default="original")
    args = cli.parse_args()
    record = prepare(WINDOWS[args.window])
    # One sample per line keeps this fixture easy to inspect without changing its precision.
    samples = record.pop("samples")
    with args.output.open("w", encoding="utf-8", newline="\n") as out:
        out.write(json.dumps(record, indent=2)[:-2])
        out.write(',\n  "samples": [\n')
        out.write(",\n".join("    " + json.dumps(row) for row in samples))
        out.write("\n  ]\n}\n")


if __name__ == "__main__":
    main()

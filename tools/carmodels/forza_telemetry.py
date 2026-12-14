"""Record HL360 FM4 Dash datagrams and export contiguous standing-start replays."""

import argparse
import itertools
import json
import math
import socket
import struct
import time
from pathlib import Path

HEADER = struct.Struct("<dI")  # monotonic receiver seconds, datagram byte count
WHEELS = ("fl", "fr", "rl", "rr")
# HL360 0.3.11 EncodeDash populates only a subset of the FM7 packet.
# Preserve every byte separately. Unwritten channels are not observations.
ARRAYS = {
    "travel_normalized": 68,
    "slip_ratio": 84,
    "rad_s": 100,
    # Surface rumble at offset 148 is reserved but unavailable in this build.
    "slip_angle": 164,
    "combined_slip": 180,
    "travel_m": 196,
}


def decode(packet):
    if len(packet) != 311:
        raise ValueError(f"Expected 311-byte HL360 Dash, got {len(packet)}")
    race, timestamp, limit, idle, rpm = struct.unpack_from("<iIfff", packet)
    if race not in (0, 1):
        raise ValueError("Invalid driving flag")
    row = {"driving": race, "timestamp_ms": timestamp}
    for key, value in zip(("limit_rpm", "idle_rpm", "rpm"), (limit, idle, rpm)):
        row[key] = value
    row["forward_mps"] = struct.unpack_from("<f", packet, 40)[0]
    row["speed_mps"] = struct.unpack_from("<f", packet, 244)[0]
    for field, offset in ARRAYS.items():
        for wheel, value in zip(WHEELS, struct.unpack_from("<4f", packet, offset)):
            row[f"{wheel}_{field}"] = value
    controls = ("throttle", "brake", "clutch", "handbrake", "gear", "steer")
    row.update(zip(controls, struct.unpack_from("<BBBBBb", packet, 303)))
    if not all(map(math.isfinite, row.values())):
        raise ValueError("Non-finite Dash field")
    if not race:
        for key in list(row)[2:]:
            row[key] = None
    return row


def packets(path):
    run, index, prev = 0, 0, -1
    with path.open("rb") as stream:
        while header := stream.read(HEADER.size):
            if len(header) != HEADER.size:
                raise ValueError("Truncated packet header")
            wall, size = HEADER.unpack(header)
            if size != 311 or not math.isfinite(wall):
                raise ValueError("Invalid capture header or unsupported packet size")
            raw = stream.read(size)
            row = decode(raw)
            if row["timestamp_ms"] < prev:
                run, index = run + 1, 0
            prev = row["timestamp_ms"]
            yield dict(run=run, frame=index, arrival_s=wall, **row), raw
            index += 1


def replay(rows, car, source):
    if len(rows) < 2 or any(
        not r["driving"]
        or not 1 <= r["gear"] <= 10
        or r["speed_mps"] < 0
        or r["rpm"] < 0
        or r["clutch"]
        or r["handbrake"]
        or r["steer"] == -128
        for r in rows
    ):
        raise ValueError(
            "Need uninterrupted forward driving without manual clutch or handbrake"
        )
    if rows[0]["speed_mps"] > 0.05 or rows[0]["gear"] != 1:
        raise ValueError("Replay must start stationary in first gear")
    samples = []
    for before, after in itertools.pairwise(rows):
        elapsed = after["timestamp_ms"] - rows[0]["timestamp_ms"]
        if (
            after["timestamp_ms"] - before["timestamp_ms"] not in (16, 17)
            or abs(elapsed - (len(samples) + 1) * 1000 / 60) > 2
        ):
            raise ValueError(f"Discontinuous 60 Hz sample at frame {after['frame']}")
        # Input at t drives the interval ending at t+1. Left is positive in Frankenrace.
        samples.append(
            {
                "throttle": before["throttle"] / 255,
                "brake": before["brake"] / 255,
                "steer": -before["steer"] / 127,
                "speed_mps": after["speed_mps"],
                "rpm": after["rpm"],
                "wheel_rad_s": [after[f"{w}_rad_s"] for w in WHEELS],
            }
        )
    return {"source": source, "car": car, "hz": 60, "samples": samples}


def record(path, port, seconds):
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.bind(("127.0.0.1", port))
        sock.settimeout(0.25)
        stop = time.monotonic() + seconds
        count = 0
        with path.open("xb", buffering=0) as stream:
            while time.monotonic() < stop:
                try:
                    raw = sock.recv(65535)
                except TimeoutError:
                    continue
                received = time.monotonic()
                decode(raw)
                stream.write(HEADER.pack(received, len(raw)) + raw)
                count += 1
        if not count:
            raise SystemExit("No UDP packets received")
        print(f"Recorded {count} Dash packets to {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    recorder = commands.add_parser("record")
    recorder.add_argument("path", type=Path)
    recorder.add_argument("--seconds", type=int, required=True)
    recorder.add_argument("--port", type=int, default=15300)
    export = commands.add_parser("export")
    export.add_argument("path", type=Path)
    export.add_argument("--car", required=True)
    for name in ("run", "start", "count"):
        export.add_argument("--" + name, type=int, required=True)
    args = parser.parse_args()
    if args.operation == "record":
        record(args.path, args.port, args.seconds)
    else:
        end = args.start + args.count
        rows = [
            r
            for r, _ in packets(args.path)
            if r["run"] == args.run and args.start <= r["frame"] <= end
        ]
        if len(rows) != args.count + 1:
            parser.error("Window outside recording")
        source = (
            f"HL360 Dash {args.path.name} run {args.run} frames {args.start}..{end}"
        )
        print(json.dumps(replay(rows, args.car, source), allow_nan=False))


if __name__ == "__main__":
    main()

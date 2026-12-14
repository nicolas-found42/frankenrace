"""Build a local, offline car physics browser and queryable SQLite snapshot."""

import argparse
import base64
import csv
import gzip
import hashlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
from collections import defaultdict
from contextlib import closing
from pathlib import Path

from forza_telemetry import packets, replay

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"


def compact(obj):
    return json.dumps(obj, allow_nan=False, separators=(",", ":"))


def load(path):
    return json.loads(path.read_bytes())


def local_sources():
    sources = defaultdict(dict)
    for name in (
        "gt_stock",
        "additional_stock",
        "vehicle_specs",
        "bulk_vehicle_specs",
        "mc3_drivetrain",
        "prius_hybrid",
        "cars/mesh_geometry",
        "gt4_iso_specs",
    ):
        data = load(ASSETS / (name + ".json"))
        for car, record in data.get("vehicles", data).items():
            sources[car][name] = record
    handling = load(ASSETS / "mc3_handling.json")
    for record in handling.pop("vehicles"):
        sources["midnight-club-3-remix/mc3_" + record["code"].lower()][
            "mc3_handling"
        ] = record
    return sources, handling


def stock_records(db):
    """Resolve stock links only. All optional parts remain in the database copy."""
    db.row_factory = sqlite3.Row
    records = {
        r["Id"]: {"Data_Car": dict(r)} for r in db.execute("SELECT * FROM Data_Car")
    }
    upgrades = []
    for (name,) in db.execute(
        "SELECT name FROM sqlite_master WHERE type='table' AND name GLOB 'List_Upgrade*'"
    ):
        table = '"' + name.replace('"', '""') + '"'
        keys = {r[1].lower(): r[1] for r in db.execute(f"PRAGMA table_info({table})")}
        if "isstock" not in keys:
            continue
        link = next(
            k
            for k in ("ordinal", "engineid", "drivetrainid", "carbodyid", "motorid")
            if k in keys
        )
        rows = defaultdict(list)
        for row in db.execute(f"SELECT * FROM {table} WHERE IsStock=1"):
            rows[row[keys[link]]].append(dict(row))
        upgrades.append((name, link, rows))
    links = {
        "Engine": ("Data_Engine", "EngineID"),
        "Motor": ("Data_Motor", "MotorID"),
        "Drivetrain": ("Data_Drivetrain", "DrivetrainID"),
        "CarBody": ("Data_CarBody", "Id"),
        "TireCompound": ("List_TireCompound", "TireCompoundID"),
    }
    lookups = {
        "AntiSwayPhysicsID": ("List_AntiSwayPhysics", "AntiSwayPhysicsID"),
        "FrontSpringDamperPhysicsID": (
            "List_SpringDamperPhysics",
            "SpringDamperPhysicsID",
        ),
        "RearSpringDamperPhysicsID": (
            "List_SpringDamperPhysics",
            "SpringDamperPhysicsID",
        ),
        "AeroPhysicsID": ("List_AeroPhysics", "AeroPhysicsID"),
        "TorqueCurveFullThrottleID": ("List_TorqueCurve", "TorqueCurveID"),
    }
    index = {
        table: {row[key]: dict(row) for row in db.execute(f"SELECT * FROM {table}")}
        for table, key in set(links.values()) | set(lookups.values())
    }
    upgrades.sort(key=lambda item: item[1] != "ordinal")
    for ordinal, result in records.items():
        ids = {"ordinal": ordinal}
        for name, link, rows in upgrades:
            if link not in ids or ids[link] not in rows:
                continue
            parts = rows[ids[link]]
            result[name] = parts
            kind = name.removeprefix("List_Upgrade")
            if kind in links and len(parts) == 1:
                table, _ = links[kind]
                key = kind + "ID"
                ids[key.lower()] = value = parts[0][key]
                if value in index[table]:
                    result[table] = index[table][value]
        for name, entries in list(result.items()):
            for i, row in enumerate(
                entries if isinstance(entries, list) else [entries]
            ):
                for key, (table, _) in lookups.items():
                    if row.get(key) in index[table]:
                        result[f"{table} / {name}[{i}].{key}"] = index[table][row[key]]
    # Keep the raw tire samples alongside their converted curves.
    for table, key, prefix in (
        ("List_TireFrictionMultiCurve", "FrictionMultiCurveID", "FrictionMultiCurve"),
        ("List_TireFrictionCurve", "FrictionCurveID", "TireFrictionCurveID"),
        ("List_TireAffectCurve", "AffectCurveID", "AffectCurve"),
    ):
        curves = {row[key]: dict(row) for row in db.execute(f"SELECT * FROM {table}")}
        for record in records.values():
            for name, row in list(record.items()):
                if name != "List_TireCompound" and not name.startswith(
                    "List_TireFrictionMultiCurve /"
                ):
                    continue
                for column, value in row.items():
                    if column.startswith(prefix) and value in curves:
                        record[f"{table} / {name}.{column}"] = curves[value]
    return records


def disc_media(carmodels, folder):
    """Extract just the FM4 database and physics files from the supplied play disc."""
    sys.path.insert(0, str(carmodels.resolve() / "tools"))
    from xdvdfs import XdvdfsDisc

    image = carmodels / "games/forza-4/raw/fm4-disc-1.iso"
    index = load(carmodels / "dealership/public/forza-4/index.json")
    expected = next(d["sha256"] for d in index["discs"] if d["name"] == image.name)
    with image.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected:
            raise ValueError("Play disc and source index disagree")
    with closing(XdvdfsDisc(image)) as disc:
        for entry in disc.entries:
            path = Path(entry["path"])
            if path == Path("Media/db/gamedb.slt") or (
                path.parent == Path("Media/physics")
                and path.suffix.lower() in {".ini", ".xml"}
            ):
                target = folder / path
                target.parent.mkdir(exist_ok=True, parents=True)
                target.write_bytes(disc.region(entry)(0, entry["size"]))
    return folder / "Media"


def fingerprint(db, name, path):
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    db.execute("INSERT INTO inspector_inputs VALUES (?,?,?)", (name, path.name, digest))


def garage(args, db):
    sources, mc3 = local_sources()
    settings = {"midnight-club-3-remix": {"mc3_handling": mc3}}
    raw = {}
    if args.media:
        path = (args.media / "db/gamedb.slt").resolve()
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as source:
            source.backup(db)
        raw = stock_records(db)
        settings["forza-4"] = {
            path.name: path.read_text(encoding="utf-8-sig").splitlines()
            for path in sorted((args.media / "physics").iterdir())
            if path.suffix.lower() in (".xml", ".ini")
        }
    db.execute(
        "CREATE TABLE inspector_inputs(kind TEXT PRIMARY KEY,filename TEXT,sha256 TEXT)"
    )
    if args.media:
        fingerprint(db, "disc database", args.media / "db/gamedb.slt")
    for i, path in enumerate(args.capture):
        fingerprint(db, f"HL360 Dash {i}", path)
    fingerprint(db, "catalog", ASSETS / "cars/catalog.json")
    catalog = load(ASSETS / "cars/catalog.json")["cars"]
    path = args.assets / "forza-4.json"
    if path.exists():
        fingerprint(db, "local stock profiles", path)
        pack = load(path)
        catalog.extend(pack["cars"])
        settings.setdefault("forza-4", {}).update(
            {k: pack[k] for k in ("hz", "aero", "calibration_passes") if k in pack}
        )
    db.execute(
        "CREATE TABLE inspector_cars(id TEXT PRIMARY KEY,game TEXT,name TEXT,ordinal INTEGER,effective_json TEXT,source_json TEXT)"
    )
    effective = json.loads(subprocess.check_output([args.bin / "vehicle_inputs"]))
    cars = {}
    for car in catalog:
        key = car["id"]
        source = sources[key]
        ordinal = None
        if car["game"] == "forza-4":
            ordinal = pack["identities"][key]
            profile = pack["profiles"][str(ordinal)]
            source.update(
                profile=profile, compound=pack["compounds"][str(profile["compound"])]
            )
            if ordinal in raw:
                source["disc"] = raw[ordinal]
        if key not in effective:
            raise ValueError(
                f"Runtime did not load {key}. Check asset root, manifest and model paths."
            )
        db.execute(
            "INSERT INTO inspector_cars VALUES (?,?,?,?,?,?)",
            (
                key,
                car["game"],
                car["name"],
                ordinal,
                compact(effective[key]),
                compact(source),
            ),
        )
        cars[key] = {
            "name": car["name"],
            "game": car["game"],
            "ordinal": ordinal,
            "effective": effective[key],
            "source": source,
        }
    db.execute(
        "CREATE TABLE inspector_settings(game TEXT PRIMARY KEY,settings_json TEXT)"
    )
    db.executemany(
        "INSERT INTO inspector_settings VALUES (?,?)",
        ((k, compact(v)) for k, v in settings.items()),
    )
    db.execute(
        "CREATE TABLE inspector_probes(car TEXT,time_s REAL,state_json TEXT,PRIMARY KEY(car,time_s))"
    )
    with subprocess.Popen(
        [args.bin / "forza_trace", "--probes"], stdout=subprocess.PIPE
    ) as proc:
        for line in proc.stdout:
            state = json.loads(line)
            car = state.pop("car")
            db.execute(
                "INSERT INTO inspector_probes VALUES (?,?,?)",
                (car, state["time_s"], compact(state)),
            )
            cars[car].setdefault("probes", []).append(state)
        if proc.wait() or any(len(car.get("probes", [])) != 2 for car in cars.values()):
            raise ValueError("Incomplete simulated probes")
    return cars, settings


def sessions(paths):
    """Never join packets across files, even if their clocks happen to line up."""
    offset = 0
    for capture, path in enumerate(paths):
        last_run = None
        for row, raw in packets(path):
            row["capture"] = capture
            row["run"] += offset
            last_run = row["run"]
            yield row, raw
        if last_run is None:
            raise ValueError(f"Empty recording: {path}")
        offset = last_run + 1


def captures(args, db):
    runs = defaultdict(list)
    if not args.capture:
        return [], []
    with (args.output / "packets.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        for row, raw in sessions(args.capture):
            if not runs:
                writer.writerow(row)
                columns = ",".join(row)
                db.execute(
                    f"CREATE TABLE inspector_packets({columns}, packet BLOB, PRIMARY KEY(run,frame))"
                )
                insert = (
                    "INSERT INTO inspector_packets VALUES ("
                    + ",".join("?" for _ in range(len(row) + 1))
                    + ")"
                )
            writer.writerow(row.values())
            db.execute(insert, (*row.values(), raw))
            runs[row["run"]].append(dict(**row, packet=raw.hex()))
    if not runs:
        raise ValueError("Empty recording")
    views = []
    db.execute(
        "CREATE TABLE inspector_replays(car TEXT,run INTEGER,start INTEGER,frame INTEGER,simulation_json TEXT,PRIMARY KEY(car,run,start,frame))"
    )
    for run, start, count in args.window:
        if (
            min(run, start) < 0
            or count <= 0
            or run not in runs
            or start + count >= len(runs[run])
        ):
            raise ValueError("Window outside recording")
        rows = runs[run][start : start + count + 1]
        name = f"run-{run}-{start}"
        recording = args.capture[rows[0]["capture"]]
        trace = replay(rows, args.car, f"HL360 Dash {recording.name} {name}")
        path = args.output / (name + ".json")
        path.write_text(compact(trace))
        trace_path = args.output / (name + ".ndjson")
        output = subprocess.check_output(
            [args.bin / "forza_trace", path, trace_path], text=True
        )
        (args.output / (name + ".csv")).write_text(output)
        sim = [
            {k: float(v) for k, v in row.items() if v}
            for row in csv.DictReader(output.splitlines())
        ]
        with trace_path.open() as diagnostics:
            for row, actual, line in zip(rows[1:], sim, diagnostics, strict=True):
                actual["last_substep"] = json.loads(line)[-1]
                db.execute(
                    "INSERT INTO inspector_replays VALUES (?,?,?,?,?)",
                    (args.car, run, start, row["frame"], compact(actual)),
                )
        views.append(
            {"name": name, "run": run, "start": start + 1, "count": count, "sim": sim}
        )
    for run, rows in runs.items():
        views.append(
            {"name": f"Session {run}", "run": run, "start": 0, "count": len(rows)}
        )
    return list(runs.values()), views


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    media = parser.add_mutually_exclusive_group()
    media.add_argument(
        "--carmodels",
        type=Path,
        help="Read FM4 data directly from the indexed play ISO",
    )
    media.add_argument(
        "--media", type=Path, help="Optional extracted FM4 Media directory"
    )
    parser.add_argument("--assets", type=Path, default=ROOT / "assets3d")
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/examples")
    parser.add_argument("--output", type=Path, default=ROOT / ".afk/physics")
    parser.add_argument(
        "--capture",
        type=Path,
        action="append",
        default=[],
        help="Repeat for additional recordings of the same car",
    )
    parser.add_argument("--car", help="User-supplied identity for replay windows")
    parser.add_argument(
        "--window",
        type=int,
        nargs=3,
        metavar=("RUN", "START", "COUNT"),
        action="append",
        default=[],
    )
    args = parser.parse_args()
    if args.capture and not args.car:
        parser.error("Use --car to associate the Dash recording with a catalog car")
    if args.window and not (args.capture and args.car):
        parser.error("Replay windows need --capture and --car")
    args.output.mkdir(exist_ok=True, parents=True)
    os.environ["FRANKENRACE_ASSETS3D_DIR"] = str(args.assets.resolve())
    with tempfile.TemporaryDirectory(dir=args.output) as tmp:
        if args.carmodels:
            args.media = disc_media(args.carmodels, Path(tmp))
        snapshot = Path(tmp) / "physics.sqlite"
        with closing(sqlite3.connect(snapshot)) as db:
            cars, settings = garage(args, db)
            if args.car and args.car not in cars:
                parser.error("Unknown catalog car")
            runs, views = captures(args, db)
            db.commit()
        snapshot.replace(args.output / snapshot.name)
    data = compact(
        {
            "cars": cars,
            "settings": settings,
            "runs": runs,
            "views": views,
            "car": args.car,
        }
    )
    payload = base64.b64encode(
        gzip.compress(data.encode(), compresslevel=4, mtime=0)
    ).decode()
    template = Path(__file__).with_suffix(".html").read_text()
    (args.output / "index.html").write_text(template.replace("PAYLOAD_BASE64", payload))
    print(
        f"{len(cars)} cars, {sum(map(len, runs))} packets, {len(args.window)} replays in {args.output}"
    )


if __name__ == "__main__":
    main()

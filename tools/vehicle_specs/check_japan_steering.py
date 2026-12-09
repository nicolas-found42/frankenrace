"""Recompute authored Japanese turning-radius estimates against the garage inputs."""
import argparse
import json
import math
from pathlib import Path
from urllib.parse import urlsplit

from toyota.lineage import REAR_STEERING, STEERING_METHOD, steering_geometry

ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "evidence/vehicle-sources/japan-steering/controls.json"
FIELD = "steering_lock_rad"
BASIS = "outer_tire_center_path_radius"
SOURCE_HOSTS = {"www.honda.co.jp", "www.subaru.co.jp", "atelier-nii.com"}
EVIDENCE_FIELDS = (
    "source", "locator", "model_code", "outer_radius_m",
    "wheelbase_m", "front_track_m", "rear_track_m", "radius_semantics",
)


def read(path):
    return json.loads(path.read_text())


def matches(actual, expected, tolerance=1e-12):
    return type(actual) in (int, float) and math.isclose(actual, expected, abs_tol=tolerance, rel_tol=0.0)


def estimate(car, row):
    if (car["name"] != row["name"] or car["year"] != str(row["year"])
            or row["market"] != "Japan domestic"
            or row["radius_semantics"] != BASIS
            or row["front_steered_rear_unsteered"] is not True
            or REAR_STEERING.search(f"{car['name']} {row['model_code']} {row['locator']}")):
        raise ValueError(f"{car['id']}: unpublished grade, market, or measurement geometry")
    source = urlsplit(row["source"])
    if source.scheme != "https" or source.hostname not in SOURCE_HOSTS or not row["locator"]:
        raise ValueError(f"{car['id']}: invalid manufacturer source")
    geometry = steering_geometry(
        row["outer_radius_m"], row["wheelbase_m"], row["front_track_m"], row["rear_track_m"]
    )
    if geometry is None or not matches(row["virtual_lock_rad"], geometry["virtual_steer_rad"]):
        raise ValueError(f"{car['id']}: receipt does not close over wheelbase, tracks and radius")
    return row["virtual_lock_rad"]


def check(receipt, catalog, authored, effective=None):
    authored_steering_ids = {
        ident for ident, profile in authored.items()
        if profile.get("evidence", {}).get("steering_lock", {}).get("radius_semantics") == BASIS
    }
    if authored_steering_ids != receipt.keys():
        raise ValueError("radius-derived authored steering IDs differ from the source panel")
    report = {}
    for ident, row in receipt.items():
        lock = estimate(catalog[ident], row)
        profile = authored[ident]
        proof = profile["evidence"]["steering_lock"]
        if (FIELD in profile or not matches(profile["estimated"].get(FIELD), lock)
                or any(proof.get(key) != row[key] for key in EVIDENCE_FIELDS)
                or row["source"] not in profile["references"]):
            raise ValueError(f"{ident}: authored estimate or attribution differs from qualified inputs")
        if effective is not None:
            gear = effective[ident]
            if gear["is_motorcycle"] or not matches(gear.get(FIELD), lock):
                raise ValueError(f"{ident}: wrong running-gear steering angle")
            for key in ("wheelbase_m", "front_track_m", "rear_track_m"):
                if not matches(gear.get(key), row[key], 0.005):
                    raise ValueError(f"{ident}: active {key} differs by more than 5 mm")
        report[ident] = lock
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--effective", type=Path, help="JSON from the Rust vehicle_inputs example")
    args = parser.parse_args()
    catalog = {car["id"]: car for car in read(ROOT / "assets/cars/catalog.json")["cars"]}
    assets = ROOT / "assets"
    rows = check(read(RECEIPT), catalog, read(assets / "vehicle_specs.json"),
                 read(args.effective) if args.effective else None)
    print(json.dumps({"locks_rad": rows, "measurement_reference": STEERING_METHOD}, indent=2))


if __name__ == "__main__":
    main()

"""Stock GT1 CAR body geometry used only to split the selected total overhang."""

import hashlib
import json

GAME = "gran-turismo"
SOURCE = "GT1 original render body LOD0 and CAR wheel anchors"
MAX_ACTIVE_DIFFERENCE_M = 0.050
DISC_SHA256 = "e1ba7def96b7f213637fa82658b53c34a3a5f6c54df7d7e5ab9c3f53a2d41f03"
CAR_SHA256 = "674f872d6a71a6e0d1d0fea08918970db2d903f2e25de80d4e0ded7c1ef83792"


def asset_digest(data):
    return hashlib.sha256(data).hexdigest()


def read_geometry(data):
    from gt_model import parse_car

    car = parse_car(data)
    wheel_z = [wheel[2] for wheel in car["wheels"]]
    if not (wheel_z[0] == wheel_z[1] > wheel_z[2] == wheel_z[3]):
        raise ValueError("GT1 CAR front and rear wheel anchors are inconsistent")
    front_axle, rear_axle = (wheel_z[index] / 4096 for index in (0, 2))

    endpoints = []
    for lod in car["lods"]:
        # The parser reflects native Z for display. Return to the CAR wheel
        # header basis, in which the nose has the larger Z coordinate.
        body = [-lod["vertices"][index][2] for face in lod["faces"] for index in face["vertices"]]
        endpoints.append((max(body), min(body)))
    nose, tail = endpoints[0]
    front, rear = nose - front_axle, rear_axle - tail
    wheelbase, length = front_axle - rear_axle, nose - tail
    if min(front, rear, wheelbase) <= 0 or abs(front + rear + wheelbase - length) > 1e-9:
        raise ValueError("GT1 CAR body endpoints do not enclose both axles")
    return {
        "front_m": front, "rear_m": rear, "wheelbase_m": wheelbase, "length_m": length,
        "wheel_z_q12": wheel_z, "body_scale": car["lods"][0]["scale"],
        "lod_endpoints_m": endpoints,
    }


def restored_body(archive, code, period):
    folder = archive / f"_{code}" / period
    manifest = json.loads((folder / "manifest.json").read_text())
    native_path = f"simulation/_{code}/{period}/model.car"
    files = [asset for asset in manifest["assets"] if asset["file"] == native_path]
    if len(files) != 1 or files[0]["source_archive"] != "CAR.DAT" or manifest["id"] != f"simulation/_{code}/{period}":
        raise ValueError(f"GT1 CAR archive identity differs for {code} {period}")
    asset = files[0]
    body = (folder / "model.car").read_bytes()
    if len(body) != asset["decoded_bytes"] or asset_digest(body) != asset["sha256"]:
        raise ValueError(f"GT1 CAR digest differs for {code} {period}")
    return body, {key: asset[key] for key in ("index", "sha256", "stored_sha256")}


def active_dimensions(car, donor, bulk, published):
    length = car["length_m"]
    wheelbase = length * 0.60
    for row in (donor, bulk, published):
        for values in (row.get("estimated", {}), row):
            length = values.get("length_m", length)
            wheelbase = values.get("wheelbase_m", wheelbase)
    return length, wheelbase


def closure_differences(length, wheelbase, geometry):
    length_delta = length - geometry["length_m"]
    wheelbase_delta = wheelbase - geometry["wheelbase_m"]
    return length_delta, wheelbase_delta, length_delta - wheelbase_delta


def compatible(length, wheelbase, geometry, tolerance=MAX_ACTIVE_DIFFERENCE_M):
    return (
        0 < wheelbase < length
        and all(abs(delta) <= tolerance for delta in closure_differences(length, wheelbase, geometry))
    )


def add_overhangs(carmodels, catalog, profiles, bulk, published):
    folder = carmodels / "games/gran-turismo/cars"
    index = json.loads((folder / "index.json").read_text())
    archives = {row["path"]: row["sha256"] for row in index["archives"]}
    if index["source"]["sha256"] != DISC_SHA256 or archives.get("/CAR.DAT;1") != CAR_SHA256:
        raise ValueError("Expected restored GT1 US Rev 1 CAR.DAT")
    rows = {}
    ordinals = set()
    for car in catalog:
        if car["game"] != GAME:
            continue
        car_id = car["id"]
        raw_code = car["code"].removeprefix("GT_SIMULATION__").lower().replace("_", "-")
        if car_id != f"{GAME}/gt_simulation_{raw_code.replace('-', '_')}" or car_id not in profiles:
            raise ValueError(f"GT1 CAR catalog identity differs for {car_id}")
        day, day_asset = restored_body(folder / "simulation", raw_code, "day")
        night, night_asset = restored_body(folder / "simulation", raw_code, "night")
        if (day_asset["index"] in ordinals or night_asset["index"] in ordinals
                or day_asset["index"] == night_asset["index"]):
            raise ValueError(f"Repeated GT1 archive ordinal for {car_id}")
        ordinals.update((day_asset["index"], night_asset["index"]))
        geometry = read_geometry(day)
        donor = profiles[car_id]
        length, wheelbase = active_dimensions(car, donor, bulk.get(car_id, {}), published.get(car_id, {}))
        agrees = geometry == read_geometry(night)
        eligible = agrees and compatible(length, wheelbase, geometry)
        if eligible:
            donor["front_overhang_fraction"] = round(geometry["front_m"] / (geometry["front_m"] + geometry["rear_m"]), 8)
            donor["front_overhang_source"] = SOURCE
        rows[raw_code] = {
            "id": car_id, "name": car["name"], "year": car["year"], "geometry": geometry,
            "active_length_m": length, "active_wheelbase_m": wheelbase,
            "active_differences_mm": [round(1000 * delta, 6) for delta in closure_differences(length, wheelbase, geometry)],
            "day_asset": day_asset, "night_asset": night_asset, "day_night_equal": agrees, "eligible": eligible,
        }
    return rows

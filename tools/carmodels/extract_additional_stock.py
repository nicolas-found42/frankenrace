#!/usr/bin/env python3
"""Generate additional Ford Racing 2 and Midnight Club profiles."""

import argparse
import hashlib
import json
import math
import re
import struct
import sys
from pathlib import Path

if __package__:
    from .check_mcla_stock import RECEIPT, compile_masses
    from .mc3_overhang import add_mc3_overhangs, projection
else:
    from check_mcla_stock import RECEIPT, compile_masses
    from mc3_overhang import add_mc3_overhangs, projection

REPO = Path(__file__).resolve().parents[2]
FR2 = "ford-racing-2"
MCLA = "midnight-club-los-angeles"
MC3 = "midnight-club-3-remix"
MC3_INDEX_SHA256 = "4d35bc1b59b3661786d5390f1e48ba5ba9746806e052b67d85b1378e5f8d6fa7"
MC3_PREVIEW_INDEX_SHA256 = "648784ffca2cc15b8b235eaccec0e91e80d32068f05b3c7f14c00b8b23b8ac95"
MCLA_NATIVE_INDEX_SHA256 = "a851c26638ba8f700d062886394e6c8d8d9ffb1cd579da810b7e353c8fdafbb8"
MCLA_INDEX_SHA256 = "a8fe37bef1e4a13e5adccfa9eaf2a512dc25780f980a0a680268ae63fbf1d319"
CONFIG = Path("games") / FR2 / "_shared" / "config"
KW_PER_BHP = 0.7456998715822702
INPUTS = {
    "CARDATA": ("CAR_TYPE", "610ff31dbbcd97a93d4abd4d2db7077800f3233b5a27d4021e6776ff10084366"),
    "CARSETUP": ("CAR_TYPE", "25c7d46c7784151192b6a65172475a691e301293dfc6639cd963c4b01956ce5b"),
    "BODYDATA": ("TYPE", "51697fdfba595316f19fa7020b6fa84cc6f3ff9d848ba6648bb3878727c3aa90"),
    "BRAKDATA": ("TYPE", None),
    "TYREDATA": ("TYPE", None),
    "ENGDATA": ("TYPE", "0b71504d6b670221addf49d1c918788f50ffb1973d2cbbf65360cdcf95ea7287"),
    "GEARDATA": ("TYPE", "9fe08089f43e37335dd07f408d2bd7ad00157048a42f65611116bae0fe4fee2d"),
}
MCLA_ENGINE_RECEIPT = Path("evidence/vehicle-sources/mcla-engine/receipt.json")
MCLA_DRIVETRAIN_RECEIPT = Path("evidence/vehicle-sources/mcla-drivetrain/receipt.json")
DRIVE_FRACTION = {"FRONT_WHEELS": 1.0, "REAR_WHEELS": 0.0, "ALL_WHEELS": 0.5}


def read_blocks(path, key, expected_hash):
    data = path.read_bytes()
    if expected_hash is not None and hashlib.sha256(data).hexdigest() != expected_hash:
        raise ValueError(f"Unexpected Ford Racing 2 configuration bytes in {path}")
    text = data.decode("latin-1")
    headers = list(re.finditer(rf"(?m)^:{key}[ \t]+(\w+)", text))
    blocks = {}
    for index, header in enumerate(headers):
        code = header[1]
        if code in blocks:
            raise ValueError(f"Duplicate {key} {code} in {path}")
        end = headers[index + 1].start() if index + 1 < len(headers) else len(text)
        blocks[code] = text[header.start():end]
    return blocks


def value(block, tag):
    match = re.search(rf"(?m)^:?{tag}[ \t]+([^\r\n]+)", block)
    return match[1].strip() if match else None


def inherited(blocks, key, read):
    seen = set()
    while key is not None:
        if key in seen:
            raise ValueError(f"Cyclic Ford Racing 2 inheritance at {key}")
        seen.add(key)
        block = blocks[key]
        result = read(block)
        if result is not None:
            return result
        key = value(block, "INHERIT_TYPE")
    return None


def gearing(block):
    match = re.search(r"(?m)^:GEARING_ARRAY[ \t]+(\d+)[ \t]*\r?\n((?:[ \t]+-?\d+,[^\n]+\n)+)", block)
    if match is None:
        return None
    raw_pairs = [line.split(",") for line in match[2].splitlines()]
    pairs = [(int(index), float(ratio)) for index, ratio in raw_pairs]
    count = int(match[1])
    if len(pairs) != count or [index for index, _ in pairs] != list(range(-1, count - 1)):
        raise ValueError("Unexpected Ford Racing 2 gearing indices")
    if not (3 <= count <= 10 and pairs[0][1] < 0 and all(ratio > 0 for _, ratio in pairs[1:])):
        raise ValueError("Unexpected Ford Racing 2 gearing values")
    final_drive = pairs[1][1]
    return final_drive, [ratio for _, ratio in pairs[2:]]


def wheelbase(block):
    wheels = [tuple(map(float, row.split())) for row in re.findall(r"(?m)^:MASS[ \t]+WHEEL[ \t]+([^\r\n]+)", block)]
    if not wheels:
        return None
    axle_z = sorted(row[3] for row in wheels)
    if len(axle_z) != 4 or not (axle_z[0] == axle_z[1] < axle_z[2] == axle_z[3]):
        raise ValueError("Unexpected Ford Racing 2 wheel mass centers")
    return round(axle_z[3] - axle_z[0], 6)


def fr2_pair(raw):
    if not raw:
        return None
    parts = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", raw)]
    return parts[:2] if len(parts) >= 2 else None


def fr2_profiles(carmodels, cars):
    tables = {table: read_blocks(carmodels / CONFIG / f"{table}.DAT;1", header, digest)
              for table, (header, digest) in INPUTS.items()}
    profiles = {}
    for car in cars:
        code = car["code"]
        cardata = tables["CARDATA"][code]
        performance = dict(re.findall(r"(?m)^:CAR_PERFORMANCE[ \t]+(\w+)[ \t]+([\d.]+)", cardata))
        setup_type = value(cardata, "CAR_SETUP_TYPE")
        body_type = value(cardata, "CAR_BODY_TYPE")
        engine_type = value(cardata, "CAR_ENGINE_TYPE")
        brake_type = value(cardata, "CAR_BRAKE_TYPE")
        front_tyre = value(cardata, "CAR_FRONT_TYRE_TYPE")
        back_tyre = value(cardata, "CAR_BACK_TYRE_TYPE")
        gearbox = tables["GEARDATA"][value(cardata, "CAR_GEARBOX_TYPE")]
        drive = value(gearbox, "DRIVE_TYPE")
        final_drive, ratios = inherited(tables["CARSETUP"], setup_type, gearing)
        profile = {
            "source": "FR2 stock game data",
            "mass_kg": float(performance["WEIGHT_IN_KILOS"]),
            "power_kw": round(float(performance["BHP"]) * KW_PER_BHP, 6),
            "wheelbase_m": inherited(tables["BODYDATA"], body_type, wheelbase),
            "front_drive_fraction": DRIVE_FRACTION[drive],
            "gear_count": len(ratios),
            "gears": ratios,
            "final_drive": final_drive,
        }
        if drive == "ALL_WHEELS":
            profile["front_drive_fraction_estimated"] = True
        rpm = inherited(tables["ENGDATA"], engine_type, lambda block: value(block, "MAX_RPM"))
        if rpm is not None:
            profile["redline_rpm"] = int(float(rpm))
        # FR2 TYREDATA: radius, width, magic grip, wet grip %, rolling resistance
        if front_tyre in tables["TYREDATA"]:
            rf = inherited(tables["TYREDATA"], front_tyre, lambda b: value(b, "RADIUS"))
            wf = inherited(tables["TYREDATA"], front_tyre, lambda b: value(b, "WIDTH"))
            rr_tyre = inherited(tables["TYREDATA"], back_tyre, lambda b: value(b, "RADIUS")) if back_tyre in tables["TYREDATA"] else rf
            wr_tyre = inherited(tables["TYREDATA"], back_tyre, lambda b: value(b, "WIDTH")) if back_tyre in tables["TYREDATA"] else wf
            grip_s = inherited(tables["TYREDATA"], front_tyre, lambda b: value(b, "ROAD_MAGIC_GRIP_NUMBER"))
            wet_s = inherited(tables["TYREDATA"], front_tyre, lambda b: value(b, "WET_MAGIC_GRIP_PERCENTAGE"))
            if rf and rr_tyre:
                r_f, r_r = float(rf), float(rr_tyre)
                if 0.22 <= r_f <= 0.48 and 0.22 <= r_r <= 0.48:
                    profile["tire_radius_m"] = r_f if drive == "FRONT_WHEELS" else r_r
                    profile["front_tire_radius_m"] = round(r_f, 5)
                    profile["rear_tire_radius_m"] = round(r_r, 5)
                    profile["tires"] = {
                        "front_width_m": round(float(wf) if wf else 0.215, 4),
                        "rear_width_m": round(float(wr_tyre) if wr_tyre else 0.215, 4),
                        "front_radius_m": round(r_f, 5),
                        "rear_radius_m": round(r_r, 5),
                        "wet_grip_scale": round(max(0.45, min(1.05, float(wet_s))) if wet_s else 0.80, 4),
                        "grass_grip_scale": 0.55,
                    }
            if grip_s:
                g = float(grip_s)
                if 15.0 <= g <= 60.0:
                    profile["tire_mu"] = round(max(0.85, min(1.30, g / 30.0)), 4)
        # FR2 CARSETUP: spring MOE (N/m), damping (Ns/m), ARB stiffness, ground clearance
        moe = fr2_pair(inherited(tables["CARSETUP"], setup_type, lambda b: value(b, "SUSPENSION_MOE")))
        damp = fr2_pair(inherited(tables["CARSETUP"], setup_type, lambda b: value(b, "SUSPENSION_DAMPING")))
        arb = fr2_pair(inherited(tables["CARSETUP"], setup_type, lambda b: value(b, "ANTI_ROLLBAR_STIFFNESS")))
        clear = fr2_pair(inherited(tables["CARSETUP"], setup_type, lambda b: value(b, "CAR_GROUND_CLEARANCE")))
        if moe and min(moe) > 5000.0:
            rh_f = max(0.06, min(0.25, 0.13 + (clear[0] if clear else 0.0)))
            rh_r = max(0.06, min(0.25, 0.13 + (clear[1] if clear else 0.0)))
            d_f = max(1.5, min(12.0, (damp[0] / 800.0) if damp else 3.2))
            d_r = max(1.5, min(12.0, (damp[1] / 800.0) if damp else 3.2))
            a_f = max(1.0, min(8.0, (arb[0] / 120.0) if arb else 2.2))
            a_r = max(1.0, min(8.0, (arb[1] / 120.0) if arb else 2.2))
            profile["suspension"] = {
                "front_spring_rate_n_m": round(max(12000.0, min(180000.0, moe[0])), 2),
                "rear_spring_rate_n_m": round(max(12000.0, min(180000.0, moe[1])), 2),
                "front_stabilizer": round(a_f, 3),
                "rear_stabilizer": round(a_r, 3),
                "damper_bound_front": round(d_f, 3),
                "damper_rebound_front": round(d_f * 1.25, 3),
                "damper_bound_rear": round(d_r, 3),
                "damper_rebound_rear": round(d_r * 1.25, 3),
                "camber_front_deg": 0.5,
                "camber_rear_deg": 0.5,
                "toe_front_rad": 0.0,
                "toe_rear_rad": 0.0,
                "ride_height_front_m": round(rh_f, 4),
                "ride_height_rear_m": round(rh_r, 4),
            }
        # FR2 BRAKDATA: BRAKE_MAX_FORCE + CAR_WHEEL tracks from BODYDATA
        if brake_type in tables["BRAKDATA"]:
            bf = fr2_pair(value(tables["BRAKDATA"][brake_type], "BRAKE_MAX_FORCE"))
            if bf and min(bf) > 500.0:
                profile["front_brake_torque_nm"] = round(bf[0] * 0.32, 3)
                profile["rear_brake_torque_nm"] = round(bf[1] * 0.32, 3)
                profile["handbrake_torque_nm"] = round(max(bf[1], bf[0] * 0.7) * 0.32, 3)
        def read_wheels(block):
            found = [
                tuple(map(float, row.split()))
                for row in re.findall(r"(?m)^:MASS[ \t]+WHEEL[ \t]+([^\r\n]+)", block)
            ]
            return found if len(found) == 4 else None

        wheels = inherited(tables["BODYDATA"], body_type, read_wheels) or []
        if len(wheels) == 4:
            by_z = sorted(wheels, key=lambda w: w[3])
            if not (by_z[0][3] <= by_z[1][3] < by_z[2][3] <= by_z[3][3]):
                raise ValueError(f"Unexpected Ford Racing 2 axle ordering for {code}")
            profile["front_track_m"] = round(abs(by_z[2][1]) + abs(by_z[3][1]), 4)
            profile["rear_track_m"] = round(abs(by_z[0][1]) + abs(by_z[1][1]), 4)
            profile["rear_track_source"] = "FR2 native BODYDATA wheel mass coordinates"
        if profile["wheelbase_m"] is None or car["id"] in profiles:
            raise ValueError(f"Incomplete or duplicate Ford Racing 2 record for {code}")
        profiles[car["id"]] = profile
    return profiles


def read_pinned_preview(folder, entry, profile):
    expected_file = f"previews/{entry['code']}.glb"
    if entry["file"] != expected_file or entry["source_profile"] != profile:
        raise ValueError("unexpected wheel preview profile or path")
    data = (folder / expected_file).read_bytes()
    if len(data) != entry["bytes"] or hashlib.sha256(data).hexdigest() != entry["sha256"]:
        raise ValueError("GLB differs from its pinned wheel preview")
    magic, version, total, size, kind = struct.unpack_from("<4sIII4s", data)
    if (magic, version, total, kind) != (b"glTF", 2, len(data), b"JSON") or 20 + size > len(data):
        raise ValueError("invalid GLB header")
    return json.loads(data[20:20 + size])


def tire_span_x(glb, node):
    primitives = glb["meshes"][node["mesh"]]["primitives"]
    positions = [glb["accessors"][primitive["attributes"]["POSITION"]] for primitive in primitives]
    left = min(pos["min"][0] for pos in positions)
    right = max(pos["max"][0] for pos in positions)
    if not math.isfinite(left) or not math.isfinite(right) or not left < 0 < right:
        raise ValueError("Wheel mesh does not straddle its lateral origin")
    return left, right


def centered_track(left, right, *, front):
    # A 1 mm tolerance also covers the native MC3 float precision and joint
    # stagger. An off-centre axle cannot be projected as this solver's
    # single symmetric tread width without a verified track centreline.
    direction = -1 if front else 1
    if not left[0] < 0 < right[0] or min(left[1], right[1], direction * left[2], direction * right[2]) <= 0:
        return None
    if max(abs((left[0] + right[0]) / 2), abs(left[1] - right[1]), abs(left[2] - right[2])) > 0.001:
        return None
    return round(right[0] - left[0], 6)


def mcla_render_axles(folder, entry, native_hashes):
    glb = read_pinned_preview(folder, entry, "mcla-xbox360-static-stock-v3")
    extras = glb["extras"]
    if extras["vehicle"] != entry["code"] or extras["profile"] != entry["source_profile"]:
        raise ValueError("MCLA GLB identity differs")

    code = entry["code"]
    native_file = f"{code}/resources/vehicle/{code}/body_lod_0.xrsc"
    body_sources = [source for source in extras["sources"] if source["file"] == native_file]
    if len(body_sources) != 1 or body_sources[0]["sha256"] != native_hashes[native_file]:
        raise ValueError("MCLA GLB native body source differs")

    # The sibling preview copies these named model-space translations from the
    # body skeleton. Wheel mesh scaling and radii use preview approximations.
    car_names = ("axl_0", "axl_1", "axl_2", "axl_3")
    bike_names = ("axl_front", "axl_rear")
    centers = {}
    for wheel in extras["wheels"]:
        center = tuple(wheel["translation"])
        if len(center) != 3 or not all(map(math.isfinite, center)):
            raise ValueError("invalid MCLA wheel translation")
        if centers.setdefault(wheel["bone"], center) != center:
            raise ValueError("MCLA wheel records disagree on the anchor")
    bike = set(centers) == set(bike_names)
    if not bike and set(centers) != set(car_names):
        raise ValueError("Unexpected MCLA named wheel set")

    tire_model = "tir_bike" if bike else "tir_car"
    root_nodes = set(glb["scenes"][glb.get("scene", 0)]["nodes"])
    tire_nodes = {}
    for name, center in centers.items():
        tire_name = f"shared/resources/tires/models/{tire_model}@{name}/model0"
        nodes = [
            (i, node) for i, node in enumerate(glb["nodes"])
            if node.get("name") == tire_name
        ]
        if len(nodes) != 1 or tuple(nodes[0][1]["matrix"][12:15]) != center:
            raise ValueError("MCLA tire node differs from the recorded axle")
        tire_nodes[name] = nodes[0]
    if bike:
        return motorcycle_wheelbase(*(centers[name] for name in bike_names)), {}

    left_front, right_front, left_rear, right_rear = (centers[name] for name in car_names)
    fronts = (left_front, right_front)
    rears = (left_rear, right_rear)
    for left, right in (fronts, rears):
        if not left[0] < 0 < right[0] or min(left[1], right[1]) <= 0:
            raise ValueError("MCLA wheel anchoring frame differs")
        if abs(left[2] - right[2]) > 0.0001:
            raise ValueError("MCLA axle anchors disagree longitudinally")
    if not max(p[2] for p in fronts) < 0 < min(p[2] for p in rears):
        raise ValueError("MCLA axle order differs")
    wheelbase = round((left_rear[2] + right_rear[2] - left_front[2] - right_front[2]) / 2, 6)
    # The unrotated tyre midplanes in the shared native tyre model lie exactly
    # on these axle origins. Width/radius preview scaling cannot shift a centred
    # midplane. The two accepted rotations keep the model X axis lateral.
    tracks = {}
    for axle, names in (("front", car_names[:2]), ("rear", car_names[2:])):
        if not all(centered_mcla_tire(glb, root_nodes, tire_nodes[name]) for name in names):
            continue
        tracks[axle] = centered_track(*(centers[name] for name in names), front=axle == "front")
    return wheelbase, tracks


def centered_mcla_tire(glb, root_nodes, wheel):
    index, tire = wheel
    matrix = tire["matrix"]
    lo, hi = tire_span_x(glb, tire)
    return (
        index in root_nodes and lo == -hi and math.isfinite(matrix[0]) and matrix[0] != 0
        and all(matrix[i] == 0 for i in (1, 2, 3, 4, 6, 7, 8, 9, 11))
        and matrix[15] == 1
    )


def mcla_profiles(carmodels, cars, published):
    folder = carmodels / "dealership/public" / MCLA
    data = (folder / "index.json").read_bytes()
    if hashlib.sha256(data).hexdigest() != MCLA_INDEX_SHA256:
        raise ValueError("Unexpected MCLA stock preview index")
    entries = {entry["code"]: entry for entry in json.loads(data)["cars"]}
    native_index = (carmodels / "games" / MCLA / "cars/index.json").read_bytes()
    if hashlib.sha256(native_index).hexdigest() != MCLA_NATIVE_INDEX_SHA256:
        raise ValueError("Unexpected MCLA native extraction index")
    native_hashes = {entry["file"]: entry["sha256"] for entry in json.loads(native_index)["files"]}
    profiles = {}
    for car in cars:
        reference = {}
        code = car["code"].removeprefix("MCLA_").lower()
        try:
            wheelbase_m, tracks = mcla_render_axles(folder, entries[code], native_hashes)
        except (KeyError, OSError, TypeError, ValueError, struct.error) as error:
            print(f"Skipping {car['id']}: {error}", file=sys.stderr)
            continue
        retain_model_axles(profiles, car["id"], reference, wheelbase_m, tracks, "MCLA", "class estimates",
                           "MCLA native XRSC axle bones and centred stock tire midplanes")
    return profiles


def add_mcla_mass_and_powertrain(profiles, receipt, eng_receipt, dt_receipt, cars):
    # Pure game-derived MCLA masses + native engine/drivetrain words across ALL 64 MCLA vehicles
    by_id = {car["id"]: car for car in cars}
    masses = compile_masses(receipt, by_id, {}, {})
    for identifier, rec in receipt["records"].items():
        car = by_id[identifier]
        row = profiles.setdefault(identifier, {})
        mass_val = masses.get(identifier, {}).get("mass_kg") or rec.get("base", {}).get("mass_kg")
        if mass_val and 100 <= mass_val <= 4000:
            row["mass_kg"] = mass_val
        row["source"] = "MCLA native Xbox 360 engine/drivetrain/mass + XRSC geometry"

        if eng_row := eng_receipt["records"].get(identifier):
            hp, _idle, opt_rpm, max_rpm, _eng_rpm = struct.unpack(
                ">5f", bytes.fromhex(eng_row["base"]["words_be"])
            )
            if 20 <= hp <= 2500 and 1500 <= opt_rpm <= 18000 and opt_rpm <= max_rpm <= 18000:
                row["power_kw"] = round(hp * KW_PER_BHP, 6)
                row["power_rpm"] = round(opt_rpm, 1)
                row["redline_rpm"] = round(max_rpm, 1)

        if dt_row := dt_receipt["records"].get(identifier):
            axle, count_raw, rev_mph, low_mph, high_mph, bias = struct.unpack(
                ">IIffff", bytes.fromhex(dt_row["base"])
            )
            fwd_count = count_raw - 2
            # axle: 0=RWD (including bikes), 1=FWD, 2=AWD (rear-biased/4WD), 3=AWD (front-biased/Haldex)
            row["front_drive_fraction"] = {0: 0.0, 1: 1.0, 2: 0.5, 3: 0.5}.get(axle, 0.0)
            if axle in (2, 3):
                row["front_drive_fraction_estimated"] = True
            if 4 <= fwd_count <= 7 and 5.0 < low_mph < high_mph:
                span = fwd_count - 1
                rel = [
                    (low_mph / high_mph) ** ((i - (i - span) * i * bias / span) / span)
                    for i in range(fwd_count)
                ]
                top_ratio = 0.85
                scale = top_ratio / max(rel[-1], 0.1)
                gears = [round(r * scale, 4) for r in rel]
                if all(0.3 <= g <= 6.0 for g in gears) and all(gears[k] > gears[k + 1] for k in range(len(gears) - 1)):
                    row["gear_count"] = fwd_count
                    row["gears"] = gears
                    row["final_drive"] = 3.70
                    if 5.0 < rev_mph < high_mph and not car.get("class", "").endswith("bike"):
                        row["reverse_ratio"] = round(gears[0] * (low_mph / rev_mph), 4)


def motorcycle_wheelbase(front, rear):
    # Frame centerline tolerance includes the small offset on the police Kawasaki.
    if not all(abs(x) <= 0.02 and y > 0 for x, y, _ in (front, rear)):
        raise ValueError("Motorcycle wheel anchors differ from the centered frame")
    if not front[2] < 0 < rear[2]:
        raise ValueError("Motorcycle axle order differs")
    return round(rear[2] - front[2], 6)


def mc3_native_wheel_slots(folder, entry):
    from mc3_model import wheel_slots
    from mc3_pck import Pck, read_bones

    model = Pck.file(folder / entry["file"])
    if (model.sha256, len(model.data)) != (entry["sha256"], entry["bytes"]):
        raise ValueError("MC3 main PCK differs from the extraction index")
    wrapper = model.pointer(model.u32(128 + 8), 0xE5)
    if model.kind != 0x38E030 or wrapper != 0xD0:
        raise ValueError("unexpected MC3 model wrapper")
    skeleton = model.pointer(model.u32(wrapper + 0xDC), 12)
    slots = wheel_slots(read_bones(model, skeleton)["bones"])
    native_kind = model.data[wrapper + 0xE4]
    if native_kind not in (0, 1) or bool(native_kind) != (len(slots) == 2):
        raise ValueError("MC3 native vehicle kind differs from its wheel joints")
    return slots


def mc3_render_wheelbase(slots):
    if len(slots) == 2:
        front, rear = sorted(slots, key=lambda slot: slot["axle"])
        return motorcycle_wheelbase(front["translation"], rear["translation"])

    axles = [[slot["translation"] for slot in slots if slot["axle"] == end] for end in (0, 1)]
    for axle in axles:
        sides = sorted(center[0] for center in axle)
        if not sides[0] < 0 < sides[1]:
            raise ValueError("MC3 axle wheel sides differ")
        if abs(axle[0][2] - axle[1][2]) > 0.001:
            raise ValueError("MC3 left and right wheel anchors differ by more than 1 mm longitudinally")
    front, rear = (sum(center[2] for center in axle) / 2 for axle in axles)
    return round(rear - front, 6)


def mc3_render_tracks(folder, preview, native, slots, car_id, reference):
    glb = read_pinned_preview(folder, preview, "mc3-ps2-static-preview-v1")
    extras = glb["extras"]
    if extras["car"] != preview["code"] or extras["source_profile"] != preview["source_profile"]:
        raise ValueError("MC3 GLB identity differs")
    native_pck = [entry for entry in extras["nativeResources"] if entry["file"] == native["file"]]
    if len(native_pck) != 1 or (native_pck[0]["sha256"], native_pck[0]["bytes"]) != (native["sha256"], native["bytes"]):
        raise ValueError("MC3 wheel preview main PCK provenance differs")
    root_nodes = set(glb["scenes"][glb.get("scene", 0)]["nodes"])
    tracks = {}
    for number, axle in enumerate(("front", "rear")):
        if reference.get(f"{axle}_track_m"):
            continue
        pair = sorted((slot for slot in slots if slot["axle"] == number), key=lambda slot: slot["translation"][0])
        try:
            centers = [mc3_tire_midplane(glb, root_nodes, slot) for slot in pair]
            tracks[axle] = centered_track(*centers, front=axle == "front")
        except (KeyError, TypeError, ValueError) as error:
            print(f"Skipping {car_id} {axle} track: {error}", file=sys.stderr)
    return tracks


def mc3_tire_midplane(glb, root_nodes, slot):
    x, y, z = slot["translation"]
    is_left = x < 0
    expected_rotation = [0.0, 0.0, 0.0, 1.0] if is_left else [0.0, 1.0, 0.0, 0.0]
    ends = []
    for index, node in enumerate(glb["nodes"]):
        metadata = node.get("extras", {})
        if metadata.get("nativeBone") != slot["bone"] or metadata.get("nativeWheelComponent") != "tire":
            continue
        if (
            index not in root_nodes or "matrix" in node
            or tuple(node["translation"]) != (x, y, z)
            or node["rotation"] != expected_rotation
        ):
            raise ValueError("MC3 stock tire placement differs from its native wheel joint")
        lo, hi = tire_span_x(glb, node)
        lateral_scale = node["scale"][0]
        if not math.isfinite(lateral_scale) or lateral_scale <= 0:
            raise ValueError("MC3 stock tire scale differs")
        direction = 1 if is_left else -1
        ends.extend((lo * lateral_scale * direction, hi * lateral_scale * direction))
    if not ends:
        raise ValueError("No stock tire mesh for a native MC3 wheel joint")
    return x + (min(ends) + max(ends)) / 2, y, z


def retain_model_axles(profiles, car_id, published, wheelbase, tracks, game, inherited_source, track_source):
    fields = {}
    if wheelbase is not None and not published.get("wheelbase_m"):
        fields["wheelbase_m"] = wheelbase
    for axle, value in tracks.items():
        field = f"{axle}_track_m"
        if value is not None and not published.get(field):
            fields[field] = value
            fields[f"{axle}_track_source"] = f"{track_source} (original rest pose)" if axle == "front" else track_source
    if fields:
        if "wheelbase_m" in fields:
            label = "wheelbase"
        elif "rear_track_m" in fields:
            label = "rear track"
        else:
            label = "front track"
        profiles[car_id] = {"source": f"{game} render {label} + {inherited_source}", **fields}


def mc3_profiles(carmodels, cars, published):
    folder = carmodels / "games" / MC3 / "cars"
    index = (folder / "index.json").read_bytes()
    if hashlib.sha256(index).hexdigest() != MC3_INDEX_SHA256:
        raise ValueError("Unexpected MC3 extraction index")
    entries = {}
    for entry in json.loads(index)["files"]:
        path = Path(entry["file"])
        code = path.parts[0]
        if path.match(f"{code}/assets/*/resources/vehicle/{code}/{code}.pck"):
            if code in entries:
                raise ValueError(f"Duplicate MC3 main model for {code}")
            entries[code] = entry

    sys.path.insert(0, str(carmodels.resolve() / "tools"))
    previews = carmodels / "dealership/public" / MC3
    data = (previews / "index.json").read_bytes()
    if hashlib.sha256(data).hexdigest() != MC3_PREVIEW_INDEX_SHA256:
        raise ValueError("Unexpected MC3 preview index")
    preview_entries = {entry["code"]: entry for entry in json.loads(data)["cars"]}
    profiles = {}
    for car in cars:
        reference = {}
        code = car["code"].removeprefix("MC3_").lower()
        if car["id"] != f"{MC3}/mc3_{code}" or car["code"] != f"MC3_{code.upper()}":
            raise ValueError(f"Unexpected MC3 catalog identity for {car['id']}")
        try:
            slots = mc3_native_wheel_slots(folder, entries[code])
        except (KeyError, OSError, TypeError, ValueError, struct.error) as error:
            print(f"Skipping {car['id']}: {error}", file=sys.stderr)
            continue
        wheelbase_m = None
        tracks = {}
        if not reference.get("wheelbase_m"):
            try:
                wheelbase_m = mc3_render_wheelbase(slots)
            except ValueError as error:
                print(f"Skipping {car['id']} wheelbase: {error}", file=sys.stderr)
        if len(slots) == 4 and not all(reference.get(field) for field in ("front_track_m", "rear_track_m")):
            try:
                tracks = mc3_render_tracks(previews, preview_entries[code], entries[code], slots, car["id"], reference)
            except (KeyError, OSError, TypeError, ValueError, struct.error) as error:
                print(f"Skipping {car['id']} tracks: {error}", file=sys.stderr)
        retain_model_axles(profiles, car["id"], reference, wheelbase_m, tracks, "MC3", "game handling",
                           "MC3 native PCK wheel joints and transformed stock tire midplanes")
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=REPO.parent / "carmodels")
    parser.add_argument("--catalog", type=Path, default=REPO / "assets/cars/catalog.json")
    parser.add_argument("--output", type=Path, default=REPO / "assets/additional_stock.json")
    parser.add_argument("--published", type=Path, default=REPO / "assets/vehicle_specs.json")
    parser.add_argument("--bulk", type=Path, default=REPO / "assets/bulk_vehicle_specs.json")
    parser.add_argument("--mcla-mass-receipt", type=Path, default=RECEIPT)
    parser.add_argument("--mc3-overhang-receipt", type=Path)
    args = parser.parse_args()
    cars = json.loads(args.catalog.read_text())["cars"]
    profiles = fr2_profiles(args.carmodels, [car for car in cars if car["game"] == FR2])
    published = {}
    bulk = {}
    mcla_cars = [car for car in cars if car["game"] == MCLA]
    profiles.update(mcla_profiles(args.carmodels, mcla_cars, published))
    add_mcla_mass_and_powertrain(
        profiles,
        json.loads(args.mcla_mass_receipt.read_text()),
        json.loads((REPO / MCLA_ENGINE_RECEIPT).read_text()),
        json.loads((REPO / MCLA_DRIVETRAIN_RECEIPT).read_text()),
        mcla_cars,
    )
    mc3_cars = [car for car in cars if car["game"] == MC3]
    profiles.update(mc3_profiles(args.carmodels, mc3_cars, published))
    admitted_overhangs = add_mc3_overhangs(
        args.carmodels, mc3_cars, profiles, bulk, published, mc3_native_wheel_slots
    )
    if args.mc3_overhang_receipt:
        receipt = projection(profiles) | {"admitted_geometry": admitted_overhangs}
        args.mc3_overhang_receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    rows = [f"  {json.dumps(key)}: {json.dumps(row)}" for key, row in sorted(profiles.items())]
    args.output.write_text("{\n" + ",\n".join(rows) + "\n}\n", encoding="utf-8")


if __name__ == "__main__":
    main()

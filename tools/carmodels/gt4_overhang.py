"""Qualify original GT4 body overhang splits using independent native geometry records."""

from argparse import ArgumentParser
from collections import defaultdict
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import struct
import sys

from gt1_overhang import active_dimensions

ROOT = Path(__file__).resolve().parents[2]
RECEIPT = ROOT / "evidence/vehicle-sources/gt4-overhang/body-geometry.json"
GAME = "gran-turismo-4"
SOURCE = "GT4 original render body LOD0 and native wheel layout"
DISC_SHA256 = "efcb2ac8428be5f4c67f3d5e97f941f4c267015ab92ea0cc1c624d75cb830ef5"
CORE_SHA256 = "2ea1fbe2f4d0c9041a3d4659935edfbdb9f73f25de626e4ffe137524c3826b7b"
NATIVE_INDEX_SHA256 = "d6483838ea99983fde8223588475aef1c74ca1b2b1ce66319a7611709a3381c3"
SHOWROOM_INDEX_SHA256 = "ac0feaed914c0940ac501787bc01c5369d483351f2fbc20914c58131422f10a8"
NATIVE_COUNT = 730
MODEL_TOLERANCE_MM = 10
ACTIVE_TOLERANCE_MM = 50


def digest(raw):
    return sha256(raw).hexdigest()


def signed_endpoints(values):
    return (
        isinstance(values, list)
        and len(values) == 2
        and all(isinstance(v, (int, float)) and math.isfinite(v) for v in values)
        and values[0] < 0 < values[1]
    )


def split(row, length_m, wheelbase_m):
    if row["layout"] != [0, 0]:
        return None, "nonstandard wheel layout"
    if row.get("decode_error"):
        return None, row["decode_error"]
    endpoints = [row.get(k) for k in ("race_z_mm", "showroom_z_mm", "variation_z_mm")]
    if row["variation_sets"] != 1 or not all(map(signed_endpoints, endpoints)):
        return None, "incomplete or ambiguous body geometry"
    if any(max(corners) - min(corners) > MODEL_TOLERANCE_MM for corners in zip(*endpoints)):
        return None, "native body sources disagree"
    nose, tail = endpoints[0]
    wheelbase = row["stock_wheelbase_mm"]
    front = -nose - wheelbase / 2
    rear = tail - wheelbase / 2
    if not (wheelbase > 0 and min(front, rear) > 0 and 0 < wheelbase_m < length_m):
        return None, "body does not enclose both axles"
    length_delta = 1000 * length_m - (tail - nose)
    wheelbase_delta = 1000 * wheelbase_m - wheelbase
    if max(abs(length_delta), abs(wheelbase_delta), abs(length_delta - wheelbase_delta)) > ACTIVE_TOLERANCE_MM:
        return None, "active dimensions disagree"
    return round(front / (front + rear), 8), None


def code_for(car):
    code = car["code"].removeprefix("GT4_").lower()
    expected_id = f"{GAME}/gt4_" + re.sub(r"_+", "_", code)
    if not re.fullmatch(r"[a-z0-9_]{8}", code) or car["id"] != expected_id:
        raise ValueError(f"GT4 catalog identity differs for {car['id']}")
    return code


def read_receipt(path):
    data = json.loads(path.read_text())
    if (
        data["schema"] != 1
        or data["disc_sha256"] != DISC_SHA256
        or data["core_sha256"] != CORE_SHA256
        or data["native_index_sha256"] != NATIVE_INDEX_SHA256
        or data["showroom_index_sha256"] != SHOWROOM_INDEX_SHA256
        or len(data["cars"]) != NATIVE_COUNT
    ):
        raise ValueError("Unexpected GT4 original-body receipt")
    return data


def add_gt4_overhangs(catalog, profiles, bulk, published, receipt):
    rows = receipt["cars"]
    seen = set()
    omitted = {}
    for car in catalog:
        if car["game"] != GAME:
            continue
        car_id = car["id"]
        row = rows[car_id]
        if row["code"] != code_for(car) or car_id in seen:
            raise ValueError(f"GT4 original-body identity differs for {car_id}")
        donor = profiles[car_id]
        if not math.isclose(donor["wheelbase_m"] * 1000, row["stock_wheelbase_mm"], rel_tol=0, abs_tol=1e-6):
            raise ValueError(f"GT4 original CHASSIS wheelbase differs for {car_id}")
        length, wheelbase = active_dimensions(car, donor, bulk.get(car_id, {}), published.get(car_id, {}))
        fraction, reason = split(row, length, wheelbase)
        if fraction is None:
            if donor.get("front_overhang_source") == SOURCE:
                del donor["front_overhang_source"]
                donor.pop("front_overhang_fraction", None)
            omitted[car_id] = reason
        else:
            donor["front_overhang_fraction"] = fraction
            donor["front_overhang_source"] = SOURCE
        seen.add(car_id)
    if seen != set(rows):
        raise ValueError("GT4 geometry receipt and catalog coverage differ")
    return omitted


def packet_positions(commands, decoded, factor):
    """Replace the preview decoder's universal Q12 scale for signed 16-bit positions only."""
    positions = []
    for address, fmt, rows in commands:
        slot = address & 0x3FF
        if slot >= 0x40 or (fmt >> 2) + 1 != 3 or slot != len(positions):
            continue
        if fmt == 9 and not address & 0x4000:
            if not 0 < factor < 0.01:
                raise ValueError("invalid packed GT4 vertex scale")
            positions.extend(tuple(value * factor for value in row) for row in rows)
        else:
            positions.extend(decoded[slot : slot + len(rows)])
    if len(positions) != len(decoded):
        raise ValueError("GT4 position partition differs")
    return positions


def fitted_body(data):
    from gt4_model import ModelSet, car4_slots, packet_geometry, transform, vif_commands, walk_model

    model = ModelSet(data, car4_slots(data)["body"])
    ends = [math.inf, -math.inf]
    for part in range(min(2, model.model_count)):
        for shape_index, _, matrix, state in walk_model(model, part, 0):
            shape = model.shape(shape_index)
            if shape["kind"] in (2, 5) or shape["kind"] == 0 and not state["depth_mask"]:
                continue
            address = model.at(model.r.u32(model.at(model.shapes_at + 4 * shape_index, 4)), 16)
            factor, _, _, count = model.r.unpack("<fBBH", address + 4)
            for packet in range(count):
                offset, qwords, _ = model.r.unpack("<IHH", address + 16 + 8 * packet)
                start = model.at(address - model.base + offset, 16 * qwords)
                commands = vif_commands(data, start, qwords)
                geometry = packet_geometry(commands)
                positions = packet_positions(commands, geometry["positions"], factor)
                used = {index for face in geometry["triangles"] for index in face}
                if used:
                    coords = [transform(matrix, positions[index])[2] for index in used]
                    ends[0] = min(ends[0], min(coords))
                    ends[1] = max(ends[1], max(coords))
    mm = [round(value * 1000, 8) for value in ends]
    if not signed_endpoints(mm):
        raise ValueError("bad GT4 race body span")
    return mm


def showroom_bounds(raw, code, source, expected_sha):
    if digest(raw) != expected_sha or raw[:4] != b"glTF" or raw[16:20] != b"JSON":
        raise ValueError(f"GT4 showroom preview digest differs for {code}")
    size = struct.unpack_from("<I", raw, 12)[0]
    glb = json.loads(raw[20 : 20 + size])
    model = glb["extras"]["record"]
    if glb["extras"]["car"] != code or model["role"] != "showroom" or model["source"] != source:
        raise ValueError(f"GT4 showroom preview identity differs for {code}")
    (body,) = [node for node in glb["nodes"] if node["name"] == "body"]
    if set(body) != {"name", "mesh"}:
        raise ValueError(f"GT4 showroom body has an unexpected transform for {code}")
    mesh = glb["meshes"][body["mesh"]]
    accessors = [
        glb["accessors"][primitive["attributes"]["POSITION"]] for primitive in mesh["primitives"]
    ]
    mm = [round(min(a["min"][2] for a in accessors) * 1000, 8),
          round(max(a["max"][2] for a in accessors) * 1000, 8)]
    if not signed_endpoints(mm):
        raise ValueError(f"GT4 showroom span differs for {code}")
    return mm


def native_specs(folder):
    from gt4_specdb import Table, car_specs

    chassis = Table(folder, "CHASSIS")
    chassis_rows = chassis.by_id()
    generic = Table(folder, "GENERIC_CAR").by_label()
    parts = Table(folder, "DEFAULT_PARTS").by_id()
    variation = Table(folder, "VARIATIONbritish")
    paints = defaultdict(set)
    for i in range(variation.count):
        row_id, row = variation.row(i)
        paints[row_id].add(struct.unpack_from("<4f", row, 16))
    records = {}
    for code, spec in car_specs(folder).items():
        label = spec["label"]
        car = generic[label]
        part = parts[struct.unpack_from("<i", car)[0]]
        source = {table: key for key, table in struct.iter_unpack("<ii", part)}
        c = chassis_rows[source[chassis.table_id]]
        bounds = set().union(*(paints[paint["variation_row_id"]] for paint in spec["factory_colours"]))
        variation_z = None
        if len(bounds) == 1:
            (_, _, front, rear), = bounds
            variation_z = [round(-front, 8), round(rear, 8)]
        records[code] = {
            "code": code,
            "spec_label": label,
            "stock_wheelbase_mm": struct.unpack_from("<h", c, 4)[0],
            "layout": [c[0x1F], car[0x13]],
            "variation_sets": len(bounds),
            "variation_z_mm": variation_z,
        }
    return records


def pinned_json(path, expected):
    raw = path.read_bytes()
    if digest(raw) != expected:
        raise ValueError(f"GT4 source manifest differs: {path}")
    return json.loads(raw)


def checked_payload(volume, packed, manifest):
    from gt4_volume import ps2zip_inflate

    source = manifest["source"]
    if (packed["offset"], packed["stored"], packed["size"], packed["kind"]) != (
        source["volume_offset"], source["stored_bytes"], manifest["bytes"], source["kind"]
    ):
        raise ValueError(f"GT4 VOL locator differs: {manifest['file']}")
    stored = volume.stored(packed)
    if digest(stored) != source["stored_sha256"]:
        raise ValueError(f"GT4 packed source digest differs: {manifest['file']}")
    raw = ps2zip_inflate(stored, packed["size"]) if packed["kind"] == "compressed" else stored
    if digest(raw) != manifest["sha256"]:
        raise ValueError(f"GT4 decoded source digest differs: {manifest['file']}")
    return raw


def rebuild(carmodels, catalog, disc_path):
    from gt4_volume import Gt4Volume
    from mc3_archive import CookedDisc

    folder = carmodels / "games/gran-turismo-4/cars"
    showroom = carmodels / "dealership/public/gran-turismo-4"
    native_index = pinned_json(folder / "index.json", NATIVE_INDEX_SHA256)
    showroom_index = pinned_json(showroom / "index.json", SHOWROOM_INDEX_SHA256)
    sources = {row["file"]: row for row in native_index["files"]}
    previews = {row["code"]: row for row in showroom_index["cars"]}
    cars = {code_for(car): car["id"] for car in catalog if car["game"] == GAME}
    specs = native_specs(folder / "provenance/specdb/GT4_EU2560")
    if len(cars) != NATIVE_COUNT or set(cars) != set(specs) or set(cars) != set(previews):
        raise ValueError("GT4 native, showroom and catalog IDs differ")
    if disc_path.stat().st_size != native_index["source"]["bytes"]:
        raise ValueError("Unexpected original GT4 disc size")

    disc = CookedDisc(disc_path)
    rows = {}
    try:
        members = {entry["path"]: entry for entry in disc.entries}
        boot = members["SYSTEM.CNF;1"]
        core = members["CORE.GT4;1"]
        volume_member = members["GT4.VOL;1"]
        expected_volume = native_index["volume"]
        if (volume_member["lba"], volume_member["size"]) != (
            expected_volume["iso_lba"], expected_volume["bytes"]
        ):
            raise ValueError("Unexpected original GT4 VOL placement")
        if digest(disc.region(boot)(0, boot["size"])) != sources["provenance/SYSTEM.CNF"]["sha256"]:
            raise ValueError("Unexpected original GT4 boot identity")
        if digest(disc.region(core)(0, core["size"])) != CORE_SHA256:
            raise ValueError("Unexpected original GT4 CORE identity")
        volume = Gt4Volume(disc.region(volume_member), volume_member["size"])
        packed = {entry["path"]: entry for entry in volume.records}
        if volume.toc_offset != expected_volume["table_offset"] or len(packed) != expected_volume["records"]:
            raise ValueError("Unexpected original GT4 VOL table")
        for path, record in sources.items():
            # Pin the local table corpus against the restored source in the owned disc.
            if path.startswith("provenance/specdb/GT4_EU2560/"):
                decoded = checked_payload(volume, packed[record["source"]["volume_path"]], record)
                if digest((folder / path).read_bytes()) != digest(decoded):
                    raise ValueError(f"GT4 restored SpecDB differs: {path}")

        def race_offset(code):
            return sources[f"{code}/car/lod/{code}"]["source"]["iso_offset"]

        for code in sorted(cars, key=race_offset):
            race_path = f"{code}/car/lod/{code}"
            menu_path = f"{code}/car/menu/{code}"
            race = sources[race_path]
            menu = sources[menu_path]
            preview = previews[code]
            if (
                race["source"]["role"] != "race-model"
                or menu["source"]["role"] != "menu-model"
                or preview["spec_label"] != specs[code]["spec_label"]
                or race["source"]["volume_path"] != f"car/lod/{code}"
                or menu["source"]["volume_path"] != f"car/menu/{code}"
                or preview["file"] != f"previews/{code}.glb"
            ):
                raise ValueError(f"GT4 original archive roles differ for {code}")
            body = checked_payload(volume, packed[f"car/lod/{code}"], race)
            checked_payload(volume, packed[f"car/menu/{code}"], menu)
            row = {
                **specs[code],
                "race_sha256": race["sha256"],
                "race_stored_sha256": race["source"]["stored_sha256"],
                "showroom_source_sha256": menu["sha256"],
                "showroom_glb_sha256": preview["sha256"],
                "showroom_z_mm": showroom_bounds(
                    (showroom / preview["file"]).read_bytes(),
                    code,
                    {"file": menu_path, "sha256": menu["sha256"], "spec_label": specs[code]["spec_label"]},
                    preview["sha256"],
                ),
            }
            try:
                row["race_z_mm"] = fitted_body(body)
            except (ValueError, IndexError, struct.error) as exc:
                row["decode_error"] = str(exc)
            rows[cars[code]] = row
    finally:
        disc.close()
    return {
        "schema": 1,
        "disc_sha256": DISC_SHA256,
        "core_sha256": CORE_SHA256,
        "native_index_sha256": NATIVE_INDEX_SHA256,
        "showroom_index_sha256": SHOWROOM_INDEX_SHA256,
        "cars": dict(sorted(rows.items())),
    }


def write_receipt(path, result):
    # Keep the audit diff human-readable while retaining one line per exact body.
    values = result["cars"]
    head = json.dumps({k: v for k, v in result.items() if k != "cars"}, indent=2)[:-2]
    rows = ",\n".join(f"    {json.dumps(key)}: {json.dumps(body)}" for key, body in values.items())
    path.write_text(head + ',\n  "cars": {\n' + rows + "\n  }\n}\n")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--disc", type=Path, required=True)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--output", type=Path)
    action.add_argument("--check", action="store_true")
    args = parser.parse_args()
    sys.path.insert(0, str(args.carmodels.resolve() / "tools"))
    catalog = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
    result = rebuild(args.carmodels, catalog, args.disc)
    if args.check:
        if result != read_receipt(RECEIPT):
            raise SystemExit("GT4 owned-disc geometry replay differs")
        print(f"Verified {len(result['cars'])} GT4 race and showroom source pairs")
    else:
        write_receipt(args.output, result)


if __name__ == "__main__":
    main()

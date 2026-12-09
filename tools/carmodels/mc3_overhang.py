"""Measure stock MC3 body overhangs in the original PCK neutral pose."""

import hashlib
import json
import math
import struct
from pathlib import Path

if __package__:
    from .gt1_overhang import active_dimensions, compatible
else:
    from gt1_overhang import active_dimensions, compatible

SOURCE = "MC3 original stock high-LOD body and native PCK wheel anchors"
METER_TOLERANCE = 0.000001
PREVIEW_PROFILE = "mc3-ps2-static-preview-v1"
NATIVE_INDEX_SHA256 = "4d35bc1b59b3661786d5390f1e48ba5ba9746806e052b67d85b1378e5f8d6fa7"
PREVIEW_INDEX_SHA256 = (
    "648784ffca2cc15b8b235eaccec0e91e80d32068f05b3c7f14c00b8b23b8ac95"
)


def projection(profiles):
    return {
        "native_index_sha256": NATIVE_INDEX_SHA256,
        "preview_index_sha256": PREVIEW_INDEX_SHA256,
        "donor_fractions": {
            car_id: row["front_overhang_fraction"]
            for car_id, row in profiles.items()
            if row.get("front_overhang_source") == SOURCE
        },
    }


def pinned(path, pin):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != pin:
        raise ValueError(f"Input digest differs for {path}")
    return json.loads(raw)


def preview(folder, row, profile):
    if row["file"] != f"previews/{row['code']}.glb" or row["source_profile"] != profile:
        raise ValueError("Preview is outside source profile")
    raw = (folder / row["file"]).read_bytes()
    if (len(raw), hashlib.sha256(raw).hexdigest()) != (row["bytes"], row["sha256"]):
        raise ValueError("Preview content differs from source")
    magic, version, size, n, tag = struct.unpack_from("<4sIIII", raw)
    if (magic, version, size, tag) != (b"glTF", 2, len(raw), 0x4E4F534A):
        raise ValueError("Unexpected GLB")
    doc = json.loads(raw[20 : 20 + n])
    count, tag = struct.unpack_from("<II", raw, 20 + n)
    data = memoryview(raw)[28 + n : 28 + n + count]
    if tag != 0x004E4942 or len(data) != count:
        raise ValueError("Missing GLB vertex buffer")
    return doc, data


def accessor(doc, data, number, form):
    item = doc["accessors"][number]
    view = doc["bufferViews"][item["bufferView"]]
    if (
        item.get("sparse")
        or item.get("normalized")
        or view["buffer"] != 0
        or view.get("byteStride")
    ):
        raise ValueError("Unexpected accessor layout")
    fmt, kind, shape = form
    if item["componentType"] != kind or item["type"] != shape:
        raise ValueError("Unexpected accessor type")
    offset = view.get("byteOffset", 0) + item.get("byteOffset", 0)
    end = offset + item["count"] * struct.calcsize(fmt)
    if end > view.get("byteOffset", 0) + view["byteLength"]:
        raise ValueError("Accessor crosses buffer view")
    return tuple(struct.iter_unpack(fmt, data[offset:end]))


def mesh_extents(doc, data, node):
    from bake_models import node_transform

    matrix = node_transform(node)
    values = []
    for primitive in doc["meshes"][node["mesh"]]["primitives"]:
        if primitive.get("mode", 4) != 4:
            raise ValueError("Non-triangle exterior primitive")
        points = accessor(
            doc, data, primitive["attributes"]["POSITION"], ("<3f", 5126, "VEC3")
        )
        index_type = doc["accessors"][primitive["indices"]]["componentType"]
        fmt = {5123: "<H", 5125: "<I"}[index_type]
        indices = accessor(doc, data, primitive["indices"], (fmt, index_type, "SCALAR"))
        coeffs = matrix[2]
        values.extend(
            sum(x * y for x, y in zip(coeffs, (*points[i], 1), strict=True))
            for (i,) in set(indices)
        )
    if not values or not all(map(math.isfinite, values)):
        raise ValueError("Body did not yield finite endpoints")
    return min(values), max(values)


def mc3_original_point_check(doc, data, node, resources, source, native):
    from mc3_model import native_rest_frames
    from mc3_pck import Pck, read_bones

    wrapper = Pck.file(source / native["file"])
    bone_array = wrapper.pointer(wrapper.u32(0xD0 + 0xDC), 12)
    bones = read_bones(wrapper, bone_array)["bones"]
    frame = native_rest_frames(bones)[node["extras"]["nativeBone"]]
    if node.get("scale", [1, 1, 1]) != [1, 1, 1] or any(
        tuple(node[key]) != tuple(frame[key]) for key in ("translation", "rotation")
    ):
        raise ValueError(
            "MC3 endpoint attachment differs from native neutral transform"
        )
    error = 0.0
    for primitive in doc["meshes"][node["mesh"]]["primitives"]:
        original = primitive["extras"]["native_vif"]
        packet = original["packet"]
        view = doc["bufferViews"][packet["bufferView"]]
        first = view["byteOffset"]
        retained = bytes(data[first : first + view["byteLength"]])
        raw = resources[original["source_carrier_sha256"]]
        offset = original["source_packet_offset"]
        if raw[offset : offset + len(retained)] != retained:
            raise ValueError("Endpoint VIF packet differs from pinned original source")
        attrs = primitive["attributes"]
        positions = accessor(doc, data, attrs["POSITION"], ("<3f", 5126, "VEC3"))
        integers = accessor(
            doc, data, attrs["_MC3_NATIVE_POSITION"], ("<3f", 5126, "VEC3")
        )
        for batch in primitive["extras"]["native_batches"]:
            scale = struct.unpack(
                "<f", struct.pack("<I", batch["position_scale_word"])
            )[0]
            for i in range(
                batch["vertex_start"], batch["vertex_start"] + batch["vertex_count"]
            ):
                error = max(
                    error,
                    *(
                        abs(a - scale * b)
                        for a, b in zip(positions[i], integers[i], strict=True)
                    ),
                )
    return error


def assembly_extents(doc, data):
    parts = []
    for index in doc["scenes"][doc.get("scene", 0)]["nodes"]:
        node = doc["nodes"][index]
        if "mesh" not in node or node.get("children"):
            raise ValueError("Unexpected nested or non-mesh MC3 scene root")
        meta = node.get("extras", {})
        name = node["name"].lower()
        if "suspension_arm" in name or any(
            key in meta for key in ("nativeWheelComponent", "nativeEffect")
        ):
            continue
        parts.append((node, mesh_extents(doc, data, node)))
    if not parts:
        raise ValueError("No indexed exterior components")
    nose = min(parts, key=lambda item: item[1][0])
    tail = max(parts, key=lambda item: item[1][1])
    panels = [
        bounds
        for node, bounds in parts
        if not any(
            token in node["name"].lower() for token in ("spoiler", "exhaust", "antenn")
        )
    ]
    if (
        not panels
        or max(
            min(span[0] for span in panels) - nose[1][0],
            tail[1][1] - max(span[1] for span in panels),
        )
        > 0.002
    ):
        return None
    return nose, tail


def longitudinal_axes(slots):
    if len(slots) == 2:
        return None
    pairs = [
        [slot["translation"] for slot in slots if slot["axle"] == axle]
        for axle in (0, 1)
    ]
    if any(
        len(pair) != 2
        or not min(point[0] for point in pair) < 0 < max(point[0] for point in pair)
        or min(point[1] for point in pair) <= 0
        or abs(pair[0][2] - pair[1][2]) > 0.001
        for pair in pairs
    ):
        return None
    front, rear = [sum(point[2] for point in pair) / 2 for pair in pairs]
    return (front, rear) if front < 0 < rear else None


def native_car_geometry(
    source, native, preview_root, preview_entry, source_hashes, slots
):
    axes = longitudinal_axes(slots)
    if axes is None:
        return None
    doc, data = preview(preview_root, preview_entry, PREVIEW_PROFILE)
    if doc["extras"]["car"] != preview_entry["code"]:
        raise ValueError("MC3 stock preview identity differs from native code")
    paths = {
        entry["file"]: entry["sha256"] for entry in doc["extras"]["nativeResources"]
    }
    if paths.get(native["file"]) != native["sha256"] or any(
        source_hashes.get(path) != digest for path, digest in paths.items()
    ):
        raise ValueError(
            "Original MC3 body component is outside the pinned source archive"
        )
    local_assets = {}
    for path, digest in paths.items():
        raw = (source / path).read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError(
                f"Original MC3 body component differs from its digest: {path}"
            )
        local_assets[digest] = raw
    placement = assembly_extents(doc, data)
    if placement is None:
        return None
    (nose, nose_extent), (tail, tail_extent) = placement
    if any(
        mc3_original_point_check(doc, data, node, local_assets, source, native)
        > METER_TOLERANCE
        for node in (nose, tail)
    ):
        raise ValueError("Original MC3 VIF positions do not match preview")
    front_axle, rear_axle = axes
    front = front_axle - nose_extent[0]
    rear = tail_extent[1] - rear_axle
    if min(front, rear) <= 0:
        return None
    return {
        "front_m": front,
        "rear_m": rear,
        "length_m": tail_extent[1] - nose_extent[0],
        "wheelbase_m": rear_axle - front_axle,
        "axle_z_m": [front_axle, rear_axle],
        "body_endpoint_z_m": [nose_extent[0], tail_extent[1]],
        "body_endpoint_nodes": [nose["name"], tail["name"]],
    }


def enroll(car, geometry, donor, bulk, published):
    if geometry is None:
        return {}
    length, wheelbase = active_dimensions(car, donor, bulk, published)
    if not compatible(length, wheelbase, geometry):
        return {}
    front, rear = geometry["front_m"], geometry["rear_m"]
    return {
        "front_overhang_fraction": round(front / (front + rear), 8),
        "front_overhang_source": SOURCE,
    }


def add_mc3_overhangs(carmodels, cars, profiles, bulk, authored, wheel_slots):
    source = carmodels / "games/midnight-club-3-remix/cars"
    preview_root = carmodels / "dealership/public/midnight-club-3-remix"
    native_rows = pinned(
        source / "index.json",
        NATIVE_INDEX_SHA256,
    )["files"]
    preview_rows = pinned(
        preview_root / "index.json",
        PREVIEW_INDEX_SHA256,
    )["cars"]
    sources = {row["file"]: row["sha256"] for row in native_rows}
    native = {
        Path(row["file"]).stem: row
        for row in native_rows
        if row["file"].endswith(".pck")
        and Path(row["file"]).parts[0] == Path(row["file"]).stem
    }
    preview_by_code = {row["code"]: row for row in preview_rows}
    if len(preview_by_code) != len(preview_rows) or len(sources) != len(native_rows):
        raise ValueError("Duplicate original MC3 preview or source identity")
    admitted = {}
    for car in cars:
        ident, catalog_code = car["id"], car["code"]
        code = catalog_code.removeprefix("MC3_").lower()
        if (
            ident != f"midnight-club-3-remix/mc3_{code}"
            or catalog_code != f"MC3_{code.upper()}"
        ):
            raise ValueError(f"Unexpected MC3 catalog identity {ident}")
        if "_cop_" in code or "_dub" in code:
            continue
        geometry = native_car_geometry(
            source,
            native[code],
            preview_root,
            preview_by_code[code],
            sources,
            wheel_slots(source, native[code]),
        )
        donor = profiles.get(ident, {})
        compiled = bulk.get(ident, {})
        published = authored.get(ident, {})
        fields = enroll(car, geometry, donor, compiled, published)
        if fields:
            length, wheelbase = active_dimensions(car, donor, compiled, published)
            admitted[ident] = {
                "stock_variant": PREVIEW_PROFILE,
                "native_vehicle_code": code,
                "native_main_pck_sha256": native[code]["sha256"],
                "preview_sha256": preview_by_code[code]["sha256"],
                "axle_z_m": geometry["axle_z_m"],
                "body_endpoint_z_m": geometry["body_endpoint_z_m"],
                "body_endpoint_nodes": geometry["body_endpoint_nodes"],
                "active_length_m": length,
                "active_wheelbase_m": wheelbase,
            }
            profiles.setdefault(
                ident, {"source": "MC3 native render geometry + game handling"}
            ).update(fields)
    return admitted

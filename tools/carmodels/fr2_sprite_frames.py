#!/usr/bin/env python3
"""Replay qualified Ford Racing 2 sprite frames from pinned local GLBs and WebPs."""

import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/fr2-sprite-frames"
FRAME_ASSET = ROOT / "assets/sprite_frames.json"
PIXEL_SIZE = (1024, 512)
EDGE_TOLERANCE_PX = 2
CANVAS_TOLERANCE_M = 0.001
MIN_LENGTH_ERROR = 0.02
MAX_LENGTH_ERROR = 0.005
MAX_WIDTH_ERROR = 0.02
MAX_REGRESSION_M = 0.003


def read_json(path):
    return json.loads(path.read_text())


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_scene_bounds(path, expected_scene):
    import numpy as np

    blob = path.read_bytes()
    magic, version, size, length, chunk = struct.unpack_from("<4sIII4s", blob)
    if (magic, version, size, chunk) != (b"glTF", 2, len(blob), b"JSON"):
        raise ValueError(f"{path}: expected a glTF 2 binary")
    doc = json.loads(blob[20:20 + length])
    if doc["scene"] != expected_scene:
        raise ValueError(f"{path}: default scene differs from scene {expected_scene}")
    base = 20 + length + 8
    lows, highs = [], []

    def access(number, components):
        accessor = doc["accessors"][number]
        view = doc["bufferViews"][accessor["bufferView"]]
        if "sparse" in accessor or view.get("extensions") or view.get("buffer", 0) != 0:
            raise ValueError(f"{path}: unsupported source accessor storage")
        dtype = np.dtype({5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]])
        stride = view.get("byteStride", dtype.itemsize * components)
        return np.ndarray((accessor["count"], components), dtype=dtype, buffer=blob,
                          offset=base + view.get("byteOffset", 0) + accessor.get("byteOffset", 0),
                          strides=(stride, dtype.itemsize))

    def matrix(node):
        if "matrix" in node:
            return np.array(node["matrix"]).reshape(4, 4).T
        x, y, z, w = node.get("rotation", (0, 0, 0, 1))
        rotation = np.array([
            [1 - 2*y*y - 2*z*z, 2*x*y - 2*z*w, 2*x*z + 2*y*w],
            [2*x*y + 2*z*w, 1 - 2*x*x - 2*z*z, 2*y*z - 2*x*w],
            [2*x*z - 2*y*w, 2*y*z + 2*x*w, 1 - 2*x*x - 2*y*y],
        ])
        result = np.eye(4)
        result[:3, :3] = rotation * node.get("scale", (1, 1, 1))
        result[:3, 3] = node.get("translation", (0, 0, 0))
        return result

    def visit(index, parent, parent_tags):
        node = doc["nodes"][index]
        transform = parent @ matrix(node)
        tags = " ".join((parent_tags, node.get("name", ""),
                         *node.get("extras", {}).get("sourceNames", ()))).lower()
        if "mesh" in node and "helmet" not in tags:
            for primitive in doc["meshes"][node["mesh"]]["primitives"]:
                if primitive.get("mode", 4) != 4 or "POSITION" not in primitive["attributes"]:
                    continue
                material = doc["materials"][primitive["material"]] if "material" in primitive else {}
                if any(tag in tags + " " + material.get("name", "").lower()
                       for tag in ("under_shadow", "drop_shadow", "neonglow")):
                    continue
                vertices = access(primitive["attributes"]["POSITION"], 3)
                if "indices" in primitive:
                    vertices = vertices[np.unique(access(primitive["indices"], 1))]
                points = vertices @ transform[:3, :3].T + transform[:3, 3]
                lows.append(points.min(axis=0))
                highs.append(points.max(axis=0))
        for child in node.get("children", ()):
            visit(child, transform, tags)

    for index in doc["scenes"][expected_scene]["nodes"]:
        visit(index, np.eye(4), "")
    low, high = np.min(lows, axis=0), np.max(highs, axis=0)
    # Blender imports glTF [x, y, z] as [x, -z, y].
    return (float(low[0]), float(high[0])), (-float(high[2]), -float(low[2]))

def included_objects():
    import bpy

    for obj in bpy.data.objects:
        if obj.type != "MESH" or not obj.data.vertices:
            continue
        names = obj.get("sourceNames")
        if names is None:
            names = []
        if isinstance(names, str):
            names = [names]
        tags = " ".join([obj.name, *map(str, names)]).lower()
        materials = [m.name.lower() for m in obj.data.materials if m is not None]
        if "helmet" in tags or "under_shadow" in tags:
            continue
        if materials and all("under_shadow" in material for material in materials):
            continue
        yield obj


def imported_bounds(path):
    import bpy
    from mathutils import Vector

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    bpy.context.view_layer.update()
    points = [
        obj.matrix_world @ Vector(co)
        for obj in included_objects()
        for co in obj.bound_box
    ]
    if not points:
        raise ValueError(f"{path}: no eligible mesh geometry")
    return [(min(point[i] for point in points), max(point[i] for point in points)) for i in (0, 1)]


def extract_frames_worker(job_path):
    rows, output = read_json(job_path)
    results = {}
    for row in rows:
        source = Path(row["path"])
        (left, right), (rear, front) = imported_bounds(source)
        (x0, x1), (y0, y1) = source_scene_bounds(source, row["scene"])
        cx, cy = (left + right) * 0.5, (rear + front) * 0.5
        canvas = max(front - rear, 2 * (right - left)) * 1.08
        # Ford Racing 2's camera maps Blender -Y rightward and -X downward.
        results[row["id"]] = {
            "canvas_m": canvas,
            "default_length_width_m": [y1 - y0, x1 - x0],
            "rect": [
                0.5 - (y1 - cy) / canvas, 0.5 - 2 * (x1 - cx) / canvas,
                0.5 - (y0 - cy) / canvas, 0.5 - 2 * (x0 - cx) / canvas,
            ],
        }
    write_json(Path(output), results)


def rendered_rectangle(path):
    from PIL import Image

    with Image.open(path) as image:
        if image.size != PIXEL_SIZE:
            raise ValueError(f"{path}: expected a {PIXEL_SIZE[0]}×{PIXEL_SIZE[1]} bake")
        rectangle = image.convert("RGBA").getchannel("A").point(lambda alpha: 255 if alpha >= 128 else 0).getbbox()
    if rectangle is None:
        raise ValueError(f"{path}: empty opaque mask")
    return rectangle


def qualification(car, profile, frame, pixels):
    left, top, right, bottom = frame["rect"]
    projected = [left * PIXEL_SIZE[0], top * PIXEL_SIZE[1],
                 right * PIXEL_SIZE[0], bottom * PIXEL_SIZE[1]]
    edge_error = max(abs(expected - actual) for expected, actual in zip(projected, pixels))
    scope = profile.get("variant") or profile.get("evidence", {}).get("variant") or ""
    exact_dimensions = (
        {"length_m", "width_m"} <= profile.keys()
        and bool(profile.get("references"))
        and bool(scope)
        and not any(token in scope.lower() for token in ("representative", "film-car", "sport trac"))
    )
    intended = [profile.get("length_m", car["length_m"]),
                profile.get("width_with_mirrors_m", profile.get("width_m", car["width_m"]))]
    canvas_w = car["canvas_m"] * intended[0] / car["length_m"]
    canvas_h = car["canvas_m"] * 0.5 * intended[1] / car["width_m"]
    x0, y0, x1, y1 = pixels
    before = [(x1 - x0) * canvas_w / PIXEL_SIZE[0], (y1 - y0) * canvas_h / PIXEL_SIZE[1]]
    scale = car["length_m"] / ((right - left) * car["canvas_m"])
    after = [dimension * scale for dimension in before]
    center_before = ((x0 + x1) * 0.5 / PIXEL_SIZE[0] - 0.5) * canvas_w
    center_after = (center_before - ((left + right) * 0.5 - 0.5) * canvas_w) * scale
    error_before = [abs(actual - target) for actual, target in zip(before, intended)]
    error_after = [abs(actual - target) for actual, target in zip(after, intended)]

    reasons = []
    if not all(0.0 <= value <= 1.0 for value in frame["rect"]) or edge_error > EDGE_TOLERANCE_PX:
        reasons.append("source projection disagrees with the baked opaque edges")
    if abs(frame["canvas_m"] - car["canvas_m"]) > CANVAS_TOLERANCE_M:
        reasons.append("source framing disagrees with catalog bake canvas")
    if not exact_dimensions:
        reasons.append("same-configuration published dimensions are unqualified")
    if error_before[0] <= MIN_LENGTH_ERROR * intended[0]:
        reasons.append("existing length is within tolerance")
    if error_after[0] > MAX_LENGTH_ERROR * intended[0] or error_after[1] > MAX_WIDTH_ERROR * intended[1]:
        reasons.append("corrected length or width exceeds tolerance")
    if error_after[1] > error_before[1] + MAX_REGRESSION_M or abs(center_after) > abs(center_before) + MAX_REGRESSION_M:
        reasons.append("corrected width or longitudinal centering regresses")

    return {
        "rect": [round(value, 12) for value in frame["rect"]],
        "projected_edge_error_px": round(edge_error, 5),
        "alpha128_rect_px": list(pixels),
        "default_length_width_m": [round(value, 6) for value in frame["default_length_width_m"]],
        "intended_length_visible_width_m": intended,
        "uniform_scale": round(scale, 8),
        "visible_before_m": [round(value, 6) for value in before],
        "visible_after_m": [round(value, 6) for value in after],
        "center_x_before_after_m": [round(center_before, 6), round(center_after, 6)],
        "reference_configuration": scope or None,
        "withheld_reasons": reasons,
    }


def replay(carmodels, blender):
    catalog = read_json(ROOT / "assets/cars/catalog.json")["cars"]
    cars = {car["id"]: car for car in catalog if car["game"] == "ford-racing-2"}
    sources = read_json(EVIDENCE / "source-inputs.json")
    if len(sources) != len(cars) or {row["id"] for row in sources} != set(cars):
        raise ValueError("FR2 source manifest does not match the complete catalog")
    profiles = read_json(ROOT / "assets/vehicle_specs.json")
    rectangles = {}
    jobs = []
    for row in sources:
        ident = row["id"]
        sprite = ROOT / "assets/cars" / cars[ident]["file"]
        source = carmodels / "dealership" / row["glb"]
        if digest(source) != row["glb_sha256"] or digest(sprite) != row["sprite_sha256"]:
            raise ValueError(f"{ident}: source GLB or baked WebP differs from the pinned input")
        rectangles[ident] = rendered_rectangle(sprite)
        jobs.append({"id": ident, "scene": row["scene"], "path": str(source)})

    with tempfile.TemporaryDirectory(prefix="fr2-sprite-frames-") as folder:
        scratch = Path(folder)
        job, output = scratch / "job.json", scratch / "frames.json"
        write_json(job, [jobs, str(output)])
        process = subprocess.run(
            [blender, "--background", "--factory-startup", "--threads", "2", "--python-exit-code", "1",
             "--python", str(Path(__file__).resolve()), "--", "--worker", str(job)],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        if process.returncode:
            raise RuntimeError(f"Blender frame extraction failed:\n{process.stdout}")
        frames = read_json(output)

    accepted, report = [], []
    for source in sources:
        ident = source["id"]
        row = qualification(cars[ident], profiles.get(ident, {}), frames[ident], rectangles[ident])
        report.append({"id": ident, **row})
        if not row["withheld_reasons"]:
            accepted.append({"id": ident, "rect": row["rect"]})
    return accepted, report


def main():
    if "--" in sys.argv and sys.argv[sys.argv.index("--") + 1:][:1] == ["--worker"]:
        extract_frames_worker(Path(sys.argv[-1]))
        return

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    parser.add_argument("--blender", default="blender")
    parser.add_argument("--out", type=Path, help="write regenerated tables to a separate directory")
    args = parser.parse_args()
    accepted, report = replay(args.carmodels.resolve(), args.blender)
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
        write_json(args.out / FRAME_ASSET.name, accepted)
        write_json(args.out / "qualification.json", report)
    else:
        if accepted != read_json(FRAME_ASSET) or report != read_json(EVIDENCE / "qualification.json"):
            raise ValueError("FR2 sprite frame replay differs from the checked qualification")
    print(f"{len(report)} exact FR2 source projections; {len(accepted)} qualified sprite frame(s).")


if __name__ == "__main__":
    main()

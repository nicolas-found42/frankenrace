"""Convert locally prepared FM4 LOD0 previews into native articulated cars."""

import hashlib
import json
import re
import struct
from concurrent.futures import ProcessPoolExecutor

from export_cars_3d import export_one_car


def preview(directory, item):
    code = item["code"]
    if not re.fullmatch("[a-z0-9_]+", code) or item["file"] != f"previews/{code}.glb":
        raise ValueError(f"Invalid preview path for {code}")
    path = directory / item["file"]
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != item["sha256"]:
        raise ValueError(f"Unexpected GLB digest for {code}")
    size = struct.unpack_from("<I", raw, 12)[0]
    meta = json.loads(raw[20 : 20 + size])["extras"]
    if meta["source_code"] != code:
        raise ValueError(f"Incorrect GLB identity for {code}")
    return path, meta["native"]


def convert(job):
    path, item, output, car = job
    glb, meta = preview(path, item)
    code = item["code"]
    model_id = f"forza-4/{code}"
    dest = output / "cars" / f"{model_id}.fr3d"
    _, ok, detail = export_one_car(
        {
            "id": model_id,
            "game": "forza-4",
            "glb": glb,
            "out": dest,
            "length_m": car["length_m"],
            "accent_hex": car["accent_hex"],
        }
    )
    if not ok:
        raise ValueError(f"{code}: {detail}")
    return code, detail, meta["native_id"]


def verify_model(dest):
    code = dest.stem
    with dest.open("rb") as f:
        magic, vertices, indices, count, textures = struct.unpack("<8s4I", f.read(24))
        f.seek(vertices * 64 + indices * 4, 1)
        nodes = {
            n: (x, y, z)
            for n, _, _, x, y, z in struct.iter_unpack("<3I3f", f.read(count * 24))
        }
    if magic != b"FR3DCAR2" or not textures or not set(range(9)) <= nodes.keys():
        raise ValueError(f"Missing geometry in {code}")
    for i in range(1, 5):
        x, y, z = nodes[i]
        if (
            (x > 0) != (i <= 2)
            or (z < 0) != (i % 2 == 1)
            or y <= 0
            or nodes[i + 4] != nodes[i]
        ):
            raise ValueError(f"Invalid pivot in {code}")


def models(directory, output, workers, cars):
    entries = json.loads((directory / "index.json").read_text())["cars"]
    by_id = {car["id"]: car for car in cars}
    jobs = [
        (directory, item, output, by_id["forza-4/" + item["code"]])
        for item in entries
        if "forza-4/" + item["code"] in by_id
    ]
    with ProcessPoolExecutor(workers) as pool:
        for result in pool.map(convert, jobs):
            print(*result, flush=True)

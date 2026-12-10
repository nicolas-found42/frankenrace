#!/usr/bin/env python3
"""Extract clean 3D body & wheel dimensions from exported .fr3d car meshes."""

import argparse
import json
import pathlib
import statistics
import struct
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
CATALOG_PATH = ROOT / "assets/cars/catalog.json"
GT_STOCK_PATH = ROOT / "assets/gt_stock.json"
CARS_3D_DIR = ROOT / "assets3d/cars"
OUT_PATH = ROOT / "assets/cars/mesh_geometry.json"

V_XYZ = struct.Struct("<3f36x")
I_ONE = struct.Struct("<I")
NODE_STRUCT = struct.Struct("<3I3f")


def inspect_fr3d(path: pathlib.Path, is_bike: bool) -> dict[str, Any]:
    data = path.read_bytes()
    if data[:8] != b"FR3DCAR1":
        raise ValueError(f"Invalid FR3D header: {path}")
    v_cnt, i_cnt, n_cnt, _t_cnt = struct.unpack_from("<4I", data, 8)
    off_v = 24
    off_i = off_v + v_cnt * 48
    off_n = off_i + i_cnt * 4
    xyz = [V_XYZ.unpack_from(data, off_v + k * 48) for k in range(v_cnt)]
    idx = [x[0] for x in I_ONE.iter_unpack(data[off_i:off_n])]
    nodes = [NODE_STRUCT.unpack_from(data, off_n + k * 24) for k in range(n_cnt)]

    body_pts: list[tuple[float, float, float]] = []
    wheel_pts: dict[int, tuple[list[tuple[float, float, float]], tuple[float, float, float]]] = {}
    all_pts: list[tuple[float, float, float]] = []
    for nid, fi, ic, px, py, pz in nodes:
        vis = set(idx[fi : fi + ic])
        pts = [(xyz[vi][0] + px, xyz[vi][1] + py, xyz[vi][2] + pz) for vi in vis]
        all_pts.extend(pts)
        if nid == 0:
            body_pts.extend(pts)
        elif nid in (1, 2, 3, 4):
            wheel_pts[nid] = (pts, (px, py, pz))

    length_m = max(p[0] for p in all_pts) - min(p[0] for p in all_pts)
    min_y = min(p[1] for p in all_pts)
    max_y = max(p[1] for p in all_pts)
    height_m = max_y - min_y
    visible_width_m = max(p[2] for p in all_pts) - min(p[2] for p in all_pts)

    bpts = body_pts if body_pts else all_pts
    if is_bike or height_m <= 0.3:
        body_width_no_mirrors_m = visible_width_m
    else:
        lo_y = min_y + 0.18 * height_m
        hi_y = min_y + 0.48 * height_m
        zs = [abs(p[2]) for p in bpts if lo_y <= p[1] <= hi_y]
        body_width_no_mirrors_m = (2.0 * max(zs)) if zs else visible_width_m

    front_nodes = [nid for nid in (1, 2) if nid in wheel_pts]
    rear_nodes = [nid for nid in (3, 4) if nid in wheel_pts]

    def avg_pivot_x(nids: list[int]) -> float | None:
        if not nids:
            return None
        return sum(wheel_pts[n][1][0] for n in nids) / len(nids)

    def avg_wheel_radius(nids: list[int]) -> float | None:
        rs = []
        for n in nids:
            pts, _ = wheel_pts[n]
            if pts:
                rs.append(0.5 * (max(p[1] for p in pts) - min(p[1] for p in pts)))
        return (sum(rs) / len(rs)) if rs else None

    def avg_wheel_width(nids: list[int]) -> float | None:
        ws = []
        for n in nids:
            pts, _ = wheel_pts[n]
            if pts:
                ws.append(max(p[2] for p in pts) - min(p[2] for p in pts))
        return (sum(ws) / len(ws)) if ws else None

    fx = avg_pivot_x(front_nodes)
    rx = avg_pivot_x(rear_nodes)
    wb_3d = round(fx - rx, 6) if (fx is not None and rx is not None and fx > rx) else None

    f_track = (
        round(abs(wheel_pts[1][1][2] - wheel_pts[2][1][2]), 6)
        if (1 in wheel_pts and 2 in wheel_pts and not is_bike)
        else None
    )
    r_track = (
        round(abs(wheel_pts[3][1][2] - wheel_pts[4][1][2]), 6)
        if (3 in wheel_pts and 4 in wheel_pts and not is_bike)
        else None
    )

    fr_3d = avg_wheel_radius(front_nodes)
    rr_3d = avg_wheel_radius(rear_nodes)
    fw_3d = avg_wheel_width(front_nodes)
    rw_3d = avg_wheel_width(rear_nodes)

    out: dict[str, Any] = {
        "length_m": round(length_m, 6),
        "visible_width_m": round(visible_width_m, 6),
        "body_width_no_mirrors_m": round(body_width_no_mirrors_m, 6),
        "height_m": round(height_m, 6),
    }
    if wb_3d is not None:
        out["wheelbase_3d_m"] = wb_3d
    if f_track is not None:
        out["front_track_3d_m"] = f_track
    if r_track is not None:
        out["rear_track_3d_m"] = r_track
    if fr_3d is not None:
        out["front_tire_radius_3d_m"] = round(fr_3d, 5)
    if rr_3d is not None:
        out["rear_tire_radius_3d_m"] = round(rr_3d, 5)
    if fw_3d is not None:
        out["front_tire_width_3d_m"] = round(fw_3d, 4)
    if rw_3d is not None:
        out["rear_tire_width_3d_m"] = round(rw_3d, 4)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--catalog", type=pathlib.Path, default=CATALOG_PATH)
    ap.add_argument("--cars3d", type=pathlib.Path, default=CARS_3D_DIR)
    ap.add_argument("--output", type=pathlib.Path, default=OUT_PATH)
    args = ap.parse_args()

    cars = json.loads(args.catalog.read_text())["cars"]
    gt_stock = json.loads(GT_STOCK_PATH.read_text()) if GT_STOCK_PATH.is_file() else {}
    records: dict[str, dict[str, Any]] = {}
    w_errs, r_errs = [], []

    for car in cars:
        cid = car["id"]
        is_bike = car.get("class") in ("bike", "chopper", "copbike")
        p = args.cars3d / f"{cid}.fr3d"
        if not p.is_file():
            raise FileNotFoundError(f"Missing 3D mesh for {cid}: {p}")
        rec = inspect_fr3d(p, is_bike)
        records[cid] = rec
        if car["game"] == "gran-turismo-4" and cid in gt_stock and not is_bike:
            gt = gt_stock[cid]
            if gt.get("width_m"):
                w_errs.append(abs(rec["body_width_no_mirrors_m"] - gt["width_m"]) / gt["width_m"] * 100.0)
            if gt.get("front_tire_radius_m") and rec.get("front_tire_radius_3d_m"):
                r_errs.append(abs(rec["front_tire_radius_3d_m"] - gt["front_tire_radius_m"]) / gt["front_tire_radius_m"] * 100.0)

    args.output.write_text(json.dumps(records, indent=2, sort_keys=True) + "\n")
    print(f"Extracted 3D mesh geometry for {len(records)} vehicles -> {args.output}")
    if w_errs:
        print(f"  GT4 validation (n={len(w_errs)}): body_width MdAPE={statistics.median(w_errs):.2f}%, tire_radius MdAPE={statistics.median(r_errs):.2f}%")


if __name__ == "__main__":
    main()

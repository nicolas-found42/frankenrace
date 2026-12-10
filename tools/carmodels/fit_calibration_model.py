#!/usr/bin/env python3
"""Fit assets/cars/calibration_model.json via LOOCV on the verified exact-twin bridge."""

import argparse
import json
import math
import pathlib
import statistics
from collections import defaultdict
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
CATALOG_PATH = ROOT / "assets/cars/catalog.json"
GT_STOCK_PATH = ROOT / "assets/gt_stock.json"
ADD_STOCK_PATH = ROOT / "assets/additional_stock.json"
MC3_HANDLING_PATH = ROOT / "assets/mc3_handling.json"
MC3_DT_PATH = ROOT / "assets/mc3_drivetrain.json"
MESH_GEOM_PATH = ROOT / "assets/cars/mesh_geometry.json"
TWINS_PATH = ROOT / "assets/cars/canonical_twins.json"
OUT_PATH = ROOT / "assets/cars/calibration_model.json"

KW_PER_HP = 0.745699872
TAU = 2.0 * math.pi
MIN_TWINS_FOR_LOOCV = 3
MIN_REL_IMPROVEMENT = 0.05  # strictly >= 5% relative LOOCV MdAPE reduction


def has_spec_width(cid: str, gt: dict, add: dict) -> bool:
    for d in (gt, add):
        src = d.get(cid)
        if not src:
            continue
        if src.get("width_m") is not None or src.get("estimated", {}).get("width_m") is not None:
            return True
    return False


def reconstruct_step_a(
    c: dict[str, Any],
    gt: dict,
    add: dict,
    mc3_by_code: dict[str, dict],
    mcdt: dict,
    mg: dict,
    k_aero_wh: float,
) -> dict[str, float | None]:
    cid = c["id"]
    code_lo = c["code"].lower()
    trimmed = code_lo[4:] if code_lo.startswith("mc3_") else code_lo
    mc3 = mc3_by_code.get(trimmed)
    donor = gt.get(cid) or add.get(cid)
    mg_row = mg.get(cid, {})

    w = c["width_m"]
    if not has_spec_width(cid, gt, add) and "body_width_no_mirrors_m" in mg_row:
        w = mg_row["body_width_no_mirrors_m"]
    h = mg_row.get("height_m", 1.35)

    p_kw = (mc3["hp_base"] * KW_PER_HP) if mc3 else None
    mass = mc3["mass_kg"] if mc3 else None
    mu = max(0.85, min(1.35, mc3["friction_mult"] / 0.85)) if mc3 else 1.0
    is_bike = c.get("class") in ("bike", "chopper", "copbike")
    if mc3 and is_bike:
        drag = max(0.42, min(0.78, 0.42 + 0.25 * mc3["drag"]))
    elif not is_bike and w > 0.3 and h > 0.3:
        drag = k_aero_wh * w * h
    else:
        drag = 0.66 * w / 1.8

    for layer_root in (gt.get(cid), add.get(cid)):
        if not layer_root:
            continue
        for layer in (layer_root.get("estimated", {}), layer_root):
            if layer.get("mass_kg") is not None:
                mass = float(layer["mass_kg"])
            if layer.get("power_kw") is not None:
                p_kw = float(layer["power_kw"])
            if layer.get("width_m") is not None:
                w = float(layer["width_m"])
            if layer.get("height_m") is not None:
                h = float(layer["height_m"])
            if layer.get("drag_area_m2") is not None:
                drag = float(layer["drag_area_m2"])
            if layer.get("tire_mu") is not None:
                mu = float(layer["tire_mu"])

    return {
        "mass_kg": mass,
        "power_kw": p_kw,
        "drag_area_m2": drag,
        "tire_mu": mu,
    }


def loocv_1dof_scale(pairs: list[tuple[float, float]]) -> dict[str, Any]:
    if len(pairs) < MIN_TWINS_FOR_LOOCV:
        return {
            "n": len(pairs),
            "active": False,
            "scale": 1.0,
            "raw_mdape_pct": None,
            "loocv_mdape_pct": None,
            "rel_improvement_pct": 0.0,
            "reason": f"insufficient twins (n={len(pairs)} < {MIN_TWINS_FOR_LOOCV})",
        }
    ratios = [y / x for x, y in pairs]
    full_scale = statistics.median(ratios)
    raw_errs = [abs(x - y) / y for x, y in pairs]
    cv_errs = []
    for i, (x, y) in enumerate(pairs):
        s_i = statistics.median(ratios[j] for j in range(len(pairs)) if j != i)
        cv_errs.append(abs(x * s_i - y) / y)
    raw_mdape = statistics.median(raw_errs) * 100.0
    cv_mdape = statistics.median(cv_errs) * 100.0
    if raw_mdape <= 1e-6:
        return {
            "n": len(pairs),
            "active": False,
            "scale": 1.0,
            "raw_mdape_pct": round(raw_mdape, 3),
            "loocv_mdape_pct": round(cv_mdape, 3),
            "rel_improvement_pct": 0.0,
            "reason": "raw median error already ~0%",
        }
    rel_imp = (raw_mdape - cv_mdape) / raw_mdape
    active = rel_imp >= MIN_REL_IMPROVEMENT and abs(full_scale - 1.0) >= 0.02
    return {
        "n": len(pairs),
        "active": bool(active),
        "scale": round(full_scale, 6) if active else 1.0,
        "candidate_scale": round(full_scale, 6),
        "raw_mdape_pct": round(raw_mdape, 3),
        "loocv_mdape_pct": round(cv_mdape, 3),
        "rel_improvement_pct": round(rel_imp * 100.0, 2),
        "reason": (
            f"LOOCV reduced MdAPE by {rel_imp * 100.0:.1f}% (>= {MIN_REL_IMPROVEMENT * 100:.0f}%)"
            if active
            else f"rejected by LOOCV gate (rel={rel_imp * 100.0:+.1f}%, scale={full_scale:.4f})"
        ),
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--output", type=pathlib.Path, default=OUT_PATH)
    args = ap.parse_args()

    cat_list = json.loads(CATALOG_PATH.read_text())["cars"]
    by_id = {c["id"]: c for c in cat_list}
    gt = json.loads(GT_STOCK_PATH.read_text())
    add = json.loads(ADD_STOCK_PATH.read_text())
    mc3h = json.loads(MC3_HANDLING_PATH.read_text())
    mcdt = json.loads(MC3_DT_PATH.read_text())
    mg = json.loads(MESH_GEOM_PATH.read_text())
    tw = json.loads(TWINS_PATH.read_text())
    mc3_by_code = {v["code"].lower(): v for v in mc3h["vehicles"]}

    # 1. Fit GT4 physical frontal-area drag constant k_aero = CdA / (width_m * height_m)
    wh_ratios = []
    for cid, row in gt.items():
        if not cid.startswith("gran-turismo-4/"):
            continue
        d, w, h = row.get("drag_area_m2"), row.get("width_m"), row.get("height_m")
        if d and w and h and d > 0.1 and w > 0.5 and h > 0.5:
            wh_ratios.append(d / (w * h))
    k_aero_wh = round(statistics.median(wh_ratios), 6)

    # 2. Fit GT4-derived drivetrain/class medians for missing front_weight and suspension defaults
    by_dt_fw = defaultdict(list)
    by_dt_hz_f, by_dt_hz_r, by_dt_rh_f, by_dt_rh_r = (
        defaultdict(list), defaultdict(list), defaultdict(list), defaultdict(list)
    )
    suv_rh = []
    for cid, row in gt.items():
        if not cid.startswith("gran-turismo-4/"):
            continue
        fdf = row.get("front_drive_fraction")
        fw = row.get("front_weight")
        m = row.get("mass_kg")
        s = row.get("suspension")
        if fdf is None:
            continue
        dt = "fwd" if fdf >= 0.85 else ("rwd" if fdf <= 0.15 else "awd")
        if fw:
            by_dt_fw[dt].append(fw)
        if s and m and fw:
            kf, kr = s.get("front_spring_rate_n_m"), s.get("rear_spring_rate_n_m")
            if kf and kr:
                by_dt_hz_f[dt].append(math.sqrt(2.0 * kf / (m * fw)) / TAU)
                by_dt_hz_r[dt].append(math.sqrt(2.0 * kr / (m * (1.0 - fw))) / TAU)
            if s.get("ride_height_front_m"):
                by_dt_rh_f[dt].append(s["ride_height_front_m"])
                if row.get("width_m", 0) > 1.85 and row.get("height_m", 0) > 1.65:
                    suv_rh.append(s["ride_height_front_m"])
            if s.get("ride_height_rear_m"):
                by_dt_rh_r[dt].append(s["ride_height_rear_m"])

    drivetrain_defaults = {}
    for dt in ("fwd", "rwd", "awd"):
        drivetrain_defaults[dt] = {
            "front_weight": round(statistics.median(by_dt_fw[dt]), 4),
            "front_hz": round(statistics.median(by_dt_hz_f[dt]), 4),
            "rear_hz": round(statistics.median(by_dt_hz_r[dt]), 4),
            "ride_height_front_m": round(statistics.median(by_dt_rh_f[dt]), 4),
            "ride_height_rear_m": round(statistics.median(by_dt_rh_r[dt]), 4),
        }

    # 3. Fit LOOCV 1-DOF scale factors per non-GT4 game
    bridges: dict[str, list[tuple[dict, dict]]] = defaultdict(list)
    for fam in tw["families"]:
        canon_id = fam["canonical_id"]
        if not canon_id.startswith("gran-turismo-4/"):
            continue
        ref = reconstruct_step_a(by_id[canon_id], gt, add, mc3_by_code, mcdt, mg, k_aero_wh)
        for m in fam["members"]:
            if m["is_canonical"]:
                continue
            src = reconstruct_step_a(by_id[m["car_id"]], gt, add, mc3_by_code, mcdt, mg, k_aero_wh)
            bridges[m["game"]].append((src, ref))

    per_game = {}
    for game in ("ford-racing-2", "gran-turismo", "midnight-club-3-remix", "midnight-club-los-angeles"):
        rows = bridges.get(game, [])
        reports = {}
        for field in ("power_kw", "drag_area_m2", "tire_mu", "mass_kg"):
            pairs = [(s[field], r[field]) for s, r in rows if s[field] and r[field] and s[field] > 0]
            reports[field] = loocv_1dof_scale(pairs)
        per_game[game] = {
            "bridge_twin_count": len(rows),
            "power_kw_scale": reports["power_kw"]["scale"],
            "drag_area_scale": reports["drag_area_m2"]["scale"],
            "tire_mu_scale": reports["tire_mu"]["scale"],
            "mass_kg_scale": reports["mass_kg"]["scale"],
            "loocv_report": reports,
        }

    model = {
        "schema_version": 1,
        "gt4_frontal_drag_coeff": k_aero_wh,
        "suv_pickup_ride_height_m": round(statistics.median(suv_rh), 4) if suv_rh else 0.175,
        "drivetrain_defaults": drivetrain_defaults,
        "per_game": per_game,
    }
    args.output.write_text(json.dumps(model, indent=2) + "\n")
    print(f"Wrote calibration model -> {args.output}")
    print(f"  gt4_frontal_drag_coeff = {k_aero_wh}, suv_pickup_ride_height_m = {model['suv_pickup_ride_height_m']}")
    for g, info in per_game.items():
        active_fields = {k: v["scale"] for k, v in info["loocv_report"].items() if v["active"]}
        print(f"  {g:26s} (n={info['bridge_twin_count']:2d}): active_scales={active_fields}")
        for f, rep in info["loocv_report"].items():
            if rep["raw_mdape_pct"] is not None:
                print(f"    {f:13s}: active={str(rep['active']):5s} scale={rep['scale']:.4f} | MdAPE {rep['raw_mdape_pct']:5.2f}% -> {rep['loocv_mdape_pct']:5.2f}% ({rep['rel_improvement_pct']:+.1f}%)")


if __name__ == "__main__":
    main()

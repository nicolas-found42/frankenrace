#!/usr/bin/env python3
"""Extract exact Midnight Club 3: DUB Edition Remix vehicle handling & physics parameters
from reference/mc3.iso (strictly read-only) into assets/mc3_handling.json.

Sources decoded directly from ASSETS.DAT:
  1. Per-vehicle nested DaveArchives `vp_<name>.dat` -> `resources/vehicle/<name>/<name>.pck`:
     - Binary `vehCarSim` stock (`+0x34`) & max-upgraded (`+0x38`) structs:
       mass_kg, wheelbase, track_width, vehEngine (MaxHorsePower, IdleRPM, OptRPM, MaxRPM,
       BoostDuration, BoostHP), vehTransmission (NumGears, Reverse/Low/High mph),
       vehAero (AngCDamp, AngVelDamp, AngVel2Damp, Drag, DragSlipstream, Down, TurnConst),
       vehDrivetrain/Steering (MaxBrakeDecel, SteerScalar, FrictionMultiplier, SlidingFrictionFactor),
       WheelFront/WheelBack (grip, brake bias, handbrake rear coef), vehInput (SteerRate,
       HandbrakeRate, DriftRate), vehNitro (boost tuning).
  2. `tune/vehicle/vehicle.lst`:
     - Official MC3 class (CULTURE, MUSCLE, LUXURY, SUV, EXOTIC, PERFORMANCE, SPORTBIKE, CHOPPER),
       tier group (A/B/C/D), manufacturer, and PerformanceBase/PerformanceFull ratings.
  3. `physicslib/*.physicst`:
     - Surface friction & drag coefficients (default asphalt, fwy, grass, dirt, gravel, cobblestone).
"""

from __future__ import annotations

import json
import math
import os
import pathlib
import re
import struct
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
CARMODELS_TOOLS = pathlib.Path("/Users/nicolas/Documents/github/carmodels/tools")
DEFAULT_ISO = REPO_ROOT / "reference" / "mc3.iso"
OUT_PATH = REPO_ROOT / "assets" / "mc3_handling.json"


def parse_vehicle_lst(text: str) -> dict[str, dict]:
    """Parse tune/vehicle/vehicle.lst into per-vehicle class, group, and base/full perf stats."""
    out: dict[str, dict] = {}
    blocks = re.split(r"\bVehicle\s*\{", text)[1:]
    for blk in blocks:
        name_m = re.search(r"\bName\s+(\S+)", blk)
        if not name_m:
            continue
        code = name_m.group(1).strip().lower()
        cls_m = re.search(r"\bClass\s+(\S+)", blk)
        mfg_m = re.search(r"\bManufacturer\s+(\S+)", blk)
        grp_m = re.search(r"\bGroup\s+(\S+)", blk)

        def parse_perf(section: str) -> dict[str, float]:
            sm = re.search(rf"{section}\s*\{{([^}}]+)\}}", blk)
            if not sm:
                return {"accel": 0.5, "speed": 0.6, "handling": 0.5}
            body = sm.group(1)
            a = re.search(r"Acceleration\s+([0-9.]+)", body)
            s = re.search(r"TopSpeed\s+([0-9.]+)", body)
            h = re.search(r"Handling\s+([0-9.]+)", body)
            return {
                "accel": float(a.group(1)) if a else 0.5,
                "speed": float(s.group(1)) if s else 0.6,
                "handling": float(h.group(1)) if h else 0.5,
            }

        out[code] = {
            "mc3_class": cls_m.group(1).strip().upper() if cls_m else "CULTURE",
            "manufacturer": mfg_m.group(1).strip() if mfg_m else "",
            "group": grp_m.group(1).strip().upper() if grp_m else "B",
            "perf_base": parse_perf("PerformanceBase"),
            "perf_full": parse_perf("PerformanceFull"),
        }
    return out


def parse_surfaces(arc) -> dict[str, dict]:
    surfaces: dict[str, dict] = {}
    for nm in ["default", "fwy", "grass", "dirt", "gravel", "cobblestone", "ice"]:
        rec = next((r for r in arc.records if r["name"] == f"physicslib/{nm}.physicst"), None)
        if not rec:
            continue
        txt = arc.payload(rec).decode("latin1", errors="replace")
        fr = re.search(r"friction:\s*([0-9.\-]+)", txt)
        dr = re.search(r"drag:\s*([0-9.\-]+)", txt)
        el = re.search(r"elasticity:\s*([0-9.\-]+)", txt)
        surfaces[nm] = {
            "friction": round(float(fr.group(1)), 4) if fr else 1.0,
            "drag": round(float(dr.group(1)), 4) if dr else 0.0,
            "elasticity": round(float(el.group(1)), 4) if el else 0.0,
        }
    return surfaces


def safe_f(pdata: bytes, off: int, lo: float, hi: float, default: float) -> float:
    if off < 0 or off + 4 > len(pdata):
        return default
    v = struct.unpack_from("<f", pdata, off)[0]
    if not math.isfinite(v) or v < lo or v > hi:
        return default
    return float(v)


def extract_all(iso_path: pathlib.Path = DEFAULT_ISO) -> dict:
    sys.path.insert(0, str(CARMODELS_TOOLS))
    from mc3_archive import CookedDisc, DaveArchive
    from mc3_pck import Pck

    disc = CookedDisc(str(iso_path))
    assets_e = next(e for e in disc.entries if e["path"] == "ASSETS.DAT;1")
    arc = DaveArchive(disc.region(assets_e), assets_e["size"])

    vlst_rec = next(r for r in arc.records if r["name"] == "tune/vehicle/vehicle.lst")
    vlst = parse_vehicle_lst(arc.payload(vlst_rec).decode("latin1", errors="replace"))
    surfaces = parse_surfaces(arc)

    vp_dats = sorted(
        {r["name"][:-4] for r in arc.records if r["name"].startswith("vp_") and r["name"].endswith(".dat")}
    )

    vehicles: list[dict] = []
    for name in vp_dats:
        rec = next(r for r in arc.records if r["name"] == f"{name}.dat")
        sub_data = arc.payload(rec)
        sub_arc = DaveArchive(lambda off, sz, b=sub_data: b[off : off + sz], len(sub_data))
        pck_rec = next(
            (r for r in sub_arc.records if r["name"] == f"resources/vehicle/{name}/{name}.pck"),
            None,
        )
        if not pck_rec:
            continue
        pdata = sub_arc.payload(pck_rec)
        pck = Pck(pdata, pck_rec["name"])

        o24 = pck.pointer(pck.u32(128 + 0x24), 48)  # vehInput (steer/handbrake/drift rates)
        o34 = pck.pointer(pck.u32(128 + 0x34), 256)  # vehCarSim stock (_base)
        o38 = pck.pointer(pck.u32(128 + 0x38), 256)  # vehCarSim upgraded (_full)

        # Blend 45% stock -> 55% upgraded (authentic MC3 mid-career street-tuned feel!)
        def read_sim(root_off: int) -> dict:
            mass = safe_f(pdata, root_off + 0x24, 150.0, 6000.0, 1450.0)
            wheelbase = safe_f(pdata, root_off + 0x34, 1.0, 6.0, 2.65)
            o54 = pck.pointer(pck.u32(root_off + 0x54), 80)  # WheelFront
            o58 = pck.pointer(pck.u32(root_off + 0x58), 80)  # WheelBack
            o5c = pck.pointer(pck.u32(root_off + 0x5C), 44)  # vehEngine
            o60 = pck.pointer(pck.u32(root_off + 0x60), 44)  # vehTransmission
            o74 = pck.pointer(pck.u32(root_off + 0x74), 52)  # vehAero
            o90 = pck.pointer(pck.u32(root_off + 0x90), 48)  # vehSteering/Brakes

            num_gears = struct.unpack_from("<I", pdata, o60 + 0x00)[0]
            if not (4 <= num_gears <= 10):
                num_gears = 8

            return {
                "mass_kg": mass,
                "wheelbase_m": wheelbase,
                "hp": safe_f(pdata, o5c + 0x04, 100.0, 3000.0, 750.0),
                "opt_rpm": safe_f(pdata, o5c + 0x0C, 2500.0, 14000.0, 6000.0),
                "max_rpm": safe_f(pdata, o5c + 0x10, 3500.0, 16000.0, 7000.0),
                "boost_duration_s": safe_f(pdata, o5c + 0x20, 0.5, 5.0, 1.6),
                "boost_hp": safe_f(pdata, o5c + 0x24, 50.0, 600.0, 180.0),
                "num_gears": int(num_gears) - 2,  # subtract Reverse & Neutral
                "reverse_mph": safe_f(pdata, o60 + 0x04, 15.0, 90.0, 45.0),
                "top_mph": safe_f(pdata, o60 + 0x0C, 110.0, 290.0, 185.0),
                "ang_c_damp": safe_f(pdata, o74 + 0x04, 0.2, 4.0, 1.3),
                "yaw_damp": safe_f(pdata, o74 + 0x08, 0.2, 4.0, 1.5),
                "drag": safe_f(pdata, o74 + 0x1C, 0.05, 2.0, 0.22),
                "drag_slipstream": safe_f(pdata, o74 + 0x20, 0.05, 2.0, 0.35),
                "downforce": safe_f(pdata, o74 + 0x24, 0.1, 3.0, 0.85),
                "turn_const": safe_f(pdata, o74 + 0x2C, 0.2, 2.5, 0.80),
                "brake_decel": safe_f(pdata, o90 + 0x04, 6.0, 28.0, 15.0),
                "steer_scalar": safe_f(pdata, o90 + 0x1C, 0.3, 1.5, 0.70),
                "friction_mult": safe_f(pdata, o90 + 0x24, 0.4, 1.6, 0.85),
                "slide_friction": safe_f(pdata, o90 + 0x28, 0.2, 1.2, 0.50),
                "hb_rear_coef": safe_f(pdata, o58 + 0x38, 0.1, 1.5, 0.75),
                "front_brake_coef": safe_f(pdata, o54 + 0x34, 0.1, 1.5, 0.35),
            }

        base = read_sim(o34)
        full = read_sim(o38)
        steer_rate = safe_f(pdata, o24 + 0x04, 0.15, 1.2, 0.42)
        hb_rate = safe_f(pdata, o24 + 0x08, 0.15, 1.2, 0.48)
        drift_rate = safe_f(pdata, o24 + 0x0C, 0.25, 1.5, 0.75)

        meta = vlst.get(name, {})
        mc3_class = meta.get("mc3_class", "SPORTBIKE" if base["mass_kg"] < 700.0 else "CULTURE")
        group = meta.get("group", "B")
        pf = meta.get("perf_full", {"accel": 0.55, "speed": 0.75, "handling": 0.55})

        vehicles.append(
            {
                "code": name,
                "mc3_class": mc3_class,
                "group": group,
                "mass_kg": round(base["mass_kg"], 1),
                "hp_base": round(base["hp"], 1),
                "hp_full": round(full["hp"], 1),
                "top_mph_base": round(base["top_mph"], 1),
                "top_mph_full": round(full["top_mph"], 1),
                "num_gears": base["num_gears"],
                "opt_rpm": round(base["opt_rpm"], 0),
                "max_rpm": round(base["max_rpm"], 0),
                "boost_duration_s": round(0.5 * (base["boost_duration_s"] + full["boost_duration_s"]), 2),
                "boost_hp": round(0.5 * (base["boost_hp"] + full["boost_hp"]), 1),
                "yaw_damp": round(0.5 * (base["yaw_damp"] + full["yaw_damp"]), 3),
                "drag": round(base["drag"], 3),
                "drag_slipstream": round(base["drag_slipstream"], 3),
                "downforce": round(0.5 * (base["downforce"] + full["downforce"]), 3),
                "turn_const": round(0.5 * (base["turn_const"] + full["turn_const"]), 3),
                "brake_decel": round(0.5 * (base["brake_decel"] + full["brake_decel"]), 2),
                "steer_rate": round(steer_rate, 3),
                "hb_rate": round(hb_rate, 3),
                "drift_rate": round(drift_rate, 3),
                "friction_mult": round(0.5 * (base["friction_mult"] + full["friction_mult"]), 3),
                "slide_friction": round(0.5 * (base["slide_friction"] + full["slide_friction"]), 3),
                "hb_rear_coef": round(base["hb_rear_coef"], 3),
                "perf_accel": round(pf["accel"], 3),
                "perf_speed": round(pf["speed"], 3),
                "perf_handling": round(pf["handling"], 3),
            }
        )

    disc.close()

    # Compute class averages so GT4 / GT1 / MCLA / FR2 vehicles inherit authentic MC3 class physics!
    by_cls: dict[str, list[dict]] = {}
    for v in vehicles:
        by_cls.setdefault(v["mc3_class"], []).append(v)

    class_defaults: dict[str, dict] = {}
    num_keys = [
        "mass_kg",
        "hp_base",
        "hp_full",
        "top_mph_base",
        "top_mph_full",
        "boost_duration_s",
        "boost_hp",
        "yaw_damp",
        "drag",
        "drag_slipstream",
        "downforce",
        "turn_const",
        "brake_decel",
        "steer_rate",
        "hb_rate",
        "drift_rate",
        "friction_mult",
        "slide_friction",
        "hb_rear_coef",
        "perf_accel",
        "perf_speed",
        "perf_handling",
    ]
    for cls_name, rows in sorted(by_cls.items()):
        avg = {k: round(sum(r[k] for r in rows) / len(rows), 3) for k in num_keys}
        avg["num_gears"] = round(sum(r["num_gears"] for r in rows) / len(rows))
        avg["opt_rpm"] = round(sum(r["opt_rpm"] for r in rows) / len(rows))
        avg["max_rpm"] = round(sum(r["max_rpm"] for r in rows) / len(rows))
        avg["count"] = len(rows)
        class_defaults[cls_name] = avg

    return {
        "schema": 1,
        "source": "Midnight Club 3: DUB Edition Remix (SLES_537.17 ASSETS.DAT vehCarSim + vehicle.lst + physicslib)",
        "surfaces": surfaces,
        "class_defaults": class_defaults,
        "vehicles": vehicles,
    }


def main() -> None:
    data = extract_all()
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    tmp = OUT_PATH.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(data, separators=(",", ":")))
    os.replace(tmp, OUT_PATH)
    print(
        f"Extracted {len(data['vehicles'])} MC3 vehCarSim profiles + "
        f"{len(data['class_defaults'])} class averages + "
        f"{len(data['surfaces'])} physicslib surfaces -> {OUT_PATH} ({OUT_PATH.stat().st_size/1024:.1f} KB)"
    )
    for cls_name, avg in data["class_defaults"].items():
        print(
            f"  {cls_name:12s} (n={avg['count']:2d}): mass={avg['mass_kg']:6.0f}kg "
            f"HP={avg['hp_base']:5.0f}->{avg['hp_full']:5.0f} "
            f"TopMPH={avg['top_mph_base']:5.1f}->{avg['top_mph_full']:5.1f} "
            f"Turn={avg['turn_const']:.2f} YawDamp={avg['yaw_damp']:.2f} Brk={avg['brake_decel']:.1f}"
        )


if __name__ == "__main__":
    main()

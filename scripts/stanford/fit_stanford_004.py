#!/usr/bin/env python3
"""Force-balance and conditioned-pose audit for the frozen Stanford 004 windows."""

import argparse
import csv
import hashlib
import json
from pathlib import Path

import numpy as np
from scipy.optimize import least_squares
from scipy.signal import savgol_filter
from select_stanford_004_windows import HOLDOUTS, rows

FIELDS = (
    "time",
    "handwheelAngle",
    "vxCG",
    "vyCG",
    "axCG",
    "ayCG",
    "yawRate",
    "yawAngle",
    "latitude",
    "longitude",
    "rollAngle",
)
MANIFEST = Path(__file__).with_name("stanford-004-calibration-windows.json")
BASELINE = np.array([9.0, 9.0, 1.0])
LOWER = np.array([0.5, 0.5, 0.35])
UPPER = np.array([100.0, 100.0, 2.5])
GRAVITY = 9.80665
DT = 0.01


def samples(fixture):
    t = np.arange(len(fixture["samples"])) * fixture["sample_ms"] / 1000
    return np.column_stack(
        (t, [[r[k] for k in FIELDS[1:]] for r in fixture["samples"]])
    )


def observe(data, steering, smooth_ms):
    t, angle, u, v, ax, ay, yaw_rate, yaw_angle, lat, lon, roll = data.T
    t = t - t[0]
    wheel = 0.5 * (
        np.interp(angle, steering[:, 0], steering[:, 1])
        + np.interp(angle, steering[:, 0], steering[:, 2])
    )
    assert np.min(angle) >= steering[0, 0] and np.max(angle) <= steering[-1, 0]
    heading = np.unwrap(np.radians(yaw_angle))
    east = np.radians(lon - lon[0]) * 6378137 * np.cos(np.radians(lat[0]))
    north = np.radians(lat - lat[0]) * 6356800
    origin = heading[0]
    window = smooth_ms // 10 + 1
    sm = lambda a, d=0: savgol_filter(a, window, 3, deriv=d, delta=DT)
    rad = np.radians(yaw_rate)
    return {
        "t": t,
        "delta": np.radians(wheel),
        "u": sm(u),
        "v": sm(v),
        "ax": sm(ax),
        "ay": sm(ay),
        "yaw": sm(rad),
        "yaw_acc": sm(rad, 1),
        "kin_y": sm(v, 1) + sm(u) * sm(rad),
        "kin_x": sm(u, 1) - sm(v) * sm(rad),
        "roll": np.radians(sm(roll)),
        "heading": heading - origin,
        "y": -north * np.sin(origin) - east * np.cos(origin),
        "x": north * np.cos(origin) - east * np.sin(origin),
        "edge": window // 2,
        "initial_v": v[0],
        "initial_yaw": rad[0],
    }


def acceleration(
    k, u, v, yaw_rate, delta, ax, mass, split, wheelbase, moment, height, shape
):
    a, b = wheelbase * (1 - split), wheelbase * split
    steering_sin, steering_cos = np.sin(delta), np.cos(delta)
    front_lat = -u * steering_sin + (v + a * yaw_rate) * steering_cos
    front_u = u * steering_cos + (v + a * yaw_rate) * steering_sin
    front_slip = -np.arctan2(front_lat, np.hypot(front_u, 2.0))
    rear_slip = -np.arctan2(v - b * yaw_rate, np.hypot(u, 2.0))
    fz_f = np.clip(
        mass * (GRAVITY * split - ax * height / wheelbase), 0, mass * GRAVITY
    )
    fz_r = mass * GRAVITY - fz_f
    if shape == "tanh":
        law = lambda slope, alpha: k[2] * np.tanh(slope * alpha / k[2])
    else:
        law = lambda slope, alpha: np.clip(slope * alpha, -k[2], k[2])
    fy_f = fz_f * law(k[0], front_slip) * steering_cos
    fy_r = fz_r * law(k[1], rear_slip)
    return (fy_f + fy_r) / mass, (a * fy_f - b * fy_r) / moment


def errors(k, obs, target, spec, inertia_scale, height, shape):
    r = []
    mass, split, wheelbase, moment = spec
    for data in obs:
        s = slice(data["edge"], -data["edge"])
        ay, yaw_acc = acceleration(
            k,
            *(data[key][s] for key in ("u", "v", "yaw", "delta", "ax")),
            mass,
            split,
            wheelbase,
            moment * inertia_scale,
            height,
            shape,
        )
        r.extend(((ay - data[target][s]) / 2).tolist())
        r.extend(((yaw_acc - data["yaw_acc"][s]) / 0.6).tolist())
    return np.array(r)


def fit(obs, target, spec, inertia=1.0, height=0.5, shape="clip"):
    fn = lambda x: errors(x, obs, target, spec, inertia, height, shape)
    fits = [
        least_squares(fn, seed, bounds=(LOWER, UPPER), x_scale="jac", loss="soft_l1")
        for seed in (BASELINE, (3.0, 3.0, 1.9), (20.0, 20.0, 1.5), (10.0, 3.0, 0.8))
    ]
    best = min(fits, key=lambda a: a.cost)
    sv = np.linalg.svd(best.jac * best.x, compute_uv=False)
    return {
        "parameters": best.x.tolist(),
        "cost": float(best.cost),
        "singular_values": sv.tolist(),
        "condition": float(sv[0] / sv[-1]) if sv[-1] > 1e-9 else None,
        "bound_active": best.active_mask.tolist(),
        "warm_starts": [{"p": x.x.tolist(), "cost": float(x.cost)} for x in fits],
    }


def integrate(k, data, spec, substeps, height=0.5):
    t = data["t"]
    mass, split, base, inertia = spec
    signals = np.column_stack([data[k] for k in ("u", "delta", "ax")])
    # Measured longitudinal u(t) is imposed. Integrate lateral velocity,
    # yaw rate, heading, and local forward/left position without correction.
    state = np.array([data["initial_v"], data["initial_yaw"], 0.0, 0.0, 0.0])
    states = [state.copy()]
    for j in range(len(t) - 1):
        dt = (t[j + 1] - t[j]) / substeps

        def derivative(s, fraction, j=j):
            u, steer, ax = signals[j] + fraction * (signals[j + 1] - signals[j])
            v, r, h, _, _ = s
            ay, rdot = acceleration(
                k, u, v, r, steer, ax, mass, split, base, inertia, height, "clip"
            )
            return np.array(
                [
                    ay - u * r,
                    rdot,
                    r,
                    u * np.cos(h) - v * np.sin(h),
                    u * np.sin(h) + v * np.cos(h),
                ]
            )

        for i in range(substeps):
            f1 = derivative(state, i / substeps)
            f2 = derivative(state + 0.5 * dt * f1, (i + 0.5) / substeps)
            f3 = derivative(state + 0.5 * dt * f2, (i + 0.5) / substeps)
            f4 = derivative(state + dt * f3, (i + 1) / substeps)
            state += dt * (f1 + 2 * f2 + 2 * f3 + f4) / 6
        states.append(state.copy())
    return np.array(states)


def score(k, data, spec, substeps=4, height=0.5):
    states = integrate(k, data, spec, substeps, height)
    v, r, h, x, y = states.T
    mass, split, base, inertia = spec
    ay, _yaw_acc = acceleration(
        k,
        data["u"],
        v,
        r,
        data["delta"],
        data["ax"],
        mass,
        split,
        base,
        inertia,
        height,
        "clip",
    )
    baseline_ay, baseline_yaw_acc = acceleration(
        k,
        data["u"],
        data["v"],
        data["yaw"],
        data["delta"],
        data["ax"],
        mass,
        split,
        base,
        inertia,
        height,
        "clip",
    )
    position = np.hypot(x - data["x"], y - data["y"])
    sl = slice(data["edge"], -data["edge"])
    rmse = lambda err: float(np.sqrt(np.mean(err[sl] ** 2)))
    return {
        "measured_state_ay_rmse_mps2": rmse(baseline_ay - data["ay"]),
        "measured_state_yaw_acc_rmse_rad_s2": rmse(baseline_yaw_acc - data["yaw_acc"]),
        "ay_rmse_mps2": rmse(ay - data["ay"]),
        "kinematic_ay_rmse_mps2": rmse(ay - data["kin_y"]),
        "longitudinal_channel_disagreement_mps2": rmse(data["ax"] - data["kin_x"]),
        "lateral_speed_rmse_mps": rmse(v - data["v"]),
        "yaw_rate_rmse_deg_s": rmse(np.degrees(r - data["yaw"])),
        "heading_rmse_deg": rmse(np.degrees(h - data["heading"])),
        "position_rmse_m": float(np.sqrt(np.mean(position[1:] ** 2))),
        "final_position_m": float(position[-1]),
    }


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path)
    cli.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    m = json.loads(MANIFEST.read_text())
    for name, digest in m["source_sha256"].items():
        if hashlib.sha256((args.source / name).read_bytes()).hexdigest() != digest:
            raise ValueError(f"Changed independent source bytes for {name}")
    header = (
        (args.source / "other-a-header.csv").read_text(encoding="latin1").splitlines()
    )
    names = next(
        next(csv.reader([line])) for line in header if line.startswith("time,")
    )
    fixtures = [json.loads(p.read_text()) for p in HOLDOUTS]
    steering = np.asarray(fixtures[0]["steering_handwheel_left_right_deg"])
    chassis = fixtures[0]["chassis"]
    mass = chassis["mass"]
    spec = (
        mass,
        chassis["massFront"] / mass,
        chassis["wheelbase"],
        mass * (4.4**2 + 1.8**2) / 12.0,
    )
    cache = {
        w["blob"]: rows(args.source / w["blob"], names, FIELDS) for w in m["windows"]
    }
    independent = []
    for w in m["windows"]:
        d = cache[w["blob"]]
        ms = np.rint(d[:, 0] * 1000).astype(int)
        j = np.searchsorted(ms, w["start_ms"])
        batches = d[j : j + w["end_ms"] - w["start_ms"] + 1 : 10]
        if len(batches) != 251 or np.max(np.abs(np.diff(batches[:, 0]) - DT)) >= 1e-9:
            raise ValueError(
                f"Incomplete 100 Hz window from {w['blob']} at {w['start_ms']} ms"
            )
        independent.append(batches)
    obs = [observe(d, steering, 200) for d in independent]
    nominal = fit(obs, "ay", spec)
    params = np.array(nominal["parameters"])
    sensitivity = {
        "kinematic_accel": fit(obs, "kin_y", spec),
        "yaw_inertia_65_percent": fit(obs, "ay", spec, inertia=0.65),
        "yaw_inertia_135_percent": fit(obs, "ay", spec, inertia=1.35),
        "statically_loaded_axles": fit(obs, "ay", spec, height=0.0),
        "savgol_100ms": fit(
            [observe(d, steering, 100) for d in independent], "ay", spec
        ),
        "savgol_300ms": fit(
            [observe(d, steering, 300) for d in independent], "ay", spec
        ),
        "smooth_saturation": fit(obs, "ay", spec, shape="tanh"),
    }
    leave_one_out = [
        fit([d for j, d in enumerate(obs) if i != j], "ay", spec)
        for i in range(len(obs))
    ]
    holdouts = {}
    for path, fx in zip(HOLDOUTS, fixtures, strict=True):
        data = observe(samples(fx), steering, 200)
        holdouts[path.name] = {
            "fixture_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "baseline": score(BASELINE, data, spec),
            "fitted": score(params, data, spec),
            "fitted_half_step": score(params, data, spec, substeps=8),
        }
    record = {
        "attribution": m["attribution"],
        "license": m["license"],
        "dataset": m["dataset"],
        "manifest_sha256": hashlib.sha256(MANIFEST.read_bytes()).hexdigest(),
        "setup": {
            "mass_kg": spec[0],
            "front_weight": spec[1],
            "wheelbase_m": spec[2],
            "estimated_yaw_inertia_kgm2": spec[3],
        },
        "baseline_parameters": BASELINE.tolist(),
        "nominal": nominal,
        "sensitivity": sensitivity,
        "leave_one_out": leave_one_out,
        "observed_training": [
            {
                "lateral_accel_disagreement_rms_mps2": float(
                    np.sqrt(np.mean((d["ay"] - d["kin_y"]) ** 2))
                ),
                "forward_speed_bounds_mps": [
                    float(np.min(d["u"])),
                    float(np.max(d["u"])),
                ],
                "yaw_rate_bounds_deg_s": [
                    float(np.min(np.degrees(d["yaw"]))),
                    float(np.max(np.degrees(d["yaw"]))),
                ],
            }
            for d in obs
        ],
        "holdouts": holdouts,
    }
    args.out.write_text(json.dumps(record, indent=2, allow_nan=False) + "\n")
    print(
        json.dumps(
            {
                "nominal": nominal,
                "sensitivity": {k: v["parameters"] for k, v in sensitivity.items()},
                "leave_one_out": [r["parameters"] for r in leave_one_out],
                "observations": record["observed_training"],
                "holdouts": holdouts,
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()

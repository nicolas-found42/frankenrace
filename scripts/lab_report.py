#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = [
#     "matplotlib>=3.9",
#     "numpy>=2.0",
#     "pillow>=10.0",
# ]
# ///
"""Generate shared visual + markdown reports for a FrankenRace Lab recording session."""

from __future__ import annotations

import argparse
import csv
import json
import math
import os
import sys
from pathlib import Path
from typing import Any

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from PIL import Image, ImageDraw, ImageOps


def load_jsonl(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    if not path.is_file():
        return rows
    with path.open("r", encoding="utf-8") as f:
        for line in f:
            s = line.strip()
            if not s:
                continue
            try:
                rows.append(json.loads(s))
            except json.JSONDecodeError:
                continue
    return rows


def load_csv_rows(path: Path) -> list[dict[str, str]]:
    if not path.is_file():
        return []
    with path.open("r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def find_nearest_frame(frames_dir: Path, tick: int) -> Path | None:
    if not frames_dir.is_dir():
        return None
    marker_exact = frames_dir / f"m{tick:07d}.jpg"
    if marker_exact.is_file():
        return marker_exact
    frame_exact = frames_dir / f"f{tick:07d}.jpg"
    if frame_exact.is_file():
        return frame_exact
    best_path: Path | None = None
    best_dist = 10**12
    for p in frames_dir.iterdir():
        if p.suffix.lower() != ".jpg":
            continue
        stem = p.stem
        if len(stem) >= 2 and stem[0] in ("f", "m") and stem[1:].isdigit():
            t = int(stem[1:])
            d = abs(t - tick)
            if d < best_dist:
                best_dist = d
                best_path = p
    return best_path


def extract_player_series(telemetry_rows: list[dict[str, Any]]) -> dict[str, np.ndarray]:
    if not telemetry_rows:
        return {}
    ticks: list[int] = []
    t_s: list[float] = []
    speed_kmh: list[float] = []
    throttle: list[float] = []
    brake: list[float] = []
    steer_deg: list[float] = []
    ax_g: list[float] = []
    ay_g: list[float] = []
    yaw_rate: list[float] = []
    front_slip_deg: list[float] = []
    rear_slip_deg: list[float] = []
    x_m: list[float] = []
    y_m: list[float] = []
    residual_n: list[float] = []
    wheel_loads = [[], [], [], []]
    wheel_utils = [[], [], [], []]

    prev_raw_t: float | None = None
    prev_raw_tick: int | None = None
    t_offset = 0.0

    for row in telemetry_rows:
        raw_tick = int(row.get("sim_tick", row.get("frame", len(ticks))))
        raw_t = float(row.get("time_s", 0.0))
        if prev_raw_t is not None and raw_t + 1e-4 < prev_raw_t:
            dt_ticks = (raw_tick - prev_raw_tick) if prev_raw_tick is not None else 6
            step_dt = max(1, dt_ticks) / 120.0 if dt_ticks > 0 else 0.05
            t_offset += prev_raw_t + step_dt - raw_t
        prev_raw_t = raw_t
        prev_raw_tick = raw_tick

        ticks.append(raw_tick)
        t_s.append(raw_t + t_offset)
        pose = row.get("pose", {})
        vx = float(pose.get("vx_world_mps", 0.0))
        vy = float(pose.get("vy_world_mps", 0.0))
        speed_kmh.append(math.hypot(vx, vy) * 3.6)
        x_m.append(float(pose.get("x_m", 0.0)))
        y_m.append(float(pose.get("y_m", 0.0)))
        yaw_rate.append(float(pose.get("yaw_rate_rad_s", 0.0)))

        ctrl = row.get("controls", {})
        throttle.append(float(ctrl.get("throttle", 0.0)))
        brake.append(float(ctrl.get("brake", 0.0)))

        ch = row.get("chassis", {})
        steer_deg.append(math.degrees(float(ch.get("steer_rad", 0.0))))
        ax_g.append(float(ch.get("ax_mps2", 0.0)) / 9.81)
        ay_g.append(float(ch.get("ay_mps2", 0.0)) / 9.81)
        front_slip_deg.append(math.degrees(float(ch.get("front_slip_angle_rad", 0.0))))
        rear_slip_deg.append(math.degrees(float(ch.get("rear_slip_angle_rad", 0.0))))

        ledger = row.get("force_ledger", {})
        residual_n.append(float(ledger.get("residual_norm_n", 0.0)))

        wheels = ch.get("wheels", [])
        tire_meta = row.get("tire_meta", [])
        for wi in range(4):
            w = wheels[wi] if wi < len(wheels) else {}
            tm = tire_meta[wi] if wi < len(tire_meta) else {}
            wheel_loads[wi].append(float(w.get("load_n", 0.0)))
            wheel_utils[wi].append(float(tm.get("utilisation", 0.0)))

    return {
        "tick": np.array(ticks, dtype=np.int64),
        "t": np.array(t_s, dtype=np.float64),
        "speed_kmh": np.array(speed_kmh, dtype=np.float64),
        "throttle": np.array(throttle, dtype=np.float64),
        "brake": np.array(brake, dtype=np.float64),
        "steer_deg": np.array(steer_deg, dtype=np.float64),
        "ax_g": np.array(ax_g, dtype=np.float64),
        "ay_g": np.array(ay_g, dtype=np.float64),
        "yaw_rate": np.array(yaw_rate, dtype=np.float64),
        "front_slip_deg": np.array(front_slip_deg, dtype=np.float64),
        "rear_slip_deg": np.array(rear_slip_deg, dtype=np.float64),
        "x_m": np.array(x_m, dtype=np.float64),
        "y_m": np.array(y_m, dtype=np.float64),
        "residual_n": np.array(residual_n, dtype=np.float64),
        "load_fl": np.array(wheel_loads[0], dtype=np.float64),
        "load_fr": np.array(wheel_loads[1], dtype=np.float64),
        "load_rl": np.array(wheel_loads[2], dtype=np.float64),
        "load_rr": np.array(wheel_loads[3], dtype=np.float64),
        "util_fl": np.array(wheel_utils[0], dtype=np.float64),
        "util_fr": np.array(wheel_utils[1], dtype=np.float64),
        "util_rl": np.array(wheel_utils[2], dtype=np.float64),
        "util_rr": np.array(wheel_utils[3], dtype=np.float64),
    }


def resolve_event_time_span(
    ev: dict[str, Any],
    series: dict[str, np.ndarray] | None = None,
) -> tuple[float, float]:
    t0_raw = float(ev.get("t_start_s", ev.get("t_s", 0.0)))
    t1_raw = float(ev.get("t_end_s", t0_raw))
    dur = max(0.0, t1_raw - t0_raw)
    if series is not None and len(series.get("tick", [])) > 0:
        ticks = series["tick"]
        t_arr = series["t"]
        tk0 = int(ev.get("tick_start", ev.get("sim_tick", -1)))
        if tk0 >= 0:
            idx = int(np.argmin(np.abs(ticks - tk0)))
            if abs(int(ticks[idx]) - tk0) <= 60:
                t0 = float(t_arr[idx])
                return t0, t0 + dur
    return t0_raw, t0_raw + dur


def shade_events(
    ax: plt.Axes,
    events: list[dict[str, Any]],
    series: dict[str, np.ndarray] | None = None,
) -> None:
    colors = {
        "user_marker": "#ffd166",
        "numeric_fault": "#ef476f",
        "wall_hit": "#ff6b6b",
        "spin": "#f78c6b",
        "snap_oversteer": "#ff9f1c",
    }
    for ev in events:
        t0, t1 = resolve_event_time_span(ev, series)
        kind = str(ev.get("kind", ""))
        c = colors.get(kind, "#4cc9f0")
        if t1 > t0 + 1e-3:
            ax.axvspan(t0, t1, color=c, alpha=0.16)
        else:
            ax.axvline(t0, color=c, alpha=0.65, lw=1.0, ls="--")


def render_overview(
    out_path: Path,
    series: dict[str, np.ndarray],
    events: list[dict[str, Any]],
    session: dict[str, Any],
) -> None:
    plt.style.use("dark_background")
    fig, axes = plt.subplots(3, 2, figsize=(16, 12), dpi=130)
    t = series["t"]

    # 1. Speed & Pedals
    ax = axes[0, 0]
    ax.plot(t, series["speed_kmh"], color="#4cc9f0", lw=1.6, label="Speed (km/h)")
    ax2 = ax.twinx()
    ax2.plot(t, series["throttle"] * 100.0, color="#06d6a0", lw=1.0, alpha=0.8, label="Throttle %")
    ax2.plot(t, series["brake"] * 100.0, color="#ef476f", lw=1.0, alpha=0.8, label="Brake %")
    ax2.set_ylim(-5, 105)
    ax.set_title("Speed & Pedals")
    ax.set_ylabel("km/h")
    shade_events(ax, events, series)
    ax.grid(alpha=0.2)

    # 2. g-g diagram
    ax = axes[0, 1]
    sc = ax.scatter(series["ay_g"], series["ax_g"], c=t, cmap="plasma", s=8, alpha=0.75)
    ax.axhline(0, color="#666", lw=0.7)
    ax.axvline(0, color="#666", lw=0.7)
    ax.set_aspect("equal", adjustable="datalim")
    ax.set_title("g-g Diagram (Lateral vs Longitudinal g)")
    ax.set_xlabel("ay (g)")
    ax.set_ylabel("ax (g)")
    ax.grid(alpha=0.2)
    fig.colorbar(sc, ax=ax, label="time (s)")

    # 3. Yaw rate, Steer & Slip
    ax = axes[1, 0]
    ax.plot(t, series["yaw_rate"], color="#ffd166", lw=1.3, label="Yaw rate (rad/s)")
    ax.plot(t, series["steer_deg"] * 0.05, color="#4cc9f0", lw=1.0, alpha=0.85, label="Steer (deg x0.05)")
    ax.plot(t, series["front_slip_deg"] * 0.1, color="#06d6a0", lw=0.9, alpha=0.75, label="Front slip (deg x0.1)")
    ax.plot(t, series["rear_slip_deg"] * 0.1, color="#ef476f", lw=0.9, alpha=0.75, label="Rear slip (deg x0.1)")
    ax.set_title("Yaw Rate, Steering & Slip Angles")
    ax.legend(loc="upper right", fontsize=8)
    shade_events(ax, events, series)
    ax.grid(alpha=0.2)

    # 4. 4-Wheel Loads & Grip Utilisation
    ax = axes[1, 1]
    ax.plot(t, series["load_fl"], label="FL load (N)", lw=1.0)
    ax.plot(t, series["load_fr"], label="FR load (N)", lw=1.0)
    ax.plot(t, series["load_rl"], label="RL load (N)", lw=1.0)
    ax.plot(t, series["load_rr"], label="RR load (N)", lw=1.0)
    ax_u = ax.twinx()
    max_util = np.maximum.reduce([series["util_fl"], series["util_fr"], series["util_rl"], series["util_rr"]])
    ax_u.plot(t, max_util, color="#ffffff", lw=0.9, alpha=0.65, ls=":", label="Max Util")
    ax_u.set_ylim(0, 1.5)
    ax.set_title("4-Wheel Normal Loads & Peak Grip Utilisation")
    ax.legend(loc="upper left", fontsize=8)
    shade_events(ax, events, series)
    ax.grid(alpha=0.2)

    # 5. Force-Ledger Residual
    ax = axes[2, 0]
    ax.plot(t, series["residual_n"], color="#f78c6b", lw=1.1)
    ax.set_title("Force-Ledger Residual |m*a - sum(F)| (N)")
    ax.set_xlabel("Time (s)")
    ax.set_ylabel("N")
    shade_events(ax, events, series)
    ax.grid(alpha=0.2)

    # 6. 2D X/Y Track Map
    ax = axes[2, 1]
    ax.plot(series["x_m"], series["y_m"], color="#4cc9f0", lw=1.5)
    if len(series["x_m"]) > 0:
        ax.scatter([series["x_m"][0]], [series["y_m"][0]], color="#06d6a0", s=50, label="Start", zorder=5)
        ax.scatter([series["x_m"][-1]], [series["y_m"][-1]], color="#ef476f", s=50, label="End", zorder=5)
    for ev in events:
        t0, _ = resolve_event_time_span(ev, series)
        idx = int(np.argmin(np.abs(t - t0)))
        ax.scatter([series["x_m"][idx]], [series["y_m"][idx]], color="#ffd166", s=28, zorder=6)
    ax.set_aspect("equal", adjustable="datalim")
    ax.set_title("2D Trajectory (m)")
    ax.set_xlabel("X (m)")
    ax.set_ylabel("Y (m)")
    ax.legend(loc="best", fontsize=8)
    ax.grid(alpha=0.2)

    title = f"FrankenRace Lab Overview · {session.get('route_id', '?')} · {session.get('car_id', '?')}"
    fig.suptitle(title, fontsize=14, fontweight="bold")
    fig.tight_layout(rect=(0, 0, 1, 0.97))
    fig.savefig(out_path)
    plt.close(fig)


def render_storyboard(
    out_path: Path,
    frames_dir: Path,
    series: dict[str, np.ndarray],
    events: list[dict[str, Any]],
) -> None:
    ticks = series["tick"]
    if len(ticks) == 0:
        return
    chosen: list[tuple[int, str]] = [(int(ticks[0]), "START")]
    if len(ticks) > 2:
        peak_lat_idx = int(np.argmax(np.abs(series["ay_g"])))
        chosen.append((int(ticks[peak_lat_idx]), f"PEAK LAT {series['ay_g'][peak_lat_idx]:+.2f}g"))
        peak_spd_idx = int(np.argmax(series["speed_kmh"]))
        chosen.append((int(ticks[peak_spd_idx]), f"VMAX {series['speed_kmh'][peak_spd_idx]:.0f} km/h"))
    for ev in events[:12]:
        etick = int(ev.get("tick_start", ev.get("sim_tick", 0)))
        chosen.append((etick, str(ev.get("kind", "event")).upper()))
    chosen.append((int(ticks[-1]), "END"))

    # Deduplicate near-identical ticks
    dedup: list[tuple[int, str]] = []
    seen: set[int] = set()
    for tk, lbl in chosen:
        frame = find_nearest_frame(frames_dir, tk)
        if frame is None:
            continue
        if tk in seen and len(dedup) >= 3:
            continue
        seen.add(tk)
        dedup.append((tk, lbl))
    if not dedup:
        return

    cols = 3
    tile_w, tile_h = 440, 270
    rows = math.ceil(len(dedup) / cols)
    sheet = Image.new("RGB", (cols * tile_w, rows * tile_h), (18, 22, 28))
    draw = ImageDraw.Draw(sheet)

    for idx, (tk, lbl) in enumerate(dedup):
        fp = find_nearest_frame(frames_dir, tk)
        if fp is None:
            continue
        r = idx // cols
        c = idx % cols
        x0, y0 = c * tile_w, r * tile_h
        try:
            with Image.open(fp) as im:
                im_rgb = ImageOps.fit(im.convert("RGB"), (tile_w - 8, tile_h - 34))
                sheet.paste(im_rgb, (x0 + 4, y0 + 4))
        except OSError:
            continue
        s_idx = int(np.argmin(np.abs(ticks - tk)))
        t_val = series["t"][s_idx]
        spd = series["speed_kmh"][s_idx]
        latg = series["ay_g"][s_idx]
        caption = f"#{tk} ({t_val:.2f}s) · {spd:.0f}km/h · {latg:+.2f}g · {lbl}"
        draw.text((x0 + 8, y0 + tile_h - 24), caption[:56], fill=(240, 215, 130))

    sheet.save(out_path, quality=88)


def render_event_detail(
    events_dir: Path,
    frames_dir: Path,
    series: dict[str, np.ndarray],
    ev: dict[str, Any],
    ev_index: int,
) -> Path | None:
    events_dir.mkdir(parents=True, exist_ok=True)
    kind = str(ev.get("kind", "event"))
    t0, t1 = resolve_event_time_span(ev, series)
    tick0 = int(ev.get("tick_start", ev.get("sim_tick", 0)))
    t = series["t"]
    mask = (t >= t0 - 2.0) & (t <= t1 + 2.0)
    if not np.any(mask):
        return None

    out_path = events_dir / f"ev_{ev_index:03d}_{kind}.png"
    plt.style.use("dark_background")
    fig = plt.figure(figsize=(12, 7), dpi=120)
    gs = fig.add_gridspec(2, 3, height_ratios=[1.4, 1.0])

    ax = fig.add_subplot(gs[0, :])
    ax.plot(t[mask], series["speed_kmh"][mask], color="#4cc9f0", label="Speed km/h")
    ax2 = ax.twinx()
    ax2.plot(t[mask], series["ay_g"][mask], color="#ffd166", label="Lat g")
    ax2.plot(t[mask], series["yaw_rate"][mask], color="#ef476f", label="Yaw rad/s")
    ax.axvspan(t0, max(t1, t0 + 0.02), color="#ffd166", alpha=0.22)
    ax.set_title(f"Event #{ev_index}: {kind} (tick {tick0}, t={t0:.2f}s..{t1:.2f}s)")
    ax.legend(loc="upper left", fontsize=8)
    ax2.legend(loc="upper right", fontsize=8)
    ax.grid(alpha=0.2)

    offsets = [(-60, "BEFORE (-0.5s)"), (0, "DURING"), (60, "AFTER (+0.5s)")]
    for ci, (dtick, lbl) in enumerate(offsets):
        ax_im = fig.add_subplot(gs[1, ci])
        ax_im.axis("off")
        fp = find_nearest_frame(frames_dir, max(0, tick0 + dtick))
        if fp is not None:
            with Image.open(fp) as im:
                ax_im.imshow(im.convert("RGB"))
        ax_im.set_title(lbl, fontsize=9)

    fig.tight_layout()
    fig.savefig(out_path)
    plt.close(fig)
    return out_path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("session_dir", nargs="?", help="Path to recording session folder")
    parser.add_argument("--check", action="store_true", help="Verify imports only")
    args = parser.parse_args()

    if args.check:
        print(f"matplotlib={matplotlib.__version__} numpy={np.__version__}")
        return 0

    if not args.session_dir:
        parser.error("session_dir is required unless --check is set")

    session_dir = Path(args.session_dir).resolve()
    session_meta = {}
    session_json = session_dir / "session.json"
    if session_json.is_file():
        session_meta = json.loads(session_json.read_text(encoding="utf-8"))

    metrics_meta = {}
    metrics_json = session_dir / "metrics.json"
    if metrics_json.is_file():
        metrics_meta = json.loads(metrics_json.read_text(encoding="utf-8"))

    telemetry_rows = load_jsonl(session_dir / "telemetry.jsonl")
    events = load_jsonl(session_dir / "events.jsonl")
    frames_dir = session_dir / "frames"

    csv_tick_rows: list[tuple[int, int]] = []
    csv_path = session_dir / "telemetry.csv"
    if csv_path.is_file():
        with csv_path.open("r", encoding="utf-8", errors="ignore") as cf:
            for line_no, raw_line in enumerate(cf, start=1):
                if line_no == 1 or not raw_line.strip():
                    continue
                head = raw_line.split(",", 1)[0].strip()
                try:
                    csv_tick_rows.append((int(head), line_no))
                except ValueError:
                    continue

    series = extract_player_series(telemetry_rows)
    overview_ok = False
    storyboard_ok = False
    event_plots: list[tuple[int, dict[str, Any], Path]] = []

    if series and len(series["t"]) > 0:
        render_overview(session_dir / "overview.png", series, events, session_meta)
        overview_ok = True
        render_storyboard(session_dir / "storyboard.png", frames_dir, series, events)
        storyboard_ok = (session_dir / "storyboard.png").is_file()
        events_dir = session_dir / "events"
        for idx, ev in enumerate(events[:20]):
            ep = render_event_detail(events_dir, frames_dir, series, ev, idx)
            if ep is not None:
                event_plots.append((idx, ev, ep))

    lines: list[str] = [
        f"# Lab Session Summary — `{session_dir.name}`",
        "",
        f"- **Map:** `{session_meta.get('route_id', 'unknown')}` | **Car:** `{session_meta.get('car_id', 'unknown')}` | **Mode:** `{session_meta.get('mode', 'Lab')}`",
        f"- **Git:** `{session_meta.get('git_sha', 'unknown')}` (dirty: `{session_meta.get('git_dirty', '?')}`) | **Fixed dt:** `{session_meta.get('fixed_dt_s', 1/120):.6f} s`",
        f"- **Scenario:** `{session_meta.get('scenario_id', 'free_roam')}`",
        "",
        "## Event Timeline",
        "",
    ]

    if not events:
        lines.append("_No automatic anomalies or user markers flagged in this session._")
    else:
        lines.append("| # | Kind | Tick Range | Time (s) | Severity | Frame | CSV | Detail |")
        lines.append("|---:|---|---|---:|---:|---|---|---|")
        for idx, ev in enumerate(events):
            kind = ev.get("kind", "event")
            tk0 = int(ev.get("tick_start", ev.get("sim_tick", 0)))
            tk1 = int(ev.get("tick_end", tk0))
            t0 = float(ev.get("t_start_s", ev.get("t_s", 0.0)))
            t1 = float(ev.get("t_end_s", t0))
            sev = ev.get("severity", 0.0)
            fp = find_nearest_frame(frames_dir, tk0)
            f_link = f"[{fp.name}](frames/{fp.name})" if fp else "—"
            if csv_tick_rows:
                csv_row = min(csv_tick_rows, key=lambda pair: abs(pair[0] - tk0))[1]
            else:
                csv_row = max(2, tk0 // 6 + 2)
            d_link = "—"
            for pidx, _, ep in event_plots:
                if pidx == idx:
                    d_link = f"[{ep.name}](events/{ep.name})"
                    break
            lines.append(
                f"| {idx} | `{kind}` | `{tk0}..{tk1}` | {t0:.2f}–{t1:.2f} | {sev:.3g} | {f_link} | row ~{csv_row} | {d_link} |"
            )

    lines.extend(["", "## Channel Peaks & Force-Ledger Integrity", ""])
    if series and len(series["t"]) > 0:
        max_spd = float(np.max(series["speed_kmh"]))
        max_lat = float(np.max(np.abs(series["ay_g"])))
        max_lon = float(np.max(np.abs(series["ax_g"])))
        max_yaw = float(np.max(np.abs(series["yaw_rate"])))
        max_res = float(np.max(np.abs(series["residual_n"])))
        rms_res = float(np.sqrt(np.mean(series["residual_n"] ** 2)))
        lines.extend([
            f"- **Duration:** {float(series['t'][-1] - series['t'][0]):.2f} s ({len(series['t'])} ticks at 120 Hz)",
            f"- **Peak Speed:** {max_spd:.1f} km/h",
            f"- **Peak Lateral / Long Accel:** {max_lat:.2f} g / {max_lon:.2f} g",
            f"- **Peak Yaw Rate:** {max_yaw:.3f} rad/s",
            f"- **Force-Ledger Residual:** max {max_res:.1f} N, RMS {rms_res:.1f} N",
        ])
    else:
        lines.append("_No telemetry samples recorded._")

    if metrics_meta:
        lines.extend(["", "## Scenario Metrics (`metrics.json`)", "", "```json", json.dumps(metrics_meta, indent=2), "```"])

    lines.extend(["", "## Artifacts", ""])
    if overview_ok:
        lines.append("- ![Overview](overview.png)")
    if storyboard_ok:
        lines.append("- ![Storyboard](storyboard.png)")
    if (session_dir / "session.mp4").is_file():
        lines.append("- Video: [session.mp4](session.mp4)")

    summary_path = session_dir / "summary.md"
    summary_path.write_text("\n".join(lines) + "\n", encoding="utf-8")

    # Update recordings/LATEST.md
    recordings_dir = session_dir.parent
    if recordings_dir.name == "recordings":
        latest_md = recordings_dir / "LATEST.md"
        latest_md.write_text(
            "\n".join([
                f"# Latest Lab Recording: `{session_dir.name}`",
                "",
                f"- Summary: [{session_dir.name}/summary.md]({session_dir.name}/summary.md)",
                f"- Overview: [{session_dir.name}/overview.png]({session_dir.name}/overview.png)",
                f"- Storyboard: [{session_dir.name}/storyboard.png]({session_dir.name}/storyboard.png)",
                f"- Events: {len(events)}",
            ]) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

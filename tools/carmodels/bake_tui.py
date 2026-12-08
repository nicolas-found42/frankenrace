#!/usr/bin/env python3
"""Frankenrace Motorsport TUI Visualizer for the 1,262-car Cycles Metal GPU bake & audit.

Features:
- 24-bit ANSI TrueColor half-block (▀) live top-down car renderer in the terminal
- Live per-game progress bars (GT4, GT1, MC3, MCLA, FR2), throughput sparkline & ETA
- Live Blender Metal GPU worker telemetry (active shards, CPU%, RAM)
- Deterministic Pixel QA & TypeSafe Jev (typesafe/jev-1.14) audit badges
- Interactive 1,262-car terminal showroom browser (works both during and after baking!)

Usage:
  python3 tools/carmodels/bake_tui.py
  python3 tools/carmodels/bake_tui.py --snapshot   # print one rendered frame and exit
"""

from __future__ import annotations

import argparse
import collections
import json
import math
import os
import pathlib
import random
import select
import shutil
import signal
import subprocess
import sys
import termios
import time
import tty
from PIL import Image

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
ASSETS_CARS = REPO_ROOT / "assets" / "cars"
CACHE_DIR = REPO_ROOT / ".afk" / "bake_cache"
JEV_AUDIT = REPO_ROOT / ".afk" / "jev_audit" / "corpus_audit.json"

GAMES = [
    ("gran-turismo-4", "GT4", "Gran Turismo 4", 730, (255, 86, 68)),
    ("gran-turismo", "GT1", "Gran Turismo", 339, (56, 239, 125)),
    ("midnight-club-3-remix", "MC3", "Midnight Club 3", 94, (255, 183, 3)),
    ("midnight-club-los-angeles", "MCLA", "Midnight Club LA", 64, (0, 212, 255)),
    ("ford-racing-2", "FR2", "Ford Racing 2", 35, (192, 132, 252)),
]
TOTAL_TARGET = sum(g[3] for g in GAMES)  # 1,262
SPARK_CHARS = " ▁▂▃▄▅▆▇█"

# ANSI helpers
ESC = "\x1b["
RESET = "\x1b[0m"
BOLD = "\x1b[1m"
DIM = "\x1b[2m"


def fg(r: int, g: int, b: int) -> str:
    return f"\x1b[38;2;{r};{g};{b}m"


def bg(r: int, g: int, b: int) -> str:
    return f"\x1b[48;2;{r};{g};{b}m"


ANSI_RE_STRIP = None


def vis_len(s: str) -> int:
    import re
    global ANSI_RE_STRIP
    if ANSI_RE_STRIP is None:
        ANSI_RE_STRIP = re.compile(r"\x1b\[[0-9;]*[mK]")
    return len(ANSI_RE_STRIP.sub("", s))


def pad_ansi(s: str, width: int) -> str:
    vl = vis_len(s)
    if vl >= width:
        return s
    return s + " " * (width - vl)


def format_duration(sec: float) -> str:
    if not math.isfinite(sec) or sec < 0:
        return "--:--"
    s = int(round(sec))
    m, s = divmod(s, 60)
    h, m = divmod(m, 60)
    return f"{h:d}:{m:02d}:{s:02d}" if h else f"{m:02d}:{s:02d}"


def render_car_halfblocks(webp_path: pathlib.Path, cols: int, rows: int) -> list[str]:
    """Render a 512x256 RGBA car sprite onto a dark asphalt pit pad using 24-bit half-blocks."""
    px_w = max(8, cols)
    px_h = max(4, rows * 2)
    pad_rgb = (24, 29, 38)
    stripe_rgb = (36, 43, 55)

    canvas = Image.new("RGBA", (px_w, px_h), (*pad_rgb, 255))
    # Subtle pit-box centerline & corner markers on the asphalt pad
    px_c = canvas.load()
    for x in range(2, px_w - 2):
        if x % 4 < 2:
            px_c[x, 1] = (*stripe_rgb, 255)
            px_c[x, px_h - 2] = (*stripe_rgb, 255)

    try:
        with Image.open(webp_path) as raw:
            im = raw.convert("RGBA")
            # Fit cleanly with tiny margin
            scale = min((px_w - 2) / im.width, (px_h - 2) / im.height)
            tw = max(1, int(round(im.width * scale)))
            th = max(1, int(round(im.height * scale)))
            resized = im.resize((tw, th), Image.Resampling.LANCZOS)
            ox = (px_w - tw) // 2
            oy = (px_h - th) // 2
            # Subtle contact shadow offset 1px down
            shadow = Image.new("RGBA", (tw, th), (8, 10, 14, 0))
            a_band = resized.getchannel("A").point(lambda v: int(v * 0.55))
            shadow.putalpha(a_band)
            canvas.alpha_composite(shadow, (min(ox + 1, px_w - tw), min(oy + 1, px_h - th)))
            canvas.alpha_composite(resized, (ox, oy))
    except Exception:
        pass

    rgb = canvas.convert("RGB")
    pixels = rgb.load()
    lines = []
    for row in range(rows):
        y_top = row * 2
        y_bot = min(y_top + 1, px_h - 1)
        parts = []
        last_key = None
        for x in range(px_w):
            tr, tg, tb = pixels[x, y_top]
            br, bg_c, bb = pixels[x, y_bot]
            key = (tr, tg, tb, br, bg_c, bb)
            if key != last_key:
                parts.append(f"\x1b[38;2;{tr};{tg};{tb};48;2;{br};{bg_c};{bb}m")
                last_key = key
            parts.append("▀")
        parts.append(RESET)
        lines.append("".join(parts))
    return lines


def scan_state() -> dict:
    """Scan assets/cars, bake_cache, blender worker processes, and QA/Jev reports."""
    # Check live Blender processes via ps first so we know if a live --force re-bake is active
    blender_procs = []
    try:
        out = subprocess.check_output(
            ["ps", "-eo", "pid,pcpu,rss,comm"],
            text=True,
            stderr=subprocess.DEVNULL,
        )
        for line in out.splitlines()[1:]:
            parts = line.split(None, 3)
            if len(parts) == 4 and "blender" in parts[3].lower():
                blender_procs.append({
                    "pid": parts[0],
                    "cpu": float(parts[1]),
                    "rss_mb": int(parts[2]) / 1024.0,
                })
    except Exception:
        pass

    force_since: float | None = None
    run_state_path = CACHE_DIR / "run_state.json"
    if run_state_path.is_file():
        try:
            rs = json.loads(run_state_path.read_text())
            if rs.get("force") and not rs.get("done") and (
                blender_procs or (time.time() - float(rs.get("started_at", 0.0))) < 20.0
            ):
                force_since = float(rs.get("started_at", 0.0)) - 0.5
        except Exception:
            pass

    by_game: dict[str, list[tuple[float, pathlib.Path, int]]] = {g[0]: [] for g in GAMES}
    all_files: list[tuple[float, str, pathlib.Path, int]] = []
    total_bytes = 0

    for g_slug, *_ in GAMES:
        g_dir = ASSETS_CARS / g_slug
        if not g_dir.is_dir():
            continue
        for p in g_dir.iterdir():
            if p.suffix == ".webp" and p.is_file():
                try:
                    st = p.stat()
                except OSError:
                    continue
                if force_since is not None and st.st_mtime < force_since:
                    continue
                by_game[g_slug].append((st.st_mtime, p, st.st_size))
                all_files.append((st.st_mtime, g_slug, p, st.st_size))
                total_bytes += st.st_size

    all_files.sort(key=lambda t: t[0], reverse=True)

    # Read worker shard manifests
    workers = []
    for wi in range(8):
        wp = CACHE_DIR / f"worker_{wi}.json"
        if not wp.is_file():
            continue
        try:
            shard = json.loads(wp.read_text())
            done_in_shard = 0
            for item in shard:
                op = pathlib.Path(item["out_webp"])
                if not op.is_file():
                    continue
                if force_since is not None:
                    try:
                        if op.stat().st_mtime < force_since:
                            continue
                    except OSError:
                        continue
                done_in_shard += 1
            workers.append((wi, done_in_shard, len(shard)))
        except Exception:
            pass

    qa = None
    qa_path = CACHE_DIR / "qa_report.json"
    if qa_path.is_file():
        try:
            qa = json.loads(qa_path.read_text())
        except Exception:
            pass

    jev = None
    if JEV_AUDIT.is_file():
        try:
            jev = json.loads(JEV_AUDIT.read_text())
        except Exception:
            pass

    thumb_sheets = len(list(ASSETS_CARS.glob("thumbs-*.webp"))) if ASSETS_CARS.is_dir() else 0
    catalog_exists = (ASSETS_CARS / "catalog.json").is_file()

    return {
        "by_game": by_game,
        "all_files": all_files,
        "total_done": len(all_files),
        "total_bytes": total_bytes,
        "workers": workers,
        "blender_procs": blender_procs,
        "qa": qa,
        "jev": jev,
        "thumb_sheets": thumb_sheets,
        "catalog_exists": catalog_exists,
    }


def load_car_meta(game: str, webp_path: pathlib.Path) -> dict:
    meta_p = CACHE_DIR / "meta" / game / f"{webp_path.stem}.json"
    if meta_p.is_file():
        try:
            return json.loads(meta_p.read_text())
        except Exception:
            pass
    return {}


def bar(frac: float, width: int, color: tuple[int, int, int]) -> str:
    frac = max(0.0, min(1.0, frac))
    filled = int(round(frac * width))
    empty = width - filled
    r, g, b = color
    return f"{fg(r, g, b)}{'█' * filled}{fg(55, 65, 82)}{'░' * empty}{RESET}"


def build_frame(
    state: dict,
    rates: collections.deque[float],
    started_at: float,
    mode_follow: bool,
    filter_idx: int,
    browse_idx: int,
    term_w: int,
    term_h: int,
    tick: int,
) -> tuple[str, int]:
    w = max(86, min(term_w, 140))
    cyan = fg(0, 212, 255)
    gold = fg(255, 209, 102)
    green = fg(56, 239, 125)
    muted = fg(148, 163, 184)
    white = fg(241, 245, 249)
    border = fg(51, 65, 85)
    red = fg(255, 77, 109)

    done = state["total_done"]
    pct = (done / TOTAL_TARGET) * 100.0 if TOTAL_TARGET else 0.0
    total_mb = state["total_bytes"] / 1e6
    avg_kb = (state["total_bytes"] / max(done, 1)) / 1024.0
    active_blenders = len(state["blender_procs"])
    cur_rate = rates[-1] if rates else 0.0
    avg_rate = (sum(rates) / len(rates)) if rates else 0.0
    remaining = max(0, TOTAL_TARGET - done)
    eta = (remaining / avg_rate) if avg_rate > 0.05 and remaining > 0 else 0.0

    # Status pill
    spinner = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"[tick % 10]
    if done >= TOTAL_TARGET and state["catalog_exists"]:
        status_pill = f"{bg(20, 83, 45)}{green}{BOLD} ● COMPLETE · 1,262/1,262 READY {RESET}"
    elif active_blenders > 0:
        status_pill = f"{bg(15, 52, 96)}{cyan}{BOLD} {spinner} CYCLES METAL GPU · {active_blenders} WORKERS {RESET}"
    else:
        status_pill = f"{bg(78, 52, 12)}{gold}{BOLD} ◆ STANDBY / SHOWROOM MODE {RESET}"

    lines: list[str] = []
    # Top Banner
    lines.append(f"{border}╭{'─' * (w - 2)}╮{RESET}")
    title = f" {BOLD}{white}FRANKENRACE{RESET} {cyan}TOP-DOWN CAR BAKER & SHOWROOM{RESET} {muted}· Blender 5.2 Cycles Metal GPU{RESET}"
    gap = max(1, (w - 2) - vis_len(title) - vis_len(status_pill) - 1)
    lines.append(f"{border}│{RESET}{title}{' ' * gap}{status_pill} {border}│{RESET}")
    lines.append(f"{border}├{'─' * (w - 2)}┤{RESET}")

    # Overall Progress + Sparkline row
    prog_w = max(24, w - 58)
    overall_bar = bar(done / TOTAL_TARGET, prog_w, (0, 212, 255))
    spark_str = ""
    if rates:
        peak = max(max(rates), 0.5)
        spark_str = "".join(
            SPARK_CHARS[min(len(SPARK_CHARS) - 1, int(round((r / peak) * (len(SPARK_CHARS) - 1))))]
            for r in list(rates)[-16:]
        )
    else:
        spark_str = "─" * 10
    row_p1 = (
        f" {BOLD}{white}{done:>4}{muted}/{TOTAL_TARGET:<4}{RESET} "
        f"{overall_bar} "
        f"{BOLD}{gold}{pct:5.1f}%{RESET}  "
        f"{cyan}{cur_rate:4.2f}/s{RESET} "
        f"{green}{spark_str:<16}{RESET}"
    )
    lines.append(f"{border}│{RESET}{pad_ansi(row_p1, w - 2)}{border}│{RESET}")

    proj_mb = (avg_kb * TOTAL_TARGET) / 1024.0 if done > 0 else 18.0
    total_cpu = sum(p["cpu"] for p in state["blender_procs"])
    total_ram_gb = sum(p["rss_mb"] for p in state["blender_procs"]) / 1024.0
    row_p2 = (
        f" {muted}Baked:{RESET} {white}{total_mb:5.2f} MB{RESET} "
        f"{muted}(~{avg_kb:4.1f} KB/car · est {proj_mb:4.1f} MB){RESET}   "
        f"{muted}ETA:{RESET} {gold}{format_duration(eta) if remaining else '00:00'}{RESET}   "
        f"{muted}Elapsed:{RESET} {white}{format_duration(time.time() - started_at)}{RESET}   "
        f"{muted}GPU Workers:{RESET} {cyan}{active_blenders}{RESET} "
        f"{muted}({total_cpu:4.0f}% CPU · {total_ram_gb:.1f} GB){RESET}"
    )
    lines.append(f"{border}│{RESET}{pad_ansi(row_p2, w - 2)}{border}│{RESET}")
    lines.append(f"{border}├{'─' * (w - 2)}┤{RESET}")

    # Pick car to display in TrueColor Preview!
    filtered = state["all_files"]
    filter_label = "ALL"
    if 1 <= filter_idx <= len(GAMES):
        g_slug, g_short, *_ = GAMES[filter_idx - 1]
        filtered = [x for x in state["all_files"] if x[1] == g_slug]
        filter_label = g_short

    if not filtered:
        sel = None
        browse_idx = 0
    else:
        if mode_follow:
            browse_idx = 0
        browse_idx = browse_idx % len(filtered)
        sel = filtered[browse_idx]

    # Split main area into LEFT (TrueColor Car Preview) and RIGHT (5-Game Progress + Workers + Feed)
    left_w = min(68, max(48, (w - 5) // 2 + 6))
    right_w = (w - 3) - left_w

    # Left column: TrueColor Car Preview!
    left_lines: list[str] = []
    mode_tag = f"{green}LIVE FOLLOW{RESET}" if mode_follow else f"{gold}SHOWROOM #{browse_idx + 1}/{max(len(filtered), 1)}{RESET}"
    left_lines.append(f" {BOLD}{cyan}TOP-DOWN STUDIO PREVIEW{RESET}  {mode_tag}  {muted}[{filter_label}]{RESET}")

    preview_rows = max(10, min(16, term_h - 16))
    preview_cols = left_w - 2
    if sel is not None:
        _, sel_game, sel_path, sel_bytes = sel
        meta = load_car_meta(sel_game, sel_path)
        g_short = next((g[1] for g in GAMES if g[0] == sel_game), sel_game)
        car_art = render_car_halfblocks(sel_path, preview_cols, preview_rows)
        for art_line in car_art:
            left_lines.append(" " + art_line)
        code_str = meta.get("code") or sel_path.stem.upper()
        len_m = meta.get("length_m", 0.0)
        wid_m = meta.get("width_m", 0.0)
        hl_n = len(meta.get("headlamps", []))
        tl_n = len(meta.get("taillamps", []))
        left_lines.append(
            f" {BOLD}{white}{code_str}{RESET}  {gold}[{g_short}]{RESET}  "
            f"{cyan}{sel_bytes / 1024.0:.1f} KB{RESET} {muted}WebP 512×256{RESET}"
        )
        left_lines.append(
            f" {muted}Size:{RESET} {white}{len_m:.2f}m × {wid_m:.2f}m{RESET}   "
            f"{muted}Lamps:{RESET} {green}{hl_n}H/{tl_n}T 3D-anchored{RESET}"
        )
    else:
        for _ in range(preview_rows):
            left_lines.append(f" {muted}(waiting for first sprite...){RESET}")
        left_lines.append("")
        left_lines.append("")

    # Right column: 5-Game Bars + Worker Shards + QA + Recent Feed
    right_lines: list[str] = []
    right_lines.append(f" {BOLD}{cyan}CORPUS BY GAME{RESET} {muted}(traffic excluded: 45){RESET}")
    g_bar_w = max(10, right_w - 28)
    for idx, (g_slug, g_short, _g_name, g_target, g_col) in enumerate(GAMES, 1):
        items = state["by_game"].get(g_slug, [])
        cnt = len(items)
        g_mb = sum(x[2] for x in items) / 1e6
        b_str = bar(cnt / g_target, g_bar_w, g_col)
        hi = f"{gold}▸{RESET}" if filter_idx == idx else " "
        right_lines.append(
            f"{hi}{fg(*g_col)}{BOLD}{g_short:<4}{RESET} {b_str} "
            f"{white}{cnt:>3}{muted}/{g_target:<3}{RESET} {muted}{g_mb:4.1f}M{RESET}"
        )

    right_lines.append("")
    right_lines.append(f" {BOLD}{cyan}METAL GPU WORKER SHARDS{RESET}")
    if state["workers"]:
        w_bar_w = max(10, right_w - 22)
        for wi, w_done, w_tot in state["workers"][:4]:
            wb = bar(w_done / max(w_tot, 1), w_bar_w, (56, 239, 125) if w_done >= w_tot else (0, 212, 255))
            right_lines.append(f" {muted}W{wi}{RESET} {wb} {white}{w_done:>3}{muted}/{w_tot:<3}{RESET}")
    else:
        right_lines.append(f" {muted}No active worker manifests{RESET}")

    right_lines.append("")
    # QA & Jev Audit Status
    qa = state["qa"]
    jev = state["jev"]
    qa_str = (
        f"{green}PASS {qa['passed']}/{qa['total_cars']}{RESET} ({qa['flagged_count']} flag)"
        if qa
        else f"{muted}pending full bake ({state['thumb_sheets']} thumb sheets){RESET}"
    )
    jev_str = (
        f"{green}CAL OK · {jev['audited_count']} checked · {jev['flagged_count']} flag{RESET}"
        if jev and jev.get("calibration_passed")
        else (f"{gold}audited {jev['audited_count']}{RESET}" if jev else f"{muted}queued after bake{RESET}")
    )
    right_lines.append(f" {BOLD}{cyan}QA:{RESET}  {qa_str}")
    right_lines.append(f" {BOLD}{cyan}JEV:{RESET} {jev_str}")

    right_lines.append("")
    right_lines.append(f" {BOLD}{cyan}RECENTLY BAKED{RESET}")
    recent_budget = max(2, len(left_lines) - len(right_lines))
    for _, g_slug, p, sz in state["all_files"][:recent_budget]:
        gs = next((g[1] for g in GAMES if g[0] == g_slug), g_slug)
        col = next((g[4] for g in GAMES if g[0] == g_slug), (200, 200, 200))
        nm = p.stem
        max_nm = max(10, right_w - 19)
        if len(nm) > max_nm:
            nm = nm[: max_nm - 1] + "…"
        right_lines.append(f" {fg(*col)}●{RESET} {muted}{gs:<4}{RESET} {white}{nm:<{max_nm}}{RESET} {cyan}{sz/1024:4.1f}K{RESET}")

    # Stitch Left & Right columns side by side
    body_h = max(len(left_lines), len(right_lines))
    for i in range(body_h):
        ll = left_lines[i] if i < len(left_lines) else ""
        rl = right_lines[i] if i < len(right_lines) else ""
        lines.append(
            f"{border}│{RESET}{pad_ansi(ll, left_w)}{border}│{RESET}{pad_ansi(rl, right_w)}{border}│{RESET}"
        )

    # Footer Controls
    lines.append(f"{border}├{'─' * (w - 2)}┤{RESET}")
    footer = (
        f" {gold}[f]{RESET} Follow live  "
        f"{gold}[←/→]{RESET} Browse cars  "
        f"{gold}[r]{RESET} Random  "
        f"{gold}[0-5]{RESET} Filter (0:All 1:GT4 2:GT1 3:MC3 4:MCLA 5:FR2)  "
        f"{red}[q]{RESET} Quit"
    )
    lines.append(f"{border}│{RESET}{pad_ansi(footer, w - 2)}{border}│{RESET}")
    lines.append(f"{border}╰{'─' * (w - 2)}╯{RESET}")
    return "\n".join(lines), browse_idx


def run_interactive() -> None:
    fd = sys.stdin.fileno()
    old_settings = termios.tcgetattr(fd)
    started_at = time.time()
    rates: collections.deque[float] = collections.deque(maxlen=24)
    prev_done = None
    prev_time = started_at
    mode_follow = True
    filter_idx = 0
    browse_idx = 0
    tick = 0
    running = True

    def handle_sig(_sig, _frame):
        nonlocal running
        running = False

    signal.signal(signal.SIGINT, handle_sig)
    signal.signal(signal.SIGTERM, handle_sig)

    try:
        tty.setcbreak(fd)
        sys.stdout.write("\x1b[?1049h\x1b[?25l\x1b[2J")
        sys.stdout.flush()

        while running:
            now = time.time()
            state = scan_state()
            if prev_done is not None:
                dt = max(now - prev_time, 0.05)
                delta = max(0, state["total_done"] - prev_done)
                if dt >= 0.45:
                    rates.append(delta / dt)
                    prev_done = state["total_done"]
                    prev_time = now
            else:
                prev_done = state["total_done"]
                prev_time = now

            tsize = shutil.get_terminal_size((110, 34))
            frame, browse_idx = build_frame(
                state, rates, started_at, mode_follow, filter_idx, browse_idx, tsize.columns, tsize.lines, tick
            )
            sys.stdout.write("\x1b[H" + frame + "\x1b[J")
            sys.stdout.flush()
            tick += 1

            # Poll keyboard for 0.5s with instant response
            deadline = time.time() + 0.5
            while time.time() < deadline and running:
                timeout = max(0.01, deadline - time.time())
                rlist, _, _ = select.select([sys.stdin], [], [], timeout)
                if not rlist:
                    break
                ch = os.read(fd, 8)
                if not ch:
                    continue
                if ch in (b"q", b"Q", b"\x03"):
                    running = False
                    break
                elif ch in (b"f", b"F"):
                    mode_follow = True
                    browse_idx = 0
                    break
                elif ch in (b"\x1b[C", b"l", b"j", b" "):
                    mode_follow = False
                    browse_idx += 1
                    break
                elif ch in (b"\x1b[D", b"h", b"k"):
                    mode_follow = False
                    browse_idx -= 1
                    break
                elif ch in (b"r", b"R"):
                    mode_follow = False
                    browse_idx = random.randint(0, max(state["total_done"] - 1, 0))
                    break
                elif ch in (b"0", b"1", b"2", b"3", b"4", b"5"):
                    filter_idx = int(ch.decode())
                    browse_idx = 0
                    break
    finally:
        termios.tcsetattr(fd, termios.TCSADRAIN, old_settings)
        sys.stdout.write("\x1b[?25h\x1b[?1049l")
        sys.stdout.flush()


def main() -> None:
    parser = argparse.ArgumentParser(description="Motorsport TUI visualizer for Frankenrace car baking")
    parser.add_argument("--snapshot", action="store_true", help="Render one static frame and exit")
    parser.add_argument("--width", type=int, default=114, help="Snapshot width in columns")
    parser.add_argument("--height", type=int, default=32, help="Snapshot height in rows")
    args = parser.parse_args()

    if args.snapshot or not sys.stdin.isatty():
        state = scan_state()
        rates = collections.deque([3.8, 4.2, 4.5, 4.1, 4.4], maxlen=24)
        frame, _ = build_frame(state, rates, time.time() - 120, True, 0, 0, args.width, args.height, 0)
        print(frame)
        return

    run_interactive()


if __name__ == "__main__":
    main()

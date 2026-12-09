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
import base64
import collections
import fcntl
import io
import json
import math
import os
import pathlib
import random
import select
import shutil
import signal
import struct
import subprocess
import sys
import termios
import time
import tty
from PIL import Image, ImageDraw, ImageFilter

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


def supports_kitty_graphics(mode: str = "auto") -> bool:
    if mode == "kitty":
        return True
    if mode == "halfblock":
        return False
    if not sys.stdout.isatty() or os.environ.get("TMUX"):
        return False
    tp = os.environ.get("TERM_PROGRAM", "").lower()
    term = os.environ.get("TERM", "").lower()
    return (
        tp in ("ghostty", "kitty", "wezterm")
        or "ghostty" in term
        or "kitty" in term
        or bool(os.environ.get("KITTY_WINDOW_ID"))
        or bool(os.environ.get("GHOSTTY_RESOURCES_DIR"))
    )


_STUDIO_BG_CACHE: dict[tuple[int, int], Image.Image] = {}


def get_terminal_cell_pixels() -> tuple[float, float]:
    """Query exact cell width/height in pixels via TIOCGWINSZ so Kitty images never stretch."""
    for stream in (sys.stdout, sys.stdin):
        try:
            res = fcntl.ioctl(stream.fileno(), termios.TIOCGWINSZ, b"\x00" * 8)
            rows, cols, xpix, ypix = struct.unpack("HHHH", res)
            if rows > 0 and cols > 0 and xpix > 0 and ypix > 0:
                return xpix / cols, ypix / rows
        except Exception:
            pass
    # Typical monospace terminal cell ratio (~1:2.05 width:height)
    return 10.0, 20.5


def studio_metrics(out_w: int, out_h: int) -> tuple[int, float]:
    """Return (pad, px_per_m) for a calibrated 7.0m × 3.5m pit bay shared by grid & car."""
    pad = max(14, min(out_w, out_h) // 26)
    avail_w = max(32, out_w - 2 * pad - 12)
    avail_h = max(32, out_h - 2 * pad - 20)
    px_per_m = min(avail_w / 7.0, avail_h / 3.5)
    return pad, px_per_m


def get_studio_backdrop(out_w: int, out_h: int, true_scale: bool = True) -> Image.Image:
    key = (out_w, out_h, true_scale)
    cached = _STUDIO_BG_CACHE.get(key)
    if cached is not None:
        return cached

    # Fast smooth radial studio spotlight built at 1/4 res and upscaled cleanly
    sw, sh = max(32, out_w // 4), max(16, out_h // 4)
    small = Image.new("RGBA", (sw, sh))
    px = small.load()
    cx, cy = sw * 0.5, sh * 0.48
    rx, ry = sw * 0.58, sh * 0.62
    for y in range(sh):
        dy = (y - cy) / ry
        for x in range(sw):
            dx = (x - cx) / rx
            d = min(1.0, math.hypot(dx, dy))
            t = 1.0 - d * d
            r = int(17 + 28 * t)
            g = int(22 + 34 * t)
            b = int(31 + 45 * t)
            px[x, y] = (r, g, b, 255)

    bg_im = small.resize((out_w, out_h), Image.Resampling.BICUBIC)
    draw = ImageDraw.Draw(bg_im, "RGBA")

    pad, px_per_m = studio_metrics(out_w, out_h)

    if true_scale:
        # True 1.0-meter calibrated studio floor grid centered on the pit bay
        mid_x, mid_y = out_w * 0.5, out_h * 0.5
        for m in range(-4, 5):
            gx = int(round(mid_x + m * px_per_m))
            if pad < gx < out_w - pad:
                a = 38 if m == 0 else 20
                draw.line([(gx, pad), (gx, out_h - pad)], fill=(148, 163, 184, a), width=1)
        for m in range(-2, 3):
            gy = int(round(mid_y + m * px_per_m))
            if pad < gy < out_h - pad:
                a = 38 if m == 0 else 20
                draw.line([(pad, gy), (out_w - pad, gy)], fill=(148, 163, 184, a), width=1)
        # 1-meter tick ruler along bottom of the 7.0m calibration bay
        y_r = out_h - pad - 4
        x_start = int(round(mid_x - 3.5 * px_per_m))
        x_end = int(round(mid_x + 3.5 * px_per_m))
        draw.line([(x_start, y_r), (x_end, y_r)], fill=(255, 209, 102, 110), width=1)
        for m in range(8):
            tx = int(round(x_start + m * px_per_m))
            draw.line([(tx, y_r - 6), (tx, y_r + 2)], fill=(255, 209, 102, 160), width=2)
    else:
        step = max(32, out_w // 12)
        for gx in range(step, out_w, step):
            draw.line([(gx, pad), (gx, out_h - pad)], fill=(148, 163, 184, 14), width=1)
        for gy in range(step, out_h, step):
            draw.line([(pad, gy), (out_w - pad, gy)], fill=(148, 163, 184, 14), width=1)

    # Pit-box blueprint frame + cyan corner L-brackets
    draw.rectangle([pad, pad, out_w - pad, out_h - pad], outline=(0, 212, 255, 36), width=1)
    blen = 22
    c_hi = (0, 212, 255, 165)
    for (x0, y0, dx, dy) in [
        (pad, pad, 1, 1),
        (out_w - pad, pad, -1, 1),
        (pad, out_h - pad, 1, -1),
        (out_w - pad, out_h - pad, -1, -1),
    ]:
        draw.line([(x0, y0), (x0 + dx * blen, y0)], fill=c_hi, width=2)
        draw.line([(x0, y0), (x0, y0 + dy * blen)], fill=c_hi, width=2)

    _STUDIO_BG_CACHE[key] = bg_im
    return bg_im


def render_car_studio_png(
    webp_path: pathlib.Path,
    out_w: int = 960,
    out_h: int = 560,
    canvas_m: float = 0.0,
    true_scale: bool = True,
) -> tuple[bytes, tuple[int, int]]:
    """Composite a top-down car WebP at exact 1:1 square pixels (true meter scale or fit-to-frame)."""
    canvas = get_studio_backdrop(out_w, out_h, true_scale=true_scale).copy()
    src_size = (0, 0)
    try:
        with Image.open(webp_path) as raw:
            src_size = raw.size
            im = raw.convert("RGBA")
            pad, px_per_m = studio_metrics(out_w, out_h)
            avail_w = max(32, out_w - 2 * pad - 12)
            avail_h = max(32, out_h - 2 * pad - 20)
            if true_scale and canvas_m > 0.5:
                # Calibrated 7.0m x 3.5m pit bay: car matches the 1.0m studio floor grid pixel-for-pixel
                tw = max(16, int(round(canvas_m * px_per_m)))
                th = max(8, int(round(tw * (im.height / max(im.width, 1)))))
                if tw > out_w - 8 or th > out_h - 8:
                    fit = min((out_w - 8) / tw, (out_h - 8) / th)
                    tw = max(16, int(round(tw * fit)))
                    th = max(8, int(round(th * fit)))
            else:
                scale = min(avail_w / max(im.width, 1), avail_h / max(im.height, 1))
                tw = max(1, int(round(im.width * scale)))
                th = max(1, int(round(im.height * scale)))

            resized = im.resize((tw, th), Image.Resampling.LANCZOS) if (tw, th) != im.size else im
            ox = (out_w - tw) // 2
            oy = (out_h - th) // 2

            # Soft directional + contact drop shadow directly under silhouette
            sh_layer = Image.new("RGBA", (out_w, out_h), (0, 0, 0, 0))
            sh_fill = Image.new("RGBA", (tw, th), (4, 6, 10, 255))
            a_band = resized.getchannel("A").point(lambda v: int(v * 0.68))
            sh_fill.putalpha(a_band)
            sh_layer.paste(sh_fill, (ox + 5, oy + 8))
            sh_layer = sh_layer.filter(ImageFilter.GaussianBlur(radius=8))
            canvas.alpha_composite(sh_layer)
            canvas.alpha_composite(resized, (ox, oy))
    except Exception:
        pass

    buf = io.BytesIO()
    canvas.convert("RGB").save(buf, format="PNG", compress_level=1)
    return buf.getvalue(), src_size


def kitty_delete_image(img_id: int = 1) -> str:
    return f"\x1b_Ga=d,d=i,i={img_id},q=2\x1b\\"


def kitty_transmit_png(png_bytes: bytes, img_id: int = 1) -> str:
    b64 = base64.b64encode(png_bytes).decode("ascii")
    chunk_sz = 4096
    chunks = [b64[i : i + chunk_sz] for i in range(0, len(b64), chunk_sz)]
    if not chunks:
        return ""
    out = []
    for idx, ch in enumerate(chunks):
        more = 1 if idx + 1 < len(chunks) else 0
        if idx == 0:
            out.append(f"\x1b_Ga=t,f=100,t=d,i={img_id},q=2,m={more};{ch}\x1b\\")
        else:
            out.append(f"\x1b_Gm={more};{ch}\x1b\\")
    return "".join(out)


def kitty_place_image(row: int, col: int, cols: int, rows: int, img_id: int = 1) -> str:
    return f"\x1b[{row};{col}H\x1b_Ga=p,i={img_id},p=1,c={cols},r={rows},C=1,q=2\x1b\\"


def render_car_halfblocks(
    webp_path: pathlib.Path,
    cols: int,
    rows: int,
    canvas_m: float = 0.0,
    true_scale: bool = True,
) -> tuple[list[str], tuple[int, int]]:
    """Fallback 24-bit half-block renderer for terminals without Kitty Graphics Protocol."""
    px_w = max(8, cols)
    px_h = max(4, rows * 2)
    pad_rgb = (24, 29, 38)
    stripe_rgb = (36, 43, 55)

    canvas = Image.new("RGBA", (px_w, px_h), (*pad_rgb, 255))
    px_c = canvas.load()
    for x in range(2, px_w - 2):
        if x % 4 < 2:
            px_c[x, 1] = (*stripe_rgb, 255)
            px_c[x, px_h - 2] = (*stripe_rgb, 255)

    src_size = (0, 0)
    try:
        with Image.open(webp_path) as raw:
            src_size = raw.size
            im = raw.convert("RGBA")
            if true_scale and canvas_m > 0.5:
                px_per_m = min((px_w - 2) / 7.0, (px_h - 4) / 3.5)
                tw = max(4, int(round(canvas_m * px_per_m)))
                th = max(2, int(round(tw * (im.height / max(im.width, 1)))))
                if tw > px_w - 2 or th > px_h - 4:
                    fit = min((px_w - 2) / tw, (px_h - 4) / th)
                    tw = max(4, int(round(tw * fit)))
                    th = max(2, int(round(th * fit)))
            else:
                scale = min((px_w - 2) / im.width, (px_h - 2) / im.height)
                tw = max(1, int(round(im.width * scale)))
                th = max(1, int(round(im.height * scale)))
            resized = im.resize((tw, th), Image.Resampling.LANCZOS)
            ox = (px_w - tw) // 2
            oy = (px_h - th) // 2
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
    return lines, src_size


_META_VER_CACHE: dict[tuple[str, float], str] = {}


def meta_bake_version(g_slug: str, stem: str) -> str:
    mp = CACHE_DIR / "meta" / g_slug / f"{stem}.json"
    try:
        mt = mp.stat().st_mtime
    except OSError:
        return ""
    key = (str(mp), mt)
    ver = _META_VER_CACHE.get(key)
    if ver is None:
        try:
            ver = str(json.loads(mp.read_text()).get("bake_version") or "")
        except Exception:
            ver = ""
        _META_VER_CACHE[key] = ver
    return ver


def scan_state() -> dict:
    """Scan assets/cars, bake_cache, blender worker processes, and QA/Jev reports."""
    # Check live Blender processes via ps first so we know if a live bake is active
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
    target_version: str | None = None
    run_state_path = CACHE_DIR / "run_state.json"
    if run_state_path.is_file():
        try:
            rs = json.loads(run_state_path.read_text())
            is_live = not rs.get("done") and (
                blender_procs or (time.time() - float(rs.get("started_at", 0.0))) < 20.0
            )
            if is_live:
                if rs.get("force"):
                    force_since = float(rs.get("started_at", 0.0)) - 0.5
                elif rs.get("bake_version"):
                    target_version = str(rs["bake_version"])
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
                if target_version is not None and meta_bake_version(g_slug, p.stem) != target_version:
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
                elif target_version is not None:
                    if meta_bake_version(item["game"], op.stem) != target_version:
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
    use_kitty: bool = False,
    true_scale: bool = True,
) -> tuple[str, int, tuple[pathlib.Path, float, int, float, int, int, int, int] | None]:
    w = max(86, min(term_w, 164))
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

    # Split main area into LEFT (Studio Car Preview) and RIGHT (5-Game Progress + Workers + Feed)
    left_w = min(88, max(54, int(w * 0.58)))
    right_w = (w - 3) - left_w

    # Left column: Native Kitty Retina PNG or TrueColor Half-Block Preview!
    left_lines: list[str] = []
    mode_tag = f"{green}LIVE FOLLOW{RESET}" if mode_follow else f"{gold}SHOWROOM #{browse_idx + 1}/{max(len(filtered), 1)}{RESET}"
    scale_tag = f"{gold}1:1 SCALE (7m BAY){RESET}" if true_scale else f"{muted}FIT{RESET}"
    gfx_tag = f"{cyan}RETINA PNG{RESET}" if use_kitty else f"{muted}HALF-BLOCK{RESET}"
    left_lines.append(f" {BOLD}{cyan}STUDIO PREVIEW{RESET}  {mode_tag}  {muted}[{filter_label}]{RESET}  {scale_tag} · {gfx_tag}")

    preview_rows = max(12, min(22, term_h - 14))
    preview_cols = left_w - 2
    kitty_slot = None
    if sel is not None:
        sel_mtime, sel_game, sel_path, sel_bytes = sel
        meta = load_car_meta(sel_game, sel_path)
        g_short = next((g[1] for g in GAMES if g[0] == sel_game), sel_game)
        canvas_m = float(meta.get("canvas_m") or 0.0)
        if use_kitty:
            try:
                with Image.open(sel_path) as raw_probe:
                    src_w, src_h = raw_probe.size
            except Exception:
                src_w, src_h = (0, 0)
            for _ in range(preview_rows):
                left_lines.append("")
            # Row 1..6 = header+progress+dividers, Row 7 = preview title, Row 8.. = image cells
            kitty_slot = (sel_path, sel_mtime, sel_bytes, canvas_m, 8, 3, preview_cols, preview_rows)
        else:
            car_art, (src_w, src_h) = render_car_halfblocks(
                sel_path, preview_cols, preview_rows, canvas_m=canvas_m, true_scale=true_scale
            )
            for art_line in car_art:
                left_lines.append(" " + art_line)
        code_str = meta.get("code") or sel_path.stem.upper()
        len_m = meta.get("length_m", 0.0)
        wid_m = meta.get("width_m", 0.0)
        hl_n = len(meta.get("headlamps", []))
        tl_n = len(meta.get("taillamps", []))
        res_str = f"{src_w}×{src_h}" if src_w and src_h else "WebP"
        left_lines.append(
            f" {BOLD}{white}{code_str}{RESET}  {gold}[{g_short}]{RESET}  "
            f"{cyan}{sel_bytes / 1024.0:.1f} KB{RESET} {muted}WebP {res_str}{RESET}"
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
        f" {gold}[f]{RESET} Follow  "
        f"{gold}[←/→]{RESET} Browse  "
        f"{gold}[r]{RESET} Random  "
        f"{gold}[0-5]{RESET} Filter  "
        f"{gold}[s]{RESET} True Scale/Fit  "
        f"{gold}[g]{RESET} GFX  "
        f"{red}[q]{RESET} Quit"
    )
    lines.append(f"{border}│{RESET}{pad_ansi(footer, w - 2)}{border}│{RESET}")
    lines.append(f"{border}╰{'─' * (w - 2)}╯{RESET}")
    return "\n".join(lines), browse_idx, kitty_slot


def run_interactive(gfx_mode: str = "auto") -> None:
    fd = sys.stdin.fileno()
    old_settings = termios.tcgetattr(fd)
    started_at = time.time()
    rates: collections.deque[float] = collections.deque(maxlen=24)
    prev_done = None
    prev_time = started_at
    mode_follow = True
    true_scale = True
    filter_idx = 0
    browse_idx = 0
    tick = 0
    running = True
    use_kitty = supports_kitty_graphics(gfx_mode)
    uploaded_key: tuple | None = None
    last_tsize: tuple[int, int] | None = None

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

            tsize = shutil.get_terminal_size((128, 38))
            cur_tsize = (tsize.columns, tsize.lines)
            resized = last_tsize is not None and cur_tsize != last_tsize
            last_tsize = cur_tsize
            frame, browse_idx, kitty_slot = build_frame(
                state,
                rates,
                started_at,
                mode_follow,
                filter_idx,
                browse_idx,
                tsize.columns,
                tsize.lines,
                tick,
                use_kitty=use_kitty,
                true_scale=true_scale,
            )

            buf_out = ["\x1b[?2026h"]
            if resized:
                buf_out.append("\x1b[2J")
                uploaded_key = None
            buf_out.extend(["\x1b[H", frame, "\x1b[J"])
            if use_kitty and kitty_slot is not None:
                sel_path, sel_mtime, sel_bytes, canvas_m, prow, pcol, pcols, prows = kitty_slot
                cell_w, cell_h = get_terminal_cell_pixels()
                raw_w = max(320.0, pcols * cell_w)
                raw_h = max(160.0, prows * cell_h)
                # Cap width at 1440px while preserving EXACT terminal cell-box pixel aspect ratio (1:1 square pixels!)
                cap = min(1.0, 1440.0 / raw_w)
                out_w = max(320, int(round(raw_w * cap)))
                out_h = max(160, int(round(raw_h * cap)))
                key = (str(sel_path), sel_mtime, sel_bytes, out_w, out_h, true_scale)
                if key != uploaded_key:
                    png_bytes, _ = render_car_studio_png(
                        sel_path, out_w=out_w, out_h=out_h, canvas_m=canvas_m, true_scale=true_scale
                    )
                    buf_out.append(kitty_delete_image(1))
                    buf_out.append(kitty_transmit_png(png_bytes, 1))
                    uploaded_key = key
                buf_out.append(kitty_place_image(prow, pcol, pcols, prows, 1))
            elif uploaded_key is not None:
                buf_out.append(kitty_delete_image(1))
                uploaded_key = None
            buf_out.append("\x1b[?2026l")

            sys.stdout.write("".join(buf_out))
            sys.stdout.flush()
            tick += 1

            # Poll keyboard for 0.35s with instant response
            deadline = time.time() + 0.35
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
                elif ch in (b"s", b"S"):
                    true_scale = not true_scale
                    uploaded_key = None
                    break
                elif ch in (b"g", b"G"):
                    use_kitty = not use_kitty
                    uploaded_key = None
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
        sys.stdout.write(kitty_delete_image(1) + "\x1b[?25h\x1b[?1049l")
        sys.stdout.flush()


def main() -> None:
    parser = argparse.ArgumentParser(description="Motorsport TUI visualizer for Frankenrace car baking")
    parser.add_argument("--snapshot", action="store_true", help="Render one static frame and exit")
    parser.add_argument("--width", type=int, default=124, help="Snapshot width in columns")
    parser.add_argument("--height", type=int, default=36, help="Snapshot height in rows")
    parser.add_argument("--gfx", choices=["auto", "kitty", "halfblock"], default="auto", help="Preview graphics protocol")
    args = parser.parse_args()

    if args.snapshot or not sys.stdin.isatty():
        state = scan_state()
        rates = collections.deque([3.8, 4.2, 4.5, 4.1, 4.4], maxlen=24)
        frame, _, _ = build_frame(
            state, rates, time.time() - 120, True, 0, 0, args.width, args.height, 0, use_kitty=False
        )
        print(frame)
        return

    run_interactive(args.gfx)


if __name__ == "__main__":
    main()

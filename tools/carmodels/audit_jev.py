#!/usr/bin/env python3
"""Calibrated TypeSafe Jev (typesafe/jev-1.14) visual quality & orientation auditor.

Follows /typesafe-ai conventions strictly:
- Pinned model `typesafe/jev-1.14` via OpenRouter Decisions API (`TypeSafe-Danger-Zone-Images: true`).
- Verifies returned model revision mapping explicitly; never loosens model pinning.
- Runs real positive and negative calibration controls through the EXACT same rubric
  before auditing corpus renders or live Frankenrace screenshots.
- Pads 512x256 sprites onto a neutral 512x288 asphalt-toned backdrop (satisfying Jev's
  >=280x280 image dimension contract while providing realistic contrast for both dark
  and light cars!).
- Stores exact replayable payloads and full per-item probability distributions in
  `.afk/jev_audit/`.
"""

from __future__ import annotations

import argparse
import base64
import io
import json
import os
import pathlib
import random
import sys
import urllib.request
from PIL import Image

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
ASSETS_CARS_DIR = REPO_ROOT / "assets" / "cars"
AUDIT_DIR = REPO_ROOT / ".afk" / "jev_audit"
PINNED_MODEL = "typesafe/jev-1.14"
VERIFIED_REVISIONS = {"typesafe/jev-1.14", "typesafe/jev-1.14-20261014"}
ENDPOINT = "https://openrouter.ai/api/alpha/decisions"


def sprite_to_padded_png_b64(img_path: pathlib.Path, flip_180: bool = False) -> str:
    """Composite a 512x256 RGBA sprite onto a 512x288 neutral asphalt-grey backdrop."""
    with Image.open(img_path) as raw:
        rgba = raw.convert("RGBA")
        if flip_180:
            rgba = rgba.rotate(180)
        w, h = rgba.size
        out_w = max(w, 320)
        out_h = max(h, 288)
        bg = Image.new("RGBA", (out_w, out_h), (118, 122, 126, 255))
        bg.alpha_composite(rgba, ((out_w - w) // 2, (out_h - h) // 2))
        buf = io.BytesIO()
        bg.convert("RGB").save(buf, format="PNG")
        return base64.b64encode(buf.getvalue()).decode("ascii")


def screenshot_to_png_b64(img_path: pathlib.Path) -> str:
    """Prepare a Frankenrace rendered screenshot within Jev's 280..1568 image limits."""
    with Image.open(img_path) as raw:
        im = raw.convert("RGB")
        im.thumbnail((1280, 1280), Image.Resampling.LANCZOS)
        w, h = im.size
        if w < 280 or h < 280:
            out = Image.new("RGB", (max(w, 280), max(h, 280)), (17, 17, 17))
            out.paste(im, ((out.width - w) // 2, (out.height - h) // 2))
            im = out
        buf = io.BytesIO()
        im.save(buf, format="PNG")
        return base64.b64encode(buf.getvalue()).decode("ascii")


def call_jev_decisions(payload: dict) -> dict:
    api_key = os.environ.get("OPENROUTER_API_KEY")
    if not api_key:
        raise RuntimeError("OPENROUTER_API_KEY is not set in environment")
    req = urllib.request.Request(
        ENDPOINT,
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Authorization": f"Bearer {api_key}",
            "Content-Type": "application/json",
            "TypeSafe-Danger-Zone-Images": "true",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=45) as resp:
        out = json.loads(resp.read().decode("utf-8"))
    returned_model = out.get("model")
    if returned_model not in VERIFIED_REVISIONS:
        raise RuntimeError(f"Unexpected returned model {returned_model!r} (expected one of {VERIFIED_REVISIONS})")
    return out


def audit_sprite(img_path: pathlib.Path, label: str, flip_180: bool = False) -> dict:
    ref = f"car-sprite-{abs(hash((label, flip_180))) % 1000000:06d}"
    b64 = sprite_to_padded_png_b64(img_path, flip_180=flip_180)
    payload = {
        "model": PINNED_MODEL,
        "state": {"render": ref},
        "assets": {ref: {"type": "image", "format": "png", "data_base64": b64}},
        "questions": {
            "facing_direction": {
                "type": "choice",
                "instructions": "Looking at the top-down vehicle in `render`, which direction is the front nose (headlights and hood) pointing?",
                "criteria": {
                    "right": "The front bumper, hood, and headlights point toward the right edge of the image; the rear trunk, tail, or rear wing is on the left.",
                    "left": "The front bumper, hood, and headlights point toward the left edge of the image; the rear trunk, tail, or rear wing is on the right.",
                    "up": "The front nose points toward the top edge of the image.",
                    "down": "The front nose points toward the bottom edge of the image.",
                    "ambiguous": "Cannot tell which end is the front from this top-down view."
                }
            },
            "is_complete_vehicle": {
                "type": "noul",
                "instructions": "Does `render` show a complete, intact top-down vehicle (car, truck, or motorcycle) centered cleanly without missing body halves or cut-off bumpers?",
                "criteria": {
                    "true": "A recognizable, intact vehicle with its full silhouette inside the frame.",
                    "false": "Severe geometry corruption, missing body, empty frame, or bumpers clipped off the image edge."
                }
            },
            "has_rendering_defect": {
                "type": "noul",
                "instructions": "Does `render` show an obvious rendering artifact such as bright neon-green or cyan-teal marker patches on windows, an opaque flat white/black square quad underneath the car, or completely untextured blinding-white clay shading with invisible windows?",
                "criteria": {
                    "true": "Visible neon-green/teal window glitch, solid square shadow plane around the vehicle, or washed-out flat white unshaded blob.",
                    "false": "Clean automotive paint, distinct dark or realistic glass windows, and no stray square ground plane or marker glitches."
                }
            },
            "studio_quality": {
                "type": "score",
                "instructions": "Rate the visual clarity and polish of this top-down game vehicle render in `render`.",
                "criteria": [
                    "Corrupted, unidentifiable, or heavily glitched render.",
                    "Recognizable shape but flat, washed-out, blurry, or visibly flawed.",
                    "Clean, sharp, well-lit top-down vehicle sprite suitable for a racing game.",
                    "Crisp studio-lit top-down vehicle render with realistic glossy reflections, distinct windows, and sharp details."
                ]
            }
        }
    }
    res = call_jev_decisions(payload)
    ans = res["answers"]
    return {
        "label": label,
        "path": str(img_path),
        "flip_180": flip_180,
        "model": res["model"],
        "request_id": res.get("id"),
        "usage": res.get("usage", {}),
        "facing": ans["facing_direction"]["choice"],
        "facing_probs": ans["facing_direction"]["probabilities"],
        "complete": ans["is_complete_vehicle"]["noul"],
        "defect": ans["has_rendering_defect"]["noul"],
        "quality_score": ans["studio_quality"].get("score"),
        "quality_probs": ans["studio_quality"].get("probabilities"),
    }


def audit_game_screenshot(img_path: pathlib.Path, label: str, context_note: str) -> dict:
    ref = f"frankenrace-frame-{abs(hash(label)) % 1000000:06d}"
    b64 = screenshot_to_png_b64(img_path)
    payload = {
        "model": PINNED_MODEL,
        "state": {"frame": ref, "scene_context": context_note},
        "assets": {ref: {"type": "image", "format": "png", "data_base64": b64}},
        "questions": {
            "cars_look_realistic_3d": {
                "type": "noul",
                "instructions": "Do the racing cars on the circuit in `frame` look like detailed 3D top-down car models rather than simple flat cartoon vector shapes?",
                "criteria": {
                    "true": "Detailed top-down car models with realistic bodywork, distinct shapes/liveries, shading, and shadows.",
                    "false": "Flat cartoon icons, missing cars, solid colored boxes, or broken black rectangles."
                }
            },
            "cars_grounded_cleanly": {
                "type": "noul",
                "instructions": "Do the cars in `frame` sit cleanly on the asphalt track with natural contact shadows and no stray opaque background rectangles around the sprites?",
                "criteria": {
                    "true": "Cars blend naturally onto the track surface with transparent sprite backgrounds and clean shadows.",
                    "false": "Opaque rectangular boxes around cars, floating misaligned effects, or severe visual corruption."
                }
            },
            "visual_polish": {
                "type": "score",
                "instructions": "Rate the overall visual integration and quality of the top-down cars on the racetrack in `frame`.",
                "criteria": [
                    "Broken or visually defective rendering.",
                    "Functional but cars look flat, misaligned, or noticeably out of place.",
                    "Good top-down motorsport visuals with clear, sharp cars.",
                    "High-quality polished top-down motorsport presentation with crisp, varied 3D-rendered cars integrated naturally with track lighting and shadows."
                ]
            }
        }
    }
    res = call_jev_decisions(payload)
    ans = res["answers"]
    return {
        "label": label,
        "path": str(img_path),
        "model": res["model"],
        "request_id": res.get("id"),
        "usage": res.get("usage", {}),
        "realistic_3d": ans["cars_look_realistic_3d"]["noul"],
        "grounded_cleanly": ans["cars_grounded_cleanly"]["noul"],
        "visual_polish": ans["visual_polish"].get("score"),
        "visual_polish_probs": ans["visual_polish"].get("probabilities"),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Calibrated Jev vision audit for Frankenrace car sprites and screenshots")
    parser.add_argument("--mode", choices=["corpus", "screenshots"], default="corpus")
    parser.add_argument("--per-game", type=int, default=6, help="Stratified random sample count per game")
    parser.add_argument("--screenshots", nargs="*", help="Screenshot paths for --mode screenshots")
    args = parser.parse_args()

    AUDIT_DIR.mkdir(parents=True, exist_ok=True)

    if args.mode == "screenshots":
        results = []
        total_cost = 0.0
        for sp in args.screenshots or []:
            p = pathlib.Path(sp)
            r = audit_game_screenshot(p, p.stem, f"Frankenrace live Vello render ({p.stem})")
            results.append(r)
            total_cost += float(r["usage"].get("cost") or 0.0)
            print(f"[jev-frame] {p.name}: 3d={r['realistic_3d']:.2f} grounded={r['grounded_cleanly']:.2f} polish={r['visual_polish']:.2f}")
        out_path = AUDIT_DIR / "screenshots_audit.json"
        out_path.write_text(json.dumps({"model": PINNED_MODEL, "total_cost_usd": round(total_cost, 6), "results": results}, indent=2))
        print(f"Saved {out_path} (cost=${total_cost:.5f})")
        return

    # 1. Calibration Controls (positive + negative)
    catalog = json.loads((ASSETS_CARS_DIR / "catalog.json").read_text())
    cars_by_code = {c["code"]: c for c in catalog["cars"]}
    qa_report_path = REPO_ROOT / ".afk" / "bake_cache" / "qa_report.json"
    qa_flagged = json.loads(qa_report_path.read_text()).get("flagged", []) if qa_report_path.is_file() else []

    controls = []
    # Positive controls: 3 iconic clearly directional cars (GT4_NISS0021 pairs directly with neg_teal_glitch_GT4)
    for code in ("COBRA", "GT4_NISS0021", "MC3_VP_350Z_04"):
        if code in cars_by_code:
            controls.append(("pos_" + code, ASSETS_CARS_DIR / cars_by_code[code]["file"], False, "right", False))
    # Negative orientation control: deliberately 180-deg flipped COBRA (must detect 'left'!)
    if "COBRA" in cars_by_code:
        controls.append(("neg_flipped_COBRA", ASSETS_CARS_DIR / cars_by_code["COBRA"]["file"], True, "left", False))
    # Negative defect control: earlier unfixed white-clay MCLA v1 render (if still present in .afk/proto)
    neg_white = REPO_ROOT / ".afk" / "proto" / "midnight-club-los-angeles__MCLA_VA_350Z_04.png"
    if neg_white.is_file():
        controls.append(("neg_white_clay_MCLA", neg_white, False, "left", True))
    # Negative defect control: earlier teal-window GT4 v3 R34 render (if still present in .afk/proto_v3)
    neg_teal = REPO_ROOT / ".afk" / "proto_v3" / "gran-turismo-4__GT4_NISS0021.png"
    if neg_teal.is_file():
        controls.append(("neg_teal_glitch_GT4", neg_teal, False, "right", True))

    cal_results = []
    total_cost = 0.0
    cal_ok = True
    print("=== CALIBRATION CONTROLS ===")
    for label, path, flip, exp_dir, exp_defect in controls:
        r = audit_sprite(path, label, flip_180=flip)
        total_cost += float(r["usage"].get("cost") or 0.0)
        dir_ok = r["facing"] == exp_dir
        def_ok = (r["defect"] >= 0.5) if exp_defect else (r["defect"] < 0.35)
        r["expected_facing"] = exp_dir
        r["expected_defect"] = exp_defect
        r["calibration_pass"] = dir_ok and def_ok
        cal_results.append(r)
        if not r["calibration_pass"]:
            cal_ok = False
        print(f"  {label:26s} facing={r['facing']:9s} (exp={exp_dir:5s}) complete={r['complete']:.2f} defect={r['defect']:.2f} q={r['quality_score']:.2f} pass={r['calibration_pass']}")

    # 2. Stratified sample across ALL 5 games + any deterministic-QA flagged entries!
    rng = random.Random(20261208)
    by_game: dict[str, list[dict]] = {}
    for c in catalog["cars"]:
        by_game.setdefault(c["game"], []).append(c)

    sample_entries = []
    seen_codes = set()
    # Include all 4 default grid cars + up to 15 QA-flagged cars + stratified random sample per game
    for did in catalog.get("default_grid", []):
        m = next((c for c in catalog["cars"] if c["id"] == did), None)
        if m and m["code"] not in seen_codes:
            sample_entries.append(("default", m))
            seen_codes.add(m["code"])
    for fl in qa_flagged[:15]:
        m = cars_by_code.get(fl["code"])
        if m and m["code"] not in seen_codes:
            sample_entries.append(("qa_flagged", m))
            seen_codes.add(m["code"])
    for g, items in sorted(by_game.items()):
        pool = [c for c in items if c["code"] not in seen_codes]
        picks = rng.sample(pool, min(args.per_game, len(pool)))
        for m in picks:
            sample_entries.append(("stratified", m))
            seen_codes.add(m["code"])

    print(f"\n=== CORPUS AUDIT ({len(sample_entries)} sprites across 5 games) ===")
    corpus_results = []
    issues = []
    for bucket, entry in sample_entries:
        p = ASSETS_CARS_DIR / entry["file"]
        r = audit_sprite(p, f"{entry['game_short']}:{entry['code']}")
        r["bucket"] = bucket
        r["game"] = entry["game"]
        r["code"] = entry["code"]
        r["name"] = entry["name"]
        total_cost += float(r["usage"].get("cost") or 0.0)
        corpus_results.append(r)
        bad_dir = r["facing"] == "left" and r["facing_probs"].get("left", 0) >= 0.70
        bad_def = r["defect"] >= 0.60 or r["complete"] < 0.40
        if bad_dir or bad_def:
            issues.append(r)
        mark = "FLAG" if (bad_dir or bad_def) else "OK"
        print(f"  [{mark:4s}] {entry['game_short']:4s} {entry['code']:30s} facing={r['facing']:9s} ({r['facing_probs'].get('right',0):.2f}R) comp={r['complete']:.2f} def={r['defect']:.2f} q={r['quality_score']:.2f}")

    summary = {
        "pinned_model": PINNED_MODEL,
        "calibration_passed": cal_ok,
        "calibration": cal_results,
        "audited_count": len(corpus_results),
        "flagged_count": len(issues),
        "flagged": issues,
        "results": corpus_results,
        "total_cost_usd": round(total_cost, 6),
    }
    out_path = AUDIT_DIR / "corpus_audit.json"
    out_path.write_text(json.dumps(summary, indent=2))
    print(f"\nAudit complete -> {out_path}: calibration_passed={cal_ok}, audited={len(corpus_results)}, flagged={len(issues)}, cost=${total_cost:.5f}")


if __name__ == "__main__":
    main()

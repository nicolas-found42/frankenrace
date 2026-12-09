"""Extract and test historical MLIT fuel-list screening candidates, offline."""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
EVIDENCE = REPO / "evidence/vehicle-sources/japan-mlit"
MAKERS = {
    "トヨタ自動車": ("Toyota", "トヨタ"),
    "日産自動車": ("Nissan", "日産"),
    "本田技研工業": ("Honda", "ホンダ"),
    "マツダ株式会社": ("Mazda", "マツダ"),
    "三菱自動車工業": ("Mitsubishi", "三菱"),
    "富士重工業": ("Subaru", "スバル"),
    "スズキ株式会社": ("Suzuki", "スズキ"),
    "ダイハツ工業": ("Daihatsu", "ダイハツ"),
    "いすゞ自動車": ("Isuzu", "いすゞ"),
}
BOOKS = {
    2004: "nenpilist0403.pdf", 2005: "nenpilist0503.pdf",
    2006: "nenpilist0603.pdf", 2007: "nenpilist0703.pdf",
}
URL = "https://www.mlit.go.jp/jidosha/nenpi/nenpilist/"
TYPE = r"[A-Z]{2,3}-[A-Z0-9]{3,12}"
ENGINE = r"[A-Z0-9][A-Z0-9-]{1,9}"
PAIR = re.compile(rf"(?P<type>{TYPE})\s+(?P<engine>{ENGINE})\s+(?P<litres>\d\.\d{{3}})", re.ASCII)
GEAR = r"(?:\d(?:AT|MT|AMT)|CVT)(?:\s*[x×]\s*\d)?"
MASS = r"(?P<mass>\d{3,4}(?:\s*[~〜・]\s*\d{3,4})*)"
EARLY = re.compile(rf"\s*(?P<gear>{GEAR})(?:\s*\([^)]*\))?\s+\d{{1,2}}\.\d\s+\d{{2,3}}(?:\.\d)?\s+{MASS}(?=\s|$)")
LATE = re.compile(rf"\s*(?P<gear>{GEAR})(?:\s*\([^)]*\))?\s+{MASS}\s+\d{{1,2}}\.\d(?=\s|$)")
NONPROD = re.compile(r"\b(?:race|racing|prototype|concept|JGTC|super gt|wrc|racecar|rally|D1GP|cup car|pacecar)\b", re.IGNORECASE)
MARKET = re.compile(r"\b(?:U\.?S\.?|USA|UK|European|Europe|Euro(?:pe)?[ -]spec|Australia|American)(?:\b|[ )])", re.IGNORECASE)
CODE = re.compile(r"\(([A-Z]{0,6}[0-9]{1,4}[A-Z0-9-]*)\)")
YEAR_LABEL = re.compile(r"\s+[’'`]\d{2}\s*$")


def load(path):
    return json.loads(path.read_text())


def normalized(text):
    return unicodedata.normalize("NFKC", text)


def model_key(text):
    return "".join(char for char in normalized(text).casefold() if char.isalnum())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def parse_pdf(path, release):
    # This conservative pass reads horizontal, single-line typed cells. Some
    # earlier editions split type/gear cells across two physical lines. Those
    # cells remain unexamined and do not make an absent match conclusive.
    source = subprocess.check_output(["pdftotext", "-layout", str(path), "-"]).decode()
    breaker = re.compile(r"ガソリン(?:乗用|貨物)|ディーゼル(?:乗用|貨物)|LPガス乗用")
    make = None
    section = None
    counters = Counter()
    rows = []
    for page, text in enumerate(source.split("\f"), 1):
        text = normalized(text)
        top = "\n".join(text.splitlines()[:16])
        headings = breaker.findall(top)
        if headings:
            section = headings[0]
        known = [value[0] for key, value in MAKERS.items() if key in top]
        if "当該自動車の製造又は輸入" in top or known:
            make = known[0] if len(known) == 1 else None
        if section != "ガソリン乗用" or not make:
            continue
        last_model = None
        lines = text.splitlines()
        for i, line in enumerate(lines):
            found = PAIR.search(line)
            if not found:
                continue
            counters["type_engine_displacement_lines"] += 1
            family = line[:found.start()].strip()
            if family:
                last_model = family
            tail = line[found.end():]
            rule = EARLY if release <= 2005 else LATE
            mass = rule.match(tail)
            if not mass and i and not PAIR.search(lines[i - 1]):
                # Older tables vertically center the type and engine one
                # line below the gearbox label. Require the preceding gear
                # token to occupy the zone after the displacement column.
                preceding = lines[i - 1][found.end():]
                gear = re.match(rf"\s*(?P<gear>{GEAR})(?:\s|$)", preceding)
                if gear and not re.match(rf"\s*{GEAR}(?:\s|$)", tail):
                    tail = gear["gear"] + " " + tail
                    mass = rule.match(tail)
                    if mass:
                        counters["wrapped_gear_qualified_rows"] += 1
            if not mass and re.fullmatch(rf"\s*{GEAR}\s*", tail) and i + 1 < len(lines):
                # A wrapped lockup qualifier and its numbers can occupy the
                # next line. Require an incomplete gear cell and an explicit
                # qualifier, so this cannot pick a separate typed record.
                next_line = lines[i + 1]
                continuation = next_line[found.end():]
                if not PAIR.search(next_line) and re.match(r"\s*\([^)]*(?:LTC|E)[^)]*\)", continuation):
                    tail += continuation
                    mass = rule.match(tail)
                    if mass:
                        counters["wrapped_gear_qualified_rows"] += 1
            if not mass:
                counters["missing_line_aligned_mass"] += 1
                continue
            values = list(map(int, re.findall(r"\d+", mass["mass"])))
            if not all(550 <= value <= 3500 for value in values) or values != sorted(values):
                counters["implausible_mass"] += 1
                continue
            engine = found["engine"]
            drive = re.search(r"(?:^|\s)([FAR])(?:\s|$)", tail[mass.end():])
            rows.append({
                "release": release, "url": URL + path.name + f"#page={page}", "page": page, "make": make,
                "model_inline": family or None, "model_carried_for_triage": last_model,
                "type": found["type"], "platform": found["type"].split("-", 1)[1],
                "engine": engine, "litres": float(found["litres"]), "gearbox": mass["gear"].replace(" ", ""),
                "mass_text": mass["mass"], "mass_values_kg": values,
                "mass_is_scalar": len(values) == 1,
                "drive_if_inline": drive[1] if drive else None,
            })
    return rows, counters


def catalogue_controls(carmodels):
    sys.path.insert(0, str(carmodels / "tools"))
    from gt4_specdb import car_specs

    specdb = carmodels / "games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560"
    specs = car_specs(specdb, "japanese")
    catalogue = load(REPO / "assets/cars/catalog.json")["cars"]
    native = load(REPO / "assets/gt_stock.json")
    authored = load(REPO / "assets/vehicle_specs.json")
    makes = dict(MAKERS.values())
    controls = {}
    for car in catalogue:
        if car["game"] != "gran-turismo-4":
            continue
        make = car["name"].split(" ")[0]
        if make not in makes:
            continue
        row = specs[car["code"].removeprefix("GT4_").lower()]
        name = row.get("name") or ""
        id_ = car["id"]
        published = authored.get(id_, {})
        note = (published.get("evidence") or {}).get("identity_note", "")
        codes = sorted(set(CODE.findall(car["name"]) + CODE.findall(name)))
        model_label = YEAR_LABEL.sub("", name.removeprefix(makes[make] + " ").strip())
        controls[id_] = {
            "name": car["name"], "japanese_game_name": name, "native_label": row["label"],
            "model_key": model_key(model_label.split("(")[0].strip()),
            "make": make, "year": int(car["year"]), "platforms": codes,
            "non_stock": bool(NONPROD.search(car["name"])) or bool(
                re.search(r"(?:race|racing|concept|proto|_wrc|_lm_)", row["label"])
            ),
            "market_conflict": bool(MARKET.search(car["name"] + " " + published.get("variant", "") + " " + note))
            or bool(re.search(r"_(?:eu|us|au)_", row["label"])),
            "authored_mass": published.get("mass_kg"),
            "donor_mass": native.get(id_, {}).get("mass_kg"),
            "donor_gear_count": native.get(id_, {}).get("gear_count"),
            "donor_drive": native.get(id_, {}).get("front_drive_fraction"),
        }
    return controls


def test(controls, rows):
    code_index = defaultdict(list)
    family_index = defaultdict(list)
    for row in rows:
        code_index[row["make"], row["platform"]].append(row)
        # A carried name is used only to count leads; bounded inline names
        # are safer, but a generic Japanese retail family still spans grades.
        label = row["model_carried_for_triage"]
        if label:
            for word in re.split(r"[、,]", label):
                if len(key := model_key(word)) >= 2:
                    family_index[row["make"], key].append(row)
    results = {}
    for id_, car in controls.items():
        codes = [r for code in car["platforms"] for r in code_index[car["make"], code]]
        near = [r for r in codes if r["release"] - 1 == car["year"]]
        families = [
            name for make, name in family_index
            if make == car["make"] and car["model_key"].startswith(name)
        ]
        best = max(families, key=len, default=None)
        family_same_year = [r for r in family_index.get((car["make"], best), [])
                            if r["release"] - 1 == car["year"]]
        if not (codes or family_same_year):
            continue
        scope = not (car["non_stock"] or car["market_conflict"])
        masses = sorted({mass for row in near for mass in row["mass_values_kg"]})
        results[id_] = {
            **car, "domestic_production_scope": scope, "chassis_rows_all_editions": len(codes),
            "family_name_key_for_triage": best, "family_rows_calendar_window": len(family_same_year),
            "code_rows_calendar_window": near, "code_calendar_mass_values_and_range_endpoints": masses,
            "unanimous_scalar": masses[0] if len(masses) == 1 and all(r["mass_is_scalar"] for r in near) else None,
        }
    return results



def retain_candidates(controls, rows):
    codes = {(car["make"], code) for car in controls.values() for code in car["platforms"]}
    names = defaultdict(set)
    for car in controls.values():
        names[car["make"]].add(car["model_key"])
    result = []
    for row in rows:
        name_keys = {
            model_key(word)
            for word in re.split(r"[、,]", row["model_carried_for_triage"] or "")
        }
        shared_code = (row["make"], row["platform"]) in codes
        possible_name = any(
            native.startswith(label)
            for label in name_keys if len(label) >= 2
            for native in names[row["make"]]
        )
        if shared_code or possible_name:
            result.append(row)
    return result


def refresh(pdf_dir, carmodels):
    rows, pins = [], {}
    for release, filename in BOOKS.items():
        pdf = pdf_dir / filename
        parsed, counts = parse_pdf(pdf, release)
        rows.extend(parsed)
        pins[release] = {
            "url": URL + filename, "sha256": sha(pdf.read_bytes()), "rows": len(parsed), **counts,
        }
    controls = catalogue_controls(carmodels)
    candidates = retain_candidates(controls, rows)
    if test(controls, rows) != test(controls, candidates):
        raise ValueError("Compact projection loses source-candidate decisions")
    native_dir = carmodels / "games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560"
    return {
        "schema": 1,
        "files": pins,
        "local_inputs_sha256": {
            str(path.relative_to(REPO)): sha(path.read_bytes())
            for path in (
                REPO / "assets/cars/catalog.json", REPO / "assets/vehicle_specs.json", REPO / "assets/gt_stock.json",
            )
        },
        "native_identity_sha256": {
            name: sha((native_dir / name).read_bytes())
            for name in ("japanese_StrDB.sdb", "CAR_NAME_japanese.dbt", "CAR_NAME_japanese.idi")
        },
        "catalogue_controls": controls,
        "candidate_source_rows": candidates,
    }


def summarize(controls, results, projection):
    code_date = [r for r in results.values() if r["domestic_production_scope"] and r["code_rows_calendar_window"]]
    row_with_specific_gear = [
        (r, row) for r in code_date for row in r["code_rows_calendar_window"]
        if row["gearbox"][0].isdigit() and int(row["gearbox"][0]) == r["donor_gear_count"]
    ]
    return {
        "files": projection["files"],
        "parsed_source_rows": sum(row["rows"] for row in projection["files"].values()),
        "compact_candidate_source_rows": len(projection["candidate_source_rows"]),
        "gt4_japanese_make_roster": len(controls),
        "gt4_scope_no_explicit_export_or_race": sum(
            not (v["market_conflict"] or v["non_stock"]) for v in controls.values()
        ),
        "source_exact_make_platform_any_snapshot_in_scope": sum(
            bool(v["chassis_rows_all_editions"]) and v["domestic_production_scope"] for v in results.values()
        ),
        "source_exact_make_platform_calendar_window_in_scope": len(code_date),
        "source_name_prefix_calendar_window_triage_in_scope": sum(
            bool(v["family_rows_calendar_window"]) and v["domestic_production_scope"] for v in results.values()
        ),
        "exact_platform_window_all_parsed_rows_single_identical_mass": sum(
            v["unanimous_scalar"] is not None for v in code_date
        ),
        "exact_platform_window_unanimous_mass_authored_missing": sum(
            v["unanimous_scalar"] is not None and v["authored_mass"] is None for v in code_date
        ),
        "exact_platform_window_unanimous_mass_donor_missing": sum(
            v["unanimous_scalar"] is not None and v["donor_mass"] is None for v in code_date
        ),
        "exact_platform_window_source_rows_matching_donor_gear_count": len(row_with_specific_gear),
        "exact_platform_window_matching_gears_mass_row_groups": {
            r["name"]: sorted({row["mass_text"] for owner, row in row_with_specific_gear if owner is r})
            for r in code_date
        },
    }


def encode(value):
    return json.dumps(value, indent=2, ensure_ascii=False, sort_keys=True) + "\n"


def save_bounded_projection(path, projection):
    # One record per line keeps the audit fixture compact and human-reviewable.
    value = dict(projection)
    controls = value.pop("catalogue_controls")
    rows = value.pop("candidate_source_rows")
    header = encode(value).removesuffix("\n}\n")
    control_values = [
        "    " + json.dumps(key) + ": " + json.dumps(row, ensure_ascii=False, separators=(",", ":"))
        for key, row in sorted(controls.items())
    ]
    source_values = ["    " + json.dumps(row, ensure_ascii=False, separators=(",", ":")) for row in rows]
    path.write_text(
        header + ',\n  "catalogue_controls": {\n' + ",\n".join(control_values)
        + '\n  },\n  "candidate_source_rows": [\n'
        + ",\n".join(source_values) + "\n  ]\n}\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=REPO.parent / "carmodels")
    parser.add_argument("--refresh-from-dir", type=Path, help="Directory containing the four named official PDFs")
    parser.add_argument("--projection", type=Path, default=EVIDENCE / "projection.json")
    parser.add_argument("--output", type=Path, default=EVIDENCE)
    parser.add_argument("--check", action="store_true", help="Verify derived traces against saved evidence")
    args = parser.parse_args()
    if args.refresh_from_dir:
        projection = refresh(args.refresh_from_dir, args.carmodels)
        save_bounded_projection(args.projection, projection)
    else:
        projection = load(args.projection)
    controls = projection["catalogue_controls"]
    results = test(controls, projection["candidate_source_rows"])
    summary = summarize(controls, results, projection)
    args.output.mkdir(parents=True, exist_ok=True)
    for filename, data in (("benchmark.json", summary), ("candidates.json", results)):
        target = args.output / filename
        if args.check:
            if target.read_text() != encode(data):
                raise ValueError(f"Saved {filename} differs from reproducible output")
        else:
            target.write_text(encode(data))
    print(encode(summary))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Bounded Japanese-market Toyota U-Car pilot. Offline comparison requires only the receipt."""

import argparse
import hashlib
import json
import re
import subprocess
import time
import unicodedata
from collections import Counter
from difflib import SequenceMatcher
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = ROOT / "evidence/vehicle-sources/japan-grades"
BASE = "https://toyota.jp"
MAKES = {"HONDA": ("HOND", "H"), "MAZDA": ("MAZD", "A"), "NISSAN": ("NISS", "N")}
FAMILY_PATH = re.compile(r"/ucar/catalog/brand-([A-Z]+)/car-([A-Z0-9_-]+)/")
GRADE_PATH = re.compile(FAMILY_PATH.pattern + r"(\d{6})/(\d+)/")
MONTH = re.compile(r"(\d{4})年(?:\([^)]*\))?\s*(\d{1,2})月")
MARKET_OR_RACE = re.compile(
    r"\b(?:concept|prototype|race car|touring car|pacecar|JGTC|GT500|rally|Le Mans|SCCA|"
    r"north america|europe|US|EU|UK|prize car|super touring|gran turismo|limited edition gran turismo)\b",
    re.IGNORECASE,
)
# Orthography and marketed family aliases only. No asset-to-grade mappings.
TERM_ALIASES = {
    "スピリット": "spirit",
    "タイプ": "type",
    "スペック": "spec",
    "バージョン": "version",
    "プレミアム": "premium",
    "リミテッド": "limited",
    "エディション": "edition",
    "クーペ": "coupe",
    "セダン": "sedan",
    "ロードスター": "roadster",
    "ターボ": "turbo",
    "ツインターボ": "twinturbo",
    "ユーノス": "eunos",
    "アンフィニ": "efini",
    "サバンナ": "savanna",
    "フルタイム": "",
    "ミッドシップ": "midship",
    "オートマチック": "at",
    "マニュアル": "mt",
    "後期": "late",
    "前期": "early",
    "周年": "anniversary",
    "スポーツ": "sport",
    "スペシャル": "special",
}
FAMILY_ALIASES = {
    "roadster": ("mx5", "miata"),
    "eunosroadster": ("mx5", "miata"),
    "efinirx7": ("rx7",),
    "savannarx7": ("rx7",),
    "crxdelsol": ("delsol",),
}
FIELDS = {
    "型式": "type_code",
    "全長×全幅×全高": "dimensions_mm",
    "ホイールベース": "wheelbase_mm",
    "トレッド前/後": "track_mm",
    "車両重量": "mass_kg",
    "エンジン型式": "engine_code",
    "最高出力": "power_label",
    "最大トルク": "torque_label",
    "駆動方式": "drive_label",
    "トランスミッション": "gearbox_label",
    "最終減速比": "final_drive",
    "後退": "reverse_ratio",
}
REQUEST_CAP = 56
MIN_WAIT = 1.0


def nfkc(text):
    return unicodedata.normalize("NFKC", text)


@lru_cache(maxsize=8192)
def folded(text):
    text = nfkc(text).casefold().replace("é", "e")
    for token in sorted(TERM_ALIASES, key=len, reverse=True):
        text = text.replace(token, TERM_ALIASES[token])
    return re.sub(r"[^\w]", "", text)


def read(path):
    return json.loads(path.read_text())


def receipt_text(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, indent=2) + "\n"


def emit(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(receipt_text(data), encoding="utf-8")


def emit_projection(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [
        f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(',', ':'))}"
        for key, value in sorted(data.items())
    ]
    path.write_text("{\n" + ",\n".join(rows) + "\n}\n")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def source_rows():
    cars = read(ROOT / "assets/cars/catalog.json")["cars"]
    donor = read(ROOT / "assets/gt_stock.json")
    specs = read(ROOT / "assets/vehicle_specs.json")
    rows = {}
    excluded = Counter()
    for car in cars:
        code = car["code"]
        make = next(
            (
                maker
                for maker, (gt4, gt1) in MAKES.items()
                if code.startswith((f"GT4_{gt4}", f"GT_SIMULATION__{gt1}"))
            ),
            None,
        )
        if make is None:
            continue
        catalog_name = car["name"]
        if (
            catalog_name.startswith(("_", "ACURA"))
            or MARKET_OR_RACE.search(catalog_name)
            or code.startswith("GT_SIMULATION__")
            and code.endswith("R")
        ):
            excluded[make] += 1
            continue
        words = re.sub(rf"^(?:{make}\s+)+", "", catalog_name, flags=re.IGNORECASE)
        year = car.get("year") or (
            re.search(r"['’](\d\d)\b", words).group(1)
            if re.search(r"['’](\d\d)\b", words)
            else ""
        )
        if len(str(year)) == 2:
            year = str((1900 if int(year) > 50 else 2000) + int(year))
        chassis = [
            candidate.upper()
            for candidate in re.findall(
                r"\b[A-Za-z]{1,4}\d{1,3}[A-Za-z]?\b",
                " ".join(re.findall(r"\(([^()]*)\)", words)),
            )
            if not re.fullmatch(r"[2456](?:WD|MT|AT)", candidate, re.IGNORECASE)
        ]
        body = re.sub(r"\([^()]*\)|['’]\d\d\b", " ", words)
        if re.search(
            r"\b(?:FD|FC|NA|NB|NC|EK|EP|EG)\b",
            " ".join(re.findall(r"\(([^()]*)\)", words)),
            re.IGNORECASE,
        ):
            chassis += re.findall(
                r"\b(?:FD|FC|NA|NB|NC|EK|EP|EG)\b",
                " ".join(re.findall(r"\(([^()]*)\)", words)),
                re.IGNORECASE,
            )
        lead = re.match(r"^([Rr][23]\d)\s*(?=skyline)", body, flags=re.IGNORECASE)
        if lead:
            chassis.append(lead[1].upper())
            body = body[lead.end() :]
        stock = donor.get(car["id"], {})
        drive = stock.get("front_drive_fraction")
        drive = (
            "ff"
            if drive == 1
            else "rwd"
            if drive == 0
            else "4wd"
            if drive is not None
            else None
        )
        rows[car["id"]] = {
            "make": make,
            "name": catalog_name,
            "body": body,
            "year": int(year) if str(year).isdigit() else None,
            "chassis": sorted({g.upper() for g in chassis}),
            "drive": drive,
            "gear_count": stock.get("gear_count"),
            "cvt": "cvt" in specs.get(car["id"], {}) or "cvt" in stock or "cvt" in catalog_name.lower(),
        }
    return rows, excluded


def cache_name(url):
    return digest(url.encode())[:24] + ".html"


class Fetch:
    def __init__(self, folder):
        self.folder = folder
        folder.mkdir(parents=True, exist_ok=True)
        self.fetched = 0
        self.last = 0.0
        self.pins = {}

    def get(self, path):
        # Restrict refresh to original static, public catalog links and fixed host.
        if not (
            FAMILY_PATH.fullmatch(path)
            or GRADE_PATH.fullmatch(path)
            or path in {f"/ucar/catalog/brand-{make}/" for make in MAKES}
        ):
            raise ValueError(f"Unexpected catalog path: {path}")
        url = BASE + path
        cached = self.folder / cache_name(url)
        if not cached.exists():
            if self.fetched >= REQUEST_CAP:
                raise ValueError("Pilot request cap reached")
            time.sleep(max(0.0, MIN_WAIT - (time.monotonic() - self.last)))
            self.fetched += 1
            self.last = time.monotonic()
            response = subprocess.run(
                [
                    "curl",
                    "--disable",
                    "--max-time",
                    "30",
                    "--max-filesize",
                    "12000000",
                    "--silent",
                    "--show-error",
                    "--fail",
                    url,
                ],
                capture_output=True,
                check=True,
            )
            cached.write_bytes(response.stdout)
        raw = cached.read_bytes()
        self.pins[path] = digest(raw)
        from bs4 import BeautifulSoup

        return BeautifulSoup(raw, "lxml")


def family_options(row, family_paths):
    market_key = folded(row["body"])
    options = {}
    for path in family_paths:
        entry = FAMILY_PATH.fullmatch(path)
        if not entry or entry[1] != row["make"]:
            continue
        slug = folded(entry[2]).replace("_", "")
        for name in (slug, *FAMILY_ALIASES.get(slug, ())):
            if market_key.startswith(name):
                options[path] = (name, len(name))
                break
    top = max((score for _, score in options.values()), default=0)
    return {path: prefix for path, (prefix, score) in options.items() if score == top}


def edition_rows(soup, family_path):
    rows = {}
    for article in soup.select("div.box-information__container"):
        period = article.select_one(".box-information-feature__title")
        if not period:
            continue
        months = [
            int(y) * 100 + int(m)
            for y, m in MONTH.findall(nfkc(period.get_text(" ", strip=True)))
        ]
        for tr in article.select("table.grade-info-table tbody tr"):
            cells = tr.find_all("td", recursive=False)
            link = cells[0].find("a", href=True) if len(cells) == 10 else None
            match = GRADE_PATH.fullmatch(link["href"]) if link else None
            if not match or not link["href"].startswith(family_path) or not months:
                continue
            key = link["href"]
            row = {
                "grade": link.get_text(" ", strip=True),
                "type": cells[1].get_text(" ", strip=True),
                "doors": cells[3].get_text(" ", strip=True),
                "gear": cells[4].get_text(" ", strip=True),
                "drive": cells[5].get_text(" ", strip=True),
                "seats": cells[6].get_text(" ", strip=True),
                "edition": int(match[3]),
                "start": months[0],
                "end": months[1] if len(months) > 1 else None,
            }
            if key in rows and rows[key] != row:
                raise ValueError(f"Conflicting representations of {key}")
            rows[key] = row
    if not rows:
        raise ValueError(f"No grade tables in {family_path}")
    return rows


def choose_family(paths, roster, cap):
    tally = Counter()
    for row in roster.values():
        tally.update(family_options(row, paths).keys())
    return {
        path
        for make in MAKES
        for path, _ in sorted(
            (
                (path, count)
                for path, count in tally.items()
                if FAMILY_PATH.fullmatch(path)[1] == make
            ),
            key=lambda item: (-item[1], item[0]),
        )[:cap]
    }


def drive_kind(text):
    drive = folded(text)
    if "4wd" in drive:
        return "4wd"
    if drive in {"fr", "rr", "midship", "mr"}:
        return "rwd"
    return drive if drive == "ff" else None


def grade_key(name, family):
    label = folded(name)
    return label.removeprefix(family)


def body_checked_grade(query, doors):
    for prefix, allowed in (("sedan", {"4", "5"}), ("coupe", {"2", "3"})):
        if query.startswith(prefix) and doors in allowed:
            return query[len(prefix) :]
    return query


@lru_cache(maxsize=8192)
def grade_similarity(query, name):
    return SequenceMatcher(None, query, name, autojunk=False).ratio()


def decide(row, paths, editions):
    family_opts = family_options(row, paths)
    queried = {
        family: prefix for family, prefix in family_opts.items() if family in editions
    }
    if not family_opts:
        return {"reason": "unlisted_family_alias"}
    if not queried:
        return {"reason": "family_outside_pilot_budget"}
    raw = []
    target = folded(row["body"])
    for family, prefix in queried.items():
        for path, grade in editions[family].items():
            query_grade = body_checked_grade(target[len(prefix) :], grade["doors"])
            name = grade_key(grade["grade"], prefix)
            score = grade_similarity(query_grade, name)
            raw.append((score, path, grade, query_grade, name))
    raw.sort(key=lambda item: (-item[0], item[1]))
    result = {
        "name_only": raw[0][1],
        "name_similarity": round(raw[0][0], 6),
        "candidates": len(raw),
    }
    choices = raw
    rules = [
        (
            "generation_or_edition",
            lambda x: (
                row["year"] is not None
                and x[2]["start"] // 100 <= row["year"]
                and (x[2]["end"] is None or row["year"] <= x[2]["end"] // 100)
                and all(token in x[2]["type"].upper() for token in row["chassis"])
            ),
        ),
        ("exact_grade", lambda x: x[3] == x[4] and bool(x[4])),
        (
            "stock_drive",
            lambda x: (
                row["drive"] is not None and drive_kind(x[2]["drive"]) == row["drive"]
            ),
        ),
        (
            "stock_gear",
            lambda x: (
                "cvt" in folded(x[2]["gear"])
                if row["cvt"]
                else (
                    re.match(r"^(\d+)(?:mt|at|dct|amt)$", folded(x[2]["gear"]))
                    is not None
                    and int(re.match(r"^\d+", folded(x[2]["gear"]))[0])
                    == row["gear_count"]
                )
            ),
        ),
    ]
    survivors = {}
    for name, keep in rules:
        choices = [entry for entry in choices if keep(entry)]
        survivors[name] = len(choices)
        if not choices:
            result.update(reason=name, stages=survivors)
            return result
    result["stages"] = survivors
    result["surviving_ids"] = [entry[1] for entry in choices]
    if len(choices) != 1:
        result["reason"] = "more_than_one_grade_or_edition"
    else:
        result["strict"] = choices[0][1]
    return result


def detail_fields(soup):
    fields = {}
    for dt in soup.select("dt"):
        dd = dt.find_next_sibling("dd")
        label = nfkc(dt.get_text(" ", strip=True)).split("※")[0].strip()
        if dd and label in FIELDS:
            fields[FIELDS[label]] = nfkc(dd.get_text(" ", strip=True))
    for item in soup.select("li.box-property__item"):
        label, field = (
            item.select_one(".box-property__label"),
            item.select_one(".box-property__text"),
        )
        if label and field:
            key = nfkc(label.get_text(" ", strip=True)).split("※")[0].strip()
            if key in FIELDS:
                fields[FIELDS[key]] = nfkc(field.get_text(" ", strip=True))
    if not {"type_code", "mass_kg", "power_label"} <= fields.keys():
        raise ValueError("Missing grade identity and physics fields")
    return fields


def project(evidence, cache, cap, grade_cap):
    if not (1 <= cap <= 9 and 0 <= grade_cap <= 20):
        raise ValueError(
            "Pilot budgets are limited to nine families per marque and 20 detailed grades"
        )
    roster, excluded = source_rows()
    fetch = Fetch(cache)
    paths = {}
    for make in MAKES:
        index = fetch.get(f"/ucar/catalog/brand-{make}/")
        for anchor in index.select("a.c-car-list__link[href]"):
            hit = FAMILY_PATH.fullmatch(anchor["href"])
            if hit and hit[1] == make:
                paths[anchor["href"]] = anchor.get_text(" ", strip=True)
    editions = {}
    errors = {}
    for family in sorted(choose_family(paths, roster, cap)):
        try:
            editions[family] = edition_rows(fetch.get(family), family)
        except (ValueError, subprocess.CalledProcessError) as error:
            errors[family] = str(error)
    wanted = Counter(
        result["strict"]
        for row in roster.values()
        if "strict" in (result := decide(row, paths, editions))
    )
    grades = {
        path: grade for family in editions.values() for path, grade in family.items()
    }
    controls = read(evidence / "original-oem-controls.json")
    # Reserve detail slots for independently identified holdout grades. This
    # happens after candidate selection, so OEM values cannot move a match.
    detailed_paths = sorted(
        path
        for path in wanted
        if any(control_matches(control, path, grades[path]) for control in controls)
    )
    catalog_rank = sorted(wanted, key=lambda path: (-wanted[path], path))
    for path in catalog_rank:
        if path not in detailed_paths:
            detailed_paths.append(path)
    details = {}
    for path in detailed_paths[:grade_cap]:
        try:
            details[path] = detail_fields(fetch.get(path))
        except (ValueError, subprocess.CalledProcessError) as error:
            errors[path] = str(error)
    emit_projection(
        evidence / "projection.json",
        {
            "schema": 1,
            "family_index": paths,
            "grades": editions,
            "grade_details": details,
            "source_sha256": fetch.pins,
            "errors": errors,
            "family_cap_per_make": cap,
            "grade_detail_cap": grade_cap,
            "excluded_catalog_rows": excluded,
        },
    )


def control_matches(control, path, grade):
    match = GRADE_PATH.fullmatch(path)
    return (
        match[1] == control["make"]
        and folded(match[2]).replace("_", "") == folded(control["family"])
        and folded(grade["grade"]) == folded(control["grade"])
        and grade["edition"] == control["edition"]
        and grade["gear"] == control["gear"]
        and (control.get("type") is None or grade["type"] == control["type"])
    )


def measured_values(raw):
    physics = {}
    for key, destination, unit in (
        ("wheelbase_mm", "wheelbase_m", "mm"),
        ("mass_kg", "mass_kg", "kg"),
        ("final_drive", "final_drive", ""),
        ("reverse_ratio", "reverse_ratio", ""),
    ):
        match = re.fullmatch(
            r"(\d+(?:\.\d+)?)" + unit, raw.get(key, "").replace(",", "")
        )
        if match:
            physics[destination] = float(match[1]) / (1000 if unit == "mm" else 1)
    dimensions = re.fullmatch(r"(\d+)×(\d+)×(\d+)mm", raw.get("dimensions_mm", ""))
    if dimensions:
        physics.update(
            length_m=int(dimensions[1]) / 1000, width_m=int(dimensions[2]) / 1000
        )
    track = re.fullmatch(r"(\d+)/(\d+)mm", raw.get("track_mm", ""))
    if track:
        physics.update(
            front_track_m=int(track[1]) / 1000, rear_track_m=int(track[2]) / 1000
        )
    power = re.search(
        r"\((\d+(?:\.\d+)?)kW\)\s*/\s*(\d+)rpm$",
        raw.get("power_label", ""),
        re.IGNORECASE,
    )
    torque = re.search(
        r"\((\d+(?:\.\d+)?)N・m\)\s*/\s*(\d+)rpm$",
        raw.get("torque_label", ""),
        re.IGNORECASE,
    )
    if power:
        physics.update(power_kw=float(power[1]), power_rpm=int(power[2]))
    if torque:
        physics.update(torque_nm=float(torque[1]), torque_rpm=int(torque[2]))
    return physics


def original_values(control):
    raw = {
        key: value.replace(",", "")
        for key, value in control["original_entries"].items()
    }
    physics = {}
    for key, fields in (
        ("dimensions", ("length_m", "width_m")),
        ("front_and_rear_track", ("front_track_m", "rear_track_m")),
    ):
        if key in raw:
            parts = raw[key].removesuffix(" m").split("/")
            physics.update(
                zip(fields, (float(part) for part in parts[: len(fields)]), strict=True)
            )
    for key, field, unit in (
        ("wheelbase", "wheelbase_m", " m"),
        ("base_vehicle_weight", "mass_kg", " kg"),
        ("reverse", "reverse_ratio", ""),
        ("final", "final_drive", ""),
    ):
        if key in raw:
            physics[field] = float(raw[key].removesuffix(unit))
    for key, field, rpm, pattern in (
        ("power", "power_kw", "power_rpm", r"(\d+)\[\d+\]/(\d+) kW\[PS\]/rpm"),
        (
            "torque",
            "torque_nm",
            "torque_rpm",
            r"(\d+)\[\d+\.\d+\]/(\d+) N·m\[kg·m\]/rpm",
        ),
        ("maximum_output", "power_kw", None, r"(\d+)kW \(\d+PS\)"),
    ):
        if key in raw:
            match = re.fullmatch(pattern, raw[key])
            if not match:
                raise ValueError(
                    f"Unsupported original {key} cell from {control['source_url']}"
                )
            physics[field] = int(match[1])
            if rpm:
                physics[rpm] = int(match[2])
    if physics != control["values"]:
        raise ValueError(
            f"Original cells and reviewed OEM values conflict for {control['source_url']}"
        )
    return physics


def compare(evidence, *, check=False):
    projection = read(evidence / "projection.json")
    controls = read(evidence / "original-oem-controls.json")
    roster, excluded = source_rows()
    donor = read(ROOT / "assets/gt_stock.json")
    published = read(ROOT / "assets/vehicle_specs.json")
    grades = {
        path: grade
        for family in projection["grades"].values()
        for path, grade in family.items()
    }
    decisions = {}
    counts = Counter()
    by_make = {make: Counter() for make in MAKES}
    points = Counter()
    accepted = {}
    for identifier, row in sorted(roster.items()):
        decision = decide(row, projection["family_index"], projection["grades"])
        counts[decision.get("reason", "strict_unique")] += 1
        make_counts = by_make[row["make"]]
        make_counts["scoped"] += 1
        make_counts[decision.get("reason", "strict_unique")] += 1
        if "name_only" in decision:
            counts["name_only"] += 1
            make_counts["name_only"] += 1
            name_grade = grades[decision["name_only"]]
            y = row["year"]
            if y and (
                y < name_grade["start"] // 100
                or name_grade["end"]
                and y > name_grade["end"] // 100
            ):
                counts["name_only_outside_edition"] += 1
                make_counts["name_only_outside_edition"] += 1
                decision["name_only_outside_edition"] = True
        decisions[identifier] = {**row, **decision}
        if not (path := decision.get("strict")):
            continue
        grade = grades[path]
        if decision["name_only"] != path:
            counts["different_strict_choice"] += 1
        raw = projection["grade_details"].get(path)
        if not raw:
            counts["strict_detail_outside_budget_or_unavailable"] += 1
            continue
        if raw["type_code"] != grade["type"]:
            raise ValueError(f"Grade/detail chassis conflict for {path}")
        counts["strict_detail_available"] += 1
        matching = [
            control for control in controls if control_matches(control, path, grade)
        ]
        if len(matching) > 1:
            raise ValueError(f"Reciprocal controls conflict for {path}")
        control = matching[0] if matching else {}
        local = published.get(identifier, {})
        direct = original_values(control) if control else {}
        fields = {}
        for field, observed in measured_values(raw).items():
            if field not in direct:
                status = "no_independent_exact_field"
            elif observed != direct[field]:
                status = "disagreement"
            elif field in local or field in local.get("estimated", {}):
                status = "already_authored"
            elif (
                field != "rear_track_m"
                or not control["type"]
                or field not in control["field_labels"]
            ):
                status = "corroborated_outside_compiler_scope"
            else:
                status = "accepted"
            points[status] += 1
            fields[field] = {
                "status": status,
                "ucar": observed,
                "oem": direct.get(field),
                "native_donor_value": donor.get(identifier, {}).get(field),
            }
            if status == "accepted":
                oem = control["source_url"]
                accepted[identifier] = {
                    field: direct[field],
                    "source": "Original OEM specification with Toyota U-Car grade corroboration",
                    "references": [oem, BASE + path],
                    "field_sources": {
                        field: f"{oem} — {control['type']} — {control['field_labels'][field]}"
                    },
                }
        for field in direct.keys() - fields.keys():
            points["missing_from_ucar_detail"] += 1
            fields[field] = {"status": "missing_from_ucar_detail", "oem": direct[field]}
        decisions[identifier].update(
            field_results=fields, independent_url=control.get("source_url")
        )
    report = {
        "schema": 1,
        "population": len(roster),
        "market_or_body_exclusions": excluded,
        "counts": counts,
        "by_make": by_make,
        "field_counts": points,
        "decisions": decisions,
        "projection_sha256": digest((evidence / "projection.json").read_bytes()),
        "oem_controls_sha256": digest(
            (evidence / "original-oem-controls.json").read_bytes()
        ),
    }
    for name, data in (("accepted.json", accepted), ("comparison.json", report)):
        path = evidence / name
        if not check:
            emit(path, data)
        elif not path.is_file() or path.read_bytes() != receipt_text(data).encode("utf-8"):
            raise SystemExit(f"Stale receipt: {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--refresh", action="store_true")
    mode.add_argument("--check", action="store_true", help="verify receipts without writing")
    parser.add_argument(
        "--cache", type=Path, default=ROOT / ".afk/research/japan-grades-cache"
    )
    parser.add_argument("--evidence", type=Path, default=EVIDENCE)
    parser.add_argument("--family-cap", type=int, default=7)
    parser.add_argument("--grade-cap", type=int, default=15)
    args = parser.parse_args()
    if args.refresh:
        project(args.evidence, args.cache, args.family_cap, args.grade_cap)
    compare(args.evidence, check=args.check)


if __name__ == "__main__":
    main()

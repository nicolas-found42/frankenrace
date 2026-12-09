"""Explore published Toyota generation/spec tables without a per-car lookup."""

import argparse
import html as html_lib
import json
import math
import re
import unicodedata
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path
from urllib.error import URLError
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/toyota"
BASE = (
    "https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/"
)
DATA = BASE + "family_tree/js/family_tree.js"
RETAIL = "https://toyota.jp"
STEERING_METHOD = "https://www.naltec.go.jp/publication/regulation/gtg5d20000000fht-att/gtg5d20000000g4o.pdf#page=1"
REAR_STEERING = re.compile(
    r"4\s*WS|四輪操舵|4輪操舵|後輪操舵|rear.wheel.steer", re.IGNORECASE
)


def key(s):
    return re.sub(r"[^a-z0-9]", "", unicodedata.normalize("NFKC", s).lower())


def words(s):
    return re.findall(r"[a-z0-9]+", unicodedata.normalize("NFKC", s).lower())


def title(car):
    return re.sub(
        r"\s+(?:\([^)]*\))?\s*'\d\d$",
        "",
        re.sub(r"^Toyota\s+", "", car["name"], flags=re.IGNORECASE),
    ).strip()


def columns_title(car):
    return re.sub(r"\s+\([^)]*\)", "", title(car))


def digest(b):
    return sha256(b).hexdigest()


def get(url):
    with urlopen(
        Request(url, headers={"User-Agent": "Frankenrace Toyota source audit"}),
        timeout=15,
    ) as f:
        return f.read()


def build_index(payload):
    return json.JSONDecoder().raw_decode(
        payload.decode("utf-8").split("=", 1)[1].lstrip()
    )[0]


def controls(c):
    if c["class"] == "race" or re.search(
        r"\brace car\b|\bRally\b|JGTC|\bRSC\b|Special|Shuichi Shigeno",
        c["name"],
        re.IGNORECASE,
    ):
        return "race_concept_or_modified"
    if c["name"].startswith("Toyota Tacoma"):
        return "outside_japanese_market"
    return None


def families(car, node_index):
    car_title = columns_title(car)
    matches = []
    for node in node_index:
        if node["bunrui"] != "1":
            continue
        names = set([node["name"]["en"]] + node.get("search_name", []))
        names = {re.sub(r"^Toyota\s+", "", n, flags=re.IGNORECASE) for n in names}
        for option in sorted(names):
            pattern = r"\s*".join(re.escape(value) for value in words(option))
            if re.match(pattern + r"(?:\s|$)", car_title.lower()):
                matches.append((len(key(option)), option, node))
    if not matches:
        return []
    return [
        (name, node)
        for count, name, node in matches
        if count == max(m[0] for m in matches)
    ]


def generations(car, matches):
    year = car["year"]
    output = {}
    for name, node in matches:
        if not node["from"].startswith(year):
            continue
        output[node["id"]] = (name, node)
    return list(output.values())


class SpecParser(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.table = None
        self.rows = []
        self.cell = None
        self.tables = {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "table" and attrs.get("summary") in {"spec", "caution_message"}:
            self.table = attrs["summary"]
            self.rows = []
        elif self.table and tag == "tr":
            self.rows.append([])
        elif self.table and tag in {"td", "th"} and self.rows:
            self.cell = {"tag": tag, "text": "", "span": int(attrs.get("colspan", 1))}
        elif self.cell and tag == "br":
            self.cell["text"] += " "

    def handle_endtag(self, tag):
        if tag == "table" and self.table:
            self.tables[self.table] = self.rows
            self.table = None
        elif tag in {"td", "th"} and self.cell:
            self.cell["text"] = " ".join(self.cell["text"].split())
            self.rows[-1].append(self.cell)
            self.cell = None

    def handle_data(self, data):
        if self.cell:
            self.cell["text"] += data


def spec(node):
    identity = node["id"]
    url = BASE + f"car/id{identity}/index.html"
    try:
        html = get(url)
    except (OSError, URLError) as exc:
        return {"error": str(exc), "url": url}
    table = SpecParser()
    text = html.decode(errors="replace").replace("\0", "")
    table.feed(text)
    return {
        "url": url,
        "sha256": digest(html),
        "launch": node["from"],
        "market": html_label(text, "country"),
        "detail_release": html_label(text, "car_releasedate"),
        "maker": html_label(text, "makers"),
        "grade_rows": table.tables.get("spec", []),
        "notes": [
            " ".join(c["text"] for c in row)
            for row in table.tables.get("caution_message", [])
        ],
    }


def table_columns(page):
    result = {}
    for row in page.get("grade_rows", []):
        label = [item["text"] for item in row if item["tag"] == "th"]
        cells = [
            item["text"]
            for item in row
            if item["tag"] == "td"
            for _ in range(item["span"])
        ]
        if label and cells:
            result[label[-1]] = cells
    labels = result.get("Grade", [])
    return [
        {
            field: cells[i]
            for field, cells in result.items()
            if len(cells) == len(labels)
        }
        for i in range(len(labels))
    ]


def html_label(text, name):
    match = re.search(r'<p class="' + re.escape(name) + r'">([^<]+)</p>', text)
    return html_lib.unescape(match[1]).strip() if match else None


def retail_grade(value):
    value = unicodedata.normalize("NFKC", value).replace(
        "ツーリングセレクション", " Touring Selection"
    )
    return "".join(char for char in value.casefold() if char.isalnum())


def grade_label(car, family):
    prefix = r"\s*".join(re.escape(value) for value in words(family))
    return re.sub(
        r"^" + prefix + r"(?:\s|$)", "", columns_title(car), flags=re.IGNORECASE
    )


def retail_slug(name):
    return "_".join(words(name)).upper()


def retail_rows(html, family):
    slug = retail_slug(family)
    rows = {}
    for block in html.split('<div class="grade-info-data__item">')[1:]:
        link = re.search(
            r'<a href="(/ucar/catalog/brand-TOYOTA/car-'
            + re.escape(slug)
            + r'/(\d{6})/\d+/)">([^<]+)</a>',
            block,
        )
        if not link:
            continue
        labels = {
            re.sub(r"<[^>]+>", "", label).split("※", 1)[0].strip(): html_lib.unescape(
                value
            ).strip()
            for label, value in re.findall(
                r"<dt[^>]*>((?:(?!</dt>).)*)</dt>\s*<dd>([^<]*)</dd>", block, re.DOTALL
            )
        }
        typ, drive, gearbox = (
            labels.get(label) for label in ("型式", "駆動方式", "シフト")
        )
        rows[link[1]] = {
            "url": RETAIL + link[1],
            "month": link[2],
            "grade": html_lib.unescape(link[3]),
            "type": typ,
            "drive": drive,
            "gearbox": gearbox,
            "doors": labels.get("ドア数"),
        }
    return list(rows.values())


def retail(family):
    url = f"{RETAIL}/ucar/catalog/brand-TOYOTA/car-{retail_slug(family)}/"
    try:
        data = get(url)
    except (OSError, URLError) as exc:
        return {"url": url, "error": str(exc), "rows": []}
    return {
        "url": url,
        "sha256": digest(data),
        "rows": retail_rows(data.decode(), family),
    }


def vehicle_drive(row):
    drive = key(row["drive"] or "")
    if "4wd" in drive or "awd" in drive:
        return "awd"
    return {"ff": "front", "fr": "rear", "mr": "rear"}.get(drive)


def matching_retail(car, family, stock, receipts, launch):
    grade = retail_grade(grade_label(car, family))
    if not grade:
        return "missing_explicit_retail_grade", []
    same_grade = [
        row
        for row in receipts["rows"]
        if row["month"].startswith(car["year"]) and retail_grade(row["grade"]) == grade
    ]
    if not same_grade or not all(
        row["type"] and row["gearbox"] and vehicle_drive(row) for row in same_grade
    ):
        return "missing_or_incomplete_dated_retail_rows", []
    if any(row["month"] != launch for row in same_grade):
        return "same_grade_later_release_uncovered", []
    axle = stock.get("front_drive_fraction")
    if axle is not None and not stock.get("front_drive_fraction_estimated"):
        expected = "front" if axle == 1 else "rear" if axle == 0 else "awd"
        same_grade = [row for row in same_grade if vehicle_drive(row) == expected]
        if not same_grade:
            return "donor_drive_excludes_all_retail_rows", []
    return "matched", same_grade


def cell_type(value):
    return "-".join(value.upper().split("-")[:2]) if value else ""


def original_coverage(chosen, retail_rows):
    required = {row["type"].upper() for row in retail_rows}
    covered = {cell_type(col.get("Model type")) for col in chosen}
    if not required or not required <= covered:
        return []
    return [col for col in chosen if cell_type(col.get("Model type")) in required]


RETAIL_FIELDS = {
    "front_track_m": "トレッド前／後, front (mm)",
    "rear_track_m": "トレッド前／後, rear (mm)",
    "final_drive": "最終減速比, dimensionless",
    "reverse_ratio": "後退, dimensionless positive reverse magnitude",
}
STEERING_FIELD = "steering_lock_rad"


def retail_detail(row):
    url = row["url"]
    try:
        raw = get(url)
    except (OSError, URLError) as exc:
        return {"url": url, "error": str(exc)}
    body = raw.decode()
    title = re.search(r"<title>[^()]+\([^)]*\)\s*([^<]+?)の車両情報", body)
    release = re.search(r'class="released-date">(\d{4})年[^<]*?\s(\d{1,2})月発売', body)
    data = dict(re.findall(r"<dt>([^<]+)</dt>\s*<dd>([^<]+)</dd>", body))
    drivetrain = dict(
        re.findall(
            r'<p class="box-property__label">([^<]+)</p>\s*<p class="box-property__text">([^<]+)</p>',
            body,
        )
    )
    return {
        "url": url,
        "sha256": digest(raw),
        "grade": title[1] if title else None,
        "month": release[1] + release[2].zfill(2) if release else None,
        "type": data.get("型式"),
        "doors": data.get("ドア数"),
        "drive": drivetrain.get("駆動方式"),
        "transmission": drivetrain.get("トランスミッション"),
        "tracks_mm": data.get("トレッド前／後"),
        "wheelbase_mm": data.get("ホイールベース ※1"),
        "turning_radius_m": drivetrain.get("最小回転半径"),
        "steering_type": drivetrain.get("ステアリング形式"),
        "rear_steering_mentioned": bool(
            REAR_STEERING.search(unicodedata.normalize("NFKC", body))
        ),
        "curb_mass": data.get("車両重量"),
        "final_drive": drivetrain.get("最終減速比"),
        "reverse_ratio": drivetrain.get("後退"),
    }


def retail_gearbox(label):
    text = unicodedata.normalize("NFKC", label or "")
    if "無段変速" in text:
        return "CVT"
    number = re.search(r"([1-9])速", text)
    if not number:
        return None
    if "オートマチック" in text:
        return number[1] + "AT"
    if "マニュアル" in text:
        return number[1] + "MT"
    return None


def matches_detail(row, page):
    return (
        row["type"] == page.get("type")
        and row["month"] == page.get("month")
        and retail_grade(row["grade"]) == retail_grade(page.get("grade") or "")
        and vehicle_drive(row) == vehicle_drive({"drive": page.get("drive")})
        and row.get("doors")
        and row["doors"] + "ドア" == page.get("doors")
        and row["gearbox"] == retail_gearbox(page.get("transmission"))
    )


def scalar(text):
    return (
        float(text)
        if text and re.fullmatch(r"\d+(?:\.\d+)?", text) and float(text) > 0
        else None
    )


def detail_fields(pages):
    values = []
    for page in pages:
        tracks = re.fullmatch(r"(\d{3,4})/(\d{3,4})mm", page.get("tracks_mm") or "")
        values.append(
            {
                "front_track_m": int(tracks[1]) / 1000 if tracks else None,
                "rear_track_m": int(tracks[2]) / 1000 if tracks else None,
                "final_drive": scalar(page.get("final_drive")),
                "reverse_ratio": scalar(page.get("reverse_ratio")),
            }
        )
    return {
        field: values[0][field]
        for field in RETAIL_FIELDS
        if values
        and values[0][field] is not None
        and len({value[field] for value in values}) == 1
    }


def measured_si(value, unit):
    match = re.fullmatch(r"(\d+(?:\.\d+)?)" + unit, value or "")
    return float(match[1]) if match else None


def steering_geometry(turn_radius, wheelbase, front_track, rear_track):
    """Invert the outdoor outer-front-tire-center circle into a bicycle angle."""
    if not (turn_radius > wheelbase > 0 and front_track > 0 and rear_track > 0):
        return None
    rear_center = (
        math.sqrt((turn_radius - wheelbase) * (turn_radius + wheelbase))
        - front_track / 2
    )
    if rear_center <= front_track / 2 or rear_center + rear_track / 2 >= turn_radius:
        return None
    return {
        "outer_tire_center_radius_m": turn_radius,
        "wheelbase_m": wheelbase,
        "front_track_m": front_track,
        "rear_track_m": rear_track,
        "rear_axle_center_radius_m": rear_center,
        "virtual_steer_rad": math.atan2(wheelbase, rear_center),
        "ideal_inner_deg": math.degrees(
            math.atan2(wheelbase, rear_center - front_track / 2)
        ),
        "ideal_outer_deg": math.degrees(
            math.atan2(wheelbase, rear_center + front_track / 2)
        ),
    }


def steering_fields(car, pages, field_wheelbase):
    if not pages or not field_wheelbase or REAR_STEERING.search(car["name"]):
        return []
    values = []
    for page in pages:
        wheelbase_mm = measured_si(page.get("wheelbase_mm"), "mm")
        radius = measured_si(page.get("turning_radius_m"), "m")
        tracks = detail_fields([page])
        steering_type = unicodedata.normalize("NFKC", page.get("steering_type") or "")
        if (
            "ラック&ピニオン" not in steering_type
            or page.get("rear_steering_mentioned") is not False
            or not radius
            or not wheelbase_mm
            or wheelbase_mm / 1000 != field_wheelbase
            or "front_track_m" not in tracks
            or "rear_track_m" not in tracks
        ):
            return []
        geometry = steering_geometry(
            radius, field_wheelbase, tracks["front_track_m"], tracks["rear_track_m"]
        )
        if geometry is None:
            return []
        values.append({"url": page["url"], **geometry})
    return values


def grade_terms(s):
    s = s.lower().replace("vvt-i", "").replace("dohc", "")
    return re.findall(r"[0-9]+(?:\.[0-9]+)?|[a-z]+", s)


def candidate_columns(car, family, page):
    suffix = grade_label(car, family)
    chassis = re.findall(r"\(([a-zA-Z]{1,3}[0-9]{2,3}[a-zA-Z]?)\)", car["name"])
    variants = page["columns"]
    desired = Counter(grade_terms(suffix))
    if not desired:
        if len(variants) != 1 or key(
            re.sub(r"^Toyota\s+", "", variants[0]["Grade"], flags=re.IGNORECASE)
        ) != key(family):
            return []
        chosen = variants
    else:
        chosen = []
        descriptive = {
            "wd",
            "wheel",
            "twin",
            "cam",
            "turbo",
            "door",
            "doors",
            "valve",
            "valves",
        }
        for column in variants:
            advertised = Counter(grade_terms(column["Grade"]))
            extra = advertised - desired
            if desired <= advertised and all(
                token in descriptive or token[0].isdigit() for token in extra
            ):
                chosen.append(column)
    if chassis:
        chosen = [
            column
            for column in chosen
            if all(
                token.casefold() in column.get("Model type", "").casefold()
                for token in chassis
            )
        ]
    return chosen


FIELD_COLUMNS = {
    "length_m": "Length(mm)",
    "width_m": "Width(mm)",
    "wheelbase_m": "Wheelbase(mm)",
    "mass_kg": "Curb mass(kg)",
    "power_kw": "Max. output kW(PS)/r.p.m.",
    "power_rpm": "Max. output kW(PS)/r.p.m.",
}


def field_values(columns, page):
    result = {}
    net = any("represents a net rating" in note.lower() for note in page["notes"])
    gross = any("gross" in note.lower() for note in page["notes"])
    for field, header in FIELD_COLUMNS.items():
        raw = [col.get(header) for col in columns]
        if field.startswith("power_"):
            if not net or gross:
                continue
            index = 0 if field == "power_kw" else 2
            raw = [
                s.split("/")[index] if s and len(s.split("/")) == 3 else None
                for s in raw
            ]
        if not raw or len(set(raw)) != 1 or not raw[0] or not raw[0].isdigit():
            continue
        amount = int(raw[0])
        if field == "mass_kg" and not 350 <= amount <= 3500:
            continue
        result[field] = amount / 1000 if field.endswith("_m") else amount
    return result


def corpus(catalog, index):
    cars = [car for car in catalog if car["id"].startswith("gran-turismo-4/gt4_toyt")]
    return {
        car["id"]: (car, [] if controls(car) else families(car, index)) for car in cars
    }


def acquire(catalog):
    raw = get(DATA)
    index = build_index(raw)
    eligible = corpus(catalog, index)
    key_nodes = {
        node["id"]: node for _, leads in eligible.values() for _, node in leads
    }
    launch_leads = {
        (name, node["id"])
        for car, leads in eligible.values()
        for name, node in generations(car, leads)
    }
    launch_families = sorted({name for name, _ in launch_leads})
    launch_nodes = sorted({ident for _, ident in launch_leads})
    with ThreadPoolExecutor(max_workers=8) as pool:
        details = dict(
            zip(
                launch_nodes,
                pool.map(spec, (key_nodes[ident] for ident in launch_nodes)),
            )
        )
        grades = dict(zip(launch_families, pool.map(retail, launch_families)))
    for page in details.values():
        page["columns"] = table_columns(page)
        page.pop("grade_rows", None)
    required_years = {
        family: {
            car["year"]
            for car, leads in eligible.values()
            for name, _ in generations(car, leads)
            if name == family
        }
        for family in launch_families
    }
    for family, page in grades.items():
        page["source_grade_rows"] = len(page["rows"])
        page["rows"] = [
            row for row in page["rows"] if row["month"][:4] in required_years[family]
        ]
    grade_urls = {}
    for car, leads in eligible.values():
        for family, node in generations(car, leads):
            _, rows = matching_retail(car, family, {}, grades[family], node["from"])
            grade_urls.update({row["url"]: row for row in rows})
    with ThreadPoolExecutor(max_workers=8) as pool:
        grade_details = dict(
            zip(grade_urls, pool.map(retail_detail, grade_urls.values()))
        )
    selected = [
        {
            key: node[key]
            for key in ("id", "name", "search_name", "bunrui", "from", "to")
            if key in node
        }
        for node in index
        if node["id"] in key_nodes
    ]
    return {
        "index": {
            "url": DATA,
            "sha256": digest(raw),
            "bytes": len(raw),
            "total_nodes": len(index),
        },
        "matching_nodes": selected,
        "detail_pages": details,
        "grade_registries": grades,
        "retail_detail_pages": grade_details,
    }


def metric_status(field, value, stock, authored):
    if field in authored or (
        field == STEERING_FIELD and field in (authored.get("estimated") or {})
    ):
        return "authored_field_retained"
    if field.startswith("power_") and stock.get("torque_curve"):
        donor = stock.get(field)
        if (
            field == "power_kw"
            and donor is not None
            and abs(donor - value) <= min(1.0, 0.01 * value)
        ):
            return "corroborates_donor_curve_rating"
        if field == "power_rpm" and donor == value:
            return "corroborates_donor_curve_rating"
        return "held_for_donor_curve_compatibility"
    if (
        field in RETAIL_FIELDS
        and stock.get(field) is not None
        and abs(stock[field] - value) < 0.0005
    ):
        return "corroborates_donor_value"
    return "accepted"


def same_grade_steering_sources(rows, family, controls):
    names = {retail_grade(row["grade"]) for row in rows}
    months = {row["month"] for row in rows}
    return [
        measurement
        for measurement in controls
        if measurement["family"] == family
        and measurement["month"] in months
        and retail_grade(measurement["grade"]) in names
    ]


def steering_receipt(geometry, period):
    return {
        "value": geometry[0]["virtual_steer_rad"],
        "unit": "rad",
        "method_url": STEERING_METHOD,
        "radius_basis": "outer front tire contact center",
        "inputs": [
            {
                key: item[key]
                for key in (
                    "url",
                    "outer_tire_center_radius_m",
                    "wheelbase_m",
                    "front_track_m",
                    "rear_track_m",
                )
            }
            for item in geometry
        ],
        "period_source_urls": sorted({item["source"] for item in period}),
    }


def corroborated_steering_only(car, family, rows, authored, retail_details, controls):
    """Use the exact retail grade and original period turning geometry only."""
    if (
        STEERING_FIELD in authored
        or STEERING_FIELD in (authored.get("estimated") or {})
        or not authored.get("references")
    ):
        return {}, []
    launch = same_grade_steering_sources(rows, family, controls)
    details = [retail_details.get(row["url"], {}) for row in rows]
    if not launch or not all(
        matches_detail(row, page) for row, page in zip(rows, details)
    ):
        return {}, []
    steering = steering_fields(car, details, authored.get("wheelbase_m"))
    radii = {item["outer_tire_center_radius_m"] for item in steering}
    locks = {item["virtual_steer_rad"] for item in steering}
    if len(locks) != 1 or radii != {claim["radius_m"] for claim in launch}:
        return {}, steering
    return {
        "source": "Toyota.jp exact JDM grade and original Japanese launch turning geometry",
        "references": sorted(
            {
                STEERING_METHOD,
                *(row["url"] for row in rows),
                *(claim["source"] for claim in launch),
                *authored["references"],
            }
        ),
        "field_sources": {STEERING_FIELD: steering_receipt(steering, launch)},
        STEERING_FIELD: steering[0]["virtual_steer_rad"],
    }, steering


def assess(
    car, lead, detail, retail_source, stock, authored, retail_details, steering_controls
):
    family, node = lead
    day = re.search(r"(\d{4})/\s*(\d{1,2})/", detail.get("detail_release") or "")
    result = {
        "family": family,
        "model_id": node["id"],
        "status": "lineage_market_or_release_unverified",
    }
    if (
        detail.get("market") != "Japan"
        or detail.get("maker") != "Toyota"
        or not day
        or day[1] + day[2].zfill(2) != node["from"]
    ):
        return result, {}
    status, rows = matching_retail(car, family, stock, retail_source, node["from"])
    result.update(status=status, retail_configurations=rows)
    if status != "matched":
        return result, {}
    picked = candidate_columns(car, family, detail)
    covered = original_coverage(picked, rows)
    result["lineage_columns"] = covered
    if not covered:
        overlay, steering = corroborated_steering_only(
            car, family, rows, authored, retail_details, steering_controls
        )
        result["steering_geometry"] = steering
        result["status"] = (
            "corroborated_period_steering_only"
            if overlay
            else "representative_lineage_columns_do_not_cover_retail_types"
        )
        return result, overlay
    fields = field_values(covered, detail)
    matched_details = [retail_details.get(row["url"], {}) for row in rows]
    detail_coverage = all(
        matches_detail(row, page) for row, page in zip(rows, matched_details)
    )
    extra = detail_fields(matched_details) if detail_coverage else {}
    steering = (
        steering_fields(car, matched_details, fields.get("wheelbase_m"))
        if detail_coverage
        else []
    )
    if detail_coverage and len({row["gearbox"] for row in rows}) != 1:
        extra = {
            field: value for field, value in extra.items() if field.endswith("_track_m")
        }
    period = same_grade_steering_sources(rows, family, steering_controls)
    radii = {item["outer_tire_center_radius_m"] for item in steering}
    conflict = [claim for claim in period if radii and radii != {claim["radius_m"]}]
    if (
        steering
        and not conflict
        and len({item["virtual_steer_rad"] for item in steering}) == 1
    ):
        extra[STEERING_FIELD] = steering[0]["virtual_steer_rad"]
    if "mass_kg" in fields and (
        not detail_coverage
        or any(
            page.get("curb_mass") != f"{fields['mass_kg']}kg"
            for page in matched_details
        )
    ):
        fields.pop("mass_kg")
    result["values"] = fields
    result["additional_grade_values"] = extra
    result["steering_geometry"] = steering
    if conflict:
        result["steering_abstention"] = "conflicting_same_launch_grade_radius"
        result["steering_conflict_sources"] = conflict
    result["grade_detail_identity"] = "matched" if detail_coverage else "unverified"
    result["donor_values"] = {field: stock.get(field) for field in (*fields, *extra)}
    result["selected_stock_drive"] = sorted({vehicle_drive(row) for row in rows})
    result["field_decisions"] = {
        field: metric_status(field, value, stock, authored)
        for field, value in {**fields, **extra}.items()
    }
    result["status"] = "complete_retail_type_coverage"
    accepted = {
        field: value
        for field, value in {**fields, **extra}.items()
        if result["field_decisions"][field] == "accepted"
        # Keep the independently identified reverse gear as the selected input.
        # A different trim can share forward ratios while using a different reverse.
        or (field == "reverse_ratio" and result["field_decisions"][field] == "corroborates_donor_value")
    }
    if not accepted:
        return result, {}
    locators = ", ".join(column["Model type"] for column in covered)
    return result, {
        "source": "Toyota 75 Years JDM lineage and Toyota.jp model-grade specifications",
        "references": sorted(
            {
                detail["url"],
                retail_source["url"],
                *(row["url"] for row in rows),
                *([STEERING_METHOD] if STEERING_FIELD in accepted else []),
                *(claim["source"] for claim in period if STEERING_FIELD in accepted),
            }
        ),
        "field_sources": {
            field: f"{detail['url']} — {locators} — {FIELD_COLUMNS[field]}"
            if field in fields
            else steering_receipt(steering, period)
            if field == STEERING_FIELD
            else "; ".join(
                f"{page['url']} — {page['type']} — {RETAIL_FIELDS[field]}"
                for page in matched_details
            )
            for field in accepted
        },
        **accepted,
    }


def replay(catalog, receipts, donor, authored, steering_controls=()):
    accepted = {}
    decisions = {}
    for ident, (car, leads) in corpus(catalog, receipts["matching_nodes"]).items():
        launch = generations(car, leads)
        control = controls(car)
        status = control or ("generation_family_lead" if leads else "no_family_lead")
        report = {
            "name": car["name"],
            "family_count": len({node["id"] for _, node in leads}),
            "status": status,
        }
        if len(launch) == 1:
            family, node = launch[0]
            assessment, overlay = assess(
                car,
                launch[0],
                receipts["detail_pages"][node["id"]],
                receipts["grade_registries"][family],
                donor.get(ident, {}),
                authored.get(ident, {}),
                receipts.get("retail_detail_pages", {}),
                steering_controls,
            )
            report.update(assessment)
            if overlay:
                accepted[ident] = overlay
        elif launch:
            report.update(
                status="competing_same_year_launch_nodes",
                candidates=[node["id"] for _, node in launch],
            )
        decisions[ident] = report
    return accepted, {
        "counts": dict(Counter(decision["status"] for decision in decisions.values())),
        "catalog_rows": len(decisions),
        "accepted_ids": sorted(accepted),
        "published_fields": dict(
            Counter(
                key
                for row in accepted.values()
                for key in row
                if key in FIELD_COLUMNS or key in RETAIL_FIELDS or key == STEERING_FIELD
            )
        ),
        "decisions": decisions,
    }


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(value, indent=2, ensure_ascii=False, sort_keys=True) + "\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["acquire", "replay"])
    parser.add_argument("--receipt", type=Path, default=EVIDENCE / "receipt.json")
    parser.add_argument("--output", type=Path, default=EVIDENCE)
    parser.add_argument(
        "--steering-controls", type=Path, default=EVIDENCE / "steering-controls.json"
    )
    args = parser.parse_args()
    catalog = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
    if args.mode == "acquire":
        write(args.receipt, acquire(catalog))
    else:
        receipts = json.loads(args.receipt.read_text())
        donor = json.loads((ROOT / "assets/gt_stock.json").read_text())
        authored = json.loads((ROOT / "assets/vehicle_specs.json").read_text())
        controls = json.loads(args.steering_controls.read_text())[
            "same_market_period_radius_checks"
        ]
        accepted, audit = replay(catalog, receipts, donor, authored, controls)
        write(args.output / "accepted.json", accepted)
        write(args.output / "qa.json", audit)


if __name__ == "__main__":
    main()

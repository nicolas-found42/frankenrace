#!/usr/bin/env python3
"""Replay exact 2005 Scion tC production fields from public Toyota documents."""
import argparse
import gzip
import hashlib
import html
import json
from pathlib import Path
import re
import subprocess
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[3]
ID = "midnight-club-3-remix/mc3_vp_d_scion_tc_05"
CACHES = {
    "tc-owner.pdf": "https://assets.sia.toyota.com/publications/en/om-s/OM21014U/pdf/OM21014U.pdf",
    "tc-brochure.pdf": "https://xr793.com/wp-content/uploads/2022/01/2005-Scion-tC.pdf",
    "naer05.pdf": "https://www.toyota.com/content/dam/tusa/environmentreport/downloads/2005_Toyota_NAER.pdf",
    "training.html": "https://www.scribd.com/document/400357173/2005tC-tech-pdf",
}
TRAINING_PAGES = (6, 13, 16, 17)
RECEIPT = ROOT / "evidence/vehicle-sources/scion-2005-tc.json"


def read_json(path):
    return json.loads(path.read_text())


def get(url, path):
    if not path.is_file():
        request = Request(url, headers={"User-Agent": "Mozilla/5.0"})
        with urlopen(request, timeout=30) as response:
            path.write_bytes(response.read())
    return path.read_bytes()


def training_urls(index):
    urls = {}
    for match in re.finditer(r"docManager\.addPage\((.*?)\}\);", index, re.S):
        page = match[1]
        number = re.search(r"pageNum:\s*(\d+)", page)
        if number and int(number[1]) in TRAINING_PAGES and re.search(r"blur:\s*false\b", page):
            urls[int(number[1])] = json.loads(re.search(r'contentUrl:\s*("[^"]+")', page)[1])
    if set(urls) != set(TRAINING_PAGES):
        raise ValueError("Toyota training pages missing from the public viewer")
    return urls


def page_labels(body, page):
    if body.startswith(b"\x1f\x8b"):
        body = gzip.decompress(body)
    prefix = f"window.page{page}_callback("
    text = body.decode()
    if not text.startswith(prefix) or not text.endswith(");"):
        raise ValueError(f"unexpected public viewer format on p. {page}")
    markup, = json.loads(text[len(prefix):-2])
    return "".join(html.unescape(re.sub(r"<[^>]+>", " ", markup)).split())


def capture(pattern, text, label):
    matches = re.findall(pattern, text)
    if len(matches) != 1:
        raise ValueError(f"expected exactly one {label} row, got {len(matches)}")
    return matches[0]


def whole(value):
    return int(value.replace(",", ""))


def pdf_text(path, page):
    return subprocess.check_output(
        ["pdftotext", "-f", str(page), "-l", str(page), "-layout", str(path), "-"], text=True
    )


def matched_roster():
    cars = read_json(ROOT / "assets/cars/catalog.json")["cars"]
    named = [car for car in cars if re.match(r"^Scion tC\b", car["name"], re.I)]
    (car,) = [car for car in named if car["year"] == "2005"]
    code = car["code"].lower().removeprefix("mc3_")
    (native,) = [row for row in read_json(ROOT / "assets/mc3_handling.json")["vehicles"]
                 if row["code"] == code]
    axles = read_json(ROOT / "assets/mc3_drivetrain.json")[car["id"]]["driven_axles"]
    if car["id"] != ID or native["num_gears"] != 5 or axles != "front":
        raise ValueError("stock roster identity no longer selects the US 5MT")
    return {"catalog_id": car["id"], "catalog_year": car["year"], "native_gear_count": 5,
            "native_driven_axles": axles, "native_mass_kg": native["mass_kg"],
            "name_candidates": [c["id"] for c in named],
            "xb_candidates": [c["id"] for c in cars
                              if re.search(r"\bScion xB\b|\bscion_xb\b", c["name"] + " " + c["id"], re.I)]}


def project(cache):
    owner = pdf_text(cache / "tc-owner.pdf", 242)
    report = pdf_text(cache / "naer05.pdf", 22)
    brochure = pdf_text(cache / "tc-brochure.pdf", 10)
    capture(r"Scion tC\s*\n\s*2\.4 L\s+5 M/T[^\n]*New Model for 2005MY\s*\n\s*\(U\.S\. only\)\s*\n\s*4 A/T",
            report, "Toyota North American Environmental Report MY/market/gearbox")
    pages = {page: page_labels((cache / f"training-page{page}.js").read_bytes(), page)
             for page in TRAINING_PAGES}
    manual, automatic, front, rear = capture(
        r"Curbweight,5M/T4A/Tlbs\.([\d,]+?)(\d,\d{3})weightdistrib\.,F/R%(\d+)/(\d+)",
        pages[6], "Toyota training curb and axle split")
    hp, power_rpm, torque, torque_rpm = capture(
        r"(\d+) hp @ ([\d,]+) rpm.*?([\d,]+) lb\.-ft\. @ ([\d,]+) rpm",
        " ".join(brochure.split()), "Scion production brochure power and torque")
    engine = rf"2AZ-FE.*?{hp}bhp@{power_rpm}rpm;b\.{torque}lb\.-ft\.@{torque_rpm}rpm"
    if not re.search(engine, pages[13]) or "E3505-speedManualTransmission" not in pages[17]:
        raise ValueError("training engine or transaxle identification differs from the selected profile")
    if "front-wheel drive, seatbelts and airbags" not in brochure:
        raise ValueError("production brochure no longer corroborates front-wheel drive")
    number = r"(\d\.\d{3})"
    ratios = capture("Gear/Ratio5MT4AT" + "".join(
        label + number * 2 for label in ("1st", "2nd", "3rd", "4th")
    ) + "5th" + number + "–Reverse" + number * 2 + "FinalDrive" + number * 2,
        pages[16], "training gearbox table")
    values = {key: int(capture(label + r"\s+mm \(in\.\):[^\n]*\n\s+(\d+) \(",
                               owner, label)) / 1000
              for key, label in [("length_m", "Overall length"), ("width_m", "Overall width"),
                                 ("wheelbase_m", "Wheelbase"), ("front_track_m", "Front tread"),
                                 ("rear_track_m", "Rear tread")]}
    values.update(mass_kg=round(whole(manual) * 0.45359237, 6),
                  front_weight=whole(front) / (whole(front) + whole(rear)),
                  front_drive_fraction=1, power_kw=round(whole(hp) * 0.7456998715822702, 6),
                  power_rpm=whole(power_rpm), torque_nm=round(whole(torque) * 1.3558179483314004, 6),
                  torque_rpm=whole(torque_rpm), gear_count=5,
                  gears=[float(ratios[i]) for i in (0, 2, 4, 6, 8)],
                  reverse_ratio=float(ratios[9]), final_drive=float(ratios[11]))
    controls = {"manual_curb_lb": whole(manual), "automatic_curb_lb": whole(automatic),
                "automatic_gears": [float(ratios[i]) for i in (1, 3, 5, 7)],
                "automatic_reverse": float(ratios[10]), "automatic_final_drive": float(ratios[12])}
    return values, controls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path, help="directory for downloaded public source files")
    parser.add_argument("--check", action="store_true", help="compare with published row and receipt")
    args = parser.parse_args()
    cache = args.cache
    cache.mkdir(parents=True, exist_ok=True)
    for filename, url in CACHES.items():
        if filename.endswith(".pdf"):
            get(url, cache / filename)
    index = get(CACHES["training.html"], cache / "training.html")
    for page, url in training_urls(index.decode()).items():
        get(url, cache / f"training-page{page}.js")
    fields, controls = project(cache)
    sources = {
        name: {"url": CACHES[name], "sha256": hashlib.sha256((cache / name).read_bytes()).hexdigest()}
        for name in CACHES if name.endswith(".pdf")
    }
    sources["training"] = {"url": CACHES["training.html"],
                           "normalized_page_sha256": {
                               str(page): hashlib.sha256(page_labels(
                                   (cache / f"training-page{page}.js").read_bytes(), page
                               ).encode()).hexdigest() for page in TRAINING_PAGES}}
    receipt = {"source_market": "US", "identity": matched_roster(), "sources": sources,
               "controls": controls, "fields": fields}
    if args.check:
        if receipt != read_json(RECEIPT):
            raise ValueError("source documents or matched roster differ from the pinned receipt")
        row = read_json(ROOT / "assets/vehicle_specs.json")[ID]
        if fields != {name: row.get(name) for name in fields}:
            raise ValueError("Scion published fields differ from the source projection")
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()

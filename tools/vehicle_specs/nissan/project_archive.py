#!/usr/bin/env python3
"""Produce the small machine-readable projection from a Nissan HTML capture."""

import argparse
import gzip
import hashlib
import json
import re
from pathlib import Path

from adapter import EVIDENCE, parse_title
from capture import BASE, document, index_rows, mirror_url, model_urls, refresh_url

METRIC = r"(\d+(?:\.\d+)?)"
COMPETITION = re.compile(r"\b(?:race|racing|rally|jg(tc)?|pace\s*car|cup\s*car|group\s*[abc]|r[38]\d[\dcp]+)\b", re.IGNORECASE)
PROTOTYPE = re.compile(r"\b(?:concept|prototype|edition|option wheel)\b", re.IGNORECASE)

def public_fields(specs):
    specs = {re.sub(r"\s", "", key.casefold()): value.replace(",", "") for key, value in specs.items()}

    def match(label, expression):
        return re.fullmatch(expression, specs.get(label.replace(" ", ""), ""), flags=re.IGNORECASE)

    result = {}
    dimensions = match("overall length/width/height", rf"{METRIC}\s*/\s*{METRIC}\s*/\s*{METRIC}\s*mm")
    if dimensions:
        result.update(zip(("length_mm", "width_mm", "height_mm"), map(float, dimensions.groups())))
    for label, unit, name in [("wheelbase", "mm", "wheelbase_mm"), ("curb weight", "kg", "mass_kg")]:
        field = match(label, rf"{METRIC}\s*{unit}")
        if field:
            result[name] = float(field[1])

    power_pattern = rf"{METRIC}\s*kW\s*(?:\({METRIC}\s*PS\))?\s*/\s*{METRIC}\s*rpm"
    power = match("engine max. power", power_pattern) or match("max. power (net)", power_pattern)
    if power:
        # Some historic English listings have malformed units. A printed PS
        # value, if present, must agree with kW at source rounding precision.
        kw, ps, rpm = power.groups()
        if ps is None or abs(float(kw) - float(ps) * 0.73549875) <= 2:
            result.update(power_kw=float(kw), power_rpm=float(rpm))

    torque_pattern = rf"{METRIC}\s*N(?:[·•∙�. -]*)m\s*(?:\({METRIC}\s*kg(?:f)?m\))?\s*/\s*{METRIC}\s*rpm"
    torque = match("engine max. torque", torque_pattern) or match("max. torque (net)", torque_pattern)
    if torque:
        nm, kgfm, rpm = torque.groups()
        if kgfm is None or abs(float(nm) - float(kgfm) * 9.80665) <= 3:
            result.update(torque_nm=float(nm), torque_rpm=float(rpm))
    tread_pair = rf"{METRIC}(?:\s*mm)?\s*/\s*{METRIC}\s*mm"
    tread = match("tread (front/rear)", tread_pair) or match("tread", tread_pair)
    both = match("tread", rf"{METRIC}\s*mm\s*\(front\s*(?:&|and)\s*rear\)")
    if tread:
        result.update(front_track_mm=float(tread[1]), rear_track_mm=float(tread[2]))
    elif both:
        result.update(front_track_mm=float(both[1]), rear_track_mm=float(both[1]))
    return result


def structured_snapshot(bundle):
    captured = {url: bytes.fromhex(item["body_hex"]) for url, item in bundle["pages"].items()}
    for url, raw in captured.items():
        if hashlib.sha256(raw).hexdigest() != bundle["pages"][url]["sha256"]:
            raise ValueError(f"Source hash mismatch: {url}")
    exhibit_rows = {}
    for family in model_urls(captured[BASE]):
        for row in index_rows(captured[family], family):
            serial = row["collection_id"]
            if serial not in exhibit_rows:
                exhibit_rows[serial] = {**row, "families": [], "index_urls": [], "detail_links": [], "identity_conflict": False}
            current = exhibit_rows[serial]
            current["families"].append(family.removeprefix(BASE).removesuffix(".html"))
            current["index_urls"].append({"url": family, "sha256": bundle["pages"][family]["sha256"]})
            current["detail_links"].append(row["url"])
            if any(current[key].casefold() != row[key].casefold() for key in ("year", "type_code")):
                current["identity_conflict"] = True
            if parse_title(current["title"])[0] != parse_title(row["title"])[0]:
                current["identity_conflict"] = True

    for row in exhibit_rows.values():
        row["detail_links"] = sorted(set(row["detail_links"]))
        detail_sources = {
            link if link in captured else mirror_url(link)
            for link in row["detail_links"]
        }
        detail_targets = {
            refresh_url(link, captured[link]) or link
            for link in detail_sources if link in captured
        }
        detail_pages = {
            link: document(captured[link]) for link in sorted(detail_targets) if link in captured
        }
        actual_pages = [link for link, page in detail_pages.items() if page.select_one("h1")]
        if len(actual_pages) > 1 and len({captured[link] for link in actual_pages}) > 1:
            row["identity_conflict"] = True
        url = actual_pages[0] if actual_pages else row["url"]
        row["url"] = url
        if url not in captured:
            row["capture_error"] = bundle["errors"].get(url, "missing from capture")
            continue
        page = document(captured[url])
        title = page.select_one("h1")
        row["detail_title"] = title.get_text(" ", strip=True) if title else None
        row["sha256"] = bundle["pages"][url]["sha256"]
        if not row["detail_title"]:
            row["identity_conflict"] = True
        elif match := re.search(r"\(((?:19|20)\d{2})\s*(?::|\))", row["detail_title"]):
            row["detail_year"] = match[1]
            row["identity_conflict"] |= row["year"] != match[1]
        row["specifications"] = {
            dl.dt.get_text(" ", strip=True): dl.dd.get_text(" ", strip=True)
            for dl in page.select(".definition_list_A01 dl")
            if dl.dt and dl.dd
        }
        row["values"] = public_fields(row["specifications"])
        detail_text = (row["detail_title"] or "") + " " + row["title"]
        race_specs = " ".join(
            value for key, value in row["specifications"].items()
            if any(selector in key.casefold() for selector in ("power", "torque", "weight", "transmission"))
        )
        row["competition"] = "racing_car" in row["families"] or bool(COMPETITION.search(detail_text))
        row["race_spec_signal"] = bool(re.search(r"\b(?:over|sequential|x-trac|hewland)\b", race_specs, flags=re.IGNORECASE))
        row["prototype"] = "concept_cars" in row["families"] or bool(PROTOTYPE.search(detail_text))
    return exhibit_rows



def project(snapshot):
    compressed = snapshot.read_bytes()
    bundle = json.loads(gzip.decompress(compressed))
    shows = structured_snapshot(bundle)
    columns = (
        "title", "year", "type_code", "url", "families", "detail_year", "detail_links",
        "index_urls", "sha256", "identity_conflict", "capture_error", "competition",
        "race_spec_signal", "prototype", "values",
    )
    exhibits = {}
    indexes = {}
    for serial, row in shows.items():
        exhibit = {key: row[key] for key in columns if key in row}
        for entry in exhibit["index_urls"]:
            indexes[entry["url"]] = entry["sha256"]
        exhibit["index_urls"] = sorted({entry["url"] for entry in exhibit["index_urls"]})
        tires = {
            re.sub(r"\s+", " ", label).strip(): value
            for label, value in row.get("specifications", {}).items()
            if re.fullmatch(r"tires(?:\s*\([^)]*\))?\s*", label, flags=re.IGNORECASE)
            and not re.search(r"none|not|[<>]", value, flags=re.IGNORECASE)
            and re.search("[0-9]", value)
        }
        if tires:
            exhibit["tire_size_labels"] = tires
        exhibits[serial] = exhibit
    return {
        "schema": 1,
        "source": "Nissan Heritage Collection",
        "index_url": BASE,
        "snapshot_sha256": hashlib.sha256(compressed).hexdigest(),
        "indexes": indexes,
    }, exhibits


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=EVIDENCE / "archive-projection.json")
    args = parser.parse_args()
    metadata, exhibits = project(args.snapshot)
    header = json.dumps(metadata, indent=2, ensure_ascii=False)[:-2]
    output = [
        f"    {json.dumps(key)}: {json.dumps(row, ensure_ascii=False, separators=(',', ':'))}"
        for key, row in sorted(exhibits.items(), key=lambda item: int(item[0]))
    ]
    args.output.write_text(header + ',\n  "exhibits": {\n' + ",\n".join(output) + "\n  }\n}\n")


if __name__ == "__main__":
    main()

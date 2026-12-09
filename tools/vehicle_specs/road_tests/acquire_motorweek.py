#!/usr/bin/env python3
"""Acquire public MotorWeek metadata and reduced article facts into a scratch directory."""

import json
import re
from argparse import ArgumentParser
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path
from time import sleep
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

from motorweek import (
    EVIDENCE,
    GEAR,
    METRICS,
    RATING_RE,
    ROOT,
    discovery,
    load_json,
    measurements,
    tested_gear,
    write_json,
)

POSTS = "https://motorweek.org/wp-json/wp/v2/posts"
INDEX = POSTS + "?categories=28&per_page=100&orderby=id&order=asc&_fields=id,date,link,slug,title&page="
HEADERS = {"User-Agent": "Frankenrace vehicle reference research"}


def request(url):
    target = urlsplit(url)
    if target.scheme != "https" or target.netloc != "motorweek.org":
        raise ValueError(f"Unexpected publisher URL {url}")
    with urlopen(Request(url, headers=HEADERS), timeout=25) as response:
        return response.read(), dict(response.headers.items())


class Article(HTMLParser):
    def __init__(self, raw):
        super().__init__()
        self.in_main = False
        self.in_specs = False
        self.item = None
        self.paragraphs = []
        self.fields = {}
        self.feed(raw.decode())

    def handle_starttag(self, tag, attrs):
        classes = set(dict(attrs).get("class", "").split())
        if tag == "div" and "main-content" in classes:
            self.in_main = True
        if tag == "div" and "specifications" in classes and self.in_main:
            self.in_specs = True
        if tag == "div" and "story-next" in classes:
            self.in_main = self.in_specs = False
        if self.in_main and (
            (tag == "p" and not self.in_specs) or (tag == "li" and self.in_specs)
        ):
            self.item = []

    def handle_data(self, data):
        if self.item is not None:
            self.item.append(data)

    def handle_endtag(self, tag):
        if tag not in {"li", "p"} or self.item is None:
            return
        value = " ".join("".join(self.item).replace("’", "'").split())
        self.item = None
        if tag == "p" and value:
            self.paragraphs.append(value)
        if tag == "li" and ":" in value:
            label, value = value.split(":", 1)
            self.fields.setdefault(label.strip().lower(), []).append(value.strip())


def tied_gear(paragraphs, rated_hp):
    found = set()
    for paragraph in paragraphs:
        for hit in re.finditer(
            r"\bour test car(?:'s| was equipped with| had)\s+([^,.]{1,80})",
            paragraph,
            re.IGNORECASE,
        ):
            if GEAR.match(hit.group(1)):
                found.add(tuple(tested_gear(hit.group(1))))
        ratings = {int(hp) for hp in RATING_RE.findall(paragraph)}
        if ratings == {rated_hp} and re.search(r"\b(?:matched|mated|paired) with a\b", paragraph, re.IGNORECASE):
            choices = {tuple(tested_gear(match.group(0))) for match in GEAR.finditer(paragraph)}
            if len(choices) == 1:
                found.update(choices)
    return [list(gear) for gear in sorted(found)]


def page_facts(raw):
    page = Article(raw)
    horsepower = page.fields.get("horsepower", [])
    rated_hp = int(horsepower[0]) if len(horsepower) == 1 and horsepower[0].isdigit() else None
    # Retain only values with numeric syntax and allowed unit tokens.
    cells = {
        key: [
            value if re.fullmatch(r"(?:[0-9. @]|seconds?|mph|feet|ft|average)+", value, re.IGNORECASE) else ""
            for value in page.fields[key]
        ]
        for key in METRICS
        if key in page.fields
    }
    endpoints, _ = measurements(cells)
    values = {endpoint["metric"]: f'{endpoint["value"]:g}' for endpoint in endpoints}
    paragraph = " ".join(page.paragraphs)
    launch = values.get("0–60 mph")
    stop = values.get("60–0 mph")
    quarter = values.get("quarter-mile elapsed")
    return {
        "sha256": sha256(raw).hexdigest(),
        "rated_hp": rated_hp,
        "epa_mileage": bool(page.fields.get("epa mileage")),
        "tested_gears": tied_gear(page.paragraphs, rated_hp),
        "cells": cells,
        "narrative_launch": bool(launch and re.search(
            r"\b0\s*(?:to|-)\s*60\b[^.]{0,35}\b" + re.escape(launch) + r"\s*seconds?\b",
            paragraph, re.IGNORECASE,
        )),
        "narrative_quarter": bool(quarter and re.search(
            r"\b(?:quarter mile|1/4 mile)\b[^.]{0,35}\b" + re.escape(quarter) + r"\s*seconds?\b",
            paragraph, re.IGNORECASE,
        )),
        "narrative_average_stop": bool(stop and re.search(
            r"\bfrom\s+60\b[^.]{0,50}\baverag\w*\s+(?:\w+\s+){0,3}" + re.escape(stop) + r"\s*feet\b",
            paragraph, re.IGNORECASE,
        )),
    }


def get_index():
    page = 1
    current = None
    rows = []
    receipts = []
    while current is None or page <= current[0]:
        url = INDEX + str(page)
        raw, headers = request(url)
        headers = {key.lower(): value for key, value in headers.items()}
        pagination = tuple(int(headers[key]) for key in ("x-wp-totalpages", "x-wp-total"))
        if current is not None and current != pagination:
            raise ValueError("MotorWeek category pagination changed during acquisition")
        current = pagination
        entries = json.loads(raw)
        rows.extend(
            [row["id"], row["date"][:10], row["link"], row["title"]["rendered"]]
            for row in entries
        )
        receipts.append({
            "page": page, "url": url, "sha256": sha256(raw).hexdigest(), "count": len(entries),
        })
        page += 1
        sleep(1.2)
    ids = [row[0] for row in rows]
    if len(rows) != current[1] or ids != sorted(set(ids)):
        raise ValueError("MotorWeek acquired rows disagree with reported ordering or total")
    return rows, receipts


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path, help="new output directory for fresh reference evidence")
    args = parser.parse_args()
    out = args.scratch
    out.mkdir(parents=True)
    index, receipts = get_index()
    write_json(out / "archive-index.json.gz", index, pretty=False)
    write_json(out / "index-receipts.json", receipts)
    catalog = load_json(ROOT / "assets/cars/catalog.json")["cars"]
    specs = load_json(ROOT / "assets/vehicle_specs.json")
    found = discovery(catalog, specs, index)
    write_json(out / "candidates.json.gz", found, pretty=False)
    controls = load_json(EVIDENCE / "controls.json")["cases"]
    control_urls = {row["source"] for row in controls}
    previous_sample = load_json(EVIDENCE / "source-receipts.json")["pages"]
    control_urls.update(row["source"] for row in previous_sample)
    sample = {post for _, post in found["exact_title"]}
    pages = {}
    for post, _, url, _ in index:
        if post in sample or url in control_urls:
            raw, _ = request(url)
            pages[str(post)] = {"source": url, **page_facts(raw)}
            sleep(1.2)
    write_json(out / "sampled-pages.json", pages)


if __name__ == "__main__":
    main()

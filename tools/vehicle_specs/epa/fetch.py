#!/usr/bin/env python3
"""Download or verify the pinned EPA Test Car List snapshot (standard library)."""

import argparse
import html
import json
import re
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime
from hashlib import sha256
from pathlib import Path
from urllib.parse import urljoin
from urllib.request import Request, urlopen

FOLDER = Path(__file__).resolve().parent
INDEX = "https://www.epa.gov/compliance-and-fuel-economy-data/data-cars-used-testing-fuel-economy"


def get(url):
    request = Request(url, headers={"User-Agent": "frankenrace EPA-data research"})
    with urlopen(request, timeout=30) as response:
        return response.read(), {
            "url": response.geturl(),
            "http_last_modified": response.headers.get("Last-Modified"),
            "http_etag": response.headers.get("ETag"),
        }


def describe(path, body):
    return {"path": str(path.relative_to(FOLDER)), "bytes": len(body), "sha256": sha256(body).hexdigest()}


def download(job):
    kind, year, label, url = job
    body, http = get(url)
    path = FOLDER / "raw" / Path(url).name
    assert body and not body[:100].lstrip().lower().startswith((b"<!doctype", b"<html"))
    path.write_bytes(body)
    return {"kind": kind, "year": year, "label": label, "published_url": url, **http, **describe(path, body)}


def refresh():
    body, http = get(INDEX)
    (FOLDER / "raw").mkdir(exist_ok=True)
    index_path = FOLDER / "raw/index.html"
    index_path.write_bytes(body)
    jobs = []
    for href, content in re.findall(r'<a[^>]+href="([^"]+)"[^>]*>(.*?)</a>', body.decode(), re.DOTALL):
        label = " ".join(html.unescape(re.sub("<[^>]+>", "", content)).split())
        year_match = re.match(r"^(\d{4}) Test Car List Data", label)
        if year_match and 1984 <= (year := int(year_match[1])) <= 2009:
            jobs.append(("test_car_list", year, label, urljoin(INDEX, href)))
        if label.startswith("Test Car List Field Definitions"):
            jobs.append(("field_definitions", None, label, urljoin(INDEX, href)))
    years = {year for kind, year, _, _ in jobs if kind == "test_car_list"}
    if years != set(range(1984, 2010)):
        raise ValueError(f"Missing source years: {sorted(set(range(1984, 2010)) - years)}")
    with ThreadPoolExecutor(max_workers=8) as pool:
        sources = list(pool.map(download, sorted(jobs)))
    result = {
        "retrieved_at_utc": datetime.now(UTC).isoformat(timespec="seconds"),
        "index": {"published_url": INDEX, **http, **describe(index_path, body)},
        "sources": sources,
    }
    (FOLDER / "input-manifest.json").write_text(json.dumps(result, indent=2) + "\n")


def verify(restore, verify_index=False):
    manifest = json.loads((FOLDER / "input-manifest.json").read_text())
    items = list(manifest["sources"])
    if verify_index:
        items.insert(0, manifest["index"])
    for item in items:
        path = FOLDER / item["path"]
        if not path.exists() and restore:
            body, _ = get(item["published_url"])
            if describe(path, body)["sha256"] != item["sha256"]:
                raise ValueError(f"Published input changed: {item['published_url']}")
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(body)
        actual = describe(path, path.read_bytes())
        if actual["sha256"] != item["sha256"] or actual["bytes"] != item["bytes"]:
            raise ValueError(f"Unpinned source content: {path}")
    print(f"Verified {len(items)} pinned source files")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["refresh", "verify", "restore"])
    parser.add_argument("--verify-index", action="store_true", help="include the mutable discovery page")
    args = parser.parse_args()
    if args.mode == "refresh":
        refresh()
    verify(restore=args.mode == "restore", verify_index=args.verify_index or args.mode == "refresh")

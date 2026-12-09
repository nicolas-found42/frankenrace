"""Capture Nissan's index, model families, and linked exhibits as a pinned offline dataset."""
import argparse
import gzip
import hashlib
import json
import re
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import urljoin
from urllib.request import Request, urlopen

from bs4 import BeautifulSoup

BASE = "https://www.nissan-global.com/EN/HERITAGE_COLLECTION/"
MIRROR = "https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/"


def mirror_url(url):
    return MIRROR + url.removeprefix(BASE)


def capture(url):
    for retry in range(3):
        try:
            request = Request(url, headers={"User-Agent": "Frankenrace source research/1.0"})
            with urlopen(request, timeout=18) as response:
                return response.read()
        except OSError:
            if retry == 2:
                raise
            time.sleep(1 + retry)


def document(raw):
    try:
        html = raw.decode("utf-8")
    except UnicodeDecodeError:
        html = raw.decode("cp1252", errors="replace")
    return BeautifulSoup(html, "html.parser")


def model_urls(raw):
    return sorted({urljoin(BASE, tag["href"]) for tag in document(raw).select("#heritage_model_navi a[href], #heritage_date_navi a[href]")})


def index_rows(raw, family_url):
    for tile in document(raw).select("div.thumbnail_block"):
        title = tile.select_one("ul.thumbnail_block_list em")
        link = tile.select_one("p.thumbnail_block_btn a[href]")
        labels = [li.get_text(" ", strip=True) for li in tile.select("ul.thumbnail_block_list li")]
        collection = [item[3:] for item in labels if re.fullmatch(r"No\.\d+", item)]
        year = [item[5:].strip() for item in labels if item.startswith("Year:")]
        type_code = [item[5:].strip() for item in labels if item.startswith("Type:")]
        if not year and (area := tile.find_parent(class_="year_area")) and (heading := area.select_one("h2")):
            year = re.findall(r"\b(?:19|20)\d{2}\b", heading.get_text())
        if title and link and collection and year and type_code and link["href"].endswith(".html"):
            yield {
                "collection_id": collection[0].lstrip("0") or "0",
                "title": title.get_text(" ", strip=True),
                "year": year[0],
                "type_code": type_code[0],
                "url": urljoin(family_url, link["href"]),
                "family_url": family_url,
            }


def refresh_url(url, raw):
    meta = document(raw).select_one('meta[http-equiv="refresh" i]')
    if meta and (target := re.search(r"\burl\s*=\s*(.+)$", meta.get("content", ""), flags=re.IGNORECASE)):
        redirected = urljoin(url, target[1].strip("'\""))
        if redirected.startswith((BASE, MIRROR)):
            return redirected
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = capture(BASE)
    with ThreadPoolExecutor(max_workers=8) as pool:
        families = model_urls(root)
        family_pages = dict(zip(families, pool.map(capture, families)))
        exhibits = sorted({
            row["url"]
            for url, page in family_pages.items()
            for row in index_rows(page, url)
        })
        pages = {BASE: root, **family_pages}
        errors = {}
        futures = {url: pool.submit(capture, url) for url in exhibits}
        for url, future in futures.items():
            try:
                pages[url] = future.result()
            except OSError as error:
                errors[url] = str(error)
        refreshes = {
            target for url in exhibits if url in pages and (target := refresh_url(url, pages[url]))
        }
        futures = {url: pool.submit(capture, url) for url in sorted(refreshes - pages.keys())}
        for url, future in futures.items():
            try:
                pages[url] = future.result()
            except OSError as error:
                errors[url] = str(error)
    print(f"{len(families)} model families, {len(exhibits)} linked exhibits, {len(errors)} failed exhibit pages")
    bundle = {
        "index_url": BASE,
        "page_count": len(pages),
        "pages": {
            url: {"sha256": hashlib.sha256(body).hexdigest(), "body_hex": body.hex()}
            for url, body in sorted(pages.items())
        },
        "errors": errors,
    }
    args.output.write_bytes(gzip.compress(json.dumps(bundle, separators=(",", ":")).encode(), mtime=0))


if __name__ == "__main__":
    main()

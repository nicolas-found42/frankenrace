"""Fetch missing public detail pages from Nissan's alternate corporate host."""
import argparse
import gzip
import hashlib
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from capture import capture, mirror_url, refresh_url


def fetch_missing(bundle, urls):
    requested = set()
    with ThreadPoolExecutor(max_workers=3) as pool:
        tasks = {url: pool.submit(capture, url) for url in sorted(urls) if url not in bundle["pages"]}
        for url, task in tasks.items():
            try:
                raw = task.result()
            except OSError as error:
                bundle["errors"][url] = str(error)
                continue
            bundle["pages"][url] = {"sha256": hashlib.sha256(raw).hexdigest(), "body_hex": raw.hex()}
            if target := refresh_url(url, raw):
                requested.add(target)
    return requested


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot", type=Path, required=True)
    parser.add_argument("--projection", type=Path, required=True)
    parser.add_argument("--decisions", type=Path, required=True)
    args = parser.parse_args()
    bundle = json.loads(gzip.decompress(args.snapshot.read_bytes()))
    exhibits = json.loads(args.projection.read_text())["exhibits"]
    matches = json.loads(args.decisions.read_text())
    scored = {serial for model in matches.values() for serial in model["candidates"]}
    urls = {
        mirror_url(link) for serial in scored for link in exhibits[serial]["detail_links"]
        if link not in bundle["pages"]
    }
    print(f"{len(scored)} exact-title exhibit candidates, {len(urls)} original links unavailable")
    redirects = fetch_missing(bundle, urls)
    fetch_missing(bundle, redirects)
    bundle["page_count"] = len(bundle["pages"])
    args.snapshot.write_bytes(gzip.compress(json.dumps(bundle, sort_keys=True, separators=(",", ":")).encode(), mtime=0))
    print(f"{sum(url in bundle['pages'] for url in urls)} recovered detail links from Nissan's alternate host")


if __name__ == "__main__":
    main()

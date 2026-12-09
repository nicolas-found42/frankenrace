#!/usr/bin/env python3
"""Screen local Car and Driver captures and check reviewed benchmark receipts."""
import argparse
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
from urllib.parse import urljoin, urlsplit

PINNED = Path(__file__).with_name("car_and_driver.json")
ARCHIVE = "https://www.caranddriver.com/from-the-archive/"
ARTICLES = re.compile(r"^/(?:reviews|features)/(?:[^/]+/)*a\d+/")
VEHICLE = re.compile(r"^(?:19|20)\d\d\s+[A-Za-z]")
RESULTS = re.compile(r"\bC/D[\s-]+TEST RESULTS\b", re.I)
ESTIMATE = re.compile(r"^\s*[:(\[–-]?\s*(?:C/D\s+)?estimat", re.I)
VOID = frozenset("area base br col embed hr img input link meta param source track wbr".split())
DISTANCES = {60: (55, 350), 70: (75, 450), 100: (145, 900), 150: (280, 1800)}
PAD_DIAMETERS = (200, 300)


class ArchiveHTML(HTMLParser):
    """Capture publisher panel and index landmarks."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack = []
        self.panels = []
        self.links = set()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a" and any(frame[0] == "main" for frame in self.stack):
            href = attrs.get("href") or ""
            if ARTICLES.match(href):
                self.links.add(urljoin(ARCHIVE, urlsplit(href).path))
        if tag in VOID:
            return
        in_body = any(frame[1] for frame in self.stack)
        in_panel = any(frame[2] is not None for frame in self.stack)
        panel = None
        if attrs.get("data-embed") == "specs-panel" or (tag == "p" and in_body and not in_panel):
            panel = {"node_id": attrs.get("data-node-id"), "parts": []}
            self.panels.append(panel)
        self.stack.append((tag, "data-journey-body" in attrs, panel))

    def handle_startendtag(self, tag, attrs):
        if tag in VOID:
            self.handle_starttag(tag, attrs)

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index][0] == tag:
                del self.stack[index:]
                break

    def handle_data(self, data):
        if self.stack and self.stack[-1][0] in {"script", "style"}:
            return
        data = " ".join(data.replace("\u00ad", "").split())
        if data:
            for _, _, panel in reversed(self.stack):
                if panel is not None:
                    panel["parts"].append(data)
                    return


def parse_html(data):
    parser = ArchiveHTML()
    parser.feed(data.decode("utf-8"))
    parser.close()
    return parser


def measured_values(results):
    values = {}
    for speed, (minimum, maximum) in DISTANCES.items():
        pattern = rf"\bbraking\s*,?\s*{speed}\s*[-–−]\s*0\s+mph(?:\s*@\s*impending lockup)?\s*:\s*(\d+)\s*ft\b"
        matches = re.findall(pattern, results, re.I)
        if len(matches) == 1 and minimum <= int(matches[0]) <= maximum:
            values[f"{speed}–0 mph"] = int(matches[0])
    for diameter in PAD_DIAMETERS:
        pattern = rf"\broadholding\s*,?\s*{diameter}[\s-]*ft(?:[\s-]*dia(?:meter)?\.?)?[\s-]*skid\s*pad\*?\s*:\s*(\d+(?:\.\d+)?)\s*g\b"
        matches = re.findall(pattern, results, re.I)
        if len(matches) == 1 and 0.3 <= float(matches[0]) <= 2:
            values[f"{diameter}-ft skidpad"] = float(matches[0])
    return values


def extract_candidates(raw, url):
    candidates = []
    for panel in parse_html(raw).panels:
        parts = panel["parts"]
        starts = [i for i, part in enumerate(parts) if VEHICLE.match(part)] or [0]
        for index, end in zip(starts, starts[1:] + [len(parts)]):
            segment = " ".join(parts[index:end])
            markers = list(RESULTS.finditer(segment))
            if len(markers) != 1:
                continue
            results = segment[markers[0].end():]
            if ESTIMATE.match(results):
                continue
            values = measured_values(results)
            if values:
                candidates.append({
                    "source": url, "node_id": panel["node_id"],
                    "vehicle": parts[index] if VEHICLE.match(parts[index]) else None,
                    "values": values,
                })
    return candidates


def verified_capture(path, digest):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError(f"{path}: SHA-256 differs from pinned input")
    return raw


def capture_name(url):
    return urlsplit(url).path.rstrip("/").split("/")[-1] + ".html"


def screen_captures(index, directory, manifest):
    index_raw = verified_capture(index, manifest["index_sha256"])
    pages = manifest["pages"]
    discovered = parse_html(index_raw).links
    if discovered | set(manifest["supplemental_urls"]) != set(pages):
        raise ValueError("pinned capture URLs differ from the archive and supplemental links")
    candidates = []
    for url, digest in sorted(pages.items()):
        raw = verified_capture(directory / capture_name(url), digest)
        candidates.extend(extract_candidates(raw, url))
    check_candidates(candidates, manifest["reviewed"])
    return candidates


def check_candidates(candidates, reviewed):
    for item in reviewed:
        rows = [
            row for row in candidates
            if row["source"] == item["source"] and row["vehicle"] == item["vehicle"]
            and row["node_id"] == item["node_id"]
        ]
        if len(rows) != 1 or rows[0]["values"] != item["values"]:
            raise ValueError(f'{item["source"]}: pinned panel does not match reviewed measurements')


def check_receipt(receipt, reviewed):
    """Verify the exact comparisons already qualified by the benchmark review."""
    for item in reviewed:
        for metric, value in item["values"].items():
            observations = [
                row for row in receipt["observations"]
                if row["source"] == item["source"] and row["metric"] == metric
                and row["configuration"] == item["configuration"]
            ]
            if len(observations) != 1:
                raise ValueError(f'{item["vehicle"]}/{metric}: expected one original observation')
            row = observations[0]
            unit = "ft" if "mph" in metric else "g"
            if (row["published_value"] != value or row["unit"] != unit
                    or row["reference_kind"] != "instrumented"):
                raise ValueError(f'{item["vehicle"]}/{metric}: receipt conflicts with published data')
            scopes = {
                match["car_id"]: match["match_scope"]
                for match in row["comparisons"]
                if match["comparison_role"] == "independent_measurement"
            }
            if len(row["comparisons"]) != len(scopes) or scopes != item["scopes"]:
                raise ValueError(f'{item["vehicle"]}/{metric}: incorrect asset match, scope or role')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="mode", required=True)
    screen = sub.add_parser("screen", help="extract candidates from pinned local captures")
    screen.add_argument("index", type=Path)
    screen.add_argument("pages", type=Path)
    check = sub.add_parser("check-receipt", help="verify reviewed published endpoints against a local sweep")
    check.add_argument("receipt", type=Path)
    args = parser.parse_args()
    try:
        manifest = json.loads(PINNED.read_text(encoding="utf-8"))
        if args.mode == "screen":
            rows = screen_captures(args.index, args.pages, manifest)
            print(json.dumps(rows, ensure_ascii=False, indent=2))
        else:
            receipt = json.loads(args.receipt.read_text(encoding="utf-8"))
            check_receipt(receipt, manifest["reviewed"])
    except (OSError, TypeError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Screen local Car and Driver captures and check reviewed benchmark receipts."""
import argparse
import hashlib
from html import unescape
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
TIMED_LABELS = {
    "0–60 mph": r"(?:zero to |0[-–−]\s*)?60 mph",
    "0–100 mph": r"(?:zero to |0[-–−]\s*)?100 mph",
}
QUARTER_LABEL = r"(?:standing )?(?:1/4|¼|quarter)[ -]mile"
TIME = r"(\d+(?:\.\d+)?)"
NEXT_DATA = re.compile(r'<script id="__NEXT_DATA__" type="application/json">(.*?)</script>', re.S)
SECTION_END = re.compile(
    r"^(?:(?:C/D|EPA|manufacturer)\s+)?(?:fuel economy|testing explained|interior sound|estimates)\b",
    re.I,
)
ROLLOUT = re.compile(r"\bresults above omit 1-ft rollout of (\d+(?:\.\d+)?) sec\.", re.I)
ROLLOUT_SUFFIX = " (1-ft rollout)"
EXACT_SCOPES = {"same_configuration", "same_road_model_donor_inputs"}
TIMED_METRICS = {*TIMED_LABELS, "quarter-mile elapsed"}
TRAP_METRICS = {"quarter-mile trap speed", "quarter-mile exit speed", "quarter-mile final 66-ft average"}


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


def fragments_after(parts, offset):
    """Keep the publisher's result fragments after a marker in their joined text."""
    for index, part in enumerate(parts):
        if offset <= len(part):
            return [part[offset:].strip(), *parts[index + 1:]]
        offset -= len(part) + 1
    return []


def acceleration_panel(results):
    rows = []
    for part in results:
        line = " ".join(part.replace("\u00ad", "").split())
        if SECTION_END.match(line):
            break
        if line:
            rows.append(line)
    if ESTIMATE.match(next(iter(rows), "")):
        return {}
    measurements = {}
    for metric, label in TIMED_LABELS.items():
        entries = [row for row in rows if re.match(label + r"\b", row, re.I)]
        if len(entries) != 1:
            continue
        match = re.fullmatch(label + rf":\s*{TIME}\s*(?:s|sec\.?)", entries[0], re.I)
        if match and 0 < float(match[1]) < 180:
            measurements[metric] = {"value": float(match[1]), "row": entries[0]}
    quarters = [row for row in rows if re.match(QUARTER_LABEL + r"\b", row, re.I)]
    if len(quarters) == 1:
        # A legacy comparison prints "14.2 @ 98 mph". The combined quarter-mile
        # row still gives a timed distance and its trap speed, not a speed alone.
        match = re.fullmatch(QUARTER_LABEL + rf":\s*{TIME}\s*(?:sec\.?|s)?\s*@\s*{TIME}\s*mph",
                             quarters[0], re.I)
        if match and 0 < float(match[1]) < 180 and 0 < float(match[2]) < 300:
            measurements["quarter-mile elapsed"] = {"value": float(match[1]), "row": quarters[0]}
            measurements["quarter-mile trap speed"] = {"value": float(match[2]), "row": quarters[0]}
    first = measurements.get("0–60 mph", {}).get("value")
    second = measurements.get("0–100 mph", {}).get("value")
    elapsed = measurements.get("quarter-mile elapsed", {}).get("value")
    if first is not None and ((second is not None and second <= first)
                              or (elapsed is not None and elapsed <= first)):
        return {}
    if not measurements:
        return {}
    panel = {"fields": measurements}
    if marker := ROLLOUT.search(" ".join(rows)):
        panel["omitted_one_foot_rollout_s"] = float(marker[1])
    return panel


def embedded_text(node):
    if node["type"] == "text":
        return node["data"]
    if node.get("name") == "br":
        return "\n"
    text = "".join(embedded_text(child) for child in node.get("children", []))
    return text + "\n" if node.get("name") in {"p", "div", "tr"} else text


def embedded_measurements(raw, item):
    """Read the publisher's serialized page data separately from the rendered DOM."""
    scripts = NEXT_DATA.findall(raw.decode("utf-8"))
    if len(scripts) != 1:
        raise ValueError(f'{item["source"]}: expected one publisher page-data script')
    props = json.loads(scripts[0])["props"]["pageProps"]
    alternative = props["data"]["content"][0].get("alternative_body")
    if alternative:
        rows = re.sub(r"<(?:br\b[^>]*|/p|/div)>", "\n", alternative, flags=re.I)
        rows = unescape(re.sub(r"<[^>]+>", "", rows))
    else:
        rows = embedded_text(props["bodyDom"]["children"][int(item["node_id"])])
    lines = [" ".join(line.replace("\u00ad", "").split()) for line in rows.splitlines()]
    headings = [i for i, line in enumerate(lines) if line == item["vehicle"]]
    if len(headings) != 1:
        raise ValueError(f'{item["source"]}: expected one exact publisher vehicle heading')
    start = headings[0] + 1
    end = next((i for i in range(start, len(lines)) if VEHICLE.match(lines[i])), len(lines))
    headings = [i for i in range(start, end) if RESULTS.fullmatch(lines[i].removesuffix(":"))]
    if len(headings) != 1:
        raise ValueError(f'{item["source"]}: expected one publisher test-results heading')
    results = lines[headings[0] + 1:end]
    if ESTIMATE.match(next((line for line in results if line), "")):
        return {}
    return acceleration_panel(results)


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
            acceleration = acceleration_panel(fragments_after(parts[index:end], markers[0].end()))
            if values or acceleration:
                candidates.append({
                    "source": url, "node_id": panel["node_id"],
                    "vehicle": parts[index] if VEHICLE.match(parts[index]) else None,
                    "values": values,
                    **({"acceleration": acceleration} if acceleration else {}),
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
    reviewed_by_url = {}
    for item in manifest["reviewed"]:
        if "acceleration" in item:
            reviewed_by_url.setdefault(item["source"], []).append(item)
    candidates = []
    for url, digest in sorted(pages.items()):
        raw = verified_capture(directory / capture_name(url), digest)
        candidates.extend(extract_candidates(raw, url))
        for item in reviewed_by_url.get(url, []):
            if embedded_measurements(raw, item) != item["acceleration"]:
                raise ValueError(f"{url}: embedded panel differs from pinned acceleration fields")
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
        if ("acceleration" in item
                and rows[0].get("acceleration") != item["acceleration"]):
            raise ValueError(f'{item["source"]}: rendered panel differs from pinned acceleration fields')


def check_receipt(receipt, reviewed):
    """Verify the exact comparisons already qualified by the benchmark review."""
    for item in reviewed:
        endpoints = {
            metric: (value, "ft" if "mph" in metric else "g")
            for metric, value in item["values"].items()
        }
        acceleration = item.get("acceleration", {})
        rollout = acceleration.get("omitted_one_foot_rollout_s")
        if acceleration and set(item["scopes"].values()) <= EXACT_SCOPES:
            suffix = ROLLOUT_SUFFIX if rollout is not None else ""
            endpoints.update({
                metric + suffix: (field["value"], "s")
                for metric, field in acceleration["fields"].items()
                if metric in TIMED_METRICS
            })
        panel_observations = [
            row for row in receipt["observations"]
            if row["source"] == item["source"] and row["configuration"] == item["configuration"]
        ]
        if acceleration:
            unexpected = {
                row["metric"] for row in panel_observations
                if row["metric"].removesuffix(ROLLOUT_SUFFIX) in TIMED_METRICS | TRAP_METRICS
                and row["metric"] not in endpoints
            }
            if unexpected:
                raise ValueError(f'{item["vehicle"]}: unqualified acceleration: {sorted(unexpected)}')
        for metric, (value, unit) in endpoints.items():
            observations = [row for row in panel_observations if row["metric"] == metric]
            if len(observations) != 1:
                raise ValueError(f'{item["vehicle"]}/{metric}: expected one original observation')
            row = observations[0]
            if (row["published_value"] != value or row["unit"] != unit
                    or row["reference_kind"] != "instrumented"):
                raise ValueError(f'{item["vehicle"]}/{metric}: receipt conflicts with published data')
            if metric.endswith(ROLLOUT_SUFFIX) and (
                f"{rollout:g} s" not in row.get("reference_protocol", "")
                or "one-foot rollout" not in row.get("reference_protocol", "")
            ):
                raise ValueError(f'{item["vehicle"]}/{metric}: incorrect rollout disclosure')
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

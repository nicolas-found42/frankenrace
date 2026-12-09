#!/usr/bin/env python3
"""Verify the reviewed publisher trial against local article captures or a fleet report."""
import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re

from screen import capture_name, embedded_measurements, extract_candidates, parse_html, verified_capture

MANIFEST = Path(__file__).with_name("publisher_trial.json")
MT_ROWS = {
    "0-30 mph": "0–30 mph",
    "0-60 mph": "0–60 mph",
    "0-100 mph": "0–100 mph",
    "Braking, 60-0 mph, ft": "60–0 mph",
    "200-ft skidpad, g": "200-ft skidpad",
}


class EditorialRows(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tables = []
        self.table = None
        self.row = None
        self.cell = None
        self.paragraphs = []
        self.paragraph = None

    def handle_starttag(self, tag, attrs):
        if tag == "table":
            self.table = []
        elif tag == "tr" and self.table is not None:
            self.row = []
        elif tag in ("td", "th") and self.row is not None:
            self.cell = []
        elif tag == "p":
            self.paragraph = []

    def handle_endtag(self, tag):
        if tag in ("td", "th") and self.cell is not None:
            self.row.append(" ".join("".join(self.cell).split()))
            self.cell = None
        elif tag == "tr" and self.row is not None:
            self.table.append(self.row)
            self.row = None
        elif tag == "table" and self.table is not None:
            self.tables.append(self.table)
            self.table = None
        elif tag == "p" and self.paragraph is not None:
            self.paragraphs.append(" ".join("".join(self.paragraph).split()))
            self.paragraph = None

    def handle_data(self, data):
        if self.cell is not None:
            self.cell.append(data)
        if self.paragraph is not None:
            self.paragraph.append(data)


def only(rows, what):
    if len(rows) != 1:
        raise ValueError(f"Expected one {what}, found {len(rows)}")
    return rows[0]


def motor_trend_endpoints(raw, vehicle):
    document = EditorialRows()
    document.feed(raw.decode("utf-8"))
    table = only([table for table in document.tables if table and vehicle in table[0]], vehicle)
    column = table[0].index(vehicle)
    test_index = table.index(["Test Data"])
    stop_index = table.index(["Consumer Info"])
    test_rows = table[test_index + 1:stop_index]
    values = {
        key: float(only([row[column] for row in test_rows if row[0] == label], label))
        for label, key in MT_ROWS.items()
    }
    time, speed = only(
        [row[column] for row in test_rows if row[0] == "1/4 mile, sec @ mph"], "quarter-mile row"
    ).split("@")
    return values | {
        "quarter-mile elapsed": float(time),
        "quarter-mile final 66-ft average": float(speed),
    }


def automobile_endpoints(raw):
    document = EditorialRows()
    document.feed(raw.decode("utf-8"))
    pattern = re.compile(r"\bR32 managed the 0-to-60 mph sprint in (\d+(?:\.\d+)?) seconds\b")
    matches = [match[1] for paragraph in document.paragraphs for match in pattern.finditer(paragraph)]
    return {"0–60 mph": float(only(matches, "instrumented R32 result"))}


def extract(raw, item):
    if item["selector"] == "motortrend_test_data":
        return motor_trend_endpoints(raw, item["vehicle"])
    if item["selector"] == "automobile_narrative":
        return automobile_endpoints(raw)
    if item["selector"] == "car_and_driver_panel":
        row = only([
            row for row in extract_candidates(raw, item["source"])
            if row["vehicle"] == item["vehicle"] and row["node_id"] == item["node_id"]
        ], item["vehicle"])
        names = {"quarter-mile trap speed": "quarter-mile final 66-ft average"}
        acceleration = row["acceleration"]
        if item.get("cross_check_embedded") and acceleration != embedded_measurements(raw, item):
            raise ValueError(f"{item['source']}: published DOM and embedded acceleration differ")
        values = row["values"] | {
            names.get(metric, metric): value["value"]
            for metric, value in acceleration["fields"].items()
        }
        if "top speed" in item["values"]:
            panel = only([
                panel for panel in parse_html(raw).panels if panel["node_id"] == item["node_id"]
            ], "measured-speed panel")
            result = only([
                match[1] for word in panel["parts"]
                if (match := re.fullmatch(r"Top Speed:\s*(\d+(?:\.\d+)?) mph", word, re.I))
            ], "unqualified measured-speed row")
            values["top speed"] = float(result)
        return values
    raise ValueError(f"Unknown selector {item['selector']}")


def check_captures(directory, manifest):
    for item in manifest:
        path = directory / capture_name(item["source"])
        values = extract(verified_capture(path, item["sha256"]), item)
        for metric, expected in item["values"].items():
            if values.get(metric) != expected:
                raise ValueError(f"{path}: {metric} differs from the reviewed measurement")


def check_receipt(report, manifest):
    for item in manifest:
        for metric, expected in item["values"].items():
            matches = [
                row for row in report["observations"]
                if row["source"] == item["source"] and row["metric"] == metric
                and row["configuration"] == item["configuration"]
            ]
            row = only(matches, f"{item['source']} {metric}")
            comparison = only(
                [match for match in row["comparisons"] if match["car_id"] == item["car_id"]],
                f"{item['car_id']} {metric}",
            )
            expected_unit = "g" if metric.endswith("skidpad") else (
                "ft" if "–0 mph" in metric else (
                    "mph" if metric in ("quarter-mile final 66-ft average", "top speed") else "s"
                )
            )
            if (row["published_value"] != expected or row["unit"] != expected_unit
                    or row["reference_kind"] != "instrumented"
                    or comparison["comparison_role"] != "independent_measurement"
                    or comparison["match_scope"] != item["scope"]):
                raise ValueError(f"{item['source']} {metric}: published comparison differs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("captures", "receipt"))
    parser.add_argument("path", type=Path)
    parser.add_argument("--manifest", type=Path, default=MANIFEST)
    args = parser.parse_args()
    try:
        manifest = json.loads(args.manifest.read_text())["reviewed"]
        if args.mode == "captures":
            check_captures(args.path, manifest)
        else:
            check_receipt(json.loads(args.path.read_text()), manifest)
    except (OSError, KeyError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()

"""Offline controls for publisher markup and observation provenance."""
import copy
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from screen import (
    acceleration_panel, check_candidates, check_receipt, extract_candidates, screen_captures,
)

SOURCE = "https://www.caranddriver.com/reviews/a100/example-comparison/"
PANEL = """<article data-journey-body>
<div data-embed="specs-panel" data-node-id="7">
<p><b>2001 Example GT</b><br>Limit: 80 feet</p>
<p><b><em>C/D</em> TEST RESULTS</b><br>Braking, 70&shy;–0 mph: 155 ft<br>
Roadholding, 300-ft-diameter skidpad: 0.92 g</p>
<p><b>2001 Example Touring</b><br>Braking, 70–0 mph: 100 ft</p>
<p><b>C/D TEST RESULTS</b><br>Braking, 70–0 mph: 191 ft</p>
</div>
<p data-node-id="8"><b>2000 Another Example</b><br><b>C/D TEST RESULTS</b><br>
Roadholding, 200-ft skidpad: 0.82 g</p>
</article>""".encode()


class ScreenTests(unittest.TestCase):
    def test_compound_panel_keeps_body_and_test_separate(self):
        cars = extract_candidates(PANEL, SOURCE)
        self.assertEqual(
            [(c["node_id"], c["vehicle"], c["values"]) for c in cars],
            [
                ("7", "2001 Example GT", {"70–0 mph": 155, "300-ft skidpad": 0.92}),
                ("7", "2001 Example Touring", {"70–0 mph": 191}),
                ("8", "2000 Another Example", {"200-ft skidpad": 0.82}),
            ],
        )

    def test_requires_published_measurement_units_and_unambiguous_result(self):
        for text in (
            "Braking, 70–0 mph: 145 ft",
            "C/D Test Results (estimated): Braking, 70–0 mph: 145 ft",
            "C/D Test Results: Braking, 70–0 mph: 145 m",
            "C/D Test Results: Braking, 70–0 mph: 1100 ft",
            "C/D Test Results: Braking, 70–0 mph: 145 ft and Braking, 70–0 mph: 151 ft",
            "C/D Test Results: Roadholding: 0.91 g",
            "C/D Test Results: Slalom, 700 ft: 62 mph",
        ):
            with self.subTest(text=text):
                raw = f'<div data-embed="specs-panel"><b>2001 Example</b><p>{text}</p></div>'
                self.assertEqual(extract_candidates(raw.encode(), SOURCE), [])

    def test_standing_rows_do_not_accept_rolling_estimated_duplicate_or_trap_only(self):
        for rows in (
            ("Street start, 5–60 mph: 5.4 sec", "Rolling start, 5–60 mph: 5.4 sec"),
            ("(estimated)", "60 mph: 5.4 sec"),
            ("Manufacturer Estimates", "60 mph: 5.4 sec"),
            ("60 mph (estimated): 5.4 sec",),
            ("60 mph: 5.4 sec", "60 mph: 5.2 sec"),
            ("1/4 mile: 98 mph",),
            ("1/4 mile: 14.2 sec @ 98 km/h",),
            ("60 mph: 5.4 sec", "100 mph: 5.3 sec"),
        ):
            with self.subTest(rows=rows):
                self.assertEqual(acceleration_panel(rows), {})
        panel = acceleration_panel((
            "Street start, 5–60 mph: 5.4 sec",
            "60 mph: 5.2 sec",
            "1/4 mile: 14.2 @ 98 mph",
            "Results above omit", "1-ft rollout", "of 0.3 sec.",
            "FUEL ECONOMY", "100 mph: 10 sec",
        ))
        self.assertEqual(panel["omitted_one_foot_rollout_s"], 0.3)
        self.assertEqual({key: field["value"] for key, field in panel["fields"].items()}, {
            "0–60 mph": 5.2, "quarter-mile elapsed": 14.2, "quarter-mile trap speed": 98.0,
        })

    def test_mutated_serialized_car_result_cannot_replay_correct_rendered_panel(self):
        body = (
            "<p>2001 Example GT<br>C/D TEST RESULTS<br>60 mph: 5.2 sec</p>"
            "<p>2001 Example Touring<br>C/D TEST RESULTS<br>60 mph: 6.1 sec</p>"
        )
        rendered = f'<div data-embed="specs-panel" data-node-id="7">{body}</div>'
        props = {"props": {"pageProps": {"data": {"content": [{"alternative_body": body}]}}}}
        script_template = '<script id="__NEXT_DATA__" type="application/json">{}</script>'
        expected = extract_candidates(rendered.encode(), SOURCE)
        self.assertEqual([r["acceleration"]["fields"]["0–60 mph"]["value"] for r in expected], [5.2, 6.1])
        with TemporaryDirectory() as folder:
            directory = Path(folder)
            index = directory / "index.html"
            page = directory / "example-comparison.html"
            index.write_text('<main><a href="/reviews/a100/example-comparison/">Test</a></main>')
            manifest = {
                "index_sha256": hashlib.sha256(index.read_bytes()).hexdigest(),
                "supplemental_urls": [],
                "reviewed": expected,
            }

            def replay():
                capture = (rendered + script_template.format(json.dumps(props))).encode()
                page.write_bytes(capture)
                manifest["pages"] = {SOURCE: hashlib.sha256(capture).hexdigest()}
                return screen_captures(index, directory, manifest)

            self.assertEqual(replay(), expected)
            props["props"]["pageProps"]["data"]["content"][0]["alternative_body"] = body.replace(
                "60 mph: 5.2 sec", "60 mph: 6.1 sec",
            )
            with self.assertRaisesRegex(ValueError, "embedded panel differs"):
                replay()

    def test_receipt_requires_documented_rollout_and_withholds_representative_timing(self):
        item = {
            "source": SOURCE, "vehicle": "2001 Example", "configuration": "2001 Example, 5MT",
            "values": {}, "scopes": {"game/id": "same_configuration"},
            "acceleration": {
                "fields": {"0–60 mph": {"value": 5.2, "row": "60 mph: 5.2 sec"}},
                "omitted_one_foot_rollout_s": 0.3,
            },
        }
        observation = {
            "source": SOURCE, "configuration": item["configuration"], "metric": "0–60 mph (1-ft rollout)",
            "unit": "s", "published_value": 5.2, "reference_kind": "instrumented",
            "reference_protocol": "The archived panel reports omitting 0.3 s for one-foot rollout.",
            "comparisons": [
                {"car_id": "game/id", "match_scope": "same_configuration",
                 "comparison_role": "independent_measurement"},
            ],
        }
        check_receipt({"observations": [observation]}, [item])
        for field, mutated in (
            ("metric", "0–60 mph"),
            ("metric", "quarter-mile trap speed"),
            ("metric", "quarter-mile final 66-ft average"),
            ("unit", "ft"),
            ("reference_protocol", "One-foot rollout of 0.2 s"),
        ):
            with self.subTest(mutated=mutated), self.assertRaises(ValueError):
                check_receipt({"observations": [observation | {field: mutated}]}, [item])
        representative = item | {"scopes": {"game/id": "representative_configuration"}}
        check_receipt({"observations": []}, [representative])
        with self.assertRaisesRegex(ValueError, "unqualified acceleration"):
            check_receipt({"observations": [observation]}, [representative])

    def test_revision_must_match_pin(self):
        with TemporaryDirectory() as folder:
            directory = Path(folder)
            index = directory / "index.html"
            page = directory / "example-comparison.html"
            index.write_text('<main><a href="/reviews/a100/example-comparison/?ref=index">Test</a></main>')
            page.write_bytes(PANEL)
            manifest = {
                "index_sha256": hashlib.sha256(index.read_bytes()).hexdigest(),
                "supplemental_urls": [],
                "pages": {SOURCE: hashlib.sha256(PANEL).hexdigest()},
                "reviewed": [],
            }
            self.assertEqual(len(screen_captures(index, directory, manifest)), 3)
            page.write_bytes(PANEL + b" ")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                screen_captures(index, directory, manifest)

    def test_reviewed_result_abstains_when_heading_or_locator_differs(self):
        rows = extract_candidates(PANEL, SOURCE)
        reviewed = [dict(rows[0])]
        check_candidates(rows, reviewed)
        for field, value in [("vehicle", "2002 Example GT"), ("node_id", "8"),
                             ("values", {"70–0 mph": 191})]:
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "pinned panel"):
                check_candidates(rows, [dict(reviewed[0], **{field: value})])

    def test_duplicate_shared_original_and_changed_evidence_role_fail(self):
        scopes = {"game_a/id_1": "same_configuration", "game_b/id_2": "same_road_model_donor_inputs"}
        item = {"source": SOURCE, "vehicle": "2001 Example",
                "configuration": "2001 Example, 5MT", "values": {"70–0 mph": 160}, "scopes": scopes}
        row = {
            "source": SOURCE, "configuration": item["configuration"], "metric": "70–0 mph", "unit": "ft",
            "published_value": 160, "reference_kind": "instrumented",
            "comparisons": [
                {"car_id": car, "match_scope": scope, "comparison_role": "independent_measurement"}
                for car, scope in scopes.items()
            ],
        }
        check_receipt({"observations": [row]}, [item])
        with self.assertRaisesRegex(ValueError, "one original observation"):
            check_receipt({"observations": [row, row]}, [item])
        changed = copy.deepcopy(row)
        changed["comparisons"][0]["comparison_role"] = "calibration_target"
        with self.assertRaisesRegex(ValueError, "scope or role"):
            check_receipt({"observations": [changed]}, [item])


if __name__ == "__main__":
    unittest.main()

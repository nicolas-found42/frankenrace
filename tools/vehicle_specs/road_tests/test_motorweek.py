import unittest
from collections import Counter
from copy import deepcopy
from unittest.mock import patch

from acquire_motorweek import page_facts
from motorweek import EVIDENCE, ROOT, load_json, measurements, project, replay


class MotorWeekTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.index = load_json(EVIDENCE / "archive-index.json.gz")
        cls.pages = load_json(EVIDENCE / "sampled-pages.json")
        cls.specs = load_json(ROOT / "assets/vehicle_specs.json")
        with patch("socket.create_connection", side_effect=AssertionError("Offline replay used network")):
            cls.found, cls.projected, cls.omitted = replay()

    def test_source_counts_and_exact_projection(self):
        self.assertEqual(len(self.index), 1951)
        self.assertEqual(len(load_json(ROOT / "assets/cars/catalog.json")["cars"]), 1262)
        self.assertEqual(len(self.pages), 26)
        self.assertEqual(
            [(len(pairs), len({car for car, _ in pairs}), len({post for _, post in pairs}))
             for pairs in self.found.values()],
            [(2586, 435, 460), (22, 21, 20), (2, 2, 2)],
        )
        self.assertEqual(self.found, load_json(EVIDENCE / "candidates.json.gz"))
        self.assertEqual(self.projected, load_json(EVIDENCE / "accepted.json"))
        self.assertEqual(self.omitted, load_json(EVIDENCE / "withheld.json"))
        self.assertEqual({row["trap_mph_withheld"] for row in self.omitted}, {87.0, 97.0})
        for panel in self.projected["panels"]:
            self.assertEqual(panel["source_region"], "US")
            self.assertEqual(panel["timing"], "unspecified")
            self.assertEqual(
                [entry["metric"] for entry in panel["endpoints"]],
                ["0–60 mph", "quarter-mile elapsed", "60–0 mph"],
            )
            self.assertEqual([entry["unit"] for entry in panel["endpoints"]], ["s", "s", "ft"])

    def test_controls_and_parse_coverage(self):
        receipt = load_json(EVIDENCE / "controls.json")
        urls = {url: post for post, _, url, _ in self.index}
        loose = {tuple(row) for row in self.found["family"]}
        strict = {tuple(row) for row in self.found["curated_identity"]}
        outcomes = Counter()
        for case in receipt["cases"]:
            with self.subTest(case=case["reason"]):
                post = urls[case["source"]]
                pair = (case["car_id"], post)
                self.assertEqual(pair in loose, case["name_only"])
                actual = pair in strict
                if case["type"] == "counterfactual config":
                    pages = deepcopy(self.pages)
                    if "4AT" in case["reason"]:
                        pages[str(post)]["tested_gears"] = [[4, "automatic"]]
                    elif "supercharged" in case["reason"]:
                        pages[str(post)]["rated_hp"] = 200
                    elif "5MT" in case["reason"]:
                        pages[str(post)]["tested_gears"] = [[5, "manual"]]
                    else:
                        self.fail("Unhandled control")
                    actual = bool(project(self.index, self.specs, [pair], pages)[0]["panels"])
                self.assertEqual(actual, case["strict"])
                self.assertEqual(actual, case["expected"])
                outcomes[(actual, case["type"])] += 1
        self.assertEqual(dict(outcomes), {(True, "real"): 2, (False, "real"): 4, (False, "counterfactual config"): 3})
        panel_counts = Counter(len(measurements(row["cells"])[0]) for row in self.pages.values())
        self.assertEqual({str(k): v for k, v in panel_counts.items()}, receipt["complete_panel_coverage"])

    def test_missing_or_conflicting_source_facts_withhold(self):
        pair = self.found["curated_identity"][0]
        post = str(pair[1])
        for key, value in (
            ("epa_mileage", False),
            ("narrative_quarter", False),
            ("narrative_average_stop", False),
            ("source", "https://example.org/"),
            ("sha256", ""),
        ):
            with self.subTest(field=key):
                pages = deepcopy(self.pages)
                pages[post][key] = value
                projected, omitted = project(self.index, self.specs, [pair], pages)
                self.assertEqual(projected["panels"], [])
                self.assertEqual(omitted, [])
        self.assertEqual(measurements({
            "0-60 mph": ["7.6 seconds", ""],
            "1/4 mile": ["15.9 seconds @ 87 kph"],
            "60-0 mph": ["130"],
        }), ([], None))

    def test_html_separates_attributed_gear_from_offered_option(self):
        facts = page_facts(b"""
            <div class="main-content">
              <p>Our test car had 5-speed manual, with a 4-speed automatic available.</p>
              <div class="specifications"><ul>
                <li><strong>Horsepower:</strong> 160</li>
                <li><strong>60-0 MPH:</strong> 130 Feet</li>
                <li><strong>60-0 MPH:</strong> unresolved alternate value</li>
              </ul></div>
              <div class="story-next"><p>Other arrangements</p></div>
            </div>
        """)
        self.assertEqual(facts["tested_gears"], [[5, "manual"]])
        self.assertEqual(facts["rated_hp"], 160)
        self.assertEqual(measurements(facts["cells"]), ([], None))


if __name__ == "__main__":
    unittest.main()

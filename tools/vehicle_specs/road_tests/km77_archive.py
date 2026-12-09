#!/usr/bin/env python3
"""Bounded replay of public km77 trim-specific measurement tables."""

import argparse
import json
import re
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from urllib.request import Request, urlopen
from urllib.robotparser import RobotFileParser

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/km77"
DEFAULT_CACHE = ROOT / ".afk/research/eu-road-archive"

HOST = "https://www.km77.com"
UA = "Mozilla/5.0"
MEASURE = "/mediciones-propias/detalle"
METRICS = {
    "Aceleración 80-120 km/h": ("rolling_80_120_kmh_s", "s"),
    "Recuperación en 4ª": ("recovery_from_gear4_80_120_kmh_s", "s"),
    "Recuperación en 5ª": ("recovery_from_gear5_80_120_kmh_s", "s"),
    "Recuperación en 6ª": ("recovery_from_gear6_80_120_kmh_s", "s"),
    "Recuperación en 7ª": ("recovery_from_gear7_80_120_kmh_s", "s"),
    "Distancia frenado 120-0 km/h": ("braking_120_0_kmh_m", "m"),
    "Distancia frenado 60-0 km/h": ("braking_60_0_kmh_m", "m"),
}


def fetch(path, allow_net, robot, cache):
    filename = cache / "km77-cache" / (sha256(path.encode()).hexdigest() + ".html")
    if filename.exists():
        return filename.read_bytes()
    if not allow_net or not robot.can_fetch(UA, HOST + path):
        raise RuntimeError("not downloaded or robots disallowed")
    url = HOST + path
    with urlopen(Request(url, headers={"User-Agent": UA}), timeout=10) as reply:
        if urlsplit(reply.geturl()).netloc != urlsplit(HOST).netloc:
            raise RuntimeError("off-domain redirect")
        raw = reply.read()
    filename.parent.mkdir(parents=True, exist_ok=True)
    filename.write_bytes(raw)
    return raw


def path_for(href):
    p = urlsplit(urljoin(HOST, href))
    if p.netloc != urlsplit(HOST).netloc or not p.path.startswith("/coches/"):
        raise ValueError(href)
    return p.path


def body(path):
    return (
        path.removesuffix("/datos")
        .removesuffix(MEASURE)
        .removesuffix("/mediciones-propias")
    )


def tables(raw):
    from bs4 import BeautifulSoup

    html = BeautifulSoup(raw, "html.parser")
    result = []
    for table in html.select("table.table-km77-measurements"):
        tr = table.select("tr")
        if not tr or tr[0].find("th").get_text(" ", strip=True) != "Prestaciones":
            continue
        headings = tr[0].find_all("th", recursive=False)[1:]
        columns = []
        for idx, heading in enumerate(headings):
            owning_link = heading.find("a", href=True)
            if owning_link is None:
                continue
            owning_path = path_for(owning_link["href"])
            if (
                not owning_path.endswith("/datos")
                or len(body(owning_path).split("/")) != 8
            ):
                raise ValueError(owning_path)
            label = owning_link.get_text(" ", strip=True)
            owner = body(owning_path)
            variant_markers = [
                option["data-nql"]
                for option in heading.select("option[selected][data-nql]")
                if option["data-nql"].count(":") == 7
            ]
            if variant_markers != [publisher_id(owner)]:
                raise ValueError(
                    f"{owner}: selected publisher variant and linked column differ"
                )
            columns.append([idx, owner, label, {}])
        for row in tr[1:]:
            cells = row.find_all(["th", "td"], recursive=False)
            if not cells:
                continue
            metric = METRICS.get(cells[0].get_text(" ", strip=True))
            if metric is None:
                continue
            if len(cells) != len(headings) + 1:
                raise ValueError("measurement row and variant column counts differ")
            field, unit = metric
            for index, _, _, values in columns:
                literal = cells[index + 1].get_text(" ", strip=True)
                m = re.fullmatch(rf"([0-9]+(?:[.,][0-9]+)?)\s+{unit}", literal)
                if m:
                    values[field] = float(m[1].replace(",", "."))
                elif literal not in {"", "-", "—"}:
                    raise ValueError((field, literal))
        result.extend(
            (owner, label, values) for _, owner, label, values in columns if values
        )
    return result


BENCHMARK = {
    "rolling_80_120_kmh_s": ("80–120 km/h", "s"),
    "recovery_from_gear4_80_120_kmh_s": ("80–120 km/h from gear 4", "s"),
    "recovery_from_gear5_80_120_kmh_s": ("80–120 km/h from gear 5", "s"),
    "recovery_from_gear6_80_120_kmh_s": ("80–120 km/h from gear 6", "s"),
    "braking_120_0_kmh_m": ("120–0 km/h", "m"),
}


def read_json(path):
    return json.loads(path.read_text())


def publisher_id(owner):
    return "ve:car:" + owner.removeprefix("/coches/").replace("/", ":")


def loose_family_hit(catalog_label, owner):
    make, family, *_ = owner.removeprefix("/coches/").split("/")
    label = re.sub(r"[^a-z0-9]+", "-", catalog_label.lower()).strip("-")
    if not label.startswith(make + "-"):
        return False
    remainder = label.removeprefix(make + "-")
    # BMW 1 Series often appears as the engine badge alone in the roster.
    if make == "bmw" and family == "serie-1":
        return bool(re.match(r"1[0-9]{2}[id]?(?:-|$)", remainder))
    return remainder == family or remainder.startswith(family + "-")


def qualification(panel, catalog, accepted):
    direct = {
        (ident, row["publisher_path"]) for ident, row in panel["bindings"].items()
    }
    admitted = {
        (row["car_id"], body(path_for(row["source"]))) for row in accepted["panels"]
    }
    challenges = {
        (row["car_id"], row["publisher_path"]): row["reason"]
        for row in panel["challenges"]
    }
    outputs = {}
    for ident, owner in sorted(direct | challenges.keys()):
        expected = (ident, owner) in direct
        outputs[ident + " | " + owner] = {
            "eligible": expected,
            "loose_family_match": loose_family_hit(catalog[ident]["name"], owner),
            "source_qualified": (ident, owner) in admitted,
            "reason": challenges.get(
                (ident, owner), "same identified 2004 production road model"
            ),
        }
    return {
        "eligible": len(direct),
        "negative_or_unresolved": len(challenges),
        "loose_positive_hits": sum(
            row["eligible"] and row["loose_family_match"] for row in outputs.values()
        ),
        "loose_ineligible_hits": sum(
            not row["eligible"] and row["loose_family_match"]
            for row in outputs.values()
        ),
        "qualified_positive_hits": sum(
            row["eligible"] and row["source_qualified"] for row in outputs.values()
        ),
        "qualified_ineligible_hits": sum(
            not row["eligible"] and row["source_qualified"] for row in outputs.values()
        ),
        "controls": outputs,
    }


def supplemental(panel, catalog, authored, donor, approvals, verified_paths=None):
    output = []
    used = set()
    for ident, binding in panel["bindings"].items():
        owner = binding["publisher_path"]
        native_id = publisher_id(owner)
        source_url = HOST + owner + MEASURE
        source = panel["variants"][owner]
        year = binding["model_year"]
        stock = donor[ident]
        if (
            (catalog[ident]["name"], catalog[ident]["year"])
            != (binding["catalog_label"], str(year))
            or binding["source_region"] != "ES"
            or approvals[ident]["name"] != binding["catalog_label"]
        ):
            raise ValueError(f"{ident}: catalog or independent market identity differs")
        if (
            native_id != binding["publisher_native_id"]
            or native_id in used
            or not binding["article"].startswith(HOST + owner + "/informacion/")
            or not binding["article_date"].startswith(str(year) + "-")
        ):
            raise ValueError(
                f"{ident}: original test locator, period, or unique owner differs"
            )
        if (
            not source["own_column_confirmed"]
            or len(source["labels"]) != 1
            or source["conflicts"]
            or source_url not in {r["url"] for r in source["reports"]}
        ):
            raise ValueError(
                f"{ident}: no unanimous directly attributable measurement column"
            )
        if (
            stock["gear_count"] != binding["test_gear_count"]
            or binding["transmission"] != "6-speed manual"
            or abs(authored[ident]["power_kw"] - binding["rated_power_kw"]) > 1
        ):
            raise ValueError(f"{ident}: peak power, grade or gearbox differs")
        metrics = source["metrics"]
        if verified_paths is not None and any(
            verified_paths[owner].get(k) != v for k, v in metrics.items()
        ):
            raise ValueError(
                f"{ident}: fresh raw source differs from the qualified measurement"
            )
        endpoints = []
        for key, (label, unit) in BENCHMARK.items():
            if key not in metrics:
                continue
            value = metrics[key]
            low, high = (25, 115) if unit == "m" else (1, 45)
            if type(value) not in {float, int} or not low <= value <= high:
                raise ValueError(f"{ident}: invalid {key} measurement")
            if unit == "s" and value < metrics.get("rolling_80_120_kmh_s", 0):
                raise ValueError(
                    f"{ident}: fixed-start gear faster than optimized time"
                )
            endpoints.append({"metric": label, "unit": unit, "value": value})
        if not endpoints:
            raise ValueError(f"{ident}: no accepted measured endpoints")
        used.add(native_id)
        output.append(
            {
                "car_id": ident,
                "source_test_id": f"km77:{native_id}",
                "source": source_url,
                "source_region": binding["source_region"],
                "test_model_year": year,
                "test_gear_count": binding["test_gear_count"],
                "transmission": binding["transmission"],
                "model_match": binding["model_match"],
                "match_scope": "same_road_model_donor_inputs",
                "configuration": binding["configuration"],
                "published": "km77 editorial road test, " + binding["article_date"],
                "protocol": "Measured 80–120 km/h from pre-applied full throttle. Optimal gears for acceleration or the named start gear for recovery, allowing an upshift at the limiter. Brakes applied at 130–140 km/h for the interval measured from 120 km/h. Test load and surface conditions unspecified.",
                "timing": "unspecified",
                "independent": True,
                "endpoints": endpoints,
            }
        )
    accepted_pairs = {
        (row["car_id"], panel["bindings"][row["car_id"]]["publisher_path"])
        for row in output
    }
    for challenge in panel["challenges"]:
        pair = (challenge["car_id"], challenge["publisher_path"])
        if (
            pair in accepted_pairs
            or pair[0] not in catalog
            or pair[1] not in panel["variants"]
        ):
            raise ValueError(f"invalid or admitted negative control: {pair}")
    return {"schema": 1, "panels": output}


def check_accepted(cache, check_sources):
    panel = read_json(EVIDENCE / "source-panel.json")
    catalog = {r["id"]: r for r in read_json(ROOT / "assets/cars/catalog.json")["cars"]}
    authored = read_json(ROOT / "assets/vehicle_specs.json")
    donor = read_json(ROOT / "assets/gt_stock.json")
    qualified = read_json(EVIDENCE.parent / "registry/projection.json")[
        "qualified_european_approval_families"
    ]
    verified = None
    if check_sources:
        verified = {}
        for binding in panel["bindings"].values():
            owner = binding["publisher_path"]
            source_path = owner + MEASURE
            raw = fetch(source_path, False, None, cache)
            records = panel["variants"][owner]["reports"]
            expected = next(
                r["sha256"] for r in records if r["url"] == HOST + source_path
            )
            if sha256(raw).hexdigest() != expected:
                raise ValueError(f"{owner}: pinned source hash differs")
            own = [metrics for path, _, metrics in tables(raw) if path == owner]
            if len(own) != 1:
                raise ValueError(
                    f"{owner}: source must have one independent owning column"
                )
            verified[owner] = own[0]
    return supplemental(panel, catalog, authored, donor, qualified, verified)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true")
    parser.add_argument("--extra", type=int, default=0)
    parser.add_argument("--cache", type=Path, default=DEFAULT_CACHE)
    parser.add_argument(
        "--accepted", action="store_true", help="emit checked supplemental panels"
    )
    parser.add_argument(
        "--check", action="store_true", help="compare offline replay to accepted.json"
    )
    parser.add_argument(
        "--qualification",
        action="store_true",
        help="emit the family-match challenge results",
    )
    parser.add_argument(
        "--check-sources",
        action="store_true",
        help="additionally replay cached original owning pages",
    )
    config = parser.parse_args()
    if config.accepted or config.check or config.check_sources or config.qualification:
        accepted = check_accepted(config.cache, config.check_sources)
        if config.check:
            if accepted != read_json(EVIDENCE / "accepted.json"):
                raise SystemExit("km77 accepted panels differ from offline replay")
        elif config.qualification:
            panel = read_json(EVIDENCE / "source-panel.json")
            catalog = {
                r["id"]: r for r in read_json(ROOT / "assets/cars/catalog.json")["cars"]
            }
            print(
                json.dumps(
                    qualification(panel, catalog, accepted),
                    indent=2,
                    ensure_ascii=False,
                )
            )
        else:
            print(json.dumps(accepted, indent=2, ensure_ascii=False))
        return
    seeds = read_json(HERE / "km77_seeds.json")
    robot = RobotFileParser()
    robot.parse((config.cache / "km-robots.html").read_text().splitlines())
    all_records = defaultdict(list)
    rows = []

    def get(path):
        try:
            raw = fetch(path, config.download, robot, config.cache)
            return path, sha256(raw).hexdigest(), tables(raw), None
        except (OSError, ValueError, RuntimeError) as exc:
            return path, None, [], str(exc)

    def process(batch):
        with ThreadPoolExecutor(max_workers=5) as pool:
            for path, digest, columns, error in pool.map(get, batch):
                rows.append(
                    {
                        "url": HOST + path,
                        "sha256": digest,
                        "columns": len(columns),
                        **({"error": error} if error else {}),
                    }
                )
                for owner, label, values in columns:
                    all_records[owner].append(
                        {
                            "label": label,
                            "metrics": values,
                            "url": HOST + path,
                            "own_column": owner == body(path),
                        }
                    )

    process(seeds)
    if config.extra:
        additional = sorted(
            {owner + MEASURE for owner in all_records if owner + MEASURE not in seeds}
        )
        process(additional[: config.extra])
    records = {}
    for owner, observations in sorted(all_records.items()):
        names = {o["label"] for o in observations}
        known = defaultdict(set)
        for o in observations:
            for k, v in o["metrics"].items():
                known[k].add(v)
        records[owner] = {
            "observations": len(observations),
            "labels": sorted(names),
            "metrics": {k: next(iter(v)) for k, v in known.items() if len(v) == 1},
            "conflicts": {k: sorted(v) for k, v in known.items() if len(v) > 1},
            "own_column_confirmed": any(o["own_column"] for o in observations),
            "urls": sorted({o["url"] for o in observations}),
        }
    print(
        json.dumps(
            {"source_pages": rows, "records": records}, indent=2, ensure_ascii=False
        )
    )


if __name__ == "__main__":
    main()

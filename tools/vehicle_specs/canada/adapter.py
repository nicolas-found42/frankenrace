#!/usr/bin/env python3
"""Qualify Transport Canada CVS geometry using exact identity and independent controls."""

import argparse
import csv
import hashlib
import io
import json
import re
import struct
import unicodedata
import zipfile
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = ROOT / "evidence/vehicle-sources/canada"
SOURCE = "https://carsp.ca/en/news-and-resources/safety-sources/canadian-vehicle-specifications/"
GUIDE = "https://open.canada.ca/data/dataset/913f8940-036a-45f2-a5f2-19bde76c1252/resource/15dd7a58-f8c1-4ff0-84bf-200198ea17fb/download/guide_to_the_canadian_vehicle_specifications_databaseen.pdf"
DIMENSIONS = {"length_m": "OL", "width_m": "OW", "wheelbase_m": "WB"}
TRACKS = {"front_track_m": "TWF", "rear_track_m": "TWR"}
NUMERIC = {"OL", "OW", "OH", "WB", "CW", "TWF", "TWR"}
BODY_NAMES = {
    "CABRIO": "OPEN", "CABRIOLET": "OPEN", "CONV": "OPEN", "CONVERTIBLE": "OPEN", "ROADSTER": "OPEN",
    "SPIDER": "OPEN", "SPYDER": "OPEN", "COUPE": "COUPE", "CPE": "COUPE", "HARDTOP": "HARDTOP",
    "HATCH": "HATCH", "HATCHBACK": "HATCH", "SEDAN": "SEDAN", "SED": "SEDAN", "SALOON": "SEDAN",
    "WAGON": "WAGON", "ESTATE": "WAGON", "SW": "WAGON", "SUV": "SUV", "TRUCK": "TRUCK",
}
MAKES = {"MERCEDES": "MERCEDES BENZ", "CHEVY": "CHEVROLET", "VW": "VOLKSWAGEN"}
EXCLUDED_CLASS = {"bike", "chopper", "copbike", "concept", "racecar", "copcar"}
NON_PRODUCTION = re.compile(
    r"\b(?:race|racing|rally|jgtc|wrc|dtm|concept|prototype|police|super gt|nascar|"
    r"pace\s*car|cup\s*car|lm\s*edition|dub\s*edition|drag\s*car)\b", re.IGNORECASE
)
MARKET = re.compile(
    r"\b(?:canadian|canada|cnd|north american|u\.?s\.?(?:\s+(?:market|spec|my)|\s+\d{4})|"
    r"usa|usdm|jdm|japan(?:ese)?|european|eu(?:rope)?\s+spec|uk(?:\s+market)?|australian)\b",
    re.IGNORECASE,
)
TOLERANCE = {"length_m": 0.015, "width_m": 0.012, "wheelbase_m": 0.012,
             "front_track_m": 0.012, "rear_track_m": 0.012}
FILE = re.compile(r"spe(19\d{2}|20\d{2})\.(csv|dbf)$", re.IGNORECASE)


def read(path):
    return json.loads(path.read_text())


def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False, sort_keys=True) + "\n")


def words(text):
    ascii_text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode()
    return re.findall("[A-Z0-9]+", ascii_text.upper())


def make_name(text):
    key = " ".join(words(text))
    return MAKES.get(key, key)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dbf_records(data):
    count, header, size = struct.unpack_from("<IHH", data, 4)
    descriptors = [
        (data[i:i+11].split(b"\0")[0].decode("ascii"), data[i+16])
        for i in range(32, header-1, 32)
    ]
    if data[header-1] != 13 or 1 + sum(width for _, width in descriptors) != size:
        raise ValueError("Unexpected CVS DBF layout")
    for row_index in range(count):
        start = header + row_index * size
        record = data[start:start+size]
        if len(record) != size:
            raise ValueError("Truncated CVS DBF")
        if record[0] == 42:
            continue
        if record[0] != 32:
            raise ValueError("Unknown CVS DBF record marker")
        offset, row = 1, {}
        for label, width in descriptors:
            row[label] = record[offset:offset+width].decode("cp1252", errors="replace").strip()
            offset += width
        yield row_index + 1, row


def numeric(text):
    text = str(text).strip()
    return float(text) if re.fullmatch(r"\d+(?:\.\d+)?", text) and float(text) > 0 else None


def source_rows(path, years):
    buckets = defaultdict(list)
    manifest = {}
    with zipfile.ZipFile(path) as archive:
        names = {}
        for name in archive.namelist():
            if match := FILE.fullmatch(name):
                year = int(match[1])
                if year not in names or match[2].casefold() == "csv":
                    names[year] = name
        for year in sorted(years & names.keys()):
            name = names[year]
            data = archive.read(name)
            if name.casefold().endswith(".csv"):
                text = data.decode("utf-8-sig", errors="replace")
                rows = enumerate(csv.DictReader(io.StringIO(text)), start=2)
            else:
                rows = dbf_records(data)
            count = 0
            for index, row in rows:
                if not row.get("MAKE") or not row.get("MODEL"):
                    continue
                make = make_name(row["MAKE"])
                metrics = {k: value for k in NUMERIC if (value := numeric(row.get(k))) is not None}
                if any(not (100 <= metrics.get(k, 100) <= 1500) for k in ("OL", "OW", "WB")):
                    raise ValueError(f"Implausible centimetre dimensions in {name}/{index}")
                buckets[year].append({
                    "id": f"{name}:{index}", "make": make, "model": row["MODEL"].strip(),
                    "source_measurement_year_code": str(row.get("MYR", "")).strip(),
                    "values": metrics,
                })
                count += 1
            manifest[year] = {"member": name, "sha256": sha(data), "row_count": count}
    return buckets, manifest


def clean_car_title(title):
    title = re.sub(r"^\s*((?:19|20)\d{2})\s+", "", title)
    title = re.sub(r"[’']\d{2}\b", "", title)
    # Parenthesized type and market tags are retained separately in the trace.
    return re.sub(r"\(([A-Z]*\d[A-Z0-9-]*|US|EU|J|UK|JP|USA)\)", " ", title, flags=re.IGNORECASE)


def descriptor(text):
    engines = {re.sub(r"\s", "", token).upper() for token in re.findall(
        r"\b(?:\d\.\d\s*L|[VI]\d|FLAT\s*[46]|[46]\s*CYL)\b", text, flags=re.IGNORECASE
    )}
    parts = words(re.sub(r"(?<![A-Z0-9])\d\.\d\s*L\b", " ", text, flags=re.IGNORECASE))
    doors = re.findall(r"\b([2345])\s*(?:DR|D)\b", text, re.IGNORECASE)
    parts = [part for part in parts if not re.fullmatch(r"[2345](?:DR|D)", part)]
    pairs = {i for i, p in enumerate(parts[:-1]) if p in "2345" and parts[i+1] in ("DR", "D")}
    parts = [part for i, part in enumerate(parts) if i not in pairs and i-1 not in pairs]
    body = sorted({BODY_NAMES[part] for part in parts if part in BODY_NAMES})
    drive = sorted({part for part in parts if part in {"FWD", "RWD", "AWD", "4WD", "2WD"}})
    model = [part for part in parts if part not in BODY_NAMES and part not in drive]
    return {"model": model, "body": body, "drive": drive, "doors": sorted(set(doors)),
            "engine_descriptors": sorted(engines)}


def split_make(title, makes):
    tokens = words(title)
    for end in range(min(5, len(tokens)-1), 0, -1):
        make = make_name(" ".join(tokens[:end]))
        if make in makes:
            expression = r"^\W*" + r"[\W_]+".join(re.escape(part) for part in tokens[:end])
            return make, re.sub(expression, "", title, count=1, flags=re.IGNORECASE).strip()
    return "", title


def get_identity(car, published, makes):
    title = car["name"]
    first_year = re.match(r"^\s*((?:19|20)\d{2})(?:\s|$)", title)
    declared = str(car.get("year", ""))
    year = int(declared) if declared.isdecimal() else int(first_year[1]) if first_year else None
    if first_year and declared.isdecimal() and int(first_year[1]) != year:
        return None, "game_year_conflict"
    if not year:
        return None, "game_year_missing"
    if car["class"] in EXCLUDED_CLASS or NON_PRODUCTION.search(title):
        return None, "non_stock_or_vehicle_class"
    raw = clean_car_title(title)
    make, name = split_make(raw, makes)
    documented = [str(published.get(key, "")) for key in ("name", "variant", "source")] if published.get("references") else []
    if not make:
        # The manufacturer can be explicit in an existing linked profile even
        # where a game removes its badge. Do not infer it from a model hit.
        inferred = set()
        for value in documented:
            normalized = " " + " ".join(words(value)) + " "
            hits = {group for group in makes if f" {group} " in normalized}
            inferred.update(group for group in hits if not any(
                group != other and f" {group} " in f" {other} " for other in hits
            ))
        if len(inferred) == 1:
            make = inferred.pop()
    if not make:
        return None, "game_make_unresolved"
    identity = descriptor(name)
    if not identity["model"]:
        return None, "game_model_unresolved"
    markets = sorted({m[0].casefold() for phrase in [title, *documented] for m in MARKET.finditer(phrase)})
    # A Canadian mention in the model or cited variant can establish scope.
    # A comparative Canadian brochure buried in the reference list cannot.
    documented_market = [title, str(published.get("variant", "")), str(published.get("name", ""))]
    canadian = any(re.search(r"\b(?:Canadian(?:[ -](?:market|spec(?:ification)?))|Canada[ -](?:market|spec)|CA-MY)\b", text, re.IGNORECASE)
                   for text in documented_market)
    other_market = any(not re.match(r"^(?:canad|cnd)", market) for market in markets)
    identity.update({
        "make": make, "year": year, "market_labels": markets,
        "market_route": "canadian" if canadian and not other_market else "cross_market_or_unspecified",
    })
    return identity, None


def candidate_kind(identity, candidate):
    game, source = identity["model"], candidate["model"]
    if not source:
        return None
    match = "".join(game) == "".join(source)
    prefix = len(game) <= len(source) and source[:len(game)] == game
    if not (match or prefix):
        return None
    if any(identity[field] and candidate[field] and not (set(identity[field]) & set(candidate[field]))
           for field in ("body", "doors", "drive", "engine_descriptors")):
        return "contradicted"
    return "exact" if match else "family"


def measurement_controls(published, donor):
    result = {}
    for field in (*DIMENSIONS, *TRACKS):
        sources = {}
        if type(donor.get(field)) in (int, float):
            sources["game"] = donor[field]
        if published.get("references") and type(published.get(field)) in (int, float):
            sources["cited"] = published[field]
        if sources:
            result[field] = sources
    return result


def residuals(row, inputs):
    return {
        field: {kind: round(row["values"][src] / 100 - value, 6) for kind, value in inputs[field].items()}
        for field, src in (DIMENSIONS | TRACKS).items() if src in row["values"] and field in inputs
    }


def geometry_check(row, inputs):
    by_field = residuals(row, inputs)
    if not DIMENSIONS.keys() <= by_field.keys():
        return "unsupported"
    return "pass" if all(abs(error) <= TOLERANCE[field] for field in DIMENSIONS for error in by_field[field].values()) else "conflict"


def exists_in_publication(field, publication):
    return any(isinstance(layer, dict) and field in layer for layer in (
        publication, publication.get("values"), publication.get("estimated")
    ))


def match_roster(catalog, source, donor, published, makes):
    index = defaultdict(list)
    for year, rows in source.items():
        for row in rows:
            index[(year, row["make"])].append((row, descriptor(row["model"])))
    traces, accepted, corroborated, referenced_rows = {}, {}, {}, {}
    for car in catalog:
        ident = car["id"]
        publication = published.get(ident, {})
        game = donor.get(ident, {})
        trace = {"catalog_title": car["name"]}
        traces[ident] = trace
        identity, skip = get_identity(car, publication, makes)
        if skip:
            trace["status"] = skip
            continue
        trace["identity"] = identity
        rows = index[(identity["year"], identity["make"])]
        tested = [(row, desc, candidate_kind(identity, desc)) for row, desc in rows]
        matched = [(row, desc, kind) for row, desc, kind in tested if kind and kind != "contradicted"]
        exact = [(row, desc) for row, desc, kind in matched if kind == "exact"]
        stems = [
            row for row, desc in rows
            if desc["model"] and desc["model"][0] == identity["model"][0]
        ]
        inputs = measurement_controls(publication, game)
        trace["controls"] = inputs
        if stems:
            baseline = stems[0]
            trace["loose"] = {"row": baseline["id"], "geometry": geometry_check(baseline, inputs)}
        relevant = {row["id"]: row for row in stems}
        relevant.update({row["id"]: row for row, desc, kind in tested if kind})
        referenced_rows.update({
            (identity["year"], row_id): row
            for row_id, row in relevant.items()
        })
        trace["candidates"] = {
            row["id"]: {"identity": kind, "geometry": geometry_check(row, inputs), "residual_m": residuals(row, inputs)}
            for row, _, kind in tested if kind
        }
        if not matched:
            trace["status"] = "no_exact_model_or_family"
            continue
        # Do not select a single grade by engineering dimensions. Keep all
        # descriptive candidates in the unanimity check; an unspecified body
        # or option can otherwise change the selected dimensions.
        exact_package = len(matched) == len(exact) == 1 and all(
            set(identity[key]) == set(exact[0][1][key]) for key in ("body", "doors", "drive")
            if identity[key]
        )
        if exact_package:
            row, desc = exact[0]
            trace["exact"] = {"row": row["id"], "geometry": geometry_check(row, inputs)}
        invariant = {}
        for field, source_field in (DIMENSIONS | TRACKS).items():
            values = {row["values"].get(source_field) for row, _, _ in matched}
            if len(values) == 1 and None not in values:
                invariant[field] = values.pop() / 100
        trace["invariant"] = invariant
        trace["invariant_geometry"] = (
            "unsupported" if DIMENSIONS.keys() - invariant.keys() else
            geometry_check(matched[0][0], inputs)
        )
        if trace["invariant_geometry"] != "pass":
            trace["status"] = "no_independent_geometry_agreement"
            continue
        trace["status"] = "corroborated_only"
        equal_native = {
            field: value for field, value in invariant.items()
            if field in DIMENSIONS and not exists_in_publication(field, publication)
            and field in game and abs(value - game[field]) < 1e-8
        }
        locator = {
            field: "; ".join(f"{row['id']}:{(DIMENSIONS | TRACKS)[field]} (cm)" for row, _, _ in matched)
            for field in invariant
        }
        if equal_native:
            corroborated[ident] = {
                "source": "Transport Canada CVS (independent dimensional corroboration)",
                "references": [SOURCE, GUIDE],
                "field_sources": {field: locator[field] for field in equal_native},
                **equal_native,
            }
        if identity["market_route"] != "canadian" or not exact_package:
            continue
        row, desc = exact[0]
        same_explicit_body = bool(identity["body"]) and identity["body"] == desc["body"]
        same_explicit_engine = bool(identity["engine_descriptors"]) and identity["engine_descriptors"] == desc["engine_descriptors"]
        if (same_explicit_body and same_explicit_engine and "/" not in row["model"]
                and "rear_track_m" in invariant and "rear_track_m" not in game
                and not exists_in_publication("rear_track_m", publication)):
            trace["status"] = "qualified"
            accepted[ident] = {
                "source": "Transport Canada CVS",
                "references": [SOURCE, GUIDE],
                "field_sources": {"rear_track_m": locator["rear_track_m"]},
                "rear_track_m": invariant["rear_track_m"],
            }
    return traces, accepted, corroborated, referenced_rows


def summarize(traces, accepted, corroborated, projection):
    comparison = {}
    for method in ("loose", "exact", "invariant"):
        results = [
            tr["invariant_geometry"] if method == "invariant" else tr[method]["geometry"]
            for tr in traces.values()
            if ("invariant_geometry" if method == "invariant" else method) in tr
        ]
        comparison[method] = dict(Counter(results))
    return {
        "fleet": len(traces), "outcomes": dict(Counter(tr["status"] for tr in traces.values())),
        "annual_source_rows": sum(member["row_count"] for member in projection["members"].values()),
        "projected_candidate_rows": sum(len(rows) for rows in projection["data"].values()),
        "accepted_rows": len(accepted),
        "equal_native_corroboration_rows": len(corroborated),
        "equal_native_corroboration_fields": sum(len(row["field_sources"]) for row in corroborated.values()),
        "rear_track_uncovered_with_geometry_agreement": sum(
            row.get("invariant_geometry") == "pass" and "rear_track_m" in row.get("invariant", {})
            and "rear_track_m" not in row.get("controls", {})
            for row in traces.values()
        ),
        "accepted_fields": dict(Counter(field for row in accepted.values() for field in row["field_sources"])),
        "geometry_controls": comparison,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Refresh the compact projection from the official CVS ZIP")
    parser.add_argument("--projection", type=Path, default=EVIDENCE / "projection.json")
    parser.add_argument("--output", type=Path, default=EVIDENCE)
    args = parser.parse_args()
    catalog = read(ROOT / "assets/cars/catalog.json")["cars"]
    donor = read(ROOT / "assets/gt_stock.json") | read(ROOT / "assets/additional_stock.json")
    published = read(ROOT / "assets/vehicle_specs.json")
    if args.archive:
        years = {
            int(car["year"]) for car in catalog
            if str(car.get("year", "")).isdigit()
        }
        years.update(int(m[1]) for car in catalog if (m := re.match(r"^\s*((?:19|20)\d{2})\s", car["name"])))
        source, manifest = source_rows(args.archive, years)
        makes = {row["make"] for rows in source.values() for row in rows}
        traces, accepted, corroborated, used = match_roster(catalog, source, donor, published, makes)
        data = {
            year: [row for row in rows if (year, row["id"]) in used]
            for year, rows in source.items()
        }
        projection = {
            "schema": 1, "source": SOURCE, "guide": GUIDE, "archive_sha256": sha(args.archive.read_bytes()),
            "members": manifest, "makes": sorted(makes), "data": data,
        }
        args.projection.parent.mkdir(parents=True, exist_ok=True)
        write(args.projection, projection)
        replay, replay_accepted, replay_corroborated, _ = match_roster(catalog, data, donor, published, makes)
        if replay != traces or accepted != replay_accepted or corroborated != replay_corroborated:
            raise ValueError("Compact candidate projection does not reproduce the full archive decisions")
    else:
        projection = read(args.projection)
        data = {int(year): rows for year, rows in projection["data"].items()}
        traces, accepted, corroborated, _ = match_roster(catalog, data, donor, published, set(projection["makes"]))
    args.output.mkdir(parents=True, exist_ok=True)
    write(args.output / "traces.json", traces)
    write(args.output / "accepted.json", accepted)
    write(args.output / "corroborated.json", corroborated)
    summary = summarize(traces, accepted, corroborated, projection)
    summary["input_hashes"] = {
        "projection.json": sha(args.projection.read_bytes()),
        **{
            str(path.relative_to(ROOT)): sha(path.read_bytes())
            for path in (
                ROOT / "assets/cars/catalog.json", ROOT / "assets/gt_stock.json",
                ROOT / "assets/additional_stock.json", ROOT / "assets/vehicle_specs.json",
            )
        },
    }
    write(args.output / "benchmark.json", summary)
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()

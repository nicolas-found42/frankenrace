#!/usr/bin/env python3
"""Compile independently qualified fields into the simulation's bulk input layer."""
import argparse
import json
import math
from pathlib import Path
from urllib.parse import urlsplit

from height_sources import HEIGHT_AUTHORITIES, SUPPLEMENT, resolve_heights
from toyota.lineage import STEERING_FIELD
from toyota.lineage import replay as replay_toyota

ROOT = Path(__file__).resolve().parents[2]
GEOMETRY = {"length_m", "width_m", "wheelbase_m", "rear_track_m"}
# Each adapter owns the fields and source authority that its qualification checks cover.
ADAPTERS = {
    "canada": (GEOMETRY, {"open.canada.ca", "carsp.ca"}),
    "epa": ({"road_load", "power_kw", "front_drive_fraction"}, {"www.epa.gov"}),
    "fuel-economy": ({"front_drive_fraction", "gear_count"}, {"www.fueleconomy.gov"}),
    "physical-height": ({"height_m", "width_m", "width_with_mirrors_m"}, HEIGHT_AUTHORITIES),
    "japan-grades": ({"rear_track_m"}, {"www.honda.co.jp"}),
    "nissan": (GEOMETRY, {"www.nissan-global.com", "www2.nissan-global.com"}),
    "oem-engine": ({"power_rpm", "torque_nm", "torque_rpm", "redline_rpm", "front_drive_fraction", "mass_kg"},
                   {"static.nhtsa.gov", "news.chevrolet.com"}),
    "registry": (GEOMETRY, {"opendata.astra.admin.ch"}),
    "toyota": ({"length_m", "width_m", "wheelbase_m", "mass_kg", "reverse_ratio", STEERING_FIELD},
               {"www.toyota-global.com", "toyota.jp"}),
}
# These broad envelopes for the garage catch mm-as-m or axle/unit mix-ups.
METRE_LIMITS = {"length_m": (0.5, 25), "width_m": (0.25, 5),
                "wheelbase_m": (0.5, 20), "rear_track_m": (0.25, 5), "height_m": (0.5, 4.0),
                "width_with_mirrors_m": (0.25, 5)}
OEM_UNITS = {"power_rpm": "rpm", "torque_rpm": "rpm", "redline_rpm": "rpm",
             "torque_nm": "N·m", "front_drive_fraction": "fraction", "mass_kg": "kg"}


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key}")
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(), object_pairs_hook=unique_keys)


def valid_value(field, value):
    if field == "road_load":
        if not (isinstance(value, list) and len(value) == 3
                and all(type(v) in (float, int) and math.isfinite(v) for v in value)):
            return False
        constant, linear, quadratic = value
        # Minimum of A+Bv+Cv² over nonnegative speed, including a negative fitted B.
        if quadratic <= 0 or constant < 0:
            return False
        return linear >= 0 or constant >= linear * linear / (4 * quadratic)
    if field == "gear_count":
        return type(value) is int and 1 <= value <= 8
    if type(value) not in (float, int) or not math.isfinite(value):
        return False
    if field == "front_drive_fraction":
        return 0 <= value <= 1
    if field == "power_kw":
        return 0 < value < 5000
    if field in ("power_rpm", "torque_rpm", "redline_rpm"):
        return 0 < value < 30000
    if field == "torque_nm":
        return 0 < value < 10000
    if field == "mass_kg":
        return 25 < value < 20000
    if field == "reverse_ratio":
        return 0 < value < 20
    if field == STEERING_FIELD:
        return 0 < value < math.pi / 2
    minimum, maximum = METRE_LIMITS[field]
    return minimum <= value <= maximum


def check_engine(ident, fields):
    # The two peaks bound one another even when there is no measured torque curve.
    # Allow one percent for the separately rounded published torque, power and RPM.
    if all(key in fields for key in ("power_kw", "power_rpm", "torque_nm", "torque_rpm")):
        power_w = fields["power_kw"] * 1000
        torque = fields["torque_nm"]
        omega_power = fields["power_rpm"] * math.tau / 60
        omega_torque = fields["torque_rpm"] * math.tau / 60
        if power_w > torque * omega_power * 1.01 or torque * omega_torque > power_w * 1.01:
            raise ValueError(f"{ident}: engine power and torque peak measurements disagree")
    if "redline_rpm" in fields and max(fields.get("power_rpm", 0), fields.get("torque_rpm", 0)) > fields["redline_rpm"]:
        raise ValueError(f"{ident}: rated engine speed above the published engine limit")


def check_steering(ident, value, receipt, references, steering_authority):
    expected = steering_authority.get(ident)
    if not expected or value != expected[STEERING_FIELD] or receipt != expected["field_sources"][STEERING_FIELD]:
        raise ValueError(f"toyota/{ident}: steering differs from independently replayed exact-grade inputs")
    if not set(expected["references"]) <= set(references):
        raise ValueError(f"toyota/{ident}: steering source references differ from the exact-grade receipt")


def compile_profiles(catalog, published, adapters, steering_authority=None, height_authority=None):
    ids = {car["id"] for car in catalog}
    if len(ids) != len(catalog):
        raise ValueError("duplicate catalog ID")
    result = {}
    for adapter, rows in adapters:
        allowed_fields, authorities = ADAPTERS[adapter]
        if adapter == "physical-height" and rows != height_authority:
            raise ValueError("physical-height: published rows differ from independently resolved source receipts")
        if adapter == "toyota" and steering_authority is not None:
            supplied_locks = {ident for ident, row in rows.items() if STEERING_FIELD in row}
            expected_locks = {ident for ident, row in steering_authority.items() if STEERING_FIELD in row}
            if supplied_locks != expected_locks:
                raise ValueError("toyota: steering IDs differ from independently replayed exact-grade inputs")
        for ident, row in rows.items():
            if ident not in ids:
                raise ValueError(f"{adapter}: unknown vehicle {ident}")
            fields = set(row) - {"source", "references", "field_sources"}
            if not fields or fields - allowed_fields or fields != set(row["field_sources"]):
                raise ValueError(f"{adapter}/{ident}: fields and source locators disagree")
            references = row["references"]
            if not row["source"] or not isinstance(references, list) or not references or not all(
                isinstance(url, str) and urlsplit(url).scheme == "https" and urlsplit(url).netloc
                for url in references
            ):
                raise ValueError(f"{adapter}/{ident}: missing attribution")
            if not authorities.intersection(urlsplit(url).hostname for url in references):
                raise ValueError(f"{adapter}/{ident}: missing primary source")
            entry = result.setdefault(ident, {"field_sources": {}, "references": []})
            for field in sorted(fields):
                value = row[field]
                receipt = row["field_sources"][field]
                if not valid_value(field, value) or not receipt:
                    raise ValueError(f"{adapter}/{ident}: invalid {field} or missing field locator")
                if field == STEERING_FIELD:
                    check_steering(ident, value, receipt, references, steering_authority or {})
                if adapter == "oem-engine" and (
                    not isinstance(receipt, dict) or receipt.get("value") != value
                    or receipt.get("unit") != OEM_UNITS[field] or receipt.get("source_url") not in references
                ):
                    raise ValueError(f"{adapter}/{ident}: {field} differs from the OEM receipt")
                # An editor may subsequently qualify this field from a more specific source.
                # Never let an obsolete generated assertion silently conflict with it.
                prior = published.get(ident, {})
                if field in prior or field in prior.get("estimated", {}):
                    raise ValueError(f"{adapter}/{ident}: {field} already exists in the authored profile")
                if field in entry and entry[field] != value:
                    raise ValueError(f"{adapter}/{ident}: sources disagree on {field}")
                entry[field] = value
                entry["field_sources"].setdefault(field, {})[adapter] = receipt
                if field == "height_m":
                    entry["height_source"] = receipt["height_source"]
            entry["references"] = sorted(set(entry["references"]) | set(references))
            sources = entry.setdefault("sources", [])
            if row["source"] not in sources:
                sources.append(row["source"])
    for ident, entry in result.items():
        entry["source"] = " + ".join(sorted(entry.pop("sources")))
        if {"power_kw", "power_rpm", "torque_nm", "torque_rpm", "redline_rpm"}.intersection(entry):
            authored = published.get(ident, {})
            check_engine(ident, {**entry, **authored.get("estimated", {}), **authored})
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare with the checked-in asset")
    args = parser.parse_args()
    assets = ROOT / "assets"
    evidence = ROOT / "evidence/vehicle-sources"
    catalog = read(assets / "cars/catalog.json")["cars"]
    published = read(assets / "vehicle_specs.json")
    toyota_evidence = evidence / "toyota"
    steering, _ = replay_toyota(
        catalog, read(toyota_evidence / "receipt.json"), read(assets / "gt_stock.json"), published,
        read(toyota_evidence / "steering-controls.json")["same_market_period_radius_checks"],
    )
    height = resolve_heights(read(evidence / "physical-height/receipt.json"), catalog, read(SUPPLEMENT))
    profiles = compile_profiles(
        catalog, published,
        [(name, read(evidence / name / "accepted.json")) for name in ADAPTERS],
        steering,
        height,
    )
    output = assets / "bulk_vehicle_specs.json"
    encoded = json.dumps(profiles, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    if args.check:
        if output.read_text() != encoded:
            raise SystemExit("bulk_vehicle_specs.json differs from the accepted source records")
    else:
        output.write_text(encoded)
    print(f"{len(profiles)} catalog IDs, {sum(len(p['field_sources']) for p in profiles.values())} qualified fields")


if __name__ == "__main__":
    main()

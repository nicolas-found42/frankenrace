#!/usr/bin/env python3
"""Replay independently sourced GT4 production overhangs and check their authored projection."""
import argparse
from collections import defaultdict
from hashlib import sha256
import json
import math
from pathlib import Path
from statistics import mean

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources"
CONTROLS = EVIDENCE / "gt4-overhang/oem-controls.json"
FRACTION = "front_overhang_fraction"
PROVENANCE = "front_overhang_source"
ASTRA_BASIS = "regulatory_type_approval"
CLOSURE_TOLERANCE_MM = 0.001
ACTIVE_TOLERANCE_MM = 3.0
NATIVE_RECEIPT = CONTROLS.with_name("body-geometry.json")
ASTRA_URL = "https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_"


def read(path):
    return json.loads(path.read_text())


def singleton(row, field, *, optional=False):
    if field == "front":
        lo, hi = row["chFrontOverhangMinimum"], row["chFrontOverhangMaximum"]
    elif field == "wheelbase":
        lo, hi = row["axleSpacingMinimum12"], row["axleSpacingMaximum12"]
    else:
        prefix = {"length": "length", "rear": "rearOverhang"}[field]
        lo, hi = row[prefix + "Minimum"], row[prefix + "Maximum"]
    if optional and lo is None and hi is None:
        return None
    if not (type(lo) is int and lo > 0 and (hi is None or hi == lo)):
        raise ValueError(f"{field} is an approval range or is missing")
    return lo


def astra_values(snapshot):
    if snapshot["numberOfAxles"] != 2:
        raise ValueError("approval must identify a two-axle road car")
    length = singleton(snapshot, "length")
    wheelbase = singleton(snapshot, "wheelbase")
    rear = singleton(snapshot, "rear")
    front = singleton(snapshot, "front", optional=True)
    if front is None:
        return (length - wheelbase - rear, rear, wheelbase, length), "length_minus_wheelbase_minus_rear"
    return (front, rear, wheelbase, length), "reported"


def check_snapshot(approval, original_dir):
    num, version = approval["key"].split(":")
    if approval["url"] != ASTRA_URL + num + ".json" or approval["same_version_rows"] < 1:
        raise ValueError(f"{approval['key']}: invalid type approval locator")
    projection = approval["projection_mm"]
    if original_dir is not None:
        path = original_dir / f"MV_{num}.json"
        if sha256(path.read_bytes()).hexdigest() != approval["sha256"]:
            raise ValueError(f"{approval['key']}: original document differs from pinned bytes")
        rows = [item for item in read(path) if item["chTypeApprovalNumber"] == num and item["versionNo"] == int(version)]
        if len(rows) != approval["same_version_rows"] or any(
            {key: row[key] for key in projection} != projection for row in rows
        ):
            raise ValueError(f"{approval['key']}: projected fields changed in original document")
    return astra_values(projection)


def point(record, approved, original_dir=None):
    if record["source_type"] == ASTRA_BASIS:
        approvals = record["approvals"]
        if approved is None or (
            record["label"] != approved["name"] or record["market"] != "Swiss/EU"
            or [approval["key"] for approval in approvals] != approved["approval_keys"]
        ):
            raise ValueError("receipt does not reproduce previously qualified year, market and grade")
        dimensions = {check_snapshot(approval, original_dir) for approval in approvals}
        if len(dimensions) != 1:
            raise ValueError("qualified type approvals disagree")
        values, front_basis = dimensions.pop()
        if (front_basis != record["front_basis"] or values[2] != approved["invariant_dimensions"]["wheelbase_m"] * 1000
            or values[3] != approved["invariant_dimensions"]["length_m"] * 1000):
            raise ValueError("approval geometry differs from the qualified projection")
        refs = [approval["url"] for approval in approvals]
        tag = "Swiss ASTRA homologated exterior dimensions"
        tag += " (front derived from length, wheelbase and rear)" if front_basis != "reported" else " (both overhangs published)"
        return values, refs, tag
    if record["source_type"] != "manufacturer_document" or record["front_basis"] != "reported" or approved:
        raise ValueError("invalid manufacturer or registry provenance")
    data = record["dimensions"]
    scale = {"mm": 1, "in": 25.4}[data["unit"]]
    values = tuple(data[key] * scale for key in ("front", "rear", "wheelbase", "length"))
    source = record["source"]
    refs = [source, *record["identity_references"]]
    if source.startswith("https://www.gm.com/"):
        tag = f"Chevrolet {record['year']} AMA/AAMA exterior dimensions"
    elif source.startswith("https://historicdb.fia.com/"):
        tag = f"{record['label'].split()[0]} manufacturer FIA road-base homologation dimensions"
    else:
        raise ValueError("unreviewed manufacturer document authority")
    return values, refs, tag


def check_receipt(receipt, catalog, approvals, original_dir=None):
    if receipt["schema"] != 1:
        raise ValueError("unsupported receipt schema")
    profiles = {}
    for ident, row in receipt["records"].items():
        if (row["label"], row["year"]) != (catalog[ident]["name"], catalog[ident]["year"]):
            raise ValueError(f"{ident}: exact roster identity changed")
        (front, rear, wheelbase, length), refs, tag = point(row, approvals.get(ident), original_dir)
        if min(front, rear, wheelbase) <= 0 or abs(front + rear + wheelbase - length) > CLOSURE_TOLERANCE_MM:
            raise ValueError(f"{ident}: unclosed source geometry")
        if row["review"] == "metric_holdout":
            if not row["hold_reason"] or not row["prior_stock_length_m"]:
                raise ValueError(f"{ident}: unexplained metric-only case")
            continue
        if row["review"] not in {"fraction", "fraction_and_length"}:
            raise ValueError(f"{ident}: unknown or unqualified review status")
        fields = {FRACTION: front / (front + rear), PROVENANCE: tag}
        if row["review"] == "fraction_and_length":
            fields["length_m"] = round(length / 1000, 8)
        profiles[ident] = (fields, refs, row["source_type"], (front, rear, wheelbase, length))
    for ident, row in receipt["exclusions"].items():
        if ident in receipt["records"] or (row["label"], row["year"]) != (catalog[ident]["name"], catalog[ident]["year"]):
            raise ValueError(f"{ident}: exclusion conflicts with exact identity")
        if "reject_source_from" in row and row["reject_source_from"] not in receipt["records"]:
            raise ValueError(f"{ident}: missing challenged donor identity")
    return profiles


def check_authored(profiles, receipt, authored, effective=None):
    output = {}
    for ident, (fields, refs, source_type, dimensions) in profiles.items():
        profile = authored[ident]
        if not set(refs) <= set(profile["references"]):
            raise ValueError(f"{ident}: authored source references differ")
        for key, value in fields.items():
            if isinstance(value, str):
                if profile[key] != value or (effective is not None and effective[ident][key] != value):
                    raise ValueError(f"{ident}: authored source tag differs")
                continue
            if not math.isclose(profile[key], value, rel_tol=0, abs_tol=1e-12):
                raise ValueError(f"{ident}: authored {key} differs")
            evidence = profile["evidence"]
            if evidence["field_sources"][key] != refs[0] or evidence["field_source_types"][key] != source_type:
                raise ValueError(f"{ident}: authored {key} loses its source")
            if effective is not None and not math.isclose(effective[ident][key], value, rel_tol=0, abs_tol=1e-12):
                raise ValueError(f"{ident}: effective {key} differs from authored")
        row = {"fraction": fields[FRACTION], "source_tag": fields[PROVENANCE], "source_type": source_type,
               "front_basis": receipt["records"][ident]["front_basis"], "references": refs}
        if effective is not None:
            front, rear, wheelbase, length = dimensions
            active_length = effective[ident]["length_m"] * 1000
            active_wheelbase = effective[ident]["wheelbase_m"] * 1000
            if max(abs(active_length - length), abs(active_wheelbase - wheelbase)) >= ACTIVE_TOLERANCE_MM:
                raise ValueError(f"{ident}: active and published body dimensions differ")
            total = active_length - active_wheelbase
            fraction = fields[FRACTION]
            row["projected_errors_mm"] = [round(total * fraction - front, 6),
                                          round(total * (1 - fraction) - rear, 6)]
        output[ident] = row
    excluded = {ident for ident in authored if ident.startswith("gran-turismo-4/")} - profiles.keys()
    source_tags = {fields[PROVENANCE] for fields, *_ in profiles.values()}
    source_urls = {url for _, refs, _, _ in profiles.values() for url in refs}
    for ident in excluded:
        profile = authored.get(ident, {})
        source = profile.get("evidence", {}).get("field_sources", {}).get(FRACTION)
        if source in source_urls or profile.get(PROVENANCE) in source_tags:
            raise ValueError(f"{ident}: excluded alias uses a reviewed GT4 road production overhang")
    return output


def native_errors(study, published):
    front, rear, wheelbase, length = published
    z_min, z_max = study["race_z_mm"]
    native_wheelbase = study["stock_wheelbase_mm"]
    front_native = -z_min - native_wheelbase / 2
    rear_native = z_max - native_wheelbase / 2
    variation_z_min, variation_z_max = study["variation_z_mm"]
    front_variation = -variation_z_min - native_wheelbase / 2
    rear_variation = variation_z_max - native_wheelbase / 2
    if min(front_native, rear_native, front_variation, rear_variation) <= 0:
        raise ValueError("native control must have ordinary positive overhangs")
    share = front_native / (front_native + rear_native)
    variation_share = front_variation / (front_variation + rear_variation)
    total = length - wheelbase
    methods = {
        "scaled_native_mm": (front_native, rear_native),
        "scaled_native_oem_total_mm": (total * share, total * (1 - share)),
        "equal_oem_total_mm": (total / 2, total / 2),
        "reversed_scaled_native_oem_total_mm": (total * (1 - share), total * share),
        "variation_proxy_mm": (front_variation, rear_variation),
        "variation_proxy_oem_total_mm": (total * variation_share, total * (1 - variation_share)),
    }
    return {key: (f - front, r - rear) for key, (f, r) in methods.items()}


def check_donor_panel(receipt, approvals, native_receipt, original=None):
    negative_ids = {ident for ident, row in receipt["exclusions"].items() if "reject_source_from" in row}
    native_sample = {ident: native_receipt["cars"][ident] for ident in receipt["records"].keys() | negative_ids}
    if original is not None:
        if sha256(original.read_bytes()).hexdigest() != receipt["donor_panel"]["native_sha256"]:
            raise ValueError("full donor scan hash differs")
        native = read(original)
        for ident, row in native_sample.items():
            full = native[ident]
            variation = full["variation_bounds_mm"]
            expected = (*full["z_min_max_mm"], full["stock_wheelbase_mm"], -variation[2], variation[3])
            actual = (*row["race_z_mm"], row["stock_wheelbase_mm"], *row["variation_z_mm"])
            deltas = [abs(a - b) for a, b in zip(expected, actual, strict=True)]
            # The original exploratory VARIATION printout was rounded to 0.1 mm.
            if max(deltas[:3]) > 1e-6 or max(deltas[3:]) > 0.05:
                raise ValueError(f"{ident}: native body receipt differs from full donor scan")
    groups = defaultdict(lambda: defaultdict(list))
    reference_pairs = {}
    for ident, row in receipt["records"].items():
        reference_pairs[ident] = point(row, approvals.get(ident))[0]
        errors = native_errors(native_sample[ident], reference_pairs[ident])
        for method, pair in errors.items():
            groups[method][row["independent_body_group"]].append(pair)
    results = {}
    for method, bodies in groups.items():
        by_body = [[abs(endpoint) for pair in group for endpoint in pair] for group in bodies.values()]
        results[method] = {"qualifying_ids": sum(map(len, bodies.values())),
                           "distinct_body_groups": len(bodies),
                           "mean_absolute_error_mm": mean(map(mean, by_body)),
                           "max_absolute_error_mm": max(map(max, by_body))}
    stored = receipt["donor_panel"]["metrics"]
    same = results.keys() == stored.keys() and all(
        set(row) == set(stored[method]) and all(math.isclose(value, stored[method][key], abs_tol=1e-6, rel_tol=0)
                                               for key, value in row.items())
        for method, row in results.items()
    )
    if not same:
        raise ValueError(f"donor panel metrics differ from pinned receipt: {results}")
    false_aliases = {}
    for ident, row in receipt["exclusions"].items():
        if "reject_source_from" in row:
            sample = native_sample[ident]
            published = reference_pairs[row["reject_source_from"]]
            false_aliases[ident] = {
                "comparison": row["reject_source_from"], "reason": row["reason"],
                "active_length_difference_mm": row["prior_active_length_mm"] - published[3],
                "active_wheelbase_difference_mm": row["prior_active_wheelbase_mm"] - published[2],
                "donor_minus_unrelated_reference_mm": native_errors(sample, published)["scaled_native_oem_total_mm"],
            }
    return {"metrics": results, "false_alias_controls": false_aliases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--effective", type=Path, help="JSON from the Rust vehicle_inputs example")
    parser.add_argument("--astra-dir", type=Path, help="optional input folder with the original ASTRA MV_*.json snapshots")
    parser.add_argument("--donor-panel", action="store_true", help="replay the independent physical comparison from the tracked native body receipt")
    parser.add_argument("--native-scan", type=Path, help="check the original full scan against the pinned source and sample")
    args = parser.parse_args()
    catalog = {car["id"]: car for car in read(ROOT / "assets/cars/catalog.json")["cars"]}
    approvals = read(EVIDENCE / "registry/projection.json")["qualified_european_approval_families"]
    receipt = read(CONTROLS)
    profiles = check_receipt(receipt, catalog, approvals, args.astra_dir)
    report = check_authored(profiles, receipt, read(ROOT / "assets/vehicle_specs.json"),
                            read(args.effective) if args.effective else None)
    if args.donor_panel or args.native_scan is not None:
        report = {"authored": report, "donor_panel": check_donor_panel(receipt, approvals, read(NATIVE_RECEIPT), args.native_scan)}
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

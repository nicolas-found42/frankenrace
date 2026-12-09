"""Replay independently qualified, scope-preserving overall height inputs."""

import argparse
import json
import re
from collections import defaultdict
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
from statistics import mean
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence/vehicle-sources/physical-height"
SUPPLEMENT = EVIDENCE / "manufacturer-supplement.json"
CONVENTIONS = {
    "Swiss type approval": ("unladen_running_order_approval", {"opendata.astra.admin.ch"}),
    "Nissan manufacturer exhibit": (
        "manufacturer_nominal_setup_unspecified", {"www.nissan-global.com", "www2.nissan-global.com"}
    ),
    "Toyota manufacturer representative-grade table": (
        "manufacturer_nominal_setup_unspecified", {"www.toyota-global.com"}
    ),
    "Toyota manufacturer launch release": ("manufacturer_nominal_setup_unspecified", {"global.toyota"}),
    "Chevrolet period manufacturer kit": ("manufacturer_nominal_setup_unspecified", {"www.gm.com"}),
    "Honda manufacturer Fact Book": ("japanese_approval_nominal", {"www.honda.co.jp"}),
    "Mazda manufacturer motorsport heritage": ("race_configuration_setup_unspecified", {"www.mazda.com"}),
    "Mazda Japanese launch specifications": (
        "manufacturer_nominal_setup_unspecified", {"newsroom.mazda.com"}
    ),
    "Acura original press kit": ("manufacturer_nominal_setup_unspecified", {"acuranews.com"}),
    "Audi 2008 production specifications": (
        "manufacturer_unladen", {"www.manualslib.com", "www.centuryu.com",
                                "www.ausmotive.com", "xr793.com"}
    ),
    "Ford period brochure": ("manufacturer_curb", {"dgv4.xr793.org"}),
    "Chrysler manufacturer specifications": ("manufacturer_curb", {"s3.amazonaws.com"}),
    "Scion period brochure": ("manufacturer_nominal_setup_unspecified", {"xr793.com"}),
    "Mercedes-Benz period brochure": (
        "manufacturer_nominal_setup_unspecified", {"www.auto-brochures.com"}
    ),
}
HEIGHT_AUTHORITIES = set().union(*(hosts for _, hosts in CONVENTIONS.values()))


def read(path):
    return json.loads(path.read_text())


def check_catalog_identity(ident, row, catalog):
    vehicle = catalog[ident]
    if (row["catalog_label"], row["year"]) != (vehicle["name"], vehicle["year"]):
        raise ValueError(f"{ident}: exact source identity differs from catalog")


def check_supplemental_height(ident, row, vehicle):
    if (row["catalog_code"], row["catalog_class"]) != (vehicle["code"], vehicle["class"]):
        raise ValueError(f"{ident}: source grade differs from the exact catalog code or class")
    cell = row["original_cell"]
    source = urlsplit(row["source_urls"][0])
    if (source.fragment != f"page={cell['page']}" or type(cell["page"]) is not int
            or cell["page"] < 1 or not re.fullmatch("[0-9a-f]{64}", cell["pdf_sha256"])
            or cell["quantity"].casefold() not in {"curb height", "overall height"}
            or cell["unit"] not in {"mm", "in"} or not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?", cell["value"])):
        raise ValueError(f"{ident}: source cell must specify a published curb or overall height")
    conversion = {"mm": Decimal(1), "in": Decimal("25.4")}
    if Decimal(cell["value"]) * conversion[cell["unit"]] != Decimal(str(row["height_mm"])):
        raise ValueError(f"{ident}: converted height differs from the manufacturer cell")


def load_identity_sources():
    directory = EVIDENCE.parent
    return (
        read(directory / "registry/projection.json")["qualified_european_approval_families"],
        read(directory / "nissan/archive-projection.json")["exhibits"],
        read(directory / "nissan/corroborated-geometry.json"),
        read(directory / "toyota/qa.json")["decisions"],
    )


def check_independent_join(ident, row, identities):
    registry, archive, joins, toyota = identities
    mm = row["height_mm"]
    if row["source_type"] == "Swiss type approval":
        grade = registry[ident]
        if set(grade["approval_keys"]) != set(row["approval_keys"]):
            raise ValueError(f"{ident}: approval identity differs from verified registry join")
    elif row["source_type"] == "Nissan manufacturer exhibit":
        approved = joins[ident]["field_sources"]["length_m"].split(", ")
        if row["collection_ids"] != approved or any(
            archive[key]["values"]["height_mm"] != mm or archive[key]["url"] not in row["source_urls"]
            or any(archive[key][flag] for flag in ("prototype", "competition", "race_spec_signal", "identity_conflict"))
            for key in approved
        ):
            raise ValueError(f"{ident}: height or identity differs from pinned Nissan exhibit")
    elif row["source_type"] == "Toyota manufacturer representative-grade table":
        grade = toyota[ident]
        columns = grade["lineage_columns"]
        if (grade["status"] != "complete_retail_type_coverage" or not columns
                or {int(col["Height(mm)"]) for col in columns} != {mm}
                or [col["Model type"] for col in columns] != row["original_type"]):
            raise ValueError(f"{ident}: height differs from verified Toyota grade")


def add_audi_widths(ident, row, vehicle, profile):
    identity = row["production_identity"]
    if (identity != {"model_year": 2008, "model": "R8", "chassis": "42",
                     "body": "coupe", "engine": "4.2 FSI V8 quattro"}
            or vehicle["code"] != "MCLA_VP_AUD_R8_08" or vehicle["class"] != "stock"):
        raise ValueError(f"{ident}: requires the exact stock MY2008 Audi V8 coupé")
    source_rows = row["production_geometry"]
    canada, germany, usa = (source_rows[key] for key in ("CA", "DE", "US"))
    fields = {
        "width_m": ("body_width_mm", "excludes_exterior_mirrors"),
        "width_with_mirrors_m": ("mirror_inclusive_width_mm", "includes_exterior_mirrors"),
    }
    if (canada["body_width_mm"] != germany["body_width_mm"]
            or canada["body_width_mm"] >= canada["mirror_inclusive_width_mm"]
            or row["height_mm"] != canada["height_mm"] or row["height_mm"] != germany["height_mm"]
            or row["height_mm"] != usa["unladen_height_mm"]
            or set(canada["transmissions"]) != {"6MT", "R tronic"}
            or set(germany["transmissions"]) != {"6MT", "R tronic"}
            or any(rec["url"] not in row["source_urls"] for rec in (canada, germany, usa))):
        raise ValueError(f"{ident}: incompatible manufacturer body, market or load comparison")
    for out, (key, basis) in fields.items():
        mm = canada[key]
        if abs(mm - usa[key.removesuffix("_mm") + "_in"] * 25.4) > 1.5:
            raise ValueError(f"{ident}: same-trim US and metric width dimensions differ")
        profile[out] = mm / 1000
        profile["field_sources"][out] = {
            "basis": basis,
            "condition": "Audi Canada MY2008 production V8 coupe body drawing, both transmissions. Same US brochure dimensions within inch rounding.",
            "source_type": row["source_type"],
            "source_url": canada["url"],
            "unit": "m",
            "value": profile[out],
        }


def resolve_heights(receipt, cars, supplement=None):
    catalog = {car["id"]: car for car in cars}
    if receipt["schema"] != 1 or len(catalog) != len(cars):
        raise ValueError("unsupported physical height receipt or duplicate catalog ID")
    accepted = {}
    identities = load_identity_sources()
    positive = dict(receipt["positive"])
    for row in receipt["negative"]:
        if row["car"] not in catalog:
            raise ValueError(f"height challenge has unknown catalog ID: {row['car']}")
    if supplement is not None:
        if (supplement["schema"] != 1 or positive.keys() & supplement["positive"].keys()
                or (positive.keys() | supplement["positive"].keys()) & supplement["held"].keys()):
            raise ValueError("supplemental height source contains conflicting or duplicate identities")
        for ident, held in supplement["held"].items():
            if ident not in catalog or held["catalog_label"] != catalog[ident]["name"]:
                raise ValueError(f"{ident}: held source has stale catalog identity")
        for ident, row in supplement["positive"].items():
            if ident not in catalog:
                raise ValueError(f"{ident}: unknown catalog ID in supplemental source")
            check_supplemental_height(ident, row, catalog[ident])
        positive.update(supplement["positive"])
    for ident, row in positive.items():
        check_catalog_identity(ident, row, catalog)
        if ident in receipt["intervals"]:
            raise ValueError(f"{ident}: simultaneous height interval and point")
        if row["basis"] == "design_load_comparison_only":
            if row["source_type"] != "Chevrolet period manufacturer kit" or "H101" not in row["condition"]:
                raise ValueError(f"{ident}: invalid loaded comparison identity")
            continue
        basis, hosts = CONVENTIONS[row["source_type"]]
        sources = row["source_urls"]
        url = urlsplit(sources[0])
        mm = row["height_mm"]
        if (row["basis"] != basis or url.scheme != "https" or url.hostname not in hosts
                or not row["condition"] or not row["height_source"]
                or type(mm) not in {int, float} or not 500 <= mm <= 4000):
            raise ValueError(f"{ident}: unqualified height units, authority or measurement basis")
        if basis == "unladen_running_order_approval":
            approvals = row["approval_keys"]
            if not approvals or any(
                rec["height_min_mm"] != mm or rec["height_max_mm"] not in (None, mm)
                or rec["url"] not in sources for rec in approvals.values()
            ):
                raise ValueError(f"{ident}: approval does not unanimously publish one point height")
        check_independent_join(ident, row, identities)
        height = round(mm / 1000, 9)
        accepted[ident] = {
            "source": row["height_source"],
            "references": sources,
            "height_m": height,
            "field_sources": {
                "height_m": {
                    "value": height,
                    "unit": "m",
                    "height_source": row["height_source"],
                    "source_url": sources[0],
                    "source_type": row["source_type"],
                    "basis": basis,
                    "condition": row["condition"],
                }
            },
        }
        if row["source_type"] == "Audi 2008 production specifications":
            add_audi_widths(ident, row, catalog[ident], accepted[ident])
    for ident, row in receipt["intervals"].items():
        check_catalog_identity(ident, row, catalog)
        low, high = row["bounds_mm"]
        if not 500 <= low < high <= 4000:
            raise ValueError(f"{ident}: invalid comparison interval")
    return accepted


def compare_native(receipt, native):
    methods = ("height_mm", "display_height_mm", "variation_model_height_mm", "car4_collision_span_y_mm")
    positive = {}
    grouped = defaultdict(lambda: defaultdict(list))
    for ident, source in receipt["positive"].items():
        if ident not in native:
            continue
        original = native[ident]
        errors = {
            key: original[key] - source["height_mm"] for key in methods
            if isinstance(original.get(key), (float, int)) and original[key] > 0
        }
        positive[ident] = errors
        for method, error in errors.items():
            grouped[method][source["body_group"]].append(error)
    summary = {}
    for method, bodies in grouped.items():
        summary[method] = {
            "ids": sum(map(len, bodies.values())),
            "body_groups": len(bodies),
            "mae_mm": round(mean(mean(map(abs, errors)) for errors in bodies.values()), 6),
            "signed_mean_error_mm": round(mean(mean(errors) for errors in bodies.values()), 6),
            "max_error_mm": round(max(abs(e) for errors in bodies.values() for e in errors), 6),
        }
    intervals = {
        ident: {
            "native_mm": native[ident]["height_mm"],
            "external_candidates_mm": source["bounds_mm_by_variant"],
            "contains_native": any(a <= native[ident]["height_mm"] <= b for a, b in source["bounds_mm_by_variant"]),
        }
        for ident, source in receipt["intervals"].items() if ident in native
    }
    return {"metrics": summary, "delta_mm": positive, "interval_candidates": intervals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify the materialized source rows")
    parser.add_argument("--native", type=Path, help="compare with an independently extracted native-height JSON")
    args = parser.parse_args()
    output = EVIDENCE / "accepted.json"
    catalog = read(ROOT / "assets/cars/catalog.json")["cars"]
    receipt = read(EVIDENCE / "receipt.json")
    accepted = resolve_heights(receipt, catalog, read(SUPPLEMENT))
    if args.native is not None:
        report = compare_native(receipt, read(args.native))
        report["native_sha256"] = sha256(args.native.read_bytes()).hexdigest()
        print(json.dumps(report, indent=2, sort_keys=True) + "\n", end="")
        return
    if args.check:
        if accepted != read(output):
            raise SystemExit("published height sources differ from exact source receipt")
    else:
        output.write_text(json.dumps(accepted, indent=2, sort_keys=True, ensure_ascii=False) + "\n")
    print(f"{len(accepted)} independently qualified nominal heights")


if __name__ == "__main__":
    main()

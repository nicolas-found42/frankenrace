#!/usr/bin/env python3
"""Compare authored, donor and bulk inputs with every configuration used by the race."""
import argparse
import copy
import csv
import json
import math
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[1] / "assets"
OVERHANG = "front_overhang_fraction"
OVERHANG_SOURCE = "front_overhang_source"
BODY_OFFSET = "body_center_offset_m"
HEIGHT = "height_m"
HEIGHT_SOURCE = "height_source"
GT4_OVERHANG_SOURCE = "GT4 original render body LOD0 and native wheel layout"
GT4_OVERHANG_PINS = {
    "disc_sha256": "efcb2ac8428be5f4c67f3d5e97f941f4c267015ab92ea0cc1c624d75cb830ef5",
    "core_sha256": "2ea1fbe2f4d0c9041a3d4659935edfbdb9f73f25de626e4ffe137524c3826b7b",
    "native_index_sha256": "d6483838ea99983fde8223588475aef1c74ca1b2b1ce66319a7611709a3381c3",
    "showroom_index_sha256": "ac0feaed914c0940ac501787bc01c5369d483351f2fbc20914c58131422f10a8",
}
MC3_OVERHANG_SOURCE = "MC3 original stock high-LOD body and native PCK wheel anchors"
MC3_OVERHANG_PINS = {
    "native_index_sha256": "4d35bc1b59b3661786d5390f1e48ba5ba9746806e052b67d85b1378e5f8d6fa7",
    "preview_index_sha256": "648784ffca2cc15b8b235eaccec0e91e80d32068f05b3c7f14c00b8b23b8ac95",
}
DIRECT = {
    "length_m", "width_m", "wheelbase_m", "front_track_m", "rear_track_m",
    "steering_lock_rad", "rear_steering", "mass_kg", "front_weight", "motorcycle_fuel_l",
    "motorcycle_fluids_and_battery_kg", "cg_height_m", "front_drive_fraction", "electric_drive",
    "power_kw", "power_rpm", "torque_nm", "torque_rpm",
    "redline_rpm", "final_drive", "gearset_reduction", "reverse_ratio", "lift_area_m2",
    "axle_lift_area_m2",
    "tire_radius_m", "drag_area_m2", "tire_mu", "lateral_mu", "service_brake_mu",
    "suspension", "tires", "front_diff", "rear_diff", "awd_control", "turbo",
    "drivetrain_inertia", "abs_enabled", "active_wing_rear_area_m2",
    "fan_downforce_n", "yaw_inertia_scale",
    "cvt", "road_load", "governed_speed_mps", "gears",
    "gear_count", "torque_curve",
}
RATINGS = {"power_kw", "power_rpm", "torque_nm", "torque_rpm"}
BRAKE_HARDWARE = ("front_brake_torque_nm", "rear_brake_torque_nm", "handbrake_torque_nm",
                  "front_tire_radius_m", "rear_tire_radius_m")


def unique_object(pairs):
    record = {}
    for key, value in pairs:
        if key in record:
            raise ValueError(f"duplicate JSON key {key!r}")
        record[key] = value
    return record


def read(path):
    return json.loads(path.read_text(), object_pairs_hook=unique_object)


def same(expected, actual):
    if isinstance(expected, bool):
        return type(actual) is bool and expected == actual
    if isinstance(expected, (float, int)):
        return type(actual) in (int, float) and math.isclose(expected, actual, rel_tol=1e-12, abs_tol=1e-12)
    if isinstance(expected, list):
        return isinstance(actual, list) and len(expected) == len(actual) and all(
            same(a, b) for a, b in zip(expected, actual)
        )
    if isinstance(expected, dict):
        return isinstance(actual, dict) and expected.keys() == actual.keys() and all(
            same(value, actual[key]) for key, value in expected.items()
        )
    return expected == actual


def source_fields(car, handling, mc3_drivetrain, stock, bulk, published, hybrid):
    # Compare values supplied by evidence. Leave solver-derived quantities outside
    # the denominator rather than validating the implementation against itself.
    fields = {
        "length_m": (car["length_m"], "mesh"), "width_m": (car["width_m"], "mesh"),
        "visible_width_m": (car["width_m"], "mesh"),
        "is_motorcycle": (car["class"] in ("bike", "copbike", "chopper"), "catalog"),
    }
    if handling:
        fields.update({
            "mass_kg": (handling["mass_kg"], "MC3"),
            "power_kw": (handling["hp_base"] * 0.745699872, "MC3"),
            "power_rpm": (max(1500.0, handling["opt_rpm"]), "MC3"),
            "redline_rpm": (handling["max_rpm"], "MC3"),
            "gear_count": (handling["num_gears"], "MC3"),
        })
    if "front_drive_fraction" in mc3_drivetrain:
        fields["front_drive_fraction"] = (mc3_drivetrain["front_drive_fraction"], "MC3 drivetrain")
    for record, origin in [(stock, "donor"), (bulk, "qualified bulk"), (published, "external")]:
        for layer, label in [(record.get("estimated", {}), origin + " estimate"), (record, origin)]:
            cvt = layer.get("cvt")
            cvt_is_valid = cvt is not None and (
                math.isfinite(cvt["min_ratio"]) and math.isfinite(cvt["max_ratio"])
                and 0 < cvt["min_ratio"] < cvt["max_ratio"]
            )
            replaces_cvt = (
                fields.get("cvt", (None,))[0] is not None and not cvt_is_valid
                and (
                    "gears" in layer or layer.get("gear_count", 0) > 1
                    or layer.get("electric_drive") is True
                    or (layer.get("gearset_reduction") or {}).get("ratio", 0) >= 0.5
                )
            )
            if replaces_cvt:
                fields["cvt"] = (None, label)
            changes_gearset = replaces_cvt or cvt_is_valid or any(
                key in layer and layer[key] != fields.get(key, (None,))[0]
                for key in ("final_drive", "gear_count", "gears")
            )
            if changes_gearset:
                fields.pop("gearset_reduction", None)
                fields.pop("reverse_ratio", None)
            if RATINGS.intersection(layer) and "torque_curve" not in layer:
                fields.pop("torque_curve", None)
            if "gear_count" in layer and fields.get("gear_count", (None,))[0] != layer["gear_count"]:
                fields.pop("gears", None)
            if "lift_area_m2" in layer:
                fields.pop("axle_lift_area_m2", None)
            for key in DIRECT.intersection(layer):
                if key == "cvt" and not cvt_is_valid:
                    continue
                source = origin + " estimate" if layer.get(key + "_estimated") else label
                fields[key] = (layer[key], source)
            if HEIGHT in layer or HEIGHT_SOURCE in layer:
                height, provenance = layer.get(HEIGHT), layer.get(HEIGHT_SOURCE)
                if (type(height) not in (int, float) or not math.isfinite(height) or height <= 0
                        or not isinstance(provenance, str) or not provenance.strip()):
                    raise ValueError(f"{car['id']}: invalid exterior height or missing provenance in {label}")
                fields[HEIGHT] = (height, label)
                fields[HEIGHT_SOURCE] = (provenance, label)
            if OVERHANG in layer:
                fraction = layer[OVERHANG]
                if fraction is not None:
                    if type(fraction) not in (int, float):
                        raise ValueError(f"{car['id']}: {OVERHANG} must be a numeric fraction")
                    if 0 < fraction < 1:
                        fields[OVERHANG] = (fraction, label)
                        fields[OVERHANG_SOURCE] = (layer.get(OVERHANG_SOURCE), label)
                    else:
                        fields.pop(OVERHANG, None)
                        fields.pop(OVERHANG_SOURCE, None)
            if "axle_lift_area_m2" in layer:
                fields["lift_area_m2"] = (sum(layer["axle_lift_area_m2"]), label)
            if not fields["is_motorcycle"][0] and all(key in layer for key in BRAKE_HARDWARE):
                front, rear, parking, front_radius, rear_radius = (layer[key] for key in BRAKE_HARDWARE)
                fields["brake_force_caps_n"] = (
                    [2 * front / front_radius, 2 * rear / rear_radius, 2 * parking / rear_radius],
                    label,
                )
            if "gears" in layer:
                fields["gear_count"] = (len(layer["gears"]), label)
            if "width_with_mirrors_m" in layer or "width_m" in layer:
                width = layer.get("width_with_mirrors_m", layer.get("width_m"))
                fields["visible_width_m"] = (width, label)
        # A chart with independent ratings in the same profile is retained.
        if "torque_curve" in record.get("estimated", {}) and "torque_curve" not in record:
            fields["torque_curve"] = (record["estimated"]["torque_curve"], origin + " estimate")
    if hybrid:
        reverse_inputs = {key: value for key, value in hybrid["reverse"].items() if key not in ("basis", "references")}
        fields["hybrid"] = ({"samples": hybrid["samples"], "reverse": reverse_inputs}, "hybrid chart")
    if fields["is_motorcycle"][0]:
        fields["reverse_ratio"] = (0.0, "motorcycle constraint")
    if fields.get("cvt", (None,))[0] is not None:
        cvt, label = fields["cvt"]
        if fields.get("electric_drive", (False,))[0] and fields.get("gear_count", (None,))[0] == 1:
            fields["cvt"] = (None, fields["electric_drive"][1])
        else:
            fields["gears"] = ([cvt["max_ratio"]], label)
            fields["gear_count"] = (1, label)
    # A donor limit below the published rated-power RPM is deliberately replaced.
    if ("redline_rpm" in fields and "power_rpm" in published
            and fields["redline_rpm"][1] in ("donor", "MC3")
            and fields["redline_rpm"][0] < published["power_rpm"]):
        del fields["redline_rpm"]
    return fields


def check_body_placement(ident, expected, actual):
    """Check the geometry from axle and body endpoints in the solver CG frame."""
    fraction, source = expected.get(OVERHANG, (None, "model fallback"))
    errors = []
    if OVERHANG not in actual or not same(fraction, actual[OVERHANG]):
        errors.append({"vehicle": ident, "field": OVERHANG, "source": source,
                       "expected": fraction, "actual": actual.get(OVERHANG)})
    provenance = expected.get(OVERHANG_SOURCE, (None,))[0]
    if OVERHANG_SOURCE not in actual or not same(provenance, actual[OVERHANG_SOURCE]):
        errors.append({"vehicle": ident, "field": OVERHANG_SOURCE, "source": source,
                       "expected": provenance, "actual": actual.get(OVERHANG_SOURCE)})
    wheelbase = actual["wheelbase_m"]
    overhang = actual["length_m"] - wheelbase
    offset = 0.0
    method = "CG-centered model fallback"
    if fraction is not None and overhang > 0:
        rear_axle_x = -actual["front_weight"] * wheelbase
        front_axle_x = rear_axle_x + wheelbase
        nose_x = front_axle_x + fraction * overhang
        tail_x = rear_axle_x - (1 - fraction) * overhang
        offset = (nose_x + tail_x) / 2
        method = "model derived from " + source
    if BODY_OFFSET not in actual or not same(offset, actual[BODY_OFFSET]):
        errors.append({"vehicle": ident, "field": BODY_OFFSET, "source": method,
                       "expected": offset, "actual": actual.get(BODY_OFFSET)})
    return method, errors


def challenge_original_overhang_orientation(assets=ASSETS):
    directory = assets.parent / "evidence/vehicle-sources/gt1-overhang"
    controls = read(directory / "oem-controls.json")["valid"]
    comparison = read(directory / "comparison.json")
    panel = comparison["panel"]["valid"]
    stock = read(assets / "gt_stock.json")
    for code in comparison["production_gate_rejections_mm"]:
        ident = "gran-turismo/gt_simulation_" + code.replace("-", "_")
        if OVERHANG in stock[ident] or OVERHANG_SOURCE in stock[ident]:
            raise ValueError(f"{ident}: dimension-incompatible donor geometry was enrolled")
    signs = set()
    for control in controls:
        entry = panel[control["raw_id"]]
        ident = entry["catalog_id"]
        if OVERHANG not in stock[ident]:
            continue  # The active dimensions can disqualify original geometry.
        original = entry["original"]
        front_axle, front_other, rear_axle, rear_other = original["wheel_z_q12"]
        nose, tail = original["lod_endpoints_m"][0]
        front = nose - front_axle / 4096
        rear = rear_axle / 4096 - tail
        if not (front_axle == front_other > rear_axle == rear_other and min(front, rear) > 0):
            raise ValueError(f"{ident}: original endpoints do not enclose ordered axle pairs")
        fraction = round(front / (front + rear), 8)
        if not same(fraction, stock[ident][OVERHANG]):
            raise ValueError(f"{ident}: donor overhang differs from raw endpoints and Q12 axles")
        unit_m = {"mm": 0.001, "in": 0.0254}[control["unit"]]
        factory_front = control["front"] * unit_m
        factory_rear = control["rear"] * unit_m
        total = (control["length"] - control["wheelbase"]) * unit_m
        if abs(factory_front + factory_rear - total) > 0.001:
            raise ValueError(f"{ident}: manufacturer overhang dimensions do not close")
        front_first = abs(fraction * total - factory_front)
        rear_first = abs((1 - fraction) * total - factory_front)
        if front_first >= rear_first:
            raise ValueError(f"{ident}: reversed axle orientation fits the manufacturer control better")
        signs.add(fraction > 0.5)
    if signs != {False, True}:
        raise ValueError("missing original front-biased and rear-biased overhang controls")


def gt4_native_overhang(row, runtime_row):
    """Independently reconstruct the GT4 split and dimension gate from receipt units."""
    if row["layout"] != [0, 0]:
        return None, "nonstandard native layout"
    if row.get("decode_error"):
        return None, "geometry decode failure"
    spans = [row.get(key) for key in ("race_z_mm", "showroom_z_mm", "variation_z_mm")]
    if row["variation_sets"] != 1:
        return None, "ambiguous factory paint geometry"
    if any(span is None for span in spans):
        return None, "missing signed endpoint corroboration"
    if any(not isinstance(span, list) or len(span) != 2
           or any(type(endpoint) not in (int, float) or not math.isfinite(endpoint) for endpoint in span)
           or not span[0] < 0 < span[1] for span in spans):
        return None, "invalid signed endpoints"
    if any(max(values) - min(values) > 10 for values in zip(*spans, strict=True)):
        return None, "signed endpoint disagreement"
    native_wheelbase = row["stock_wheelbase_mm"]
    if type(native_wheelbase) not in (int, float) or not math.isfinite(native_wheelbase) or native_wheelbase <= 0:
        return None, "invalid native wheelbase"
    nose_z, tail_z = spans[0]
    front = -nose_z - native_wheelbase / 2
    rear = tail_z - native_wheelbase / 2
    if min(front, rear) <= 0:
        return None, "native axle outside body"
    length = 1000 * runtime_row["length_m"]
    wheelbase = 1000 * runtime_row["wheelbase_m"]
    residuals = (length - (tail_z - nose_z), wheelbase - native_wheelbase,
                 length - wheelbase - (front + rear))
    if runtime_row["is_motorcycle"] or not 0 < wheelbase < length or any(abs(diff) > 50 for diff in residuals):
        return None, "active dimensions disagree"
    return round(front / (front + rear), 8), "qualified"


def check_gt4_overhang_row(car, row, runtime_row, donor):
    code = row["code"]
    normalized_id = "gran-turismo-4/gt4_" + re.sub(r"_+", "_", code)
    if "GT4_" + code.upper() != car["code"] or normalized_id != car["id"]:
        raise ValueError(f"{car['id']}: GT4 overhang receipt has a different native identity")
    if not isinstance(row["spec_label"], str) or not row["spec_label"]:
        raise ValueError(f"{car['id']}: GT4 overhang receipt omits the native spec label")
    if not same(1000 * donor["wheelbase_m"], row["stock_wheelbase_mm"]):
        raise ValueError(f"{car['id']}: GT4 donor wheelbase disagrees with the original CHASSIS record")
    fraction, reason = gt4_native_overhang(row, runtime_row)
    if fraction is None:
        if OVERHANG in donor or OVERHANG_SOURCE in donor:
            raise ValueError(f"{car['id']}: unsupported GT4 donor overhang ({reason})")
    else:
        hashes = ("race_sha256", "race_stored_sha256", "showroom_source_sha256", "showroom_glb_sha256")
        if not all(re.fullmatch(r"[0-9a-f]{64}", row.get(key) or "") for key in hashes):
            raise ValueError(f"{car['id']}: GT4 original body asset digest is missing")
        if not same(fraction, donor.get(OVERHANG)) or donor.get(OVERHANG_SOURCE) != GT4_OVERHANG_SOURCE:
            raise ValueError(f"{car['id']}: GT4 overhang value or source differs from gated endpoints")
    return fraction, reason


def check_gt4_overhang_receipt(runtime, assets=ASSETS, mutate=False):
    path = assets.parent / "evidence/vehicle-sources/gt4-overhang/body-geometry.json"
    stock = read(assets / "gt_stock.json")
    if not path.is_file():
        if any(OVERHANG in row or OVERHANG_SOURCE in row for ident, row in stock.items()
               if ident.startswith("gran-turismo-4/")):
            raise ValueError("GT4 donor overhang has no independent geometry receipt")
        return None
    receipt = read(path)
    catalog = {row["id"]: row for row in read(assets / "cars/catalog.json")["cars"]
               if row["game"] == "gran-turismo-4"}
    rows = receipt["cars"]
    if (receipt["schema"] != 1 or rows.keys() != catalog.keys()
            or any(receipt.get(key) != value for key, value in GT4_OVERHANG_PINS.items())):
        raise ValueError("GT4 geometry receipt must cover each exact GT4 catalog ID")
    dispositions = Counter()
    layout_failures = decode_failures = overlapping_failures = 0
    orientation = {}
    rejected = {}
    for ident, row in rows.items():
        nonstandard = row["layout"] != [0, 0]
        decode_error = bool(row.get("decode_error"))
        layout_failures += nonstandard
        decode_failures += decode_error
        overlapping_failures += nonstandard and decode_error
        fraction, reason = check_gt4_overhang_row(catalog[ident], row, runtime[ident], stock[ident])
        dispositions[reason] += 1
        if fraction is None:
            rejected.setdefault(reason, ident)
        elif not same(fraction, 0.5):
            orientation.setdefault(fraction > 0.5, ident)
    if mutate:
        if orientation.keys() != {False, True} or "nonstandard native layout" not in rejected:
            raise ValueError("missing GT4 signed geometry or variant mutation controls")
        for sign in (False, True):
            ident = orientation[sign]
            swapped = stock[ident] | {OVERHANG: 1 - stock[ident][OVERHANG]}
            expect_gt4_overhang_rejection(catalog[ident], rows[ident], runtime[ident], swapped,
                                          "differs from gated endpoints")
        ident = rejected["nonstandard native layout"]
        forged = stock[ident] | {OVERHANG: 0.6, OVERHANG_SOURCE: GT4_OVERHANG_SOURCE}
        expect_gt4_overhang_rejection(catalog[ident], rows[ident], runtime[ident], forged,
                                      "unsupported GT4 donor overhang")
        first, second = (orientation[sign] for sign in (False, True))
        expect_gt4_overhang_rejection(catalog[first], rows[second], runtime[first], stock[first],
                                      "different native identity")
    return {"catalog_ids": len(rows), "gate_outcomes_layout_before_decode": dict(sorted(dispositions.items())),
            "wheel_layout_and_decode_predicates": {"nonstandard_native_layout": layout_failures,
                                                 "geometry_decode_failure": decode_failures,
                                                 "both": overlapping_failures}}


def expect_gt4_overhang_rejection(car, row, runtime_row, donor, message):
    expect_rejection(check_gt4_overhang_row, (car, row, runtime_row, donor), message)


def expect_rejection(check, args, message):
    try:
        check(*args)
    except ValueError as error:
        if message not in str(error):
            raise
    else:
        raise ValueError(f"mutation was not rejected ({message})")


def gt4_oem_oriented_extent(row):
    if row["source_type"] == "regulatory_type_approval":
        # The source checker verifies that every qualified approval gives the same envelope.
        approval = row["approvals"][0]["projection_mm"]
        rear = approval["rearOverhangMinimum"]
        total = approval["lengthMinimum"] - approval["axleSpacingMinimum12"]
        front = approval["chFrontOverhangMinimum"]
        return (total - rear if front is None else front), rear
    dimensions = row["dimensions"]
    unit_mm = {"mm": 1.0, "in": 25.4}[dimensions["unit"]]
    return dimensions["front"] * unit_mm, dimensions["rear"] * unit_mm


def check_gt4_oem_overhang_inventory(assets=ASSETS, mutate=False):
    path = assets.parent / "evidence/vehicle-sources/gt4-overhang/oem-controls.json"
    authored = {ident: row for ident, row in read(assets / "vehicle_specs.json").items()
                if ident.startswith("gran-turismo-4/") and OVERHANG in row}
    if not path.is_file():
        if authored:
            raise ValueError("GT4 authored overhang has no manufacturer or regulatory receipt")
        return None
    receipt = read(path)
    if receipt["schema"] != 1:
        raise ValueError("unsupported GT4 OEM overhang receipt")
    records = receipt["records"]
    approved = {ident: row for ident, row in records.items() if row["review"] in {"fraction", "fraction_and_length"}}
    if authored.keys() != approved.keys() or authored.keys() & receipt["exclusions"].keys():
        raise ValueError("authored GT4 overhang enrollment differs from the approved OEM identities")
    catalog = {row["id"]: row for row in read(assets / "cars/catalog.json")["cars"]}
    stock = read(assets / "gt_stock.json")
    source_types = Counter()
    front_methods = Counter()
    approval_keys = set()
    signed_controls = set()
    for ident, row in approved.items():
        car = catalog[ident]
        if car["game"] != "gran-turismo-4" or (car["name"], car["year"]) != (row["label"], row["year"]):
            raise ValueError(f"{ident}: GT4 OEM overhang model or model year differs")
        source_type = authored[ident]["evidence"]["field_source_types"].get(OVERHANG)
        if source_type != row["source_type"]:
            raise ValueError(f"{ident}: GT4 OEM overhang provenance class differs")
        source_types[source_type] += 1
        front_methods[row["front_basis"]] += 1
        approval_keys.update(approval["key"] for approval in row.get("approvals", []))
        native = stock[ident].get(OVERHANG)
        if mutate and native is not None:
            front, rear = gt4_oem_oriented_extent(row)
            total = front + rear
            correct = abs(native * total - front)
            reversed_axis = abs((1 - native) * total - front)
            if correct < reversed_axis:
                signed_controls.add(native > 0.5)
    if mutate and signed_controls != {False, True}:
        raise ValueError("GT4 native placement lacks independent manufacturer controls for both orientations")
    return {"reviewed_ids": len(records), "approved_ids": len(approved),
            "reviewed_exclusions": len(receipt["exclusions"]), "distinct_approval_revisions": len(approval_keys),
            "source_types": dict(sorted(source_types.items())),
            "front_endpoint_basis": dict(sorted(front_methods.items()))}


def check_mc3_overhang_row(car, row, runtime_row, donor):
    ident = car["id"]
    code = row["native_vehicle_code"]
    if (car["game"] != "midnight-club-3-remix" or "MC3_" + code.upper() != car["code"]
            or ident != "midnight-club-3-remix/mc3_" + code
            or "_cop_" in code or "_dub" in code or runtime_row["is_motorcycle"]
            or row["stock_variant"] != "mc3-ps2-static-preview-v1"):
        raise ValueError(f"{ident}: unsupported MC3 geometry identity")
    if not all(re.fullmatch(r"[0-9a-f]{64}", row[key]) for key in ("native_main_pck_sha256", "preview_sha256")):
        raise ValueError(f"{ident}: original MC3 body asset digest is missing")
    nodes = row["body_endpoint_nodes"]
    if len(nodes) != 2 or any(not isinstance(node, str) or not node for node in nodes):
        raise ValueError(f"{ident}: missing MC3 native endpoint node")
    nose, tail = row["body_endpoint_z_m"]
    front_axle, rear_axle = row["axle_z_m"]
    if (not all(type(z) in (int, float) and math.isfinite(z) for z in (nose, front_axle, rear_axle, tail))
            or not nose < front_axle < 0 < rear_axle < tail):
        raise ValueError(f"{ident}: invalid signed MC3 geometry ordering")
    length, wheelbase = runtime_row["length_m"], runtime_row["wheelbase_m"]
    if not same(length, row["active_length_m"]) or not same(wheelbase, row["active_wheelbase_m"]):
        raise ValueError(f"{ident}: active MC3 dimensions disagree with the geometry receipt")
    front, rear = front_axle - nose, tail - rear_axle
    residuals = length - (tail - nose), wheelbase - (rear_axle - front_axle), length - wheelbase - (front + rear)
    if not 0 < wheelbase < length or any(abs(error) > 0.05 for error in residuals):
        raise ValueError(f"{ident}: MC3 geometry is outside the dimension gate")
    fraction = round(front / (front + rear), 8)
    if not same(fraction, donor.get(OVERHANG)) or donor.get(OVERHANG_SOURCE) != MC3_OVERHANG_SOURCE:
        raise ValueError(f"{ident}: MC3 overhang value or source differs from signed endpoints")
    return fraction


def check_midnight_oem_overhang_row(car, admission, control, runtime_row, authored):
    ident = car["id"]
    evidence = authored["evidence"]
    if (ident not in control["ids"] or car["name"] != admission["identity"]
            or car["year"] != admission["catalog_year"] or admission["declared_edition"] != control["family"]
            or runtime_row["is_motorcycle"]):
        raise ValueError(f"{ident}: Midnight Club factory overhang identity differs")
    if (admission["source"] != control["source"]
            or evidence["field_sources"].get(OVERHANG) != control["source"]
            or evidence["field_source_types"].get(OVERHANG) != "manufacturer_document"
            or not authored.get(OVERHANG_SOURCE)):
        raise ValueError(f"{ident}: Midnight Club factory overhang provenance differs")
    unit_m = {"in": 0.0254, "mm": 0.001}[control["unit"]]
    length, wheelbase, front, rear = (unit_m * control[key] for key in ("length", "wheelbase", "front", "rear"))
    if min(front, rear, wheelbase) <= 0 or abs(length - wheelbase - front - rear) > 0.0026:
        raise ValueError(f"{ident}: Midnight Club factory endpoints do not close")
    for key, value in (("length_m", length), ("wheelbase_m", wheelbase)):
        if (not same(value, admission["factory_dimensions_m"][key])
                or not same(runtime_row[key], admission["active_dimensions_m"][key])
                or abs(value - runtime_row[key]) > 0.003):
            raise ValueError(f"{ident}: Midnight Club factory dimension differs ({key})")
    fraction = front / (front + rear)
    if not same(fraction, authored.get(OVERHANG)):
        raise ValueError(f"{ident}: Midnight Club factory overhang differs from front/rear distances")
    total = runtime_row["length_m"] - runtime_row["wheelbase_m"]
    errors = [1000 * (total * fraction - front), 1000 * (total * (1 - fraction) - rear)]
    if any(abs(actual - recorded) > 1e-6 for actual, recorded in zip(
            errors, admission["active_front_rear_projection_error_mm"], strict=True)):
        raise ValueError(f"{ident}: Midnight Club factory overhang projected residual differs")
    return max(map(abs, errors))


def check_midnight_overhang_receipts(runtime, assets=ASSETS, mutate=False):
    directory = assets.parent / "evidence/vehicle-sources/midnight-overhang"
    games = {"midnight-club-3-remix", "midnight-club-los-angeles"}
    cars = {row["id"]: row for row in read(assets / "cars/catalog.json")["cars"] if row["game"] in games}

    def overhang_profiles(filename):
        return {ident: row for ident, row in read(assets / filename).items()
                if ident in cars and (OVERHANG in row or OVERHANG_SOURCE in row)}

    donor = overhang_profiles("additional_stock.json")
    authored = overhang_profiles("vehicle_specs.json")
    if not directory.is_dir() and not donor and not authored:
        return None
    projection = read(directory / "mc3-projection.json")
    rows = projection["admitted_geometry"]
    fractions = projection["donor_fractions"]
    if (not all(projection.get(key) == value for key, value in MC3_OVERHANG_PINS.items())
            or donor.keys() != rows.keys() or donor.keys() != fractions.keys()):
        raise ValueError("Midnight Club donor enrollment differs from the exact original MC3 projection")
    orientation = {}
    for ident, row in rows.items():
        fraction = check_mc3_overhang_row(cars[ident], row, runtime[ident], donor[ident])
        if not same(fraction, fractions[ident]):
            raise ValueError(f"{ident}: inconsistent signed MC3 projection")
        if not same(fraction, 0.5):
            orientation.setdefault(fraction > 0.5, ident)

    oem = read(directory / "oem-admission.json")
    reviews = read(directory / "oem-controls.json")
    admissions = oem["factory_cases"]
    controls = {ident: control for control in reviews["independent_factory"] for ident in control["ids"]}
    negatives = {row["id"] for row in reviews["identity_negatives"]}
    if (authored.keys() != admissions.keys() or authored.keys() & negatives
            or donor.keys() & negatives or not authored.keys() <= controls.keys()
            or not all(re.fullmatch(r"[0-9a-f]{64}", h) for h in oem["original_pdf_hashes"].values())):
        raise ValueError("Midnight Club factory overhang enrollment differs from exact reviewed editions")
    residuals = {ident: check_midnight_oem_overhang_row(cars[ident], admission, controls[ident], runtime[ident],
                                                       authored[ident]) for ident, admission in admissions.items()}
    if mutate:
        if orientation.keys() != {False, True}:
            raise ValueError("missing MC3 native geometry orientation controls")
        for ident in orientation.values():
            args = (cars[ident], rows[ident], runtime[ident])
            swapped = donor[ident] | {OVERHANG: 1 - donor[ident][OVERHANG]}
            expect_rejection(check_mc3_overhang_row, (*args, swapped), "differs from signed endpoints")
        first, second = orientation.values()
        expect_rejection(check_mc3_overhang_row, (cars[first], rows[second], runtime[first], donor[first]),
                                  "unsupported MC3 geometry identity")
        resized = runtime[first] | {"length_m": runtime[first]["length_m"] + 0.1}
        expect_rejection(check_mc3_overhang_row, (cars[first], rows[first], resized, donor[first]),
                                  "active MC3 dimensions disagree with the geometry receipt")
        standard = next(ident for ident in authored if cars[ident]["game"] == "midnight-club-los-angeles")
        dub = next(ident for ident in negatives if ident == standard + "_dub")
        args = (cars[standard], admissions[standard], controls[standard], runtime[standard])
        swapped = authored[standard] | {OVERHANG: 1 - authored[standard][OVERHANG]}
        expect_rejection(check_midnight_oem_overhang_row, (*args, swapped), "differs from front/rear distances")
        expect_rejection(check_midnight_oem_overhang_row,
                                  (cars[dub], admissions[standard], controls[standard], runtime[dub], authored[standard]),
                                  "factory overhang identity differs")
    return {"native_mc3_ids": len(donor),
            "native_mc3_ids_overridden_by_factory": len(donor.keys() & authored.keys()),
            "factory_ids_by_game": dict(sorted(Counter(cars[ident]["game"] for ident in authored).items())),
            "factory_projection_max_abs_error_mm": round(max(residuals.values()), 6),
            "excluded_identity_controls": len(negatives)}


def compare(runtime, assets=ASSETS, field_rows=None):
    cars = read(assets / "cars/catalog.json")["cars"]
    ids = {car["id"] for car in cars}
    if len(ids) != len(cars) or runtime.keys() != ids:
        raise ValueError("runtime IDs differ from the unique complete garage roster")
    gt = read(assets / "gt_stock.json")
    additional = read(assets / "additional_stock.json")
    bulk = read(assets / "bulk_vehicle_specs.json")
    published = read(assets / "vehicle_specs.json")
    hybrids = read(assets / "prius_hybrid.json")
    drives = read(assets / "mc3_drivetrain.json")
    if gt.keys() & additional.keys() or (gt.keys() | additional.keys() | bulk.keys() | published.keys() | hybrids.keys()) - ids:
        raise ValueError("duplicate donor map or input outside the garage roster")
    stock = {**gt, **additional}
    mc3_rows = read(assets / "mc3_handling.json")["vehicles"]
    mc3 = {x["code"]: x for x in mc3_rows}
    if len(mc3) != len(mc3_rows) or drives.keys() != {c["id"] for c in cars if c["game"] == "midnight-club-3-remix"}:
        raise ValueError("MC3 handling codes repeat or drivetrain release does not cover MC3")
    checks = Counter()
    by_field = defaultdict(Counter)
    body_methods = Counter()
    body_sources = Counter()
    body_weight_sources = Counter()
    body_methods_by_game = defaultdict(Counter)
    height_sources = Counter()
    height_layers_by_game = defaultdict(Counter)
    errors = []
    for car in cars:
        ident = car["id"]
        handling = mc3[car["code"].lower().removeprefix("mc3_")] if car["game"] == "midnight-club-3-remix" else {}
        expected = source_fields(car, handling, drives.get(ident, {}), stock.get(ident, {}),
                                 bulk.get(ident, {}), published.get(ident, {}), hybrids.get(ident))
        actual = runtime[ident]
        if actual["is_motorcycle"] or not actual["length_m"] > actual["wheelbase_m"]:
            expected.pop(OVERHANG, None)
            expected.pop(OVERHANG_SOURCE, None)
        body_method, body_errors = check_body_placement(ident, expected, actual)
        body_methods[body_method] += 1
        body_methods_by_game[car["game"]][body_method] += 1
        if OVERHANG in expected:
            body_sources[expected[OVERHANG_SOURCE][0] or "Unspecified overhang provenance"] += 1
            body_weight_sources[expected.get("front_weight", (None, "model fallback"))[1]] += 1
        errors.extend(body_errors)
        height_layer = expected.get(HEIGHT, (None, "no qualified exterior height"))[1]
        height_layers_by_game[car["game"]][height_layer] += 1
        if HEIGHT in expected:
            height_sources[expected[HEIGHT_SOURCE][0]] += 1
        else:
            for key in (HEIGHT, HEIGHT_SOURCE):
                if key not in actual or actual[key] is not None:
                    errors.append({"vehicle": ident, "field": key, "source": height_layer,
                                   "expected": None, "actual": actual.get(key)})
        for key, (value, source) in expected.items():
            if key == OVERHANG_SOURCE:
                continue
            observed = actual.get(key)
            if key == "gears" and isinstance(observed, list):
                observed = observed[:actual["gear_count"]]
            if key != OVERHANG and (key not in actual or not same(value, observed)):
                errors.append({"vehicle": ident, "field": key, "source": source,
                               "expected": value, "actual": observed})
            if key != HEIGHT_SOURCE:
                checks[source] += 1
                by_field[key][source] += 1
        for key in ("brake_force_caps_n", "service_brake_mu", "gearset_reduction", "axle_lift_area_m2",
                    "cvt", "road_load", "hybrid", "governed_speed_mps", "front_track_m"):
            if key not in expected and actual.get(key) is not None:
                errors.append({"vehicle": ident, "field": key, "source": "unqualified",
                               "expected": None, "actual": actual[key]})
        if field_rows is not None:
            # Keep unchecked solver inputs in the export, including absent optional equipment.
            # The padded gearbox array only has gear_count active elements in the race.
            optional_fields = {OVERHANG, OVERHANG_SOURCE, BODY_OFFSET, HEIGHT, HEIGHT_SOURCE}
            for key in sorted((actual.keys() | expected.keys() | optional_fields) - {"source"}):
                value = actual.get(key)
                if key == "gears" and isinstance(value, list):
                    value = value[:actual["gear_count"]]
                layer = expected[key][1] if key in expected else ""
                if key == BODY_OFFSET:
                    layer = body_method
                field_rows.append((ident, key, layer, json.dumps(value, separators=(",", ":"))))
    return {"catalog_ids": len(cars), "field_checks": sum(checks.values()),
            "checks_by_input_layer": dict(sorted(checks.items())),
            "checks_by_field": {key: sum(counts.values()) for key, counts in sorted(by_field.items())},
            "source_layers_by_field": {key: dict(sorted(counts.items())) for key, counts in sorted(by_field.items())},
            "model_body_center_checks_by_method": dict(sorted(body_methods.items())),
            "active_front_overhang_sources": dict(sorted(body_sources.items())),
            "model_body_center_front_weight_sources": dict(sorted(body_weight_sources.items())),
            "model_body_center_checks_by_game": {
                game: dict(sorted(methods.items())) for game, methods in sorted(body_methods_by_game.items())
            },
            "active_height_sources": dict(sorted(height_sources.items())),
            "height_checks_by_game": {
                game: dict(sorted(layers.items())) for game, layers in sorted(height_layers_by_game.items())
            },
            "mismatches": errors}


def challenge(runtime, assets=ASSETS):
    """Demonstrate detection on real selected fields without editing any source asset."""
    challenge_original_overhang_orientation(assets)
    mutated = copy.deepcopy(runtime)
    expected = set()
    challenge_fields = ("wheelbase_m", "road_load", "torque_curve", "hybrid", "cvt",
                        "brake_force_caps_n", "service_brake_mu", "gearset_reduction", "axle_lift_area_m2")
    for field in challenge_fields:
        for ident, row in mutated.items():
            value = row[field]
            if not value:
                continue
            if field == "hybrid":
                value["samples"][0][1] += 100.0
            elif field == "cvt":
                value["min_ratio"] *= 0.5
            elif field == "gearset_reduction":
                value["ratio"] += 1.0
            elif field == "torque_curve":
                value[0][1] += 100.0
            elif field in ("road_load", "brake_force_caps_n", "axle_lift_area_m2"):
                value[0] += 100.0
            else:
                row[field] += 1.0
            expected.add((ident, field))
            break
    if len(expected) != len(challenge_fields):
        raise ValueError("one or more mutation controls have no runtime examples")
    # A transferred configuration can also introduce equipment the selected car did not have.
    for field in ("cvt", "road_load", "hybrid", "governed_speed_mps"):
        donor_value = next(row[field] for row in runtime.values() if row.get(field))
        ident = next(ident for ident, row in runtime.items() if row[field] is None)
        mutated[ident][field] = donor_value
        expected.add((ident, field))
    sourced_body = next(
        (ident for ident, row in runtime.items() if row[OVERHANG] is not None
         and not same(row[OVERHANG], 0.5)), None,
    )
    if sourced_body is None:
        raise ValueError("missing asymmetric overhang mutation control")
    mutated[sourced_body][OVERHANG] = 1.0 - runtime[sourced_body][OVERHANG]
    mutated[sourced_body][BODY_OFFSET] += 0.1
    mutated[sourced_body][OVERHANG_SOURCE] = "Invented source"
    expected.update({(sourced_body, OVERHANG), (sourced_body, BODY_OFFSET), (sourced_body, OVERHANG_SOURCE)})
    fallback_body = next(ident for ident, row in runtime.items() if row[OVERHANG] is None)
    mutated[fallback_body][OVERHANG] = runtime[sourced_body][OVERHANG]
    mutated[fallback_body][BODY_OFFSET] = 0.1
    expected.update({(fallback_body, OVERHANG), (fallback_body, BODY_OFFSET)})
    height_ids = [ident for ident, row in runtime.items() if row[HEIGHT] is not None]
    fallback_height = next((ident for ident, row in runtime.items() if row[HEIGHT] is None), None)
    if not height_ids or fallback_height is None:
        raise ValueError("missing sourced and unknown exterior height mutation controls")
    height_id = next(ident for ident in height_ids if not same(runtime[ident][HEIGHT], runtime[ident]["cg_height_m"]))
    mutated[height_id][HEIGHT] = runtime[height_id]["cg_height_m"]
    mutated[height_id][HEIGHT_SOURCE] = next(
        (runtime[ident][HEIGHT_SOURCE] for ident in height_ids
         if runtime[ident][HEIGHT_SOURCE] != runtime[height_id][HEIGHT_SOURCE]),
        "Invented height provenance",
    )
    mutated[fallback_height][HEIGHT] = runtime[height_id][HEIGHT]
    mutated[fallback_height][HEIGHT_SOURCE] = runtime[height_id][HEIGHT_SOURCE]
    expected.update((ident, key) for ident in (height_id, fallback_height) for key in (HEIGHT, HEIGHT_SOURCE))
    bulk_profiles = read(assets / "bulk_vehicle_specs.json")
    mirror_ids = {ident for ident, profile in bulk_profiles.items()
                  if {"width_m", "width_with_mirrors_m"} <= profile.keys()}
    if not mirror_ids:
        raise ValueError("missing independent body and mirror width mutation control")
    for ident in mirror_ids:
        row = mutated[ident]
        row["width_m"], row["visible_width_m"] = row["visible_width_m"], row["width_m"]
        expected.update((ident, key) for key in ("width_m", "visible_width_m"))
    reverse_ids = {
        ident for path in ("gt_stock.json", "bulk_vehicle_specs.json", "vehicle_specs.json")
        for ident, profile in read(assets / path).items() if "reverse_ratio" in profile
    }
    for ident in reverse_ids:
        row = mutated[ident]
        if row["reverse_ratio"] != row["gears"][0]:
            row["reverse_ratio"] = row["gears"][0]
            expected.add((ident, "reverse_ratio"))
    found = {(error["vehicle"], error["field"]) for error in compare(mutated, assets)["mismatches"]}
    if found != expected:
        raise ValueError(f"runtime mutation checks failed: expected {expected}, observed {found}")
    for ident in (height_id, fallback_height):
        incomplete = runtime.copy()
        incomplete[ident] = {key: value for key, value in runtime[ident].items() if key not in (HEIGHT, HEIGHT_SOURCE)}
        found = {(error["vehicle"], error["field"]) for error in compare(incomplete, assets)["mismatches"]}
        if found != {(ident, HEIGHT), (ident, HEIGHT_SOURCE)}:
            raise ValueError(f"{ident}: absent exterior height fields passed the runtime checks")
    car = next(row for row in read(assets / "cars/catalog.json")["cars"] if row["id"] == height_id)
    for invalid in ({HEIGHT: 1.4}, {HEIGHT_SOURCE: "test source"}, {HEIGHT: 1.4, HEIGHT_SOURCE: " "},
                    {HEIGHT: float("inf"), HEIGHT_SOURCE: "test source"}, {HEIGHT: True, HEIGHT_SOURCE: "test source"}):
        expect_rejection(source_fields, (car, {}, {}, {}, {}, invalid, None), "invalid exterior height")
    mutated.pop(next(iter(mutated)))
    try:
        compare(mutated, assets)
    except ValueError as exc:
        if "runtime IDs differ" not in str(exc):
            raise
    else:
        raise ValueError("missing catalog ID passed the runtime checks")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runtime_json", type=Path, help="output from the vehicle_inputs Rust example")
    parser.add_argument("--challenge", action="store_true", help="also verify known corruptions are detected")
    parser.add_argument("--field-report", type=Path, metavar="CSV",
                        help="write every active input and its checked source layer, including unsourced inputs")
    args = parser.parse_args()
    runtime = read(args.runtime_json)
    field_rows = [] if args.field_report else None
    result = compare(runtime, field_rows=field_rows)
    if not result["mismatches"]:
        gt4_gate = check_gt4_overhang_receipt(runtime, mutate=args.challenge)
        if gt4_gate is not None:
            result["gt4_native_overhang_gate"] = gt4_gate
        gt4_oem = check_gt4_oem_overhang_inventory(mutate=args.challenge)
        if gt4_oem is not None:
            result["gt4_oem_overhang_receipt"] = gt4_oem
        midnight = check_midnight_overhang_receipts(runtime, mutate=args.challenge)
        if midnight is not None:
            result["midnight_overhang_receipts"] = midnight
    if args.challenge and not result["mismatches"]:
        challenge(runtime)
    if field_rows is not None:
        failures = {(row["vehicle"], row["field"]) for row in result["mismatches"]}
        with args.field_report.open("w", newline="", encoding="utf-8") as stream:
            writer = csv.writer(stream)
            writer.writerow(("catalog_id", "field", "input_check", "source_layer", "runtime_value_json"))
            for ident, key, layer, value in field_rows:
                if (ident, key) in failures:
                    status = "mismatch"
                elif key == BODY_OFFSET:
                    status = "model fallback" if layer == "CG-centered model fallback" else "model derived"
                elif key in {OVERHANG_SOURCE, HEIGHT_SOURCE}:
                    status = "absent" if value == "null" else "provenance matched"
                elif layer:
                    status = "matched"
                else:
                    status = "absent" if value == "null" else "unverified"
                writer.writerow((ident, key, status, layer, value))
    print(json.dumps(result, indent=2))
    return bool(result["mismatches"])


if __name__ == "__main__":
    sys.exit(main())

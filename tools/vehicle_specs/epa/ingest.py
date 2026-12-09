#!/usr/bin/env python3
"""Audit US test configurations and stage source-backed road-load overlays."""

import argparse
import csv
import json
import re
import subprocess
import unicodedata
from collections import Counter, defaultdict
from decimal import Decimal, InvalidOperation
from hashlib import sha256
from io import StringIO
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LBF_N = Decimal("4.4482216152605")
MPH_MPS = Decimal("0.44704")
LB_KG = Decimal("0.45359237")
MECHANICAL_HP_KW = Decimal("0.74569987158227022")
REVIEWED_SCOPES = {"single_native_configuration", "proven_invariant_variants"}
EPA_DRIVEN_AXLE = {"F": 1.0, "R": 0.0}
RATED_FIELDS = ("power_kw", "front_drive_fraction")

MODERN = {
    "year": "MDLYR_DT", "maker": "VI_MFR_NM", "model": "CL_NM",
    "vehicle_id": "OV_ID", "configuration": "VC_CNFG_NUM", "test_id": "TST_NUM_ID",
    "purpose": "TST_PRPS_CD", "procedure": "TST_PRC_CD", "cycle": "CH_CD",
    "fuel_code": "VEH_FL_TYP_CD", "test_originator": "Test Originator",
    "cubic_inches": "GBE_CID_MSR", "rated_hp": "VC_RTD_HP_MSR",
    "engine_code": "ENG_CD", "test_group": "EF_ID", "transmission": "TRNS",
    "drive": "DRV_SYS_CD", "equivalent_weight_lb": "VC_DSN_ETW_MSR",
    "axle_ratio": "VC_AXLE_RAT_MSR", "head_a": "TPF_DYN_TRK_A_MSR",
    "head_b": "TPF_DYN_TRK_B_MSR", "head_c": "TPF_DYN_TRK_C_MSR",
    "set_a": "TPF_EDYN_TRK_A_MSR", "set_b": "TPF_EDYN_TRK_B_MSR",
    "set_c": "TPF_EDYN_TRK_C_MSR", "dyno_hp_setting": "TPF_DYNO_HP_MSR",
}
HISTORIC_CSV = dict(zip(MODERN, (
    "yr", "mfr name", "carline", "vid", "cfg", "tnum", "prp", "prc", "C/H",
    "fuel", "", "cid", "rhp", "engine code", "eng family", "trns", "drv",
    "etw", "axle", "target-a", "target-b", "target-c",
    "set-a", "set-b", "set-c", "dhp",
)))
LATE = {
    "year": "Model Year", "maker": "Vehicle Manufacturer Name",
    "model": "Represented Test Veh Model", "vehicle_id": "Test Vehicle ID",
    "configuration": "Test Veh Configuration #", "test_id": "Test Number",
    "procedure": "Test Procedure Cd", "cycle": "Test Category",
    "fuel_code": "Test Fuel Type Cd", "test_originator": "Test Originator",
    "displacement_l": "Test Veh Displacement (L)", "rated_hp": "Rated Horsepower",
    "engine_code": "Engine Code", "test_group": "Actual Tested Testgroup",
    "transmission": "Tested Transmission Type Code", "gears": "# of Gears",
    "drive": "Drive System Code", "equivalent_weight_lb": "Equivalent Test Weight (lbs.)",
    "axle_ratio": "Axle Ratio", "head_a": "Target Coef A (lbf)",
    "head_b": "Target Coef B (lbf/mph)", "head_c": "Target Coef C (lbf/mph**2)",
    "set_a": "Set Coef A (lbf)", "set_b": "Set Coef B (lbf/mph)",
    "set_c": "Set Coef C (lbf/mph**2)",
}

FIXED = {
    "year": (1, 4), "maker": (84, 5), "model": (166, 25),
    "vehicle_id": (101, 16), "cubic_inches": (15, 4),
    "rated_hp": (121, 3), "transmission": (44, 2),
    "drive": (204, 3), "equivalent_weight_lb": (51, 4),
    "axle_ratio": (55, 4), "dyno_hp_setting": (127, 4),
}
ABC = ("head_a", "head_b", "head_c")
IDENTITY_FIELDS = ("year", "maker", "model", "cubic_inches", "rated_hp", "transmission", "drive")
AUDIT_FIELDS = (
    *IDENTITY_FIELDS, "engine_code", "test_group", "vehicle_id", "configuration",
    "test_id", "cycle", "procedure", "purpose", "test_originator", "fuel_code",
    "displacement_l", "raw_transmission", "gears",
    "equivalent_weight_lb", "axle_ratio", "dyno_hp_setting", "target_original_abc",
    "dyno_set_original_abc", "schema", "source", "source_sha256", "archive_member", "line",
)


def normalize_label(label):
    return re.sub(r"[^A-Z0-9]", "", label.upper())


def source_rows(entry):
    path = HERE / entry["path"]
    digest = sha256(path.read_bytes()).hexdigest()
    if digest != entry["sha256"]:
        raise ValueError(f"Input checksum mismatch: {path}")
    member = None
    if path.suffix == ".zip":
        with ZipFile(path) as archive:
            files = [name for name in archive.namelist() if not name.endswith("/")]
            if len(files) != 1:
                raise ValueError(f"Unexpected archive layout: {path}")
            member = files[0]
            try:
                payload = archive.read(member)
            except NotImplementedError:
                # EPA 1984–1993 archives use method 6 ("imploded").
                payload = subprocess.run(["unzip", "-p", path, member], check=True, capture_output=True).stdout
            content = payload.decode("cp1252", errors="replace")
    else:
        content = path.read_bytes().decode("cp1252", errors="replace")
    year = entry["year"]
    schema = (
        "epa_2009_late_csv" if "laterelease" in path.name else
        "epa_2000_2009_csv" if year >= 2000 else
        "epa_1998_1999_csv" if year >= 1998 else "epa_1984_1997_fixed"
    )
    if year >= 1998:
        fields = LATE if schema == "epa_2009_late_csv" else MODERN if year >= 2000 else HISTORIC_CSV
        reader = csv.DictReader(StringIO(content))
        required = (*IDENTITY_FIELDS, "vehicle_id", "test_id", *ABC)
        if not {fields[key] for key in required if key in fields} <= set(reader.fieldnames):
            raise ValueError(f"Missing documented columns: {path}")
        records = (
            (reader.line_num, {key: (row.get(field) or "").strip() for key, field in fields.items()})
            for row in reader
        )
    else:
        records = (
            (number, {key: line[start - 1 : start + width - 1].strip() for key, (start, width) in FIXED.items()})
            for number, line in enumerate(content.splitlines(), 1)
            if len(line) >= 235 and line[:4].isdigit()
        )
    for line, record in records:
        if (record["year"], record["model"]) == ("", ""):
            continue
        if record["year"] not in {str(year), str(year)[-2:]}:
            raise ValueError(f"Wrong model year at {path}:{line}: {record['year']}")
        record.update(
            year=year, schema=schema, source=entry["published_url"], source_sha256=digest,
            archive_member=member, line=line,
        )
        if schema == "epa_2009_late_csv":
            try:
                record["cubic_inches"] = str(round(Decimal(record["displacement_l"]) * Decimal("61.0237441")))
            except InvalidOperation:
                record["cubic_inches"] = ""
            record["raw_transmission"] = record["transmission"]
            record["transmission"] += record["gears"]
        for field in ("rated_hp", "cubic_inches", "equivalent_weight_lb"):
            record[field] = int(record[field]) if record[field].isdigit() else None
        if schema == "epa_1984_1997_fixed":
            for field, scale in (("axle_ratio", 100), ("dyno_hp_setting", 10)):
                value = record[field]
                if value.isdigit():
                    record[field] = str(Decimal(value) / scale)
        record["target_original_abc"] = [record.get(key, "") for key in ABC]
        record["dyno_set_original_abc"] = [record.get(key, "") for key in ("set_a", "set_b", "set_c")]
        yield record


def target_tuple(row):
    try:
        values = tuple(Decimal(value) for value in row["target_original_abc"])
    except (InvalidOperation, TypeError):
        return None
    if not all(value.is_finite() for value in values) or not any(values):
        return None
    return values


def to_si(values):
    return [float(a * LBF_N / MPH_MPS**i) for i, a in enumerate(values)]


def explicit_year(car):
    supplied = re.fullmatch(r"(?:19|20)\d{2}", str(car.get("year", "")))
    prefix = re.match(r"^((?:19|20)\d{2})\s", car["name"])
    return int(supplied[0]) if supplied else int(prefix[1]) if prefix else None


def loose_rows(car, records):
    label = normalize_label(re.sub(r"^(?:19|20)\d{2}\s|['`’]\d{2}$", "", car["name"]))
    return [
        row for row in records
        if len(model := normalize_label(row["model"])) >= 4
        and (model in label or (len(label) >= 5 and label in model))
    ]


# Code-derived keys are evidence leads. Short ambiguous trim tokens are ignored.
GENERIC_KEYS = frozenset({
    "BASE", "CAR", "CONCEPT", "COUPE", "DIESEL", "DOOR", "EDITION",
    "EXPORT", "HATCHBACK", "LIMITED", "MANUAL", "MODEL", "MOTOR",
    "PACKAGE", "PREMIUM", "RACE", "ROADSTER", "SEDAN", "SPORT", "TRUCK",
    "TURBO", "WAGON", "GT", "GS", "GX", "LX", "SE", "SL", "SS", "ST", "SX",
    "EX", "V6", "V8", "V10", "V12", "AWD", "FWD", "RWD", "DUB",
    "2WD", "4WD", "2X4", "4X4", "TYPE", "CONVERTIBLE", "SPIDER", "SPYDER",
    "PICKUP", "HYBRID", "FLEX", "FFV", "QUATTRO", "LITRE", "COMP", "LAND",
    "ACURA", "AUDI", "BMW", "BUICK", "CADILLAC", "CHEVROLET", "CHRYSLER",
    "DODGE", "FERRARI", "FORD", "GMC", "HONDA", "HYUNDAI", "INFINITI",
    "JAGUAR", "LAMBORGHINI", "LEXUS", "LINCOLN", "MAZDA", "MERCEDES",
    "MERCEDESBENZ", "MITSUBISHI", "NISSAN", "OLDSMOBILE", "PONTIAC", "SAAB",
    "SCION", "SUBARU", "SUZUKI", "TOYOTA", "VOLKSWAGEN", "VOLVO",
})
CATALOG_PREFIXES = frozenset({
    "VP", "VPD", "GT", "GT4", "SIMULATION", "MCLA", "MC3", "D",
    "A", "US", "USA", "JP", "J", "EU",
})


def key_tokens(value):
    plain = unicodedata.normalize("NFKD", value).encode("ascii", errors="ignore").decode()
    return re.findall(r"[A-Z0-9]+", plain.upper())


def useful_key(key):
    if key in GENERIC_KEYS or not any(character.isalpha() for character in key):
        return False
    return len(key) >= 4 or (len(key) >= 2 and any(character.isdigit() for character in key)) or key in {
        "NSX", "RSX", "XLR", "GTO", "GTI", "VTS", "SRT", "CRX", "GTX"
    }


def model_keys(value, catalog=False):
    tokens = key_tokens(value)
    if catalog:
        tokens = [item for item in tokens if item not in CATALOG_PREFIXES]
        tokens = [item for item in tokens if not re.fullmatch(r"(?:GT4)?[A-Z]{3,5}\d{4}", item)]
        tokens = [item for item in tokens if not (item.isdigit() and len(item) in (2, 4))]
    groups = [
        "".join(tokens[i : i + width])
        for width in range(1, min(len(tokens), 5) + 1)
        for i in range(len(tokens) - width + 1)
        if any(useful_key(token) for token in tokens[i : i + width])
    ]
    return set(filter(useful_key, groups))


def catalog_year_hint(car, native_label):
    year = explicit_year(car)
    if year is not None:
        return year, "catalog_model_year"
    if car["id"].startswith(("midnight-club-3-remix/", "midnight-club-los-angeles/")) or native_label:
        code = native_label or car["id"].split("/", 1)[1]
        match = re.search(r"_(\d{2})(?:_(?:dub|cop))?$", code, re.IGNORECASE)
        if match:
            value = int(match[1])
            return ((1900 + value if value >= 50 else 2000 + value), "native_suffix_hint")
    return None, "unknown"


def make_search_index(records):
    groups = defaultdict(list)
    for row in records:
        groups[(row["year"], row["maker"], row["model"])].append(row)
    index = defaultdict(set)
    for group in groups:
        for key in model_keys(group[2]):
            index[key].add(group)
    return groups, index


def discover(car, native_label, search_groups, search_index):
    names = [car["name"]]
    codes = [car["code"], car["id"].split("/", 1)[1], native_label]
    name_keys = model_keys(names[0], catalog=True)
    code_keys = set().union(*(model_keys(code, catalog=True) for code in codes if code))
    year, year_basis = catalog_year_hint(car, native_label)
    by_group = defaultdict(set)
    for key in sorted(name_keys | code_keys):
        for group in search_index.get(key, ()):
            if year is None or year == group[0]:
                by_group[group].add(key)
    previews = []
    for (epa_year, maker, model), keys in sorted(by_group.items()):
        source_rows = search_groups[(epa_year, maker, model)]
        abc_count = sum(target_tuple(row) is not None for row in source_rows)
        previews.append({
            "year": epa_year, "maker": maker, "model": model,
            "display_keys": sorted(keys & name_keys), "native_keys": sorted(keys & code_keys),
            "row_count": len(source_rows), "abc_row_count": abc_count,
        })
    return {
        "display_name": car["name"], "native_label": native_label or None,
        "year": year, "year_basis": year_basis,
        "candidate_model_groups": previews,
    }

def strict_identity(row, anchor):
    return (
        row["year"] == anchor["year"]
        and normalize_label(row["maker"]) == normalize_label(anchor["maker"])
        and normalize_label(row["model"]) in {normalize_label(model) for model in anchor["models"]}
        and all(row[key] == anchor[key] for key in ("cubic_inches", "rated_hp", "drive"))
        and row["transmission"] in anchor["transmissions"]
        and (not anchor.get("engine_codes") or row.get("engine_code") in anchor["engine_codes"])
    )


def audit_row(record):
    return {key: record[key] for key in AUDIT_FIELDS if key in record}


def locator(row):
    path = row["archive_member"] or Path(row["source"]).name
    return f"{path}, line {row['line']}, vehicle {row['vehicle_id']}, test {row.get('test_id') or 'unknown'}"


def close_power(value, rated_kw):
    difference = abs(value - rated_kw)
    return difference <= 1.0 and difference <= rated_kw * 0.01


def authored_value(profile, key):
    estimated = profile.get("estimated")
    return profile.get(key, estimated.get(key) if isinstance(estimated, dict) else None)


def reviewed_configuration(matches, anchor):
    if not matches:
        return "no_exact_epa_configuration"
    if {row["transmission"] for row in matches} != set(anchor["transmissions"]):
        return "missing_permissible_transmission"
    if not all(row["vehicle_id"] and row.get("test_id") for row in matches):
        return "source_record_untraceable"
    if anchor["scope"] not in REVIEWED_SCOPES:
        return "native_or_test_grade_unresolved"
    return "qualified"


def rated_power_status(rated_kw, authored, donor, has_curve):
    if authored is not None:
        return "authored_rating_retained"
    if donor is not None and close_power(donor, rated_kw):
        return "corroborated_donor_rating_retained"
    if has_curve:
        return "held_for_donor_curve_compatibility"
    return "candidate"


def driven_axle_status(front_fraction, authored, donor, fallback):
    if front_fraction is None:
        return "no_binary_driven_axle"
    if authored is not None:
        return "authored_fraction_retained"
    if donor is not None:
        return "corroborated_donor_fraction_retained" if donor == front_fraction else "donor_fraction_conflict"
    if fallback is None:
        return "runtime_fallback_unverified"
    return "candidate" if fallback != front_fraction else "runtime_fallback_already_matches"


def rate_stock_fields(anchor, matches, existing, donor):
    qualification = reviewed_configuration(matches, anchor)
    rated_kw = float(Decimal(anchor["rated_hp"]) * MECHANICAL_HP_KW)
    authored_power = authored_value(existing, "power_kw")
    donor_power = donor.get("power_kw")
    has_curve = bool(authored_value(existing, "torque_curve") or donor.get("torque_curve"))
    fraction = EPA_DRIVEN_AXLE.get(anchor["drive"])
    authored_axle = authored_value(existing, "front_drive_fraction")
    axle_estimated = donor.get("front_drive_fraction_estimated")
    donor_axle = donor.get("front_drive_fraction") if not axle_estimated else None
    fallback_axle = donor.get("front_drive_fraction") if axle_estimated else None
    power_status = qualification
    axle_status = qualification
    if qualification == "qualified":
        power_status = rated_power_status(rated_kw, authored_power, donor_power, has_curve)
        axle_status = driven_axle_status(fraction, authored_axle, donor_axle, fallback_axle)
    return {
        "power_kw": {
            "status": power_status,
            "anchor_rated_hp": anchor["rated_hp"],
            "mechanical_hp_kw": str(MECHANICAL_HP_KW),
            "rated_kw": rated_kw,
            "authored_power_kw": authored_power,
            "donor_power_kw": donor_power,
            "torque_curve_compatibility": "unverified_existing_curve_retained" if has_curve else "no_curve",
        },
        "front_drive_fraction": {
            "status": axle_status,
            "epa_drive_code": anchor["drive"],
            "binary_front_drive_fraction": fraction,
            "authored_front_drive_fraction": authored_axle,
            "donor_front_drive_fraction": donor_axle,
            "tracked_fallback_front_drive_fraction": fallback_axle,
        },
    }


MARKET = re.compile(r"(?<![A-Za-z])(?:U\.S\.(?:A\.)?|USA|US|United States)(?![A-Za-z])")
DISPLACEMENT = re.compile(r"\b(\d{1,2}\.\d{1,3})\s*(?:-\s*)?(?:L|liters?|litres?)\b", re.IGNORECASE)
RATED_HP = re.compile(r"\b(\d{2,4})\s*(?:(?:SAE)(?:\s+net)?\s+)?(?:bhp|hp)\b", re.IGNORECASE)
GEARBOX = re.compile(r"\b(\d{1,2})\s*(?:-|\s)\s*speed\s+(manual|automatic)\b", re.IGNORECASE)

EPA_BRANDS = {
    "CHRYSLER": ("CHRYSLER", "DODGE", "PLYMOUTH", "JEEP"),
    "CHRYSLERLLC": ("CHRYSLER", "DODGE", "JEEP"),
    "DAIMLERCHRYSLER": ("CHRYSLER", "DODGE", "PLYMOUTH", "JEEP"),
    "FORDMOTORCOMPANY": ("FORD", "LINCOLN", "MERCURY"),
    "GENERALMOTORS": ("CHEVROLET", "PONTIAC", "BUICK", "CADILLAC", "GMC", "SATURN", "OLDSMOBILE"),
    "HONDA": ("HONDA", "ACURA"),
    "MERCEDESBENZ": ("MERCEDES",),
    "NISSAN": ("NISSAN", "INFINITI"),
    "NEWUNITEDMOTORMFGINC": ("PONTIAC", "TOYOTA"),
    "TOYOTA": ("TOYOTA", "LEXUS", "SCION"),
    "VOLKSWAGEN": ("VOLKSWAGEN", "VW"),
}


def asset_variant(profile):
    return " ".join((profile.get("variant") or "", profile.get("source") or "")).split("https://")[0]


# These fields are never used to derive the candidate's identity or its EPA tuple.
# Unknown estimated fields stay blocked until their scope is reviewed.
SCREENING_INDEPENDENT_ESTIMATES = frozenset({
    "axle_lift_area_m2", "cg_height_m", "drag_area_m2", "front_weight",
    "lateral_mu", "lift_area_m2", "mass_kg", "motorcycle_fluids_and_battery_kg",
    "motorcycle_fuel_l", "service_brake_mu", "steering_lock_rad", "tire_mu", "tire_radius_m",
})


def has_identity_estimates(profile):
    estimates = profile.get("estimated")
    return bool(estimates) and (
        not isinstance(estimates, dict) or bool(estimates.keys() - SCREENING_INDEPENDENT_ESTIMATES)
    )


def existing_asset_check(car, profile, groups, rows):
    """Audit existing structured evidence and separately test explicitly printed attribute candidates."""
    if not profile:
        return {"status": "missing_existing_oem_profile"}
    identity = asset_variant(profile)
    notes = profile.get("notes", "")
    if isinstance(notes, list):
        notes = " ".join(value for value in notes if isinstance(value, str))
    cited = f"{identity} {notes}"
    if not profile.get("references") or not MARKET.search(identity):
        return {"status": "missing_unambiguous_us_market_label"}
    if has_identity_estimates(profile):
        return {"status": "estimated_identity_fields"}
    if not re.search(rf"\b{explicit_year(car)}\b", identity):
        return {"status": "missing_exact_quoted_model_year"}
    liters = set(DISPLACEMENT.findall(cited))
    hp = set(RATED_HP.findall(cited))
    gearboxes = {(int(count), "M" if kind.lower() == "manual" else "L")
                 for count, kind in GEARBOX.findall(cited)}
    fraction = profile.get("front_drive_fraction")
    if len(liters) != 1 or len(hp) != 1 or not gearboxes or fraction is None:
        return {"status": "missing_quoted_displacement_power_gearbox_or_drive"}
    displacement = Decimal(next(iter(liters)))
    horsepower = int(next(iter(hp)))
    drive = "F" if fraction == 1 else "R" if fraction == 0 else "4"
    # A printed "automatic" rating does not distinguish EPA L/S/A classifications.
    # This is a diagnostic attribute join and cannot qualify a configuration by itself.
    matches = [
        row for group in groups for row in rows[group]
        if row["drive"] == drive and row["rated_hp"] == horsepower
        and row["cubic_inches"] is not None
        and (Decimal(row["cubic_inches"]) / Decimal("61.0237441")).quantize(displacement) == displacement
        and row["transmission"][:1] in {"M", "L", "S", "A"}
        and row["transmission"][1:].isdigit()
        and (int(row["transmission"][1:]), "M" if row["transmission"][0] == "M" else "L") in gearboxes
    ]
    status = "no_printed_attribute_join"
    if matches:
        status = "printed_attributes_join_without_exact_grade_or_gearbox_proof"
    return {"status": status, "attribute_matching_epa_rows": len(matches)}


def family_consensus(groups, rows):
    matches = [row for group in groups for row in rows[group]]
    targets = {target_tuple(row) for row in matches}
    if not matches:
        return "no_explicit_make_family_lead"
    if len(targets - {None}) > 1:
        return "observed_family_targets_conflict"
    if None in targets:
        return "observed_family_target_incomplete"
    return "observed_family_consensus_unproven_coverage"


def asset_family_check(car, profile, groups, rows):
    if not profile or not profile.get("references"):
        return "missing_existing_oem_profile"
    if has_identity_estimates(profile):
        return "estimated_identity_fields"
    identity = asset_variant(profile)
    if not MARKET.search(identity):
        return "missing_unambiguous_us_market_label"
    explicit_make = set(key_tokens(f"{car['name']} {identity}"))
    brand_groups = []
    for group in groups:
        maker = normalize_label(group[1])
        if explicit_make.intersection(EPA_BRANDS.get(maker, (maker,))):
            brand_groups.append(group)
    return family_consensus(brand_groups, rows)


def read_inputs():
    manifest = json.loads((HERE / "input-manifest.json").read_text())
    rows = [
        row for item in manifest["sources"] if item["kind"] == "test_car_list"
        for row in source_rows(item)
    ]
    return rows


def inspect(rows, year, pattern):
    matches = defaultdict(list)
    for record in rows:
        if record["year"] == year and re.search(pattern, record["model"], re.IGNORECASE):
            key = (
                *(record[field] for field in IDENTITY_FIELDS),
                record.get("engine_code"), record["vehicle_id"], record.get("configuration"),
                tuple(record["target_original_abc"]),
            )
            matches[key].append(record.get("test_id"))
    for key, tests in sorted(matches.items(), key=lambda item: str(item[0])):
        print(json.dumps([*key, tests]))


def build(rows, catalog, anchors, known, native, existing, stock=None):
    stock = stock or {}
    by_year = defaultdict(list)
    for row in rows:
        by_year[row["year"]].append(row)
    coverage = Counter()
    decisions = {}
    candidates = {}
    search_groups, search_index = make_search_index(rows)
    discovery = {}
    automatic = {}
    families = {}
    rating_status_counts = {field: Counter() for field in RATED_FIELDS}
    for car in catalog:
        id = car["id"]
        found = discover(car, native.get(id, ""), search_groups, search_index)
        discovery[id] = found
        groups = found["candidate_model_groups"]
        family_keys = [(group["year"], group["maker"], group["model"]) for group in groups]
        exact_year = found["year_basis"] == "catalog_model_year"
        if groups:
            coverage["full_discovery_catalog_rows_with_hits"] += 1
            if exact_year:
                coverage["full_discovery_exact_year_rows_with_hits"] += 1
            if any(group["abc_row_count"] for group in groups):
                coverage["full_discovery_catalog_rows_with_abc_hits"] += 1
                if exact_year:
                    coverage["full_discovery_exact_year_rows_with_abc_hits"] += 1
                    automatic[id] = existing_asset_check(
                        car, existing.get(id), family_keys, search_groups,
                    )
                    families[id] = asset_family_check(car, existing.get(id), family_keys, search_groups)
            if any(group["native_keys"] and not group["display_keys"] for group in groups):
                coverage["full_discovery_rows_with_native_only_groups"] += 1
        year = explicit_year(car)
        if year is None:
            coverage["year_unknown"] += 1
            continue
        if year not in by_year:
            coverage["year_unavailable"] += 1
            continue
        loose = loose_rows(car, by_year[year])
        if loose:
            coverage["loose_catalog_matches"] += 1
            if any(target_tuple(row) is not None for row in loose):
                coverage["loose_catalog_matches_with_abc"] += 1
        anchor = anchors.get(car["id"])
        if anchor is None:
            continue
        if year != anchor["year"]:
            raise ValueError(f"Catalog year differs from anchor: {car['id']}")
        matches = [row for row in by_year[year] if strict_identity(row, anchor)]
        values = {target_tuple(row) for row in matches}
        distinct_configs = {
            (row["vehicle_id"], row.get("configuration"), row.get("test_group"), row.get("engine_code"))
            for row in matches
        }
        coverage["anchored_catalog_rows"] += 1
        if matches:
            coverage["strict_identity_candidates"] += 1
        if not matches:
            status = "no_exact_epa_configuration"
        elif {row["transmission"] for row in matches} != set(anchor["transmissions"]):
            status = "missing_permissible_transmission"
        elif len(values - {None}) > 1:
            status = "conflicting_target_coefficients"
        elif None in values:
            status = "missing_target_coefficients_in_configuration"
        elif not all(row["vehicle_id"] and row.get("test_id") for row in matches):
            status = "source_record_untraceable"
        elif anchor["scope"] not in REVIEWED_SCOPES:
            status = "native_or_test_grade_unresolved"
        elif car["id"] in known:
            status = "existing_overlay"
        else:
            status = "candidate"
        rating = rate_stock_fields(anchor, matches, existing.get(id, {}), stock.get(id, {}))
        for field, assessment in rating.items():
            rating_status_counts[field][assessment["status"]] += 1
        stock_fields = {
            field: rating[field][key]
            for field, key in (("power_kw", "rated_kw"), ("front_drive_fraction", "binary_front_drive_fraction"))
            if rating[field]["status"] == "candidate"
        }
        if status == "candidate" or stock_fields:
            candidates[id] = {
                "name": car["name"],
                "references": sorted(set(anchor["references"]) | {row["source"] for row in matches}),
                "evidence": {"anchor": anchor, "target_si_order": ["N", "N/(m/s)", "N/(m/s)^2"],
                             "epa_records": [audit_row(row) for row in matches]},
                **stock_fields,
            }
            if status == "candidate":
                candidates[id]["road_load"] = to_si(next(iter(values)))
        coverage[status] += 1
        decisions[car["id"]] = {
            "status": status, "anchor": anchor,
            "stock_field_assessment": rating,
            "all_discovered_family_rows_status": family_consensus(
                [group for group in family_keys
                 if group[0] == year and normalize_label(group[1]) == normalize_label(anchor["maker"])],
                search_groups,
            ),
            "loose_name_matches": len(loose), "matching_configuration_count": len(distinct_configs),
            "strict_rows": [audit_row(row) for row in matches],
            "same_model_other_engine_or_transmission": [
                audit_row(row) for row in by_year[year]
                if normalize_label(row["maker"]) == normalize_label(anchor["maker"])
                and normalize_label(row["model"]) in {normalize_label(model) for model in anchor["models"]}
                and not strict_identity(row, anchor)
            ],
        }
    unseen = set(anchors) - set(decisions)
    if unseen:
        raise ValueError(f"Anchors missing catalog IDs or source years: {sorted(unseen)}")
    coverage["catalog_rows"] = len(catalog)
    coverage["epa_test_rows"] = len(rows)
    coverage["epa_rows_with_target_abc"] = sum(target_tuple(row) is not None for row in rows)
    return candidates, discovery, {"counts": dict(coverage), "inputs_by_schema": dict(Counter(row["schema"] for row in rows)),
                        "year_target_counts": dict(Counter(row["year"] for row in rows if target_tuple(row) is not None)),
                        "existing_asset_qualification": {
                            "reviewed_exact_year_target_leads": len(automatic),
                            "status_counts": dict(Counter(value["status"] for value in automatic.values())),
                            "also_has_reviewed_anchor": sorted(set(automatic) & set(decisions)),
                            "manually_accepted": sorted(ident for ident, profile in candidates.items()
                                                        if "road_load" in profile),
                            "automatically_accepted": [],
                        },
                        "existing_asset_candidate_audit": automatic,
                        "existing_asset_family_bounds": {
                            "status_counts": dict(Counter(families.values())),
                            "observed_consensus_ids": sorted(
                                ident for ident, status in families.items()
                                if status == "observed_family_consensus_unproven_coverage"
                            ),
                            "eligible_without_complete_family_proof": 0,
                        },
                        "existing_asset_family_audit": families,
                        "stock_field_qualification": {
                            field: {
                                "accepted_ids": sorted(ident for ident, profile in candidates.items() if field in profile),
                                "status_counts": dict(rating_status_counts[field]),
                            }
                            for field in RATED_FIELDS
                        },
                        "decisions": decisions}


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def rated_hp_column(schema):
    return {
        "epa_1984_1997_fixed": "RATED-HP",
        "epa_1998_1999_csv": HISTORIC_CSV["rated_hp"],
        "epa_2000_2009_csv": MODERN["rated_hp"],
        "epa_2009_late_csv": LATE["rated_hp"],
    }[schema]


def accepted_profile(profile):
    rows = profile["evidence"]["epa_records"]
    locations = "; ".join(locator(row) for row in rows)
    field_locations = {
        "road_load": locations,
        "front_drive_fraction": f"DRV_SYS_CD, {profile['evidence']['anchor']['drive']}; {locations}",
    }
    if "power_kw" in profile:
        columns = {rated_hp_column(row["schema"]) for row in rows}
        if len(columns) != 1:
            raise ValueError("EPA power source rows do not share one rated horsepower column")
        column, = columns
        field_locations["power_kw"] = f"{column}, {profile['evidence']['anchor']['rated_hp']} mechanical hp; {locations}"
    fields = {field: profile[field] for field in ("road_load", *RATED_FIELDS) if field in profile}
    return {
        "source": "US EPA Test Car List and independent manufacturer specifications",
        "references": profile["references"],
        "field_sources": {field: field_locations[field] for field in fields},
        **fields,
    }


def stock_profiles(paths):
    profiles = defaultdict(dict)
    for path in paths:
        for ident, profile in json.loads(path.read_text()).items():
            profiles[ident].update(profile)
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inspect", nargs=2, metavar=("YEAR", "MODEL_REGEX"))
    parser.add_argument("--catalog", type=Path, default=ROOT / "assets/cars/catalog.json")
    parser.add_argument("--vehicle-specs", type=Path, default=ROOT / "assets/vehicle_specs.json")
    parser.add_argument("--native-profiles", type=Path, help="optional raw donor profile snapshot")
    parser.add_argument("--evidence-dir", type=Path, required=False)
    parser.add_argument("--audit-dir", type=Path, help="optional directory for complete row-level audit")
    args = parser.parse_args()
    rows = read_inputs()
    if args.inspect:
        inspect(rows, int(args.inspect[0]), args.inspect[1])
    else:
        catalog = json.loads(args.catalog.read_text())["cars"]
        existing = json.loads(args.vehicle_specs.read_text())
        donor_paths = (ROOT / "assets/gt_stock.json", ROOT / "assets/additional_stock.json")
        stock = stock_profiles(donor_paths)
        anchors = json.loads((HERE / "anchors.json").read_text())
        known = json.loads((HERE / "known-road-load.json").read_text())
        native = {}
        if args.native_profiles:
            native = {
                key: (value.get("native_label") or "")
                for key, value in json.loads(args.native_profiles.read_text())["profiles"].items()
            }
        candidates, discovery, audit = build(rows, catalog, anchors, known, native, existing, stock)
        for input_name, path in (
            ("catalog", args.catalog),
            ("vehicle_specs", args.vehicle_specs),
            *((path.stem, path) for path in donor_paths),
            ("native_donor_labels", args.native_profiles),
            ("anchors", HERE / "anchors.json"),
            ("known_overlays", HERE / "known-road-load.json"),
        ):
            if path is None:
                continue
            payload = path.read_bytes()
            audit.setdefault("identity_input_digests", {})[input_name] = {
                "name": path.name, "sha256": sha256(payload).hexdigest(), "bytes": len(payload),
            }
        if args.audit_dir:
            for file, data in (
                ("candidate-overlays.json", candidates), ("audit.json", audit),
                ("catalog-discovery.json", discovery),
            ):
                write_json(args.audit_dir / file, data)
        if args.evidence_dir:
            accepted = {ident: accepted_profile(value) for ident, value in candidates.items()}
            write_json(args.evidence_dir / "accepted.json", accepted)
            compact = {key: value for key, value in audit.items()
                       if key not in ("decisions", "existing_asset_candidate_audit",
                                      "existing_asset_family_audit")}
            compact["decisions"] = {
                ident: {
                    "status": decision["status"],
                    "stock_field_assessment": decision["stock_field_assessment"],
                    "all_discovered_family_rows_status": decision["all_discovered_family_rows_status"],
                    "loose_name_matches": decision["loose_name_matches"],
                    "matching_configuration_count": decision["matching_configuration_count"],
                    "strict_rows": [
                        {
                            "locator": locator(row), "source": row["source"],
                            "gearbox": row["transmission"], "engine_code": row.get("engine_code"),
                            "rated_hp": row["rated_hp"], "drive": row["drive"],
                            "target_original_abc": row["target_original_abc"],
                            "equivalent_test_weight_lb": row.get("equivalent_weight_lb"),
                            **({"rated_hp_schema": row["schema"]}
                               if decision["stock_field_assessment"]["power_kw"]["status"] == "candidate" else {}),
                        }
                        for row in decision["strict_rows"]
                    ],
                    **({"rejected_power_configurations": [
                        {k: row[k] for k in ("maker", "model", "cubic_inches", "rated_hp",
                                             "drive", "transmission", "vehicle_id", "test_id")}
                        | {"locator": locator(row)}
                        for row in decision["same_model_other_engine_or_transmission"]
                    ]} if ident in accepted and set(accepted[ident]["field_sources"]) == {"power_kw"} else {}),
                }
                for ident, decision in audit["decisions"].items()
            }
            write_json(args.evidence_dir / "qa.json", compact)
        print(json.dumps(audit["counts"], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

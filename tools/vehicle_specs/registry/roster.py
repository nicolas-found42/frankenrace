"""Generate auditable Swiss passenger type-approval candidates for the entire catalog."""
import argparse
import hashlib
import json
import re
import unicodedata
from collections import Counter, defaultdict
from datetime import date
from pathlib import Path

from fetch import NUM_FIELDS, STR_FIELDS, fetch_approvals, fetch_astra, number

# Make spelling, independent of model and of the OEM evaluation controls.
MAKE_ALIASES = {
    "VW": "VOLKSWAGEN", "MERCEDES": "MERCEDES BENZ", "MERCEDES AMG": "MERCEDES BENZ",
    "ROLLSROYCE": "ROLLS ROYCE", "JENSEN MOTORS": "JENSEN", "CHEVY": "CHEVROLET",
    "AC CARS": "AC", "MINI COOPER": "MINI", "OPEL VAUXHALL": "VAUXHALL",
}
RACE = re.compile(r"\b(race car|racing car|touring car|rally car|concept|prototype|drift car|"
                  r"pace car|nascar|drag car|police|dtm|jgtc|super gt|wrc|rally raid|lm edition)\b", re.IGNORECASE)
NON_SWISS = re.compile(
    r"\b(?:jdm|usdm|adm|usa|"
    r"(?:u\.?s\.?|north american|japan(?:ese)?|austral(?:ian|ia)|canadian)"
    r"(?:[ -](?:market|spec(?:ification)?|domestic|launch|model))|north american)\b",
    re.IGNORECASE,
)
EU_IDENTITY = re.compile(
    r"^\s*(?:(?:model year|my)\s*)?(?:(?:19|20)\d{2}\s+)?"
    r"(?:uk/)?(?:european(?:[ -](?:market|spec(?:ification)?))?|eu[ -](?:market|spec)|"
    r"ece[ -](?:market|spec)|german[ -]market|swiss(?:[ -]market)?|uk[ -]market|"
    r"euro(?:pe)?[ -]spec)(?=\s|$)",
    re.IGNORECASE,
)
GEAR = re.compile(r"\b([1-9])(?:-speed (manual|automatic|DSG|PDK|AMT)|\s*(MT|AT|DSG|PDK|AMT))\b", re.IGNORECASE)
YEAR = re.compile(r"[’']\d{2}\b")
OPEN_BODY = {"ROADSTER", "CONVERTIBLE", "CABRIO", "CABRIOLET", "SPIDER", "SPYDER"}
COUPE_BODY = {"COUPE"}
HATCHBACK_BODY = {"HATCHBACK"}
WAGON_BODY = {"WAGON", "ESTATE", "KOMBI"}
BODY_WORDS = OPEN_BODY | COUPE_BODY | HATCHBACK_BODY | WAGON_BODY
DIMENSIONS = {
    "length_m": ("lengthMinimum", "lengthMaximum"),
    "width_m": ("widthMinimum", "widthMaximum"),
    "wheelbase_m": ("axleSpacingMinimum12", "axleSpacingMaximum12"),
}
OBSERVATIONS = DIMENSIONS | {
    "mass_running_order_kg": ("chMassOfTheVehicleInRunningOrderMinimum",
                              "chMassOfTheVehicleInRunningOrderMaximum"),
    "power_kw": ("maximumNetPower", "maximumNetPower"),
    "power_rpm": ("engineSpeedMaximumNetPower", "engineSpeedMaximumNetPower"),
    "torque_nm": ("maximumTorque", "maximumTorque"),
    "torque_rpm": ("engineSpeedMaximumTorque", "engineSpeedMaximumTorque"),
}
ENGINE_FIELDS = ("engineType", "type", "variant", "version")
GEAR_FIELDS = tuple("gearboxEmissions" + str(index) + ".chGearboxType" for index in range(1, 5))
LEGAL_CLASSES = {"bike", "chopper", "copbike", "concept", "racecar", "copcar"}


def words(text):
    stripped = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().upper()
    return re.findall(r"[A-Z0-9]+", stripped)


def make_code(text):
    rendered = " ".join(words(text))
    return MAKE_ALIASES.get(rendered, rendered)


def commercial(text):
    return words(YEAR.sub(" ", text))


def record_key(record):
    return record["chTypeApprovalNumber"] + ":" + str(int(record["versionNo"]))


def load_records(path):
    records = {}
    by_prefix = defaultdict(set)
    makes = set()
    counts = Counter()
    # Only the workbook refresh needs the optional reader; keep the evaluation
    # helpers importable (and unit-testable) on a stock Python.
    from python_calamine import CalamineWorkbook

    with CalamineWorkbook.from_path(path) as workbook:
        row_iter = workbook.get_sheet_by_name("Personenwagen").iter_rows()
        positions = {header: i for i, header in enumerate(next(row_iter))}
        str_field = [(field, positions[field]) for field in STR_FIELDS]
        num_field = [(field, positions[field]) for field in NUM_FIELDS]
        for row in row_iter:
            counts["all_workbook_rows"] += 1
            name = row[positions["commercialName"]]
            if not name or not row[positions["chTypeApprovalNumber"]]:
                continue
            name_words = commercial(str(name))
            if not name_words:
                continue
            # Use commercial-name tokens independently of model year and type.
            # Index all leading token combinations so punctuation can differ.
            record = {field: row[index] for field, index in str_field if row[index] != ""}
            record.update({field: number(row[index]) for field, index in num_field if row[index] != ""})
            key = record_key(record)
            make = make_code(record["makeName"])
            makes.add(make)
            if key in records:
                raise ValueError(f"Repeated record key {key}")
            records[key] = record
            for end in range(1, len(name_words) + 1):
                by_prefix["".join(name_words[:end])].add(key)
            counts["indexed_named_rows"] += 1
    return records, by_prefix, makes, counts


def split_make(title, makes):
    tokens = commercial(title)
    for end in range(min(5, len(tokens) - 1), 0, -1):
        candidate = make_code(" ".join(tokens[:end]))
        if candidate in makes:
            return candidate, tokens[end:]
    return "", tokens


def cited(profile, field):
    evidence = profile.get("evidence") or {}
    sources = evidence.get("field_sources") or profile.get("field_sources") or {}
    return sources.get(field)


def identity_inputs(car, profile, makes):
    title = car["name"]
    catalog_year = str(car["year"])
    title_for_identity = title.removeprefix(catalog_year + " ") if catalog_year else title
    make, tokens = split_make(title_for_identity, makes)
    alternate = profile.get("name")
    if alternate and not make:
        alternate_make, _ = split_make(alternate, makes)
        make = alternate_make
    evidence = profile.get("evidence") or {}
    variant = str(profile.get("variant") or "")
    identity_note = str(evidence.get("identity_note") or "")
    european_identity = any(EU_IDENTITY.match(text) for text in (variant, identity_note))
    other_market = any(NON_SWISS.search(text) for text in (title, variant, identity_note))
    code_text = [title, variant, identity_note]
    codes = {code for text in code_text for code in words(text)
             if re.fullmatch(r"(?=.*[A-Z])(?=.*[0-9])[A-Z0-9]{3,13}", code)}
    gear = GEAR.search(str(profile.get("variant") or "") + " " + str(evidence.get("identity_note") or ""))
    gear_mode = None
    if gear:
        gear_mode = (int(gear[1]), (gear[2] or gear[3]).lower())
    year = int(car["year"]) if str(car["year"]).isdigit() else None
    power = profile.get("power_kw")
    dimensional_references = {field: profile[field] for field in DIMENSIONS
                              if isinstance(profile.get(field), (int, float))
                              and profile.get("references")}
    is_excluded = car["class"] in LEGAL_CLASSES or bool(RACE.search(title))
    return {
        "known_make": make, "model_tokens": tokens, "catalog_year": year,
        "existing_power_kw": power if profile.get("references") else None,
        "existing_power_field_source": cited(profile, "power_kw"),
        "existing_geometry_m": dimensional_references,
        "existing_reference_urls": profile.get("references", []),
        "mentioned_codes": sorted(codes),
        "gear_box_hint": gear_mode,
        "gear_count_profile": profile.get("gear_count") if profile.get("references") else None,
        "market": ("conflicting" if european_identity and other_market else
                   "outside_europe" if other_market else
                   "europe_supported" if european_identity else "unspecified"),
        "claimed_body_words": sorted(set(words(title + " " + variant)) & BODY_WORDS),
        "excluded_class_or_name": is_excluded,
    }


def iso_date(value):
    try:
        return date.fromisoformat(str(value)[:10])
    except ValueError:
        return None


def approval_date_compatible(record, year):
    approved = iso_date(record.get("dateOfApproval"))
    if not year or not approved or not 0 <= year - approved.year <= 4:
        return False
    year_start = date(year, 1, 1)
    for terminal in ("dateOfApprovalExpiry", "cancelationDate"):
        if terminal in record:
            end = iso_date(record[terminal])
            if end is None or end < max(approved, year_start):
                return False
    return True


def body_compatible(record, claimed):
    categories = {
        name for name, labels in (
            ("open", OPEN_BODY), ("coupe", COUPE_BODY),
            ("hatchback", HATCHBACK_BODY), ("wagon", WAGON_BODY),
        )
        if set(claimed) & labels
    }
    if len(categories) > 1:
        return False
    code = str(record.get("chVehicleBodyFormCode", "")).removesuffix(".0")
    doors = str(record.get("chNrOfDoors", "")).removesuffix(".0")
    if "open" in categories:
        return code == "176"
    if "coupe" in categories:
        return code == "163" and doors in ("2", "2+1")
    if "hatchback" in categories:
        return code == "163" and doors in ("3", "5", "2+1", "4+1")
    if "wagon" in categories:
        return code == "161"
    return True


def candidate_details(record, identity, tokens):
    approved = iso_date(record.get("dateOfApproval"))
    year = identity["catalog_year"]
    age = year - approved.year if year and approved else None
    reference_power = identity["existing_power_kw"]
    power = record.get("maximumNetPower")
    power_match = (None if reference_power is None or power is None else abs(reference_power - power) <= 1)
    registry_tokens = commercial(record["commercialName"])
    identifier_tokens = {part for field in ENGINE_FIELDS for part in words(str(record.get(field, "")))}
    matched_codes = sorted(set(identity["mentioned_codes"]) & identifier_tokens)
    # A shared chassis code can explain its own token, but cannot remove a
    # retail trim label such as Track from the catalog's name.
    clean_title = [token for token in tokens if token not in BODY_WORDS and token not in matched_codes]
    clean_registry = [token for token in registry_tokens if token not in BODY_WORDS and token not in matched_codes]
    subtype_name_matches = bool(clean_title) and "".join(clean_title) == "".join(clean_registry)
    codes = [str(record[key]).lower().strip() for key in GEAR_FIELDS if key in record]
    matched_gear = None
    gear_mode = identity["gear_box_hint"]
    count = gear_mode[0] if gear_mode else identity["gear_count_profile"]
    if count and codes:
        filtered = [code for code in codes if code in (f"m{count}", f"m{count}a", f"a{count}")]
        if gear_mode:
            mode = gear_mode[1]
            if mode in {"manual", "mt"}:
                filtered = [code for code in filtered if code == f"m{count}"]
            elif mode in {"dsg", "pdk", "amt"}:
                filtered = [code for code in filtered if code == f"m{count}a"]
            else:
                filtered = [code for code in filtered if code == f"a{count}"]
        matched_gear = bool(filtered)
    dimension_conflicts = []
    for field, reference in identity["existing_geometry_m"].items():
        low, high = DIMENSIONS[field]
        minimum = record.get(low)
        if minimum is None:
            continue
        maximum = record.get(high, minimum)
        reference_mm = round(reference * 1000)
        if not minimum - 5 <= reference_mm <= maximum + 5:
            dimension_conflicts.append(field)
    return {
        "existing_geometry_conflicts": dimension_conflicts,
        "date_gap_years": age, "date_compatible": approval_date_compatible(record, year),
        "approval_version": record["versionNo"],
        "exact_commercial_name": "".join(registry_tokens) == "".join(tokens),
        "compatible_subtype_name": subtype_name_matches,
        "confirmed_type_or_engine_tokens": matched_codes,
        "body_compatible": body_compatible(record, identity["claimed_body_words"]),
        "reference_power_compatible": power_match, "reference_gear_compatible": matched_gear,
    }


def collect_candidates(identity, records, by_prefix):
    tokens = identity["model_tokens"]
    if not tokens:
        return {}
    candidate_keys = set()
    for end in range(1, len(tokens) + 1):
        prefix = "".join(tokens[:end])
        if len(prefix) >= 2:
            candidate_keys.update(by_prefix.get(prefix, ()))
    candidates = {}
    for key in sorted(candidate_keys):
        record = records[key]
        if identity["known_make"] and make_code(record["makeName"]) != identity["known_make"]:
            continue
        candidates[key] = candidate_details(record, identity, tokens)
    return candidates


def values_invariant(candidates, records):
    values = {}
    for field, (low_key, high_key) in OBSERVATIONS.items():
        raw = set()
        absent = 0
        for key in candidates:
            row = records[key]
            if low_key in row:
                raw.add((row[low_key], row.get(high_key, row[low_key])))
            else:
                absent += 1
        if raw:
            values[field] = {
                "raw_approval_pairs": sorted(raw),
                "missing_records": absent,
                "invariant_single_value": len(raw) == 1 and absent == 0 and all(a == b for a, b in raw),
                "units": ("mm" if field in DIMENSIONS else
                          "kg_including_75_kg_conventional_driver" if field == "mass_running_order_kg" else
                          field.split("_")[-1]),
            }
    return values


def evaluate_car(car, profile, records, by_prefix, makes):
    identity = identity_inputs(car, profile, makes)
    candidates = collect_candidates(identity, records, by_prefix)
    plausible = [
        key for key, flags in candidates.items()
        if flags["date_compatible"] and flags["body_compatible"] and
        flags["reference_power_compatible"] is not False and flags["reference_gear_compatible"] is not False
    ]
    identity_qualified = [
        key for key in plausible
        if (candidates[key]["exact_commercial_name"] or candidates[key]["compatible_subtype_name"])
        and candidates[key]["reference_power_compatible"] is True
        and records[key].get("vehicleCategoryCode") == "M1"
    ]
    supported = [key for key in identity_qualified if not candidates[key]["existing_geometry_conflicts"]]
    enough = all([
        bool(identity["known_make"]), not identity["excluded_class_or_name"],
        identity["market"] == "europe_supported", bool(supported),
    ])
    if identity["excluded_class_or_name"]:
        disposition = "outside_passenger_production_scope"
    elif identity["market"] in ("outside_europe", "conflicting"):
        disposition = "market_conflict"
    elif not identity["known_make"] or not identity["catalog_year"]:
        disposition = "catalog_identity_incomplete"
    elif not plausible:
        disposition = "no_date_body_power_compatible_candidate"
    elif not enough:
        disposition = "candidate_requires_market_or_trim_confirmation"
    else:
        disposition = "supported_european_approval_family"
    # An exact name or corroborated body/type is a stronger identity input than
    # retaining every divergent sales trim. Multiple compatible records remain.
    agreement = values_invariant(supported, records)
    result = {
        "name": car["name"], "inputs": identity, "disposition": disposition,
        "all_name_prefix_candidate_ids": list(candidates),
        "plausible_candidate_ids": plausible,
        "trim_supported_candidate_ids": supported,
        "trim_supported_invariance": agreement,
    }
    if not enough:
        return result, {}
    proposal = {}
    claim_candidates = {}
    for field in DIMENSIONS:
        if field in profile or field in profile.get("estimated", {}):
            continue
        independent_keys = [key for key in identity_qualified
                            if not set(candidates[key]["existing_geometry_conflicts"]) - {field}]
        observed = values_invariant(independent_keys, records).get(field, {})
        if observed.get("invariant_single_value"):
            proposal[field] = observed["raw_approval_pairs"][0][0] / 1000
            claim_candidates[field] = independent_keys
    result["field_independent_candidate_ids"] = claim_candidates
    return result, proposal


def same_approval_identity(workbook, official):
    text_fields = ("chTypeApprovalNumber", "makeName", "commercialName", "type", "variant",
                   "version", "vehicleCategoryCode", "typeApprovalNumber")
    number_fields = ("versionNo", "chVehicleBodyFormCode", "maximumNetPower")
    date_fields = ("dateOfApproval", "dateOfApprovalExpiry", "cancelationDate", "dateOfLastChange")
    return (
        all(str(workbook.get(key) or "").strip() == str(official.get(key) or "").strip() for key in text_fields)
        and all(workbook.get(key) == (number(official[key]) if official.get(key) is not None else None)
                for key in number_fields)
        and all(iso_date(workbook.get(key)) == iso_date(official.get(key)) for key in date_fields)
    )


def corroborate(proposals, roster, records, cache, refresh=False):
    """Verify every proposed field against its exact official approval version."""
    record_keys = {key for asset_id in proposals
                   for keys in roster[asset_id]["field_independent_candidate_ids"].values()
                   for key in keys}
    official, receipts = fetch_approvals(cache, {key.split(":")[0] for key in record_keys},
                                         refresh=refresh)
    overlay = {}
    for asset_id, fields in proposals.items():
        claim_candidates = roster[asset_id]["field_independent_candidate_ids"]
        approvals = sorted({key.split(":")[0] for keys in claim_candidates.values() for key in keys})
        urls = [receipts[approval]["url"] for approval in approvals]
        for field, value in fields.items():
            low, high = DIMENSIONS[field]
            for key in claim_candidates[field]:
                row = official[key]
                workbook = records[key]
                if not same_approval_identity(workbook, row):
                    raise ValueError(f"Workbook and direct record identify different approvals for {key}")
                observed = row[low]
                expected = round(value * 1000)
                if not (observed == expected == workbook[low] and
                        row[high] in (None, expected)):
                    raise ValueError(f"Workbook and direct record differ for {key} {field}")
        overlay[asset_id] = {
            "source": "Swiss FEDRO type approval",
            "references": urls,
            "field_sources": {field: ", ".join(claim_candidates[field]) for field in fields},
            **fields,
        }
    return overlay, receipts


def write_json(path, data, compact=False):
    path.write_text(json.dumps(data, indent=None if compact else 2, ensure_ascii=False) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path(".afk/research/bulk-registry/cache"))
    parser.add_argument("--evidence", type=Path, default=Path("evidence/vehicle-sources/registry/projection.json"))
    parser.add_argument("--accepted", type=Path, default=Path("evidence/vehicle-sources/registry/accepted.json"))
    parser.add_argument("--full-candidates", type=Path,
                        help="Also export the large candidate graph under an ignored path")
    parser.add_argument("--catalog", type=Path, default=Path("assets/cars/catalog.json"))
    parser.add_argument("--profiles", type=Path, default=Path("assets/vehicle_specs.json"))
    parser.add_argument("--refresh", action="store_true")
    parser.add_argument("--check", action="store_true", help="Require outputs to match the current inputs")
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    workbook, origin = fetch_astra(args.cache, args.refresh)
    records, by_prefix, makes, counters = load_records(workbook)
    catalog, profiles = [path.read_bytes() for path in (args.catalog, args.profiles)]
    catalog_hash, profile_hash = [hashlib.sha256(data).hexdigest() for data in (catalog, profiles)]
    assets, source_profiles = json.loads(catalog)["cars"], json.loads(profiles)
    roster, proposal_by_id, matched = {}, {}, set()
    for asset in assets:
        asset_id = asset["id"]
        row, proposal = evaluate_car(asset, source_profiles.get(asset_id, {}), records, by_prefix, makes)
        roster[asset_id] = row
        matched.update(row["all_name_prefix_candidate_ids"])
        counters[row["disposition"]] += 1
        if row["all_name_prefix_candidate_ids"]:
            counters["catalog_ids_with_any_name_candidate"] += 1
        if proposal:
            proposal_by_id[asset_id] = proposal

    overlay, receipts = corroborate(proposal_by_id, roster, records, args.cache, args.refresh)
    common = {
        "source": origin, "catalog_sha256": catalog_hash, "referenced_profiles_sha256": profile_hash,
        "catalog_ids": len(roster), "counts": counters, "distinct_matched_approval_records": len(matched),
        "direct_approval_receipts": receipts, "proposed_ids": len(overlay),
    }
    approved = {key: roster[key] for key in overlay}
    projection = {
        **common,
        "qualified_european_approval_families": {
            key: {
                "name": row["name"],
                "approval_keys": row["trim_supported_candidate_ids"],
                "invariant_dimensions": {
                    field: definition["raw_approval_pairs"][0][0] / 1000
                    for field, definition in row["trim_supported_invariance"].items()
                    if field in DIMENSIONS and definition["invariant_single_value"]
                },
            }
            for key, row in roster.items()
            if row["disposition"] == "supported_european_approval_family"
        },
        "corroborated_geometry_additions": {
            key: {
                "name": row["name"], "existing_reference_urls": row["inputs"]["existing_reference_urls"],
                "field_independent_candidate_ids": row["field_independent_candidate_ids"],
                "approval_records": {candidate: records[candidate] for candidate in sorted({
                    key for keys in row["field_independent_candidate_ids"].values() for key in keys
                })},
                "geometry": {field: value for field, value in overlay[key].items() if field in DIMENSIONS},
            }
            for key, row in approved.items()
        },
    }
    if args.check:
        for path, calculated in ((args.accepted, overlay), (args.evidence, projection)):
            if json.loads(path.read_bytes()) != calculated:
                raise SystemExit(f"Registry projection differs from {path}")
    else:
        for path, calculated in ((args.accepted, overlay), (args.evidence, projection)):
            path.parent.mkdir(parents=True, exist_ok=True)
            write_json(path, calculated)
    if args.full_candidates:
        args.full_candidates.parent.mkdir(parents=True, exist_ok=True)
        write_json(args.full_candidates, {
            **common,
            "by_catalog_id": roster,
            "candidate_records_by_approval_key": {key: records[key] for key in sorted(matched)},
        }, compact=True)
    print(json.dumps(dict(counters), indent=2))
    print(f"catalog ids {len(roster)}, distinct candidate records {len(matched)}, overlay IDs {len(overlay)}")


if __name__ == "__main__":
    main()

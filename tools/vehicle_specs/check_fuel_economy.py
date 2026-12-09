#!/usr/bin/env python3
"""Verify or generate the FuelEconomy source artifacts and run the qualification controls."""

import argparse
import json
from dataclasses import replace
from pathlib import Path

import fuel_economy

EVIDENCE = fuel_economy.ROOT / "evidence/vehicle-sources/fuel-economy"


def qualification_checks(source_zip, catalog, runtime, profiles, donor, result, accepted):
    size, exact, prefix, families = fuel_economy.read_index(source_zip)
    checks = {}

    def check(name, assertion):
        if not assertion:
            raise AssertionError(name)
        checks[name] = "pass"

    integra = catalog["gran-turismo-4/gt4_acra0002"]
    integra_family = ("2001", "Acura", "Integra")
    check(
        "real Acura Integra Type R only retrieved by prefix",
        fuel_economy.prefix_families(integra, prefix) == {integra_family}
        and not exact.get(("2001", fuel_economy.names(integra), True)),
    )
    check(
        "missing catalog make",
        not fuel_economy.prefix_families({**integra, "name": "Integra Type R '01"}, prefix),
    )
    check(
        "token boundary after family",
        not fuel_economy.prefix_families({**integra, "name": "Acura Integrax Type R '01"}, prefix),
    )
    check(
        "bare family belongs only to exact route",
        not fuel_economy.prefix_families({**integra, "name": "Acura Integra '01"}, prefix),
    )
    check(
        "printed year conflicts",
        not fuel_economy.prefix_families({**integra, "name": "Acura Integra Type R '02"}, prefix),
    )
    check("absent catalog model year", not fuel_economy.prefix_families({**integra, "year": ""}, prefix))
    competing = ("2001", "Acura", "Integra Type")
    joint = {**prefix, ("2001", ("acura", "integra", "type")): {competing}}
    check(
        "competing prefix families retained for abstention",
        fuel_economy.prefix_families(integra, joint) == {integra_family, competing},
    )
    check(
        "race class rejected",
        not fuel_economy.road_profile({**integra, "class": "racecar"}, "US 2001 Acura Integra Type R"),
    )
    check(
        "concept suffix rejected",
        not fuel_economy.road_profile(
            {**integra, "name": "Acura Integra Concept"}, "US 2001 Acura Integra"
        ),
    )
    check(
        "competition qualifier rejected",
        not fuel_economy.road_profile(
            {**integra, "name": "Acura Integra Type R LM Edition"}, "US 2001 Acura Integra"
        ),
    )
    check(
        "competing region in title rejected",
        not fuel_economy.road_profile(
            {**integra, "name": "Acura Integra Type R (J)"}, "US 2001 Acura Integra"
        ),
    )
    check(
        "competing region in assignment rejected",
        not fuel_economy.road_profile(integra, "US specification plus Japanese launch"),
    )
    check(
        "US mention in commentary is insufficient",
        fuel_economy.us_reference(
            {"variant": "Also shown in a US brochure", "references": ["https://example.org/x"]}
        )
        is None,
    )
    check(
        "only importer source is circular",
        fuel_economy.us_reference({"variant": "US 2001 Integra", "references": [fuel_economy.DATA_URL]})
        is None,
    )

    gt = ("2005", "Ford", "GT")
    gt_id = "gran-turismo-4/gt4_ford0006"
    doc = {"references": profiles[gt_id]["references"]}
    records = families[gt]
    market = profiles[gt_id]["variant"]
    run = runtime[gt_id]

    def qualify(records, row=doc, prior=None, current=run):
        return fuel_economy.qualified_fields(
            gt, records, row, prior or {}, current, market, "exact_label"
        )

    control = qualify(records)
    check(
        "real Ford GT positive if authored fields are absent",
        control.get("gear_count") == 6 and control.get("front_drive_fraction") == 0,
    )
    check(
        "Ford GT verifies all configurations",
        control["field_sources"]["gear_count"]["vehicle_ids"] == sorted(r.id for r in records),
    )
    check(
        "authored positive Ford GT fields are preserved",
        not qualify(records, profiles[gt_id], donor[gt_id]),
    )
    check(
        "estimated values preserved",
        not qualify(records, {**doc, "estimated": {"gear_count": 5, "front_drive_fraction": 1.0}}),
    )
    check("donor gear count conflict", "gear_count" not in qualify(records, prior={"gear_count": 5}))
    check("donor ratios conflict", "gear_count" not in qualify(records, prior={"gears": [1.0] * 5}))
    check(
        "effective runtime count conflict",
        "gear_count" not in qualify(records, current={**run, "gear_count": 5}),
    )
    check(
        "effective runtime ratios conflict",
        "gear_count" not in qualify(records, current={**run, "gears": [1.0] * 5}),
    )
    check(
        "active electric runtime rejected",
        "gear_count" not in qualify(records, current={**run, "electric_drive": True}),
    )
    check(
        "active variable runtime rejected",
        "gear_count" not in qualify(records, current={**run, "cvt": {"min_ratio": 1}}),
    )
    check(
        "mixed axle family rejected",
        "front_drive_fraction"
        not in qualify(records + [replace(records[0], id=1, drive="Front-Wheel Drive")]),
    )
    check(
        "unknown axle family rejected",
        "front_drive_fraction" not in qualify(records + [replace(records[0], id=1, drive="")]),
    )
    for label, changes in {
        "mixed stepped count": {"transmission": "Automatic 5-spd"},
        "labeled CVT with simulated steps": {"transmission": "Automatic (AV-S6)"},
        "explicit CVT descriptor": {"transmission_descriptor": "CVT"},
        "variable gear ratios": {"transmission": "Automatic (variable gear ratios)"},
        "electric stepped-looking record": {"fuel_type": "Electricity"},
        "hydrogen stepped-looking record": {"fuel_type": "Hydrogen"},
        "missing transmission": {"transmission": ""},
        "ambiguous doubled gears": {"transmission": "Manual 4-spd Doubled"},
        "unknown code": {"transmission": "Automatic (H6)"},
        "zero count": {"transmission": "Manual 0-spd"},
    }.items():
        check(label, "gear_count" not in qualify(records + [replace(records[0], id=1, **changes)]))
    check(
        "too many gears for runtime",
        not qualify(
            [replace(records[0], transmission="Automatic 10-spd")],
            current={**run, "gear_count": 10, "gears": [1.0] * 10},
        ).get("gear_count"),
    )
    check(
        "automated manual is physical stepped",
        replace(records[0], transmission="Automatic (AM-S6)").gears() == 6,
    )
    check(
        "computer-controlled lockup does not negate a stepped code",
        replace(records[0], transmission="Automatic (S6)", transmission_descriptor="2MODE CLKUP").gears()
        == 6,
    )
    check("all federal baseModel rows included", len(families[("2009", "Mitsubishi", "Eclipse")]) == 8)
    check("families read from checksum-pinned release", size == 50744)

    expected = {
        "gran-turismo-4/gt4_lotu0014": 0.0,
        "midnight-club-los-angeles/mcla_vpd_cad_xlrv_08": 0.0,
        "midnight-club-los-angeles/mcla_vpd_mbz_cl65amg_08": 0.0,
        "midnight-club-los-angeles/mcla_vpd_mit_eclipse_09": 1.0,
    }
    check(
        "regenerates accepted source data",
        {ident: row["front_drive_fraction"] for ident, row in accepted.items()} == expected,
    )
    check(
        "exact route production count",
        result["accepted_fields_by_method"]
        == {
            "exact_label": {"front_drive_fraction": 4},
        },
    )
    check(
        "secondary route finds five new hypotheses",
        result["retrieval"]["stock US prefix-only candidates"] == 5,
    )
    check(
        "secondary route promotes no authored fields",
        "family_prefix" not in result["accepted_ids_by_method"],
    )
    return {"cases": len(checks), "results": checks}


def render_artifacts(source_zip, runtime_json):
    catalog, runtime, profiles, donor = fuel_economy.load_inputs(runtime_json)
    result, accepted = fuel_economy.crosscheck(catalog, runtime, profiles, donor, source_zip)
    checks = qualification_checks(
        source_zip,
        {car["id"]: car for car in catalog},
        runtime,
        profiles,
        donor,
        result,
        accepted,
    )
    comparison = {key: value for key, value in result.items() if key != "comparisons"}
    comparison["qualified_identity_candidates"] = [
        row for row in result["comparisons"] if row["match_method"] is not None
    ]
    return {
        "accepted.json": json.dumps(accepted, indent=2, sort_keys=True) + "\n",
        "method-comparison.json": json.dumps(comparison, indent=2) + "\n",
        "qualification-checks.json": json.dumps(checks, indent=2) + "\n",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_zip", type=Path, help="checksum-pinned FuelEconomy.gov vehicles.csv.zip")
    parser.add_argument("runtime_json", type=Path, help="JSON from the Rust vehicle_inputs example")
    parser.add_argument("--output-dir", type=Path, default=EVIDENCE)
    parser.add_argument(
        "--write", action="store_true", help="regenerate the three artifacts instead of checking them"
    )
    args = parser.parse_args()

    artifacts = render_artifacts(args.source_zip, args.runtime_json)
    if args.write:
        args.output_dir.mkdir(parents=True, exist_ok=True)
        for name, content in artifacts.items():
            (args.output_dir / name).write_bytes(content.encode("utf-8"))
        print("Regenerated accepted fields, method comparison, and 45 qualification results.")
        return

    different = []
    for name, content in artifacts.items():
        path = args.output_dir / name
        if not path.is_file() or path.read_bytes() != content.encode("utf-8"):
            different.append(name)
    if different:
        raise SystemExit(f"FuelEconomy evidence differs: {', '.join(different)}")
    print("Verified all three FuelEconomy evidence files and 45 qualification controls.")


if __name__ == "__main__":
    main()

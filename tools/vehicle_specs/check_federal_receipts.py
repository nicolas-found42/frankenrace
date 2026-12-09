#!/usr/bin/env python3
"""Replay US adapter field values and row locators against the offline source projections."""
from decimal import Decimal
from pathlib import Path

from compile_profiles import read
from epa.ingest import rated_hp_column

EVIDENCE = Path(__file__).resolve().parents[2] / "evidence/vehicle-sources"


def epa(approved, decisions):
    selected = {}
    for ident, row in decisions.items():
        fields = {key for key, value in row.get("stock_field_assessment", {}).items()
                  if value["status"] == "candidate"}
        if row["status"] == "candidate":
            fields.add("road_load")
        if fields:
            selected[ident] = fields
    if selected != {ident: set(record["field_sources"]) for ident, record in approved.items()}:
        raise ValueError("EPA decisions and accepted vehicle fields differ")
    for ident, record in approved.items():
        rows = decisions[ident]["strict_rows"]
        locations = [r["locator"] for r in rows]
        if not locations or len(locations) != len(set(locations)):
            raise ValueError(f"{ident}: EPA test records are empty or duplicated")
        locators = "; ".join(locations)
        for row in rows:
            if row["source"] not in record["references"]:
                raise ValueError(f"{ident}: EPA source differs")
            if "road_load" in selected[ident]:
                # F[lbf] = A + B*v[mph] + C*v[mph]^2. Convert each term to N at v in m/s.
                coefficients = [float(Decimal(c) * Decimal("4.4482216152605") / Decimal("0.44704")**i)
                                for i, c in enumerate(row["target_original_abc"])]
                if coefficients != record["road_load"] or locators != record["field_sources"]["road_load"]:
                    raise ValueError(f"{ident}: EPA target coefficients or row locators differ")
            if "power_kw" in selected[ident]:
                # A mechanical horsepower is 550 foot-pounds-force per second.
                hp = row["rated_hp"]
                watts = Decimal(hp) * 550 * Decimal("0.3048") * Decimal("4.4482216152605")
                column = rated_hp_column(row["rated_hp_schema"])
                locator = f"{column}, {hp} mechanical hp; {locators}"
                if float(watts / 1000) != record["power_kw"] or locator != record["field_sources"]["power_kw"]:
                    raise ValueError(f"{ident}: EPA rated horsepower or row locators differ")
            if "front_drive_fraction" in selected[ident]:
                fraction = {"F": 1.0, "R": 0.0}.get(row["drive"])
                locator = f"DRV_SYS_CD, {row['drive']}; {locators}"
                if fraction != record["front_drive_fraction"] or locator != record["field_sources"]["front_drive_fraction"]:
                    raise ValueError(f"{ident}: EPA driven axle or row locators differ")


def fuel(approved, projection):
    candidates = {row["car_id"]: row for row in projection["qualified_identity_candidates"]}
    counts = projection["accepted_fields_by_method"]
    if (len(approved) != sum(projection["accepted_ids_by_method"].values())
            or sum(len(v["field_sources"]) for v in approved.values()) != sum(sum(c.values()) for c in counts.values())):
        raise ValueError("Fuel economy accepted ID or field count differs from the projection")
    for ident, record in approved.items():
        candidate = candidates[ident]
        rows = candidate["source_configurations"]
        ids = sorted(row["id"] for row in rows)
        if not ids or len(set(ids)) != len(ids) or ids != candidate["epa_ids"]:
            raise ValueError(f"{ident}: duplicate or missing federal configuration")
        for field, basis in record["field_sources"].items():
            if (basis["family"] != candidate["annual_us_family"] or basis["vehicle_ids"] != ids
                    or basis["release_sha256"] != projection["sha256"]
                    or basis["match_method"] != candidate["match_method"]):
                raise ValueError(f"{ident}: federal vehicle identifiers or source revision differ")
            if field == "front_drive_fraction":
                drive = {0.0: "Rear-Wheel Drive", 1.0: "Front-Wheel Drive"}.get(record[field])
                if drive is None or any(row["drive"] != drive for row in rows):
                    raise ValueError(f"{ident}: federal family does not agree on driven axle")
                column = "drive"
            elif field == "gear_count":
                if (candidate["unknown_or_nonstepped_configuration"]
                        or candidate["source_gear_counts"] != [record[field]]):
                    raise ValueError(f"{ident}: federal family differs in transmission")
                column = "trany"
            else:
                raise ValueError(f"{ident}: unsupported federal field {field}")
            if (basis["source_column"] != column
                    or basis["configuration_values"] != {str(row["id"]): row[column] for row in rows}):
                raise ValueError(f"{ident}: original federal configuration columns differ")


if __name__ == "__main__":
    epa(read(EVIDENCE / "epa/accepted.json"), read(EVIDENCE / "epa/qa.json")["decisions"])
    fuel(read(EVIDENCE / "fuel-economy/accepted.json"), read(EVIDENCE / "fuel-economy/method-comparison.json"))
    print("Federal field values and row locators reproduced from the retained projections")

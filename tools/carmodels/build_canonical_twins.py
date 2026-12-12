#!/usr/bin/env python3
"""Build assets/cars/canonical_twins.json from audited Jev-verified exact-twin verdicts."""

import argparse
import json
import pathlib
import re
from collections import defaultdict
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
CATALOG_PATH = ROOT / "assets/cars/catalog.json"
GT_STOCK_PATH = ROOT / "assets/gt_stock.json"
ADD_STOCK_PATH = ROOT / "assets/additional_stock.json"
MC3_DT_PATH = ROOT / "assets/mc3_drivetrain.json"
MESH_GEOM_PATH = ROOT / "assets/cars/mesh_geometry.json"
VERDICTS_PATH = ROOT / "evidence/canonical-twins/jev_verdicts.json"
OUT_PATH = ROOT / "assets/cars/canonical_twins.json"

AUTHORITY_RANK = {
    "gran-turismo-4": 0,
    "gran-turismo": 1,
    "midnight-club-los-angeles": 2,
    "ford-racing-2": 3,
    "midnight-club-3-remix": 4,
}

# Visual fidelity authority for 3D geometry/material donor substitution (Pass 4):
# prefer MCLA (~105k tris) -> GT4 (~7.4k tris + emblems) -> MC3 (~8k tris) -> FR2 -> GT1 (~530 tris).
VISUAL_AUTHORITY_RANK = {
    "midnight-club-los-angeles": 0,
    "gran-turismo-4": 1,
    "midnight-club-3-remix": 2,
    "ford-racing-2": 3,
    "gran-turismo": 4,
}

OPEN_TOP = re.compile(r"\b(roadster|convertible|spyder|spider|cabriolet|targa|drophead)\b", re.I)
SPECIAL_LIVERY_RE = re.compile(
    r"\b(racer|rally|wrc|lm|gt\d|jgtc|touring|anniversary|spoon|mugen|mine'?s|toms|castrol|pennzoil|calsonic|xanavi|takata|arta|raybrig|mobil)\b",
    re.I,
)


def has_special_livery(car_id: str, name: str) -> bool:
    """Return True if the vehicle carries a race or special-edition livery."""
    return bool(SPECIAL_LIVERY_RE.search(name)) or car_id.endswith("_r")


def merged_dt(cid: str, gt: dict, add: dict, mcdt: dict) -> str:
    for d in (gt, add, mcdt):
        val = d.get(cid, {}).get("front_drive_fraction")
        if val is not None:
            return "FWD" if val >= 0.85 else ("RWD" if val <= 0.15 else "AWD")
    return "?"


def chassis_tag(name: str, make_hint: str) -> str | None:
    lo = re.sub(r"\br3([234])([a-z])", r"r3\1 \2", name.lower())
    if "golf" in lo or "golfr32" in lo or make_hint.startswith("vw"):
        if "iv" in lo or "'03" in lo or "'04" in lo:
            return "golf_mk4"
        if "v" in lo or "'07" in lo or "'08" in lo:
            return "golf_mk5"
    m = re.search(r"\b(r32|r33|r34|s13|s14|s15|c2|c3|c4|c5|fc|fd|gc|gf)\b", lo)
    return m.group(1) if m else None


def resolve_canonical_wheelbase(cid: str, gt: dict, add: dict, mg: dict) -> float:
    for d in (gt, add):
        wb = d.get(cid, {}).get("wheelbase_m")
        if wb is not None and wb > 0.3:
            return round(float(wb), 6)
    wb3d = mg.get(cid, {}).get("wheelbase_3d_m")
    if wb3d is not None and wb3d > 0.3:
        return round(float(wb3d), 6)
    raise ValueError(f"Missing finite wheelbase for canonical vehicle {cid}")


def build_manifest() -> dict[str, Any]:
    cat_list = json.loads(CATALOG_PATH.read_text())["cars"]
    by_id = {c["id"]: c for c in cat_list}
    gt = json.loads(GT_STOCK_PATH.read_text())
    add = json.loads(ADD_STOCK_PATH.read_text())
    mcdt = json.loads(MC3_DT_PATH.read_text())
    mg = json.loads(MESH_GEOM_PATH.read_text())
    verdicts = json.loads(VERDICTS_PATH.read_text())["records"]

    # Deterministic veto validation + edge collection
    links: list[tuple[str, str, dict[str, Any]]] = []
    for rec in verdicts:
        if rec.get("audited_classification") != "exact_twin":
            continue
        low_id, hi_id = rec["id"].split("=>")
        c_low, c_hi = by_id[low_id], by_id[hi_id]
        if AUTHORITY_RANK[c_low["game"]] <= AUTHORITY_RANK[c_hi["game"]]:
            raise ValueError(f"Authority inversion in twin pair: {low_id} => {hi_id}")
        if bool(OPEN_TOP.search(c_low["name"])) != bool(OPEN_TOP.search(c_hi["name"])):
            raise ValueError(f"Open-top/fixed-roof mismatch in twin pair: {low_id} => {hi_id}")
        dt_l = merged_dt(low_id, gt, add, mcdt)
        dt_h = merged_dt(hi_id, gt, add, mcdt)
        if dt_l != "?" and dt_h != "?" and dt_l != dt_h:
            raise ValueError(f"Drivetrain mismatch ({dt_l} vs {dt_h}) in twin pair: {low_id} => {hi_id}")
        ch_l = chassis_tag(c_low["name"], low_id)
        ch_h = chassis_tag(c_hi["name"], hi_id)
        if ch_l and ch_h and ch_l != ch_h:
            raise ValueError(f"Chassis generation mismatch ({ch_l} vs {ch_h}) in twin pair: {low_id} => {hi_id}")
        links.append((low_id, hi_id, rec))

    # Disjoint union resolving transitive chains onto single highest-authority canonical ID
    parent: dict[str, str] = {}
    meta_by_member: dict[str, dict[str, Any]] = {}
    for low_id, hi_id, rec in links:
        if low_id in parent:
            raise ValueError(f"Duplicate lower twin mapping for {low_id}")
        parent[low_id] = hi_id
        meta_by_member[low_id] = rec

    def find_root(cid: str) -> str:
        cur = cid
        seen = set()
        while cur in parent:
            if cur in seen:
                raise ValueError(f"Cycle in canonical_twins at {cur}")
            seen.add(cur)
            cur = parent[cur]
        return cur

    groups: dict[str, list[str]] = defaultdict(list)
    all_nodes = set(parent.keys()) | set(parent.values())
    for nid in sorted(all_nodes):
        root = find_root(nid)
        groups[root].append(nid)

    families = []
    member_map: dict[str, str] = {}
    visual_upgrade_count = 0
    for idx, (canon_id, member_ids) in enumerate(sorted(groups.items()), 1):
        c_canon = by_id[canon_id]
        wb = resolve_canonical_wheelbase(canon_id, gt, add, mg)
        # Disallow merging two GT4 vehicles under one family
        gt4_count = sum(1 for m in member_ids if by_id[m]["game"] == "gran-turismo-4")
        if gt4_count > 1:
            raise ValueError(f"Multiple GT4 vehicles merged into one family at {canon_id}: {member_ids}")
        vis_id = min(member_ids, key=lambda m: (VISUAL_AUTHORITY_RANK[by_id[m]["game"]], m))
        c_vis = by_id[vis_id]
        vis_special = has_special_livery(vis_id, c_vis["name"])
        members_out = []
        # Deterministic ordering: canonical member first, then sorted lower-authority members
        ordered_members = [canon_id] + sorted(m for m in member_ids if m != canon_id)
        for mid in ordered_members:
            mc = by_id[mid]
            rec = meta_by_member.get(mid)
            if mid != canon_id:
                member_map[mid] = canon_id
            compatible = has_special_livery(mid, mc["name"]) == vis_special
            use_vis_donor = compatible and (VISUAL_AUTHORITY_RANK[mc["game"]] > VISUAL_AUTHORITY_RANK[c_vis["game"]])
            donor_id = vis_id if use_vis_donor else mid
            if use_vis_donor:
                visual_upgrade_count += 1
            members_out.append({
                "car_id": mid,
                "game": mc["game"],
                "name": mc["name"],
                "is_canonical": mid == canon_id,
                "livery_compatible": compatible,
                "visual_donor_id": donor_id,
                "verification": (
                    "canonical_authority"
                    if mid == canon_id
                    else rec.get("audit_note") or f"jev:{rec.get('decision')}(p={rec.get('top_probability', 1.0):.2f})"
                ),
            })
        families.append({
            "family_id": f"twin_{idx:03d}_{c_canon['code'].lower()}",
            "canonical_id": canon_id,
            "canonical_game": c_canon["game"],
            "canonical_name": c_canon["name"],
            "canonical_wheelbase_m": wb,
            "visual_canonical_id": vis_id,
            "visual_canonical_game": c_vis["game"],
            "visual_canonical_name": c_vis["name"],
            "members": members_out,
        })

    return {
        "schema_version": 1,
        "authority_order": ["gran-turismo-4", "gran-turismo", "midnight-club-los-angeles", "ford-racing-2", "midnight-club-3-remix"],
        "visual_authority_order": ["midnight-club-los-angeles", "gran-turismo-4", "midnight-club-3-remix", "ford-racing-2", "gran-turismo"],
        "family_count": len(families),
        "non_canonical_member_count": len(member_map),
        "visual_donor_upgrade_count": visual_upgrade_count,
        "families": families,
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--output", type=pathlib.Path, default=OUT_PATH)
    args = ap.parse_args()
    manifest = build_manifest()
    args.output.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"Built {manifest['family_count']} canonical twin families ({manifest['non_canonical_member_count']} merged members) -> {args.output}")


if __name__ == "__main__":
    main()

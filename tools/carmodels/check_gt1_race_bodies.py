#!/usr/bin/env python3
"""Replay original US Rev 1 GTMAIN body and equipment routines from an owned disc."""

import argparse
import hashlib
import importlib.util
import json
import statistics
import struct
import sys
from collections import defaultdict
from pathlib import Path

from gt1_overhang import restored_body
from gt1_race_body import (
    CARINF_SHA256,
    FIELDS,
    SYSTEM_SHA256,
    body_fields,
    checked,
    equipped_rows,
    read_tables,
    selected_body,
    unique_field_values,
    verify,
    word,
)

ROOT = Path(__file__).resolve().parents[2]
DISC_SHA256 = "e1ba7def96b7f213637fa82658b53c34a3a5f6c54df7d7e5ab9c3f53a2d41f03"
UNPACKER_SHA256 = "b820d5f4c2b8d23649e22fd5764ba21c7bfa71fd7395e3c4a779c570dd39394d"
PACKED_MAIN_SHA256 = "3fd17ae24e23b9c939d15951d6dafe254fa6611488327c128dfe4637f83d36f8"
MAIN_SHA256 = "0d7e00755c0d9234113607daf39ced3728ffe42d4e1984e32eb664f4542f48fd"
PACKED_MENU_SHA256 = "dd1b0e6e8b203f989b34a8d661e78b81c973f41ef04cc44a47711e02f73c0959"
MENU_SHA256 = "fbe8308992c9dfedf32cf78a6e36e37f05649d85370812b72c05281695961764"
PACKED_CARINF_SHA256 = (
    "0f98c1c75391adb064eceae901065bc38dcea9985fc62b3a0bc4a6ed9ce25f22"
)
CAR_DAT_SHA256 = "674f872d6a71a6e0d1d0fea08918970db2d903f2e25de80d4e0ded7c1ef83792"
RESOLVE_MODEL = 0x8001E6D4
BUILD_SPEC = 0x8006BAB4
DATABASE = 0x80100000
SYSTEM = 0x80180000
OUTPUT = 0x80190000
SELECTION = 0x80191000
STOP = 0x801F0000
# Independent period gameplay observations transcribed as displayed US pounds.
DISPLAY_MASS_LB = {
    "tstlr": 1459,
    "n-00r": 2460,
    "hinsr": 1785,
    "ademr": 1417,
    "adglr": 1417,
    "adlxr": 1342,
    "a-emr": 1210,
    "ld7cr": 2738,
    "ld7vr": 2976,
    "dvprr": 2134,
    "dvpgr": 2169,
    "ccrvr": 2156,
    "ccrcr": 2156,
    "ccamr": 2317,
    "vgr5r": 1565,
    "tceer": 2189,
}

LONGITUDINAL = {"front_extent_mm": 0x08, "rear_extent_mm": 0x0A, "wheelbase_mm": 0x10}
# Exact production body/grade references, one per family. They control
# geometry method agreement with the production cars.
OEM_WHEELBASE_MM = {"ccrcr": 2444, "n-00r": 2720, "tceer": 2535}


def hash_bytes(data, expected, label):
    verify(hashlib.sha256(data).hexdigest() == expected, f"Wrong {label} digest")


def original_inputs(args, *, include_menu=False, include_archive=False):
    sys.path.insert(0, str(args.carmodels / "tools"))
    from gt_archive import Disc, decompress, file_digest

    verify(file_digest(args.disc) == DISC_SHA256, "Expected GT1 US Rev 1 disc")
    checked(args.unpacker, UNPACKER_SHA256)
    spec = importlib.util.spec_from_file_location("gt1_unpacker", args.unpacker)
    loader = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loader)
    disc = Disc(args.disc)
    try:
        entries = {entry["path"]: entry for entry in disc.entries}
        packed_main = disc.read(entries["/GTMAIN.EXE;1"])
        packed_menu = disc.read(entries["/GTMENU.EXE;1"])
        packed_cars = disc.read(entries["/CARINF.DAT;1"])
        system = disc.read(entries["/SYSTEM.DAT;1"])
        car_dat = disc.read(entries["/CAR.DAT;1"])
    finally:
        disc.close()
    hash_bytes(packed_main, PACKED_MAIN_SHA256, "packed GTMAIN")
    base, image, entry = loader.unpack(packed_main)
    verify(base == entry == 0x80010000, "Unsupported GTMAIN load addresses")
    hash_bytes(image, MAIN_SHA256, "unpacked GTMAIN")
    hash_bytes(packed_menu, PACKED_MENU_SHA256, "packed GTMENU")
    menu_base, menu_image, menu_entry = loader.unpack(packed_menu)
    verify(menu_base == menu_entry == 0x80010000, "Unsupported GTMENU load addresses")
    hash_bytes(menu_image, MENU_SHA256, "unpacked GTMENU")
    verify(
        struct.unpack_from("<I", menu_image, 0x80014CFC - menu_base)[0] == 0xA6020022
        and struct.unpack_from("<I", menu_image, 0x80014D0C - menu_base)[0]
        == 0xA6000018,
        "GTMENU racing installation and lightweight clearing instructions differ",
    )
    hash_bytes(packed_cars, PACKED_CARINF_SHA256, "compressed CARINF")
    database = decompress(packed_cars)
    hash_bytes(database, CARINF_SHA256, "decoded CARINF")
    hash_bytes(system, SYSTEM_SHA256, "SYSTEM directory")
    hash_bytes(car_dat, CAR_DAT_SHA256, "CAR archive")
    inputs = (image, database, system)
    if include_menu:
        inputs += (menu_image,)
    if include_archive:
        inputs += (car_dat,)
    return inputs


class Original:
    def __init__(self, image, database, system):
        from unicorn import UC_ARCH_MIPS, UC_MODE_LITTLE_ENDIAN, UC_MODE_MIPS32, Uc

        self.cpu = Uc(UC_ARCH_MIPS, UC_MODE_MIPS32 | UC_MODE_LITTLE_ENDIAN)
        self.cpu.mem_map(0, 0x200000)
        self.write(0x80010000, image)
        self.write(DATABASE, database)
        self.write(SYSTEM, system)
        # Retail SYSTEM loader fixes up these entries in the GTMAIN globals.
        self.write(0x800C0C44, struct.pack("<I", SYSTEM + 0xB7C))
        self.write(0x800C0C2E, system[14:16])

    def write(self, address, data):
        self.cpu.mem_write(address & 0x1FFFFFFF, bytes(data))

    def read(self, address, length):
        return bytes(self.cpu.mem_read(address & 0x1FFFFFFF, length))

    def call(self, entry, a0, a1=0, a2=0, a3=0, *, instruction_budget=35000):
        from unicorn import mips_const as mips

        self.cpu.reg_write(mips.UC_MIPS_REG_A0, a0)
        self.cpu.reg_write(mips.UC_MIPS_REG_A1, a1)
        self.cpu.reg_write(mips.UC_MIPS_REG_A2, a2)
        self.cpu.reg_write(mips.UC_MIPS_REG_A3, a3)
        self.cpu.reg_write(mips.UC_MIPS_REG_RA, STOP)
        self.cpu.reg_write(mips.UC_MIPS_REG_SP, 0x801FFF00)
        self.cpu.emu_start(entry, STOP, count=instruction_budget)
        verify(
            self.cpu.reg_read(mips.UC_MIPS_REG_PC) == STOP,
            f"Routine {entry:#x} timed out",
        )
        return self.cpu.reg_read(mips.UC_MIPS_REG_V0)

    def configured_spec(self, equipment):
        self.write(0x800BB7C0, equipment[:96])
        self.write(SELECTION, equipment[:96])
        self.write(OUTPUT, bytes(386))
        self.call(RESOLVE_MODEL, 0, DATABASE)
        ordinal = word(self.read(0x800B63F4, 2), 0)
        self.call(BUILD_SPEC, OUTPUT, SELECTION, DATABASE)
        return ordinal, self.read(OUTPUT, 386)

    def configuration(self, equipment):
        ordinal, result = self.configured_spec(equipment)
        return ordinal, {
            field: word(result, offset)
            for field, offset in (FIELDS | LONGITUDINAL).items()
        }


def verify_asset(stock, catalog, candidates, specs):
    for row in specs:
        code = row[:5].decode("ascii")
        verify(
            stock[catalog[code]]["front_track_m"] == word(row, 0x14) / 1000,
            f"Direct SPEC front track differs for {code}",
        )

    for code, setups in candidates.items():
        row = stock[catalog[code]]
        native = unique_field_values(setups)
        expected = {
            "mass_kg": native["mass_kg"],
            "width_m": native["width_mm"] / 1000,
            "front_track_m": native["front_tread_mm"] / 1000,
            "rear_track_m": native["rear_tread_mm"] / 1000,
        }
        verify(
            all(row.get(field) == value for field, value in expected.items()),
            f"GT1 donor asset differs for {code}",
        )


RACE_CHASSIS_FIELDS = ("mass_kg", "width_m", "front_track_m", "rear_track_m")


def chassis_projection(stock, direct, configured, unresolved):
    cohorts = [set(direct), set(configured), set(unresolved)]
    verify(
        tuple(map(len, cohorts)) == (178, 159, 2)
        and len(set.union(*cohorts)) == sum(map(len, cohorts)),
        "Unexpected chassis projection cohorts",
    )
    published = {car_id for car_id in stock if car_id.startswith("gran-turismo/")}
    verify(published == set.union(*cohorts), "Unexpected GT1 identities in stock asset")
    projection = {
        car_id: {"front_track_m": stock[car_id]["front_track_m"]} for car_id in direct
    }
    for car_id in configured:
        projection[car_id] = {
            field: stock[car_id][field]
            for field in (*RACE_CHASSIS_FIELDS, "wheelbase_m")
        }
    for car_id in unresolved:
        row = stock[car_id]
        verify(
            not any(field in row for field in RACE_CHASSIS_FIELDS),
            f"Unresolved GT1 alias gained configured chassis fields: {car_id}",
        )
        projection[car_id] = {"wheelbase_m": row["wheelbase_m"]}
    return projection


def chassis_sha256(projection):
    return hashlib.sha256(
        json.dumps(projection, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def chassis_catalog_projection(catalog, configured):
    configured = set(configured)
    return {
        car["id"]: (
            {"code": car["code"], "render_length_m": car["length_m"]}
            if car["id"] in configured
            else {"code": car["code"]}
        )
        for car in catalog
        if car["game"] == "gran-turismo"
    }


def verify_render_wheelbases(carmodels, car_dat, stock, catalog, codes):
    from gt_archive import archive_entries

    archived = archive_entries(car_dat)
    directory = carmodels / "games/gran-turismo/cars/simulation"
    for code in codes:
        anchors = []
        for period in ("day", "night"):
            body, local = restored_body(directory, code, period)
            original = archived[local["index"]]
            verify(
                body == original["data"]
                and local["stored_sha256"] == original["stored_sha256"],
                f"Sibling GT1 render payload differs from disc for {code} {period}",
            )
            verify(
                body.startswith(b"@(#)GT-CAR\0"),
                f"Unexpected GT1 CAR format for {code}",
            )
            anchors.append(struct.unpack_from("<16h", body, 16)[2::4])
        front, front_right, rear, rear_right = anchors[0]
        verify(
            anchors[0] == anchors[1] and front == front_right > rear == rear_right,
            f"Unexpected original GT1 axle coordinates for {code}",
        )
        verify(
            stock[catalog[code]]["wheelbase_m"] == round((front - rear) / 4096, 6),
            f"GT1 render wheelbase differs for {code}",
        )


def run(args):
    image, database, system, car_dat = original_inputs(args, include_archive=True)
    original = Original(image, database, system)
    metadata = args.carmodels / "games/gran-turismo/cars/_metadata"
    directory, specs, race_parts, equipment = read_tables(metadata)
    archive_codes = set(directory)
    base_codes = [row[:5].decode("ascii") for row in specs]
    full_catalog = json.loads(args.catalog.read_text())["cars"]
    catalog_rows = {
        row["code"].removeprefix("GT_SIMULATION__").lower().replace("_", "-"): row
        for row in full_catalog
        if row["game"] == "gran-turismo"
    }
    catalog = {code: row["id"] for code, row in catalog_rows.items()}
    target = catalog.keys() - set(base_codes)
    verify(len(target) == 161, "Unexpected GT1 missing direct SPEC count")
    observed = defaultdict(list)
    longitudinal = defaultdict(set)
    engines = defaultdict(set)
    cases = 0
    race_equipped = 0
    for origin, row in equipped_rows(equipment, race_parts):
        spec_id = word(row, 0) & 0xFFF
        part_id = word(row, 0x22)
        verify(
            0 < spec_id <= len(specs) and part_id <= len(race_parts),
            f"Invalid native replay row {origin}",
        )
        ordinal, configured = original.configuration(row)
        code = directory[ordinal]
        verify(
            code == selected_body(base_codes[spec_id - 1], part_id, archive_codes),
            f"Body ordinal differs for {origin}",
        )
        cases += 1
        if not part_id:
            continue
        race_equipped += origin[0] != "shop"
        part = race_parts[part_id - 1]
        base = specs[spec_id - 1]
        expected = body_fields(base, part) | {
            field: word(base, offset) for field, offset in LONGITUDINAL.items()
        }
        verify(
            word(row, 0x18) == 0 and configured == expected,
            f"Racing fields differ for {origin}",
        )
        if code in target:
            observed[code].append({field: configured[field] for field in FIELDS})
            longitudinal[code].add(
                (
                    configured["wheelbase_mm"],
                    (configured["front_extent_mm"], configured["rear_extent_mm"]),
                    word(base, 0x194),
                )
            )
            # Torque-curve-changing installed part slots. Engine output itself
            # is intentionally outside this chassis replay.
            engines[code].add(
                tuple(
                    word(row, offset) for offset in (4, 12, 14, 16, 22, 26, 28, 30, 44)
                )
            )
    unresolved = target - observed.keys()
    verify(
        cases == 961 and race_equipped == 80 and len(observed) == 159,
        "Unexpected GT1 replay coverage",
    )
    verify(unresolved == {"a-odn", "c-67n"}, "Unexpected unresolved GT1 body IDs")
    verify(
        all(
            len(unique_field_values(rows)) == len(FIELDS) for rows in observed.values()
        ),
        "GT1 chassis conflict",
    )
    primary_controls = {
        "dvpgr": (984, 1923, 1574, 1599),
        "tceer": (993, 1750, 1570, 1540),
    }
    for code, control in primary_controls.items():
        verify(
            tuple(unique_field_values(observed[code]).values()) == control,
            f"GT1 configuration control differs for {code}",
        )
    viper = bytearray(equipment[5][14])
    struct.pack_into("<H", viper, 0, word(viper, 0) | 0x3000)
    ordinal, painted = original.configuration(viper)
    verify(
        directory[ordinal] == "dvpgr" and painted["mass_kg"] == 984,
        "Viper paint nibble must preserve body and mass",
    )
    struct.pack_into("<H", viper, 0x18, 469)
    ordinal, stacked = original.configuration(viper)
    verify(
        directory[ordinal] == "dvpgr" and stacked["mass_kg"] == 767,
        "Synthetic Viper double-reduction negative control differs",
    )
    for code, observed_lb in DISPLAY_MASS_LB.items():
        mass_kg = unique_field_values(observed[code])["mass_kg"]
        verify(
            mass_kg * 220462 // 100000 == observed_lb,
            f"GT1 display mass differs for {code}",
        )
    stock = json.loads(args.assets.read_text())
    verify_asset(stock, catalog, observed, specs)
    verify_render_wheelbases(args.carmodels, car_dat, stock, catalog, sorted(target))
    chassis_cohorts = {
        "direct": sorted(catalog[code] for code in base_codes),
        "configured": sorted(catalog[code] for code in observed),
        "unresolved": sorted(catalog[code] for code in unresolved),
    }
    projection = chassis_projection(stock, **chassis_cohorts)
    longitudinal_comparison = {}
    for code, options in longitudinal.items():
        verify(len(options) == 1, f"Conflicting longitudinal values for {code}")
        ((wheelbase, extents, menu_length),) = options
        verify(
            extents == (2260, 2260), f"Unexpected original collision extents for {code}"
        )
        longitudinal_comparison[code] = {
            "native_wheelbase_mm": wheelbase,
            "render_wheelbase_mm": round(stock[catalog[code]]["wheelbase_m"] * 1000, 3),
            "base_menu_length_mm": menu_length,
            "render_length_mm": round(catalog_rows[code]["length_m"] * 1000),
        }
    wheelbase_errors = [
        abs(row["native_wheelbase_mm"] - row["render_wheelbase_mm"])
        for row in longitudinal_comparison.values()
    ]
    length_errors = [
        abs(row["base_menu_length_mm"] - row["render_length_mm"])
        for row in longitudinal_comparison.values()
    ]
    wheelbase_controls = {}
    for code, reference in OEM_WHEELBASE_MM.items():
        row = longitudinal_comparison[code]
        wheelbase_controls[code] = {
            "nominal_oem_mm": reference,
            "native_absolute_error_mm": abs(row["native_wheelbase_mm"] - reference),
            "render_absolute_error_mm": round(
                abs(row["render_wheelbase_mm"] - reference), 3
            ),
        }
    return {
        "disc_sha256": DISC_SHA256,
        "packed_gtmain_sha256": PACKED_MAIN_SHA256,
        "gtmain_memory_image_sha256": MAIN_SHA256,
        "packed_gtmenu_sha256": PACKED_MENU_SHA256,
        "gtmenu_memory_image_sha256": MENU_SHA256,
        "car_archive_sha256": CAR_DAT_SHA256,
        "decoded_carinf_sha256": CARINF_SHA256,
        "system_sha256": SYSTEM_SHA256,
        "source_recipes": {
            "shipped": 803,
            "shipped_with_racing_part": race_equipped,
            "shop": cases - 803,
        },
        "matched_body_only_catalog_ids": len(observed),
        "unresolved_body_codes": sorted(unresolved),
        "shipped_or_shop_multiple_engine_part_tuples": sorted(
            code for code, tuples in engines.items() if len(tuples) > 1
        ),
        "primary_racing_controls_kg_and_mm": {
            code: unique_field_values(observed[code]) for code in primary_controls
        },
        "synthetic_viper_stacked_mass_kg": stacked["mass_kg"],
        "longitudinal_checks": {
            "unique_in_all_matched_bodies": len(longitudinal_comparison),
            "native_vs_render_wheelbase_mae_mm": round(
                statistics.mean(wheelbase_errors), 4
            ),
            "native_vs_render_wheelbase_max_mm": round(max(wheelbase_errors), 3),
            "base_menu_vs_render_length_mae_mm": round(
                statistics.mean(length_errors), 4
            ),
            "collision_extents_mm": [2260, 2260],
            "road_family_wheelbase_controls": wheelbase_controls,
            "road_family_wheelbase_mae_mm": {
                method: round(
                    statistics.mean(
                        row[f"{method}_absolute_error_mm"]
                        for row in wheelbase_controls.values()
                    ),
                    3,
                )
                for method in ("native", "render")
            },
            "mechanical_and_render_controls": {
                code: longitudinal_comparison[code]
                for code in ("ccrcr", "ccrvr", "dvpgr", "n-00r", "tceer")
            },
        },
        "corroborating_display_controls_lb": DISPLAY_MASS_LB,
        "verified_render_wheelbases": len(target),
        "verified_original_render_payloads": 2 * len(target),
        "gt1_chassis_cohorts": chassis_cohorts,
        "gt1_chassis_fields_sha256": chassis_sha256(projection),
        "gt1_catalog_fields_sha256": chassis_sha256(
            chassis_catalog_projection(full_catalog, chassis_cohorts["configured"])
        ),
    }


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--disc", type=Path, required=True)
    cli.add_argument("--unpacker", type=Path, required=True)
    cli.add_argument("--carmodels", type=Path, default=ROOT.parent / "carmodels")
    cli.add_argument("--catalog", type=Path, default=ROOT / "assets/cars/catalog.json")
    cli.add_argument("--assets", type=Path, default=ROOT / "assets/gt_stock.json")
    print(json.dumps(run(cli.parse_args()), indent=2, sort_keys=True))

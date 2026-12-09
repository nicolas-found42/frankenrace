"""Recover invariant chassis fields for stock GT1 race-modification bodies.

The US Rev 1 GTMAIN executable implements these rules at 0x8001e6d4
(body selection) and 0x8006bab4 (full equipment construction).
"""

import hashlib
import struct
from collections import defaultdict

CARINF_SHA256 = "1b2b04070faced8e402053b2cc3fb98dff6aaf9230693132ffea803570c3f73a"
SYSTEM_SHA256 = "1af60e0df9d44ff890c2a82979f4b689228cc6128b45053685873b6c2c97223b"
FIELDS = {
    "mass_kg": 0x5A,
    "width_mm": 0x0C,
    "front_tread_mm": 0x14,
    "rear_tread_mm": 0x16,
}


def verify(condition, message):
    if not condition:
        raise ValueError(message)


def checked(path, expected):
    data = path.read_bytes()
    verify(
        hashlib.sha256(data).hexdigest() == expected,
        f"Incorrect GT1 source digest: {path}",
    )
    return data


def word(data, offset):
    return struct.unpack_from("<H", data, offset)[0]


def section(database, index, title, stride):
    start = struct.unpack_from("<I", database, 16 + index * 12)[0]
    verify(
        database[start : start + 12] == title.ljust(12, b"\x00"),
        f"Unexpected GT1 table {index}",
    )
    count, zero, size = struct.unpack_from("<HII", database, start + 14)
    end = start + 24 + count * stride
    verify(
        zero == 0 and size == stride and end <= len(database),
        f"Invalid GT1 table {index}",
    )
    return [
        database[offset : offset + stride] for offset in range(start + 24, end, stride)
    ]


def read_tables(metadata):
    database = checked(metadata / "CARINF.decoded.arc", CARINF_SHA256)
    system = checked(metadata / "SYSTEM.DAT", SYSTEM_SHA256)
    count = word(system, 14)
    directory = [
        system[offset : offset + 5].decode("ascii")
        for offset in range(0xB9C, 0xB9C + 6 * count, 6)
    ]
    verify(
        count == 344 and len(set(directory)) == count, "Unexpected GT1 model directory"
    )
    specs = section(database, 13, b"@(#)SPEC", 424)
    race_parts = section(database, 30, b"@(#)RACING", 32)
    equipment = [section(database, index, b"@(#)EQUIP", 108) for index in range(13)]
    verify(
        (len(specs), len(race_parts), sum(map(len, equipment))) == (178, 173, 803),
        "Unexpected GT1 US Rev 1 table counts",
    )
    return directory, specs, race_parts, equipment


def selected_body(base_code, racing_part_id, archive_codes):
    """Mirror the exact GTMAIN SYSTEM lookup, including missing-variant fallback."""
    race_code = base_code[:4] + "r"
    if racing_part_id and race_code in archive_codes:
        return race_code
    return base_code


def equipped_rows(equipment, race_parts):
    for section_id, rows in enumerate(equipment):
        for row_id, row in enumerate(rows, 1):
            yield (section_id, row_id), row

    stock = {word(row, 0) & 0xFFF: row for row in equipment[0]}
    verify(len(stock) == len(equipment[0]), "Ambiguous GT1 default equipment row")
    for part_id, part in enumerate(race_parts, 1):
        if part[16:20] != b"\x00" * 4:
            owner = word(part, 14)
            race_setup = bytearray(stock[owner])
            # The US shop clears installed lightweight and writes the one-based
            # racing part. The livery nibble does not affect the body lookup.
            struct.pack_into("<H", race_setup, 0x18, 0)
            struct.pack_into("<H", race_setup, 0x22, part_id)
            yield ("shop", part_id), bytes(race_setup)


def body_fields(base, part):
    """Apply the native RACING chassis commands to a base SPEC."""
    return {
        "mass_kg": word(base, FIELDS["mass_kg"]) * part[7] // 100,
        "width_mm": word(part, 4),
        "front_tread_mm": word(part, 0),
        "rear_tread_mm": word(part, 2),
    }


def unique_field_values(setups):
    """An archive may be shared by several separately configured entrants."""
    values = {field: {row[field] for row in setups} for field in FIELDS}
    return {
        field: next(iter(options))
        for field, options in values.items()
        if len(options) == 1 and next(iter(options)) > 0
    }


def race_body_candidates(directory, specs, race_parts, equipment):
    archive_codes = set(directory)
    direct_codes = [row[:5].decode("ascii") for row in specs]
    verify(len(set(direct_codes)) == len(specs), "Duplicate GT1 SPEC codes")
    direct_set = set(direct_codes)
    candidates = defaultdict(list)
    for origin, row in equipped_rows(equipment, race_parts):
        spec_id = word(row, 0) & 0xFFF
        part_id = word(row, 0x22)
        verify(
            0 < spec_id <= len(specs) and part_id <= len(race_parts),
            f"Invalid GT1 selection {origin}",
        )
        code = selected_body(direct_codes[spec_id - 1], part_id, archive_codes)
        if part_id and code not in direct_set:
            verify(
                word(row, 0x18) == 0,
                f"Stacked GT1 race and lightweight selection {origin}",
            )
            candidates[code].append(
                body_fields(specs[spec_id - 1], race_parts[part_id - 1])
            )
    return candidates


def read_race_bodies(metadata):
    return {
        code: unique_field_values(setups)
        for code, setups in race_body_candidates(*read_tables(metadata)).items()
    }


def default_reverse_ratios(directory, specs, default_equipment, gear_kits):
    """Expose reverse when the shipped equipment keeps the base gearbox."""
    archive = set(directory)
    results = {}
    seen = set()
    for equipment in default_equipment:
        spec_id = word(equipment, 0) & 0xFFF
        verify(
            0 < spec_id <= len(specs) and spec_id not in seen,
            "Invalid GT1 default SPEC",
        )
        seen.add(spec_id)
        base = specs[spec_id - 1]
        code = base[:5].decode("ascii")
        racing_id = word(equipment, 0x22)
        if code not in archive or selected_body(code, racing_id, archive) != code:
            continue
        gear_kit = word(equipment, 0x14)
        verify(gear_kit <= len(gear_kits), f"Invalid GT1 gearbox selection for {code}")
        if gear_kit:
            # Parts dispatch copies the seven forward slots and final drive
            # from TuneCar settings; the reverse slot precedes its destination.
            chosen_count = gear_kits[gear_kit - 1][0]
            chosen = struct.unpack_from("<8H", equipment, 0x2E)
            original = struct.unpack_from("<8H", base, 0x1A)
            if chosen_count != base[0x2A] or chosen != original:
                continue
        reverse = word(base, 0x18)
        if reverse > 0:
            results[code] = reverse / 1000
    return results


def read_default_reverse_ratios(metadata):
    directory, specs, _, equipment = read_tables(metadata)
    database = checked(metadata / "CARINF.decoded.arc", CARINF_SHA256)
    return default_reverse_ratios(
        directory, specs, equipment[0], section(database, 23, b"@(#)GEAR", 68)
    )

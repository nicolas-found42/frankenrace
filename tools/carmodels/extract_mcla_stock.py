#!/usr/bin/env python3
"""Read original MCLA Complete Edition's stock mass candidates from a supplied ISO."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[2]
GAME = "midnight-club-los-angeles"
INDEX_SHA256 = "a851c26638ba8f700d062886394e6c8d8d9ffb1cd579da810b7e353c8fdafbb8"
DECODER_SHA256 = {
    "mcla_lzx.py": "c97b2effec18386fec32a9e488bb3172fec6fe6b3cf8cf1e7aefcfe776cc3dd5",
    "mcla_tuning.py": "98a1b965f50ab791e7f391d69e18c8b79e3e208d356d9fdc5d7be225c7f9663f",
    "xex2.py": "dba4ced91bb1eef6b9b2fe025eb4c48028a0f748767a18095ea4e3f94af112d1",
}
MASS_BYTES = 0x70
XEX_OFFSET = 316166144
XEX_SIZE = 9252864
XEX_SHA256 = "c386f4001fa569e6ad4b982f441f67412f00b3f47c166134555cd4b59854a432"
IMAGE_SHA256 = "5a9de5cd05f32ae66d2a7fd3b09a569e18239ffa258bb1a0efb9126de1cff319"
IMAGE_BASE = 0x82000000
MASS_DESCRIPTOR = 0x827E6D8C
MASS_NAME = 0x82048FD0
MASS_REGISTRATION = (0x8236C8D8, 0x8236C8F4, 0x8236C914, 0x8236C920)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def mass_registration(image):
    def word(address):
        return struct.unpack_from(">I", image, address - IMAGE_BASE)[0]

    high, low, offset, store = map(word, MASS_REGISTRATION)
    name = MASS_NAME - IMAGE_BASE
    if (
        word(MASS_DESCRIPTOR) != MASS_NAME
        or image[name:name + 5] != b"Mass\x00"
        or (high, low, offset, store) != (0x3C60827E, 0x39236D8C, 0x39600070, 0x91690008)
    ):
        raise ValueError("Executable Mass property registration differs")
    return {
        "property": "Mass",
        "type": "float32_be",
        "relative_offset": MASS_BYTES,
        "descriptor_address": MASS_DESCRIPTOR,
        "name_address": MASS_NAME,
        "registration_address": list(MASS_REGISTRATION),
        "xex_sha256": XEX_SHA256,
        "decrypted_image_sha256": IMAGE_SHA256,
    }


def source_index(carmodels):
    path = carmodels / "games" / GAME / "cars/index.json"
    data = path.read_bytes()
    if sha256(data) != INDEX_SHA256:
        raise ValueError("Unexpected MCLA Complete Edition native index")
    return json.loads(data)


def rows_for_catalog(index, cars):
    paths = {}
    for row in index["files"]:
        if row["file"] in paths:
            raise ValueError("Duplicate native file path " + row["file"])
        paths[row["file"]] = row
    for car in cars:
        if car["game"] != GAME:
            continue
        code = car["code"].removeprefix("MCLA_").lower()
        stem = f"resources/vehicle/{code}/{code}.xct"
        row = paths[f"{code}/{stem}"]
        source = row["source"]
        if source["resource_type"] != 50 or source["archive_path"] != stem:
            raise ValueError("Unexpected native tune " + stem)
        if row["sha256"] != source["stored_sha256"] or row["bytes"] != source["stored_bytes"]:
            raise ValueError("Mismatched native tune index entry " + stem)
        yield car, code, row


def decode_mass(data, decoded, code, variant, slot):
    expected = f"{code}_{variant}"
    section = decoded["sections"][slot]
    if section["class"] != "vehSim" or section["owner"].lower() != expected or section["bytes"] != 352:
        raise ValueError("Unexpected vehicle simulation section " + expected)
    matches = [f for f in section["fields"] if f["offset"] == MASS_BYTES]
    if len(matches) != 1 or matches[0]["type"] != "float":
        raise ValueError("Missing float at mass offset " + expected)
    position = section["offset"] + MASS_BYTES
    raw = data[position:position + 4]
    mass, = struct.unpack(">f", raw)
    if not 100 <= mass <= 4000 or mass != matches[0]["value"]:
        raise ValueError("Unexpected native mass word " + expected)
    return {"mass_kg": mass, "owner": section["owner"], "word_be": raw.hex(), "decoded_offset": position}


def eligibility(car, code):
    if code == "vp_nsn_gtr_08":
        return "placeholder"
    if car["class"] == "bike":
        return "motorcycle_load_unknown"
    if code.endswith("_dub"):
        return "custom_dub_edition"
    if code == "vp_chv_police_96":
        return "police_configuration"
    return "passenger_base"


def extract(iso, carmodels, cars, *, on_owner=None):
    index = source_index(carmodels)
    if iso.stat().st_size != index["source"]["bytes"]:
        raise ValueError("Unexpected ISO length for MCLA Complete Edition")
    tools = carmodels / "tools"
    for name, expected in DECODER_SHA256.items():
        if sha256((tools / name).read_bytes()) != expected:
            raise ValueError("Unexpected decoder revision " + name)
    sys.path.insert(0, str(tools))
    import mcla_lzx
    import mcla_tuning
    import xex2

    lookup = sorted(rows_for_catalog(index, cars), key=lambda row: row[2]["source"]["iso_offset"])
    records = {}
    with iso.open("rb", buffering=0) as disc:
        xex = os.pread(disc.fileno(), XEX_SIZE, XEX_OFFSET)
        if sha256(xex) != XEX_SHA256:
            raise ValueError("Original default.xex SHA-256 mismatch")
        image, _ = xex2.load_image(xex)
        if sha256(image) != IMAGE_SHA256:
            raise ValueError("Original decrypted executable SHA-256 mismatch")
        registration = mass_registration(image)
        for car, code, row in lookup:
            source = row["source"]
            data = os.pread(disc.fileno(), row["bytes"], source["iso_offset"])
            if sha256(data) != row["sha256"]:
                raise ValueError("Native tune SHA-256 mismatch for " + car["id"])
            unpacked, header = mcla_lzx.decompress(data)
            decoded = mcla_tuning.decode(unpacked, header["virtual"], header["physical"])
            if decoded["code"].lower() != code or car["id"] in records:
                raise ValueError("Embedded tune owner differs for " + car["id"])
            records[car["id"]] = {
                "archive_entry": source["entry"],
                "archive_path": source["archive_path"],
                "iso_offset": source["iso_offset"],
                "stored_bytes": row["bytes"],
                "stored_sha256": row["sha256"],
                "base": decode_mass(unpacked, decoded, code, "base", 6),
                "mods": decode_mass(unpacked, decoded, code, "mods", 7),
                "qualification": eligibility(car, code),
            }
            if on_owner is not None:
                on_owner(car, code, unpacked, decoded)
    return {
        "source": index["source"],
        "index_sha256": INDEX_SHA256,
        "mass_registration": registration,
        "records": records,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, required=True)
    parser.add_argument("--iso", type=Path, required=True)
    args = parser.parse_args()
    cars = json.loads((ROOT / "assets/cars/catalog.json").read_text())["cars"]
    print(json.dumps(extract(args.iso, args.carmodels, cars), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

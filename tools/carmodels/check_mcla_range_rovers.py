#!/usr/bin/env python3
"""Verify the original engine horsepower words for two South Central vehicles."""

import argparse
import json
import struct
from pathlib import Path

from extract_mcla_stock import IMAGE_BASE, IMAGE_SHA256, sha256

# Original property registration constructs both descriptor pointers, writes the
# parameter's relative offset at +8 and retains the literal property names.
REGISTRATION_WORDS = {
    0x8236CA68: "3d40827e",
    0x8236CA74: "3bca6fd8",
    0x8236CA78: "39400090",
    0x8236CA80: "915e0008",
    0x827E6FD8: "82048ea8",
    0x8255EB18: "3ce08281",
    0x8255EB30: "388715f4",
    0x8255EB40: "39400004",
    0x8255EB50: "91440008",
    0x828115F4: "8207d788",
}
TUNES = {
    "vpd_lr_hse_08": (
        "d20dac945d38ef17f837d250fbd4a430a72f0df66b50a217aaa89777122c8e1e",
        400,
    ),
    "vpd_lr_sport_08": (
        "a812c867e27191d41f649ca474dd1813ecc3cd271cb2bbef5d4d425462eea3ec",
        390,
    ),
}


def check(image, tunes_dir):
    if sha256(image) != IMAGE_SHA256:
        raise ValueError("Unrecognized decrypted Complete Edition executable")
    for address, word in REGISTRATION_WORDS.items():
        position = address - IMAGE_BASE
        if image[position : position + 4].hex() != word:
            raise ValueError(f"Engine property registration differs at {address:#x}")
    for address, label in [(0x82048EA8, b"Engine\0"), (0x8207D788, b"MaxHorsePower\0")]:
        position = address - IMAGE_BASE
        if image[position : position + len(label)] != label:
            raise ValueError(f"Unexpected property name at {address:#x}")

    observations = {}
    for code, (digest, expected_hp) in TUNES.items():
        raw = (tunes_dir / f"{code}.bin").read_bytes()
        if sha256(raw) != digest or raw[8:].split(b"\0", 1)[0] != code.encode():
            raise ValueError(f"Unexpected native tune {code}")
        (base_pointer,) = struct.unpack_from(">I", raw, 0x50 + 6 * 4)
        if base_pointer >> 28 != 5:
            raise ValueError(f"Missing native vehSim base object {code}")
        base = base_pointer & 0x0FFFFFFF
        owner_pointer, class_pointer = struct.unpack_from(">II", raw, base + 4)
        for pointer, expected in [
            (owner_pointer, code + "_base"),
            (class_pointer, "vehSim"),
        ]:
            position = pointer & 0x0FFFFFFF
            if (
                pointer >> 28 != 5
                or raw[position:].split(b"\0", 1)[0] != expected.encode()
            ):
                raise ValueError(f"Unexpected native owner or class for {code}")
        (engine_pointer,) = struct.unpack_from(">I", raw, base + 0x90)
        if engine_pointer >> 28 != 5:
            raise ValueError(f"Missing native Engine object for {code}")
        engine = engine_pointer & 0x0FFFFFFF
        power, idle_rpm, optimum_rpm, max_rpm = struct.unpack_from(
            ">4f", raw, engine + 4
        )
        if power != expected_hp:
            raise ValueError(f"{code}: original MaxHorsePower differs")
        observations[code] = {
            "decoded_sha256": digest,
            "vehSim_offset": base,
            "Engine_offset": engine,
            "MaxHorsePower": power,
            "MaxHorsePower_word": raw[engine + 4 : engine + 8].hex(),
            "IdleRPM": idle_rpm,
            "OptRPM": optimum_rpm,
            "MaxRPM": max_rpm,
        }
    return observations


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "image", type=Path, help="decrypted original Complete Edition executable"
    )
    parser.add_argument(
        "tunes_dir", type=Path, help="directory with two hash-pinned decoded XCT files"
    )
    args = parser.parse_args()
    try:
        print(json.dumps(check(args.image.read_bytes(), args.tunes_dir), indent=2))
    except (OSError, ValueError) as error:
        parser.error(str(error))

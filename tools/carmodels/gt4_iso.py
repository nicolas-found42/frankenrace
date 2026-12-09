#!/usr/bin/env python3
"""Extract complete Gran Turismo 4 SpecDB specifications directly from a GT4 ISO.

Reads ISO9660 -> GT4.VOL (RoFS 3.1 + PS2Zip) -> SpecDB (GTDB/GTID/GTST) using
only the Python standard library. Decodes every stock DEFAULT_PARTS table plus
GENERIC_CAR, VARIATION, TIRESIZE, TIRECOMPOUND, and TIREFORCEVOL for all 730
GT4 catalog entries.
"""

import argparse
import hashlib
import json
import math
import re
import struct
import zlib
from pathlib import Path

from gt4_generated_gears import stock_gear_fields

REPO = Path(__file__).resolve().parents[2]
GT4 = "gran-turismo-4"
KW_PER_PS = 0.73549875
NM_PER_KGFM = 9.80665
DRIVE_LAYOUTS = ("FR", "FF", "4WD", "MR", "RR")

ENCRYPTED_MAGIC = 0xAD90B9AC
PLAIN_MAGIC = 0x526F4653
VERSION_3_1 = 0x00030001
OFFSET_KEY = 0x14AC327A
PAGE_XOR = 0x55
PS2ZIP_MAGIC = 0xC5EEF7FF
SCAN_PAGES = 10000
MAX_PAYLOAD = 64 * 1024 * 1024
MAX_ROWS = 100000
KINDS = {0: "directory", 1: "file", 2: "compressed"}

# Verified 1:1 mapping from PAL GT4_EU2560 GENERIC_CAR labels to NTSC-U GT4_US2560
# labels inside SCUS_973.28 (reference/gt4.iso) for regional rebadges and liveries.
EU_TO_US_LABELS = {
    "_200sx_180_eu_96": "_240sx_180_us_96",
    "_200sx_silvia_eu_96": "_240sx_silvia_us_96",
    "_206_wrc_99": "_206_wrc_exxon_99",
    "_3000gt_sr_95": "_3000gt_sl_95",
    "_3000gt_sr_96": "_3000gt_sl_96",
    "_3000gt_sr_98": "_3000gt_sl_98",
    "_3000gt_vr4t_eu_98": "_3000gt_vr4_us_98",
    "_350z_eu_03": "_350z_03",
    "_350z_roadster_eu_03": "_350z_roadster_03",
    "_905b_evo1_92": "_905b_evo1_exxon_92",
    "accord_coupe_88": "accord_coupe_us_88",
    "accord_coupe_exv6_6_us_03": "accord_coupe_exv6_6_03",
    "bb_15z_x_2wd_00": "xb_15z_x_2wd_03",
    "civic_r_eu_01": "civic_r_01",
    "coupe_27_v6_01": "tiburon_gt_v6_01",
    "cuore_tr_xx_avar_97": "mira_tr_xx_avar_97",
    "dualnote_tmv_01": "acura_dnx_02",
    "familia_sd_sport20_02": "protege_sport20_02",
    "gt_one_race_99": "gt_one_race_exxon_99",
    "hsc_concept_03": "acura_hsc_04",
    "ist_15s_2wd_02": "xa_15s_2wd_03",
    "jazz_14_dsi_se_sp_01": "fit_w_ff_01",
    "lexus_sc430_eu_01": "lexus_sc430_us_01",
    "mazda2_03": "demio_sport_03",
    "mazda6_mps_05": "mazdaspeed_6_05",
    "mr2_spyder_eu_99": "mr2_spyder_us_99",
    "mr2_spyder_v_02": "mr2_spyder_v_us_02",
    "mx5_1600_nra_04": "miata_1600_nra_04",
    "mx5_1800_rs_04": "miata_1800_rs_04",
    "mx5_18i_eu_00": "miata_rs_00",
    "mx5_eu_89": "miata_us_89",
    "mx5_eu_98": "miata_18rs_98",
    "mx5_j_lim2_93": "miata_j_lim2_93",
    "mx5_j_lim_91": "miata_j_lim_91",
    "mx5_sr_lim_97": "miata_sr_lim_97",
    "mx5_sspl1_95": "miata_sspl1_95",
    "mx5_vr_lim_95": "miata_vr_lim_95",
    "mx5_vspl2_93": "miata_vspl2_93",
    "primera_20te_eu_90": "infiniti_g20_20te_90",
    "primera_20v_eu_01": "primera_20v_us_01",
    "s2000_e_99": "s2000_a_99",
    "s2000_eu_01": "s2000_us_01",
    "s2000_eu_03": "s2000_us_04",
    "s2000_typev_eu_00": "s2000_typev_us_00",
    "s2000_typev_eu_01": "s2000_typev_us_01",
    "s2000_typev_eu_03": "s2000_typev_03",
    "sirion_cx_2wd_98": "storia_cx_2wd_98",
    "sirion_cx_4wd_98": "storia_cx_4wd_98",
    "sirion_x4_98": "storia_x4_98",
    "v35_skyline_coupe_350gt_03": "infiniti_g35_coupe_03",
    "vauxhall_astra_race_00": "opel_astra_race_00",
    "vauxhall_calibra_race_94": "opel_calibra_race_94",
    "vauxhall_corsa_comf_14_3dr_01": "opel_corsa_comf_14_3dr_01",
    "vauxhall_tigra_16i_99": "opel_tigra_16i_99",
    "vauxhall_vectra_32v6_jp_03": "opel_vectra_32v6_jp_03",
    "vauxhall_vx220_00": "opel_speedster_00",
    "vauxhall_vx220_turbo_00": "opel_speedster_turbo_00",
    "viper_gtsr_oreca_00": "dodge_viper_gtsr_oreca_00",
    "yaris_15_16v_00": "vitz_rs15_00",
    "yaris_euro_00": "vitz_euro_00",
    "yaris_f_99": "vitz_f_99",
    "yaris_rs_turbo_02": "vitz_rs_turbo_02",
    "z_tmv_lm_01": "_350z_lm_us_02",
}

# Model-code overrides for catalog codes whose PAL/EU model code differs from US VARIATION.
MODEL_CODE_TO_US_LABEL = {
    "chry0003": "dodge_viper_gtsr_oreca_00",
    "daih0008": "mira_tr_xx_avar_97",
    "daih0013": "storia_cx_2wd_98",
    "daih0014": "storia_cx_4wd_98",
    "daih0015": "storia_x4_98",
    "hond0010": "accord_coupe_us_88",
    "hond0020": "acura_hsc_04",
    "hond0029": "fit_w_ff_01",
    "hond0030": "s2000_us_04",
    "hond0034": "acura_dnx_02",
    "hond0040": "accord_coupe_exv6_6_03",
    "hond0049": "s2000_a_99",
    "hond0052": "s2000_typev_us_00",
    "hond0055": "s2000_typev_us_01",
    "hond0057": "s2000_us_01",
    "hond0064": "civic_r_01",
    "hond0086": "s2000_typev_03",
    "hydi0001": "tiburon_gt_v6_01",
    "lxus0004": "lexus_sc430_us_01",
    "mazd0004": "protege_sport20_02",
    "mazd0011": "demio_sport_03",
    "mazd0012": "miata_us_89",
    "mazd0040": "miata_sspl1_95",
    "mazd0042": "miata_j_lim_91",
    "mazd0044": "miata_j_lim2_93",
    "mazd0046": "miata_vspl2_93",
    "mazd0048": "miata_vr_lim_95",
    "mazd0050": "miata_sr_lim_97",
    "mazd0053": "mazdaspeed_6_05",
    "mazd0060": "miata_18rs_98",
    "mazd0062": "miata_rs_00",
    "mazd0086": "miata_1800_rs_04",
    "mazd0089": "miata_1600_nra_04",
    "mits0058": "_3000gt_sl_95",
    "mits0063": "_3000gt_sl_96",
    "mits0067": "_3000gt_sl_98",
    "mits0069": "_3000gt_vr4_us_98",
    "niss0004": "_350z_03",
    "niss0008": "_350z_lm_us_02",
    "niss0022": "infiniti_g35_coupe_03",
    "niss0030": "_240sx_silvia_us_96",
    "niss0032": "_350z_roadster_03",
    "niss0085": "primera_20v_us_01",
    "niss0104": "_240sx_180_us_96",
    "niss0116": "infiniti_g20_20te_90",
    "peug0002": "_206_wrc_exxon_99",
    "peug0013": "_905b_evo1_exxon_92",
    "toyt0018": "gt_one_race_exxon_99",
    "toyt0021": "xb_15z_x_2wd_03",
    "toyt0024": "xa_15s_2wd_03",
    "toyt0040": "vitz_rs15_00",
    "toyt0068": "vitz_euro_00",
    "toyt0070": "mr2_spyder_us_99",
    "toyt0071": "mr2_spyder_v_us_02",
    "toyt0073": "vitz_rs_turbo_02",
    "toyt0075": "vitz_f_99",
    "vxhl0001": "opel_astra_race_00",
    "vxhl0002": "opel_calibra_race_94",
    "vxhl0003": "opel_corsa_comf_14_3dr_01",
    "vxhl0004": "opel_tigra_16i_99",
    "vxhl0005": "opel_speedster_00",
    "vxhl0006": "opel_speedster_turbo_00",
    "vxhl0007": "opel_vectra_32v6_jp_03",
}


def ps2zip_inflate(stored, size):
    if len(stored) < 8 or struct.unpack_from(">I", stored)[0] != PS2ZIP_MAGIC:
        raise ValueError("missing PS2Zip header")
    if -struct.unpack_from("<i", stored, 4)[0] != size or not 0 <= size <= MAX_PAYLOAD:
        raise ValueError("PS2Zip size differs from table")
    inflater = zlib.decompressobj(-15)
    data = inflater.decompress(stored[8:], size + 1)
    if len(data) != size or not inflater.eof or inflater.unconsumed_tail or inflater.unused_data:
        raise ValueError("PS2Zip stream length differs")
    return data


def find_gt4_vol_offset(iso_file):
    """Locate GT4.VOL inside an ISO9660 PS2 disc image."""
    iso_file.seek(16 * 2048)
    pvd = iso_file.read(2048)
    if pvd[1:6] != b"CD001":
        raise ValueError("Not an ISO9660 image")
    root_lba = struct.unpack_from("<I", pvd, 156 + 2)[0]
    root_len = struct.unpack_from("<I", pvd, 156 + 10)[0]
    iso_file.seek(root_lba * 2048)
    root = iso_file.read(root_len)
    pos = 0
    disc_id = None
    vol_lba = None
    while pos < len(root):
        rec_len = root[pos]
        if rec_len == 0:
            pos = ((pos // 2048) + 1) * 2048
            continue
        lba = struct.unpack_from("<I", root, pos + 2)[0]
        name_len = root[pos + 32]
        name = root[pos + 33 : pos + 33 + name_len].decode("ascii", "ignore")
        base = name.split(";", 1)[0].upper()
        if base == "GT4.VOL":
            vol_lba = lba
        elif re.fullmatch(r"S[CL][EUJ][SM]_\d{3}\.\d{2}", base):
            disc_id = base
        pos += rec_len
    if vol_lba is None:
        raise ValueError("GT4.VOL not found in ISO root directory")
    return vol_lba * 2048, disc_id or "UNKNOWN"


class Gt4Volume:
    def __init__(self, read, size):
        self.read, self.size = read, size
        self.toc_offset = self._find_table()
        header = read(self.toc_offset, 0x40)
        self.encrypted = struct.unpack_from(">I", header)[0] == ENCRYPTED_MAGIC
        (
            version,
            self.compressed_toc,
            self.header_pages,
            self.page_length,
            self.table_pages,
        ) = struct.unpack_from("<IiiHH", header, 4)
        if version != VERSION_3_1 or self.page_length != 0x800:
            raise ValueError("unsupported RoFS table header")
        self.data_offset = self.toc_offset + self.header_pages * self.page_length
        offsets = self._page_offsets()
        records = []
        for page_index, (start, end) in enumerate(zip(offsets, offsets[1:])):
            page = self._page(start, end)
            flag, count = struct.unpack_from("<hH", page)
            if flag:
                continue
            records.extend(self._records(page, count, page_index))
        self.records = self._paths(records)
        self.by_path = {r["path"]: r for r in self.records}

    def _find_table(self):
        for page in range(min(self.size // 0x800, SCAN_PAGES)):
            head = self.read(page * 0x800, 8)
            magic = struct.unpack_from(">I", head)[0]
            version = struct.unpack_from("<I", head, 4)[0]
            if magic in (ENCRYPTED_MAGIC, PLAIN_MAGIC) and version == VERSION_3_1:
                return page * 0x800
        raise ValueError("RoFS 3.1 table not found")

    def _page_offsets(self):
        raw = self.read(self.toc_offset + 0x40, 4 * (self.table_pages + 1))
        offsets = []
        for i in range(self.table_pages + 1):
            value = struct.unpack_from("<I", raw, 4 * i)[0]
            if self.encrypted:
                value ^= (OFFSET_KEY * (i + 1)) & 0xFFFFFFFF
            offsets.append(value)
        return offsets

    def _page(self, start, end):
        inflater = zlib.decompressobj(-15)
        page = inflater.decompress(
            self.read(self.toc_offset + start, end - start), self.page_length + 1
        )
        if len(page) != self.page_length or inflater.unconsumed_tail or inflater.unused_data:
            raise ValueError("RoFS table page length differs")
        return bytes(b ^ PAGE_XOR for b in page) if self.encrypted else page

    def _records(self, page, count, page_index):
        rows = []
        for i in range(count // 2):
            name_at, name_len, meta_at, meta_len = struct.unpack_from(
                "<hhhh", page, len(page) - 8 * (i + 1)
            )
            parent = struct.unpack_from(">i", page, name_at)[0]
            name = page[name_at + 4 : name_at + name_len].decode("ascii")
            kind = KINDS[page[meta_at]]
            layout = {"directory": "<i", "file": "<iIi", "compressed": "<iIii"}[kind]
            values = struct.unpack_from(layout, page, meta_at + 1)
            row = {"parent": parent, "name": name, "kind": kind, "table_page": page_index}
            if kind == "directory":
                row["node"] = values[0]
            else:
                row["page"], row["modified"], row["stored"], row["size"] = (
                    values[0], values[1], values[2], values[-1]
                )
                row["offset"] = self.data_offset + row["page"] * self.page_length
            rows.append(row)
        return rows

    def _paths(self, rows):
        directories = {r["node"]: r for r in rows if r["kind"] == "directory"}
        root = next(r for r in rows if r["kind"] == "directory" and r["name"] == "." and r["parent"] == 0)["node"]
        paths = {}

        def resolve(node):
            if node == root:
                return ""
            if node in paths:
                return paths[node]
            entry = directories[node]
            paths[node] = resolve(entry["parent"]) + entry["name"] + "/"
            return paths[node]

        result = []
        for row in rows:
            if row["kind"] == "directory" and row["node"] == root:
                continue
            path = resolve(row["parent"]) + row["name"]
            result.append({**row, "path": path + ("/" if row["kind"] == "directory" else "")})
        return result

    def payload(self, path):
        rec = self.by_path[path]
        stored = self.read(rec["offset"], rec["stored"])
        if rec["kind"] == "compressed":
            return ps2zip_inflate(stored, rec["size"])
        return stored


class SpecTable:
    def __init__(self, name, dbt_bytes, idi_bytes):
        self.name = name
        self.data = dbt_bytes
        if self.data[:4] != b"GTDB" or idi_bytes[:4] != b"GTID":
            raise ValueError(f"invalid SpecDB table: {name}")
        self.attribute, _, self.count, self.row_size = struct.unpack_from("<HHIi", self.data, 4)
        labels = struct.unpack_from("<i", idi_bytes, 4)[0]
        self.table_id = struct.unpack_from("<i", idi_bytes, 12)[0]
        self.labels = {}
        for i in range(labels):
            offset, row_id = struct.unpack_from("<ii", idi_bytes, 16 + 8 * i)
            start = 16 + 8 * labels + offset + 2
            end = idi_bytes.find(b"\0", start)
            self.labels[row_id] = idi_bytes[start:end].decode("latin-1")
        self.rows_at = [struct.unpack_from("<ii", self.data, 16 + 8 * i) for i in range(self.count)]
        position = 16 + 8 * self.count
        self.codebook = position
        if self.attribute & 1:
            self.lookup = position + 8
            self.codes = position + 0x208
            position += self._i32(position)
            self.templates = position + 8
            self.data_at = position + self._i32(position)
        else:
            self.data_at = position

    def _i32(self, offset):
        return struct.unpack_from("<i", self.data, offset)[0]

    def _symbol(self, bits):
        data = self.data
        entry = self.lookup + (bits & 0xFF) * 2
        if data[entry + 1]:
            return data[entry], data[entry + 1]
        count = self._i32(self.codebook + 4)
        for size in range(9, 32):
            target = bits & ((1 << size) - 1)
            low, high = -1, count
            while low + 1 != high:
                mid = (low + high) // 2
                at = self.codes + mid * 8
                code_size, code = data[at], self._i32(at + 4)
                if code == target and code_size == size:
                    return data[at + 1], size
                if size > code_size or (size == code_size and target > code):
                    low = mid
                else:
                    high = mid
        raise ValueError(f"SpecDB Huffman code not found: {self.name}")

    def row(self, index):
        row_id, offset = self.rows_at[index]
        start, data, size = self.data_at + offset, self.data, self.row_size
        if not self.attribute & 1:
            return row_id, data[start : start + size]
        parts, symbols, bit = data[start], bytearray(), 0
        for _ in range(parts):
            byte = bit // 8
            chunk = data[start + 1 + byte : start + 5 + byte].ljust(4, b"\0")
            value, used = self._symbol(struct.unpack("<I", chunk)[0] >> (bit - byte * 8))
            symbols.append(value)
            bit += used
        kind, template, raw = symbols[0] >> 6, symbols[0] & 63, symbols[1:]
        base = self.templates + template * size
        if kind == 0:
            return row_id, data[base : base + size]
        if kind == 1:
            return row_id, bytes(raw[:size])
        if kind == 2:
            row = bytearray(data[base : base + size])
            patch = 1 + size // 8 + (1 if size % 8 else 0)
            for i in range(size):
                if raw[i // 8] >> (i % 8) & 1 and patch < len(symbols):
                    row[i] = symbols[patch]
                    patch += 1
            return row_id, bytes(row)
        raise ValueError(f"unsupported SpecDB row type: {self.name}")

    def by_id(self):
        return dict(self.row(i) for i in range(self.count))

    def by_label(self):
        return {self.labels[row_id]: data for row_id, data in (self.row(i) for i in range(self.count))}


def parse_strings(data):
    if data[:4] != b"GTST":
        raise ValueError("invalid SpecDB string table")
    count = struct.unpack_from("<i", data, 4)[0]
    out = []
    for i in range(count):
        offset = struct.unpack_from("<i", data, 16 + 4 * i)[0]
        start = 16 + 4 * count + offset + 2
        end = data.find(b"\0", start)
        out.append(data[start:end].decode("utf-8", "replace"))
    return out


class SpecDBSource:
    """Unified SpecDB loader from either a GT4 ISO image or an extracted SpecDB directory."""

    def __init__(self, get_bytes, folder_name, locale="american", disc_id=None, handle=None):
        self.get_bytes = get_bytes
        self.folder_name = folder_name
        self.locale = locale
        self.disc_id = disc_id
        self._file = handle
        self.hashes = {}

    def close(self):
        if self._file is not None:
            self._file.close()
            self._file = None

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def read_file(self, filename):
        data = self.get_bytes(filename)
        self.hashes[filename] = hashlib.sha256(data).hexdigest()
        return data

    def table(self, name):
        return SpecTable(name, self.read_file(name + ".dbt"), self.read_file(name + ".idi"))

    def strings(self, name):
        return parse_strings(self.read_file(name))


def open_iso_specdb(iso_path):
    """Open reference/gt4.iso and return a SpecDBSource backed by its GT4.VOL."""
    iso_path = Path(iso_path)
    f = iso_path.open("rb")
    try:
        vol_offset, disc_id = find_gt4_vol_offset(f)
        vol_size = iso_path.stat().st_size - vol_offset

        def reader(offset, length):
            f.seek(vol_offset + offset)
            return f.read(length)

        vol = Gt4Volume(reader, vol_size)
        folders = sorted({
            r["path"].split("/")[1]
            for r in vol.records
            if r["path"].startswith("specdb/") and r["path"].count("/") >= 2
        })
        if not folders:
            raise ValueError("No specdb folder found in GT4.VOL")
        folder = folders[0]
        locale = "american" if "US" in folder else "british"
        prefix = f"specdb/{folder}/"

        def get_bytes(filename):
            return vol.payload(prefix + filename)

        return SpecDBSource(get_bytes, folder, locale=locale, disc_id=disc_id, handle=f)
    except Exception:
        f.close()
        raise


def open_dir_specdb(folder_path, locale="british"):
    folder_path = Path(folder_path)
    return SpecDBSource(lambda name: (folder_path / name).read_bytes(), folder_path.name, locale=locale)


def gt4_truncate_f32(value):
    fraction, exponent = math.frexp(value)
    return math.ldexp(math.trunc(math.ldexp(fraction, 24)), exponent - 24)


def gt4_spring_rate(rate, lever):
    rate_n_m = gt4_truncate_f32(rate * float.fromhex("0x1.e9fffcp+9"))
    lever_factor = gt4_truncate_f32(lever * float.fromhex("0x1.47ae14p-7"))
    return gt4_truncate_f32(rate_n_m * lever_factor)


def gt4_brake_torque(value):
    return gt4_truncate_f32(value * 10 * float.fromhex("0x1.399998p+3"))


def gt4_tire_radius(tire):
    return round((tire["rim_inches"] * 12.7 + tire["width_mm"] * tire["aspect"] / 100) / 1000, 6)


def decode_tire_size(row):
    rim = row[2] / 10 if row[2] >= 90 else row[2]
    info = {
        "width_mm": row[3] * 5,
        "aspect": row[0] * 5,
        "rim_inches": rim,
        "category": row[1],
    }
    if rim <= 24:
        info["radius_m"] = gt4_tire_radius(info)
        rim_str = f"{rim:g}"
        info["label"] = f"{info['width_mm']}/{info['aspect']}R{rim_str}"
    else:
        info["label"] = f"{info['width_mm']}mm/{info['aspect']} ({rim:g}in)"
    return info


def decode_gears(gear, engine, drivetrain, front_tire, rear_tire, car_category):
    final_drive = struct.unpack_from("<h", gear, 28)[0]
    final_min, final_max = struct.unpack_from("<2h", gear, 24)
    gear_type, gear_count, gear_flag = gear[35], gear[36], gear[37]
    out = {
        "gear_type": gear_type,
        "gear_flag": gear_flag,
        "final_drive": final_drive / 1000 if final_drive > 0 else None,
        "final_drive_min": final_min / 1000 if final_min > 0 else None,
        "final_drive_max": final_max / 1000 if final_max > 0 else None,
    }
    if gear_type == 1:
        maximum, minimum = struct.unpack_from("<2h", gear)
        reverse = struct.unpack_from("<h", gear, 22)[0]
        out["cvt"] = {"min_ratio": minimum / 1000, "max_ratio": maximum / 1000}
        out["reverse_ratio"] = reverse / 1000
        out["gear_count"] = 1
        return out
    if gear_flag != 0:
        spec = {"front_tire": front_tire, "rear_tire": rear_tire}
        generated = stock_gear_fields(gear, engine, drivetrain, spec)
        out["gear_count"] = gear_count
        out["gears"] = generated["gears"]
        out["reverse_ratio"] = generated["reverse_ratio"]
        out["ratios_generated"] = True
        return out
    first, *remaining = struct.unpack_from(f"<{gear_count}h", gear)
    reverse = struct.unpack_from("<h", gear, 22)[0]
    ratios = [first]
    for r in remaining:
        if r < 100:
            break
        ratios.append(r)
    out["gear_count"] = len(ratios)
    out["gears"] = [r / 1000 for r in ratios]
    out["reverse_ratio"] = reverse / 1000
    layout = {1: "series", 2: "upper_gears", 3: "middle_gears"}.get(gear[41])
    secondary = struct.unpack_from("<h", gear, 30)[0]
    if layout is not None and secondary >= 500:
        out["gearset_reduction"] = {"layout": layout, "ratio": secondary / 1000}
    return out


def decode_full_car(label, crow, ctx):
    """Decode every SpecDB table linked from GENERIC_CAR -> DEFAULT_PARTS."""
    dp_id = struct.unpack_from("<i", crow, 0)[0]
    keys = {tid: rid for rid, tid in struct.iter_unpack("<ii", ctx["rows"]["DEFAULT_PARTS"][dp_id])}
    tids = ctx["tids"]
    rows = ctx["rows"]

    def part(name):
        tid = tids[name]
        return rows[name].get(keys.get(tid))

    chassis = part("CHASSIS")
    racing = part("RACINGMODIFY")
    engine = part("ENGINE")
    drivetrain = part("DRIVETRAIN")
    gear = part("GEAR")
    brake = part("BRAKE")
    brakectrl = part("BRAKECONTROLLER")
    susp = part("SUSPENSION")
    clutch = part("CLUTCH")
    lsd = part("LSD")
    turbo = part("TURBINEKIT")
    steer = part("STEER")
    ft = part("FRONTTIRE")
    rt = part("REARTIRE")

    # Identity + variation bounds/frontal area
    price, year, reg_disp = struct.unpack_from("<ihh", crow, 8)
    name = ctx["locale_str"][struct.unpack_from("<i", ctx["car_names"][label], 0)[0]] if label in ctx["car_names"] else label
    var_id = struct.unpack_from("<i", ctx["car_vars"][label], 0)[0]
    var_row = ctx["var_rows"][var_id]
    model_code = ctx["locale_str"][struct.unpack_from("<i", var_row, 0)[0]]
    model_bounds_mm = [round(v, 2) for v in struct.unpack_from("<4f", var_row, 16)]
    frontal_area_m2 = round(struct.unpack_from("<f", var_row, 32)[0], 5)

    # Chassis & RacingModify
    ch_s = struct.unpack_from("<13h", chassis, 0)
    front_track_mm, rear_track_mm, width_mm = struct.unpack_from("<3h", racing, 2)
    length_m = ch_s[0] / 1000
    height_m = ch_s[1] / 1000 if ch_s[1] > 0 else None
    wheelbase_m = ch_s[2] / 1000
    mass_kg = ch_s[3]
    front_weight = chassis[28] / 100
    chassis_info = {
        "length_m": length_m,
        "width_m": width_mm / 1000,
        "height_m": height_m,
        "wheelbase_m": wheelbase_m,
        "front_track_m": front_track_mm / 1000 if front_track_mm > 0 else None,
        "rear_track_m": rear_track_mm / 1000 if rear_track_mm > 0 else None,
        "mass_kg": mass_kg,
        "front_weight": front_weight,
        "yaw_factor": chassis[29],
        "cg_height_factor": chassis[30],
        "wheel_layout": chassis[31],
        "front_stiffness": chassis[34],
        "rear_stiffness": chassis[35],
        "gas_capacity_l": chassis[36],
        "model_bounds_mm": model_bounds_mm,
    }

    aero_info = {
        "frontal_area_m2": frontal_area_m2,
        "cd_pct": racing[12],
        "cl_front_min_pct": racing[13],
        "cl_front_max_pct": racing[14],
        "cl_front_default_pct": racing[15],
        "cl_rear_min_pct": racing[16],
        "cl_rear_max_pct": racing[17],
        "cl_rear_default_pct": racing[18],
        "has_active_wing": bool(racing[24]),
        "active_wing_type": racing[25],
    }

    # Engine
    disp_id, etype_id, cam_id, asp_id, prpm_id, trpm_id = struct.unpack_from("<6i", engine, 0)
    sound_num, power_ps, torque_raw = struct.unpack_from("<Hhh", engine, 24)
    unistr = ctx["unistr"]
    n_pts = engine[84]
    tvol = engine[111]
    raw_rpms = [r * 100 for r in engine[85 : 85 + n_pts]]
    raw_torques = [
        round(raw * (NM_PER_KGFM / 100) * (tvol / 100), 6)
        for raw in struct.unpack_from("<24h", engine, 30)[:n_pts]
    ]
    engine_info = {
        "displacement": unistr[disp_id],
        "layout": unistr[etype_id],
        "valvetrain": unistr[cam_id],
        "aspiration": unistr[asp_id],
        "power_ps": power_ps if power_ps > 0 else None,
        "power_kw": round(power_ps * KW_PER_PS, 6) if power_ps > 0 else None,
        "power_rpm_label": unistr[prpm_id],
        "torque_kgfm": round(torque_raw / 100, 3) if torque_raw > 0 else None,
        "torque_nm": round(torque_raw * NM_PER_KGFM / 100, 6) if torque_raw > 0 else None,
        "torque_rpm_label": unistr[trpm_id],
        "shift_limit_rpm": engine[80] * 100 if engine[80] > 0 else None,
        "rev_limit_rpm": engine[81] * 100 if engine[81] > 0 else None,
        "redline_rpm": engine[109] * 100 if engine[109] > 0 else None,
        "torque_volume_pct": tvol,
        "gas_consumption_rate": engine[112],
        "raw_torque_curve": [[r, t] for r, t in zip(raw_rpms, raw_torques)],
    }
    if turbo is not None and any(turbo[9:15]):
        engine_info["turbo"] = {
            "wastegate": turbo[8],
            "boost1": turbo[9],
            "peak_rpm1": turbo[10] * 100,
            "response1": turbo[11],
            "boost2": turbo[12],
            "peak_rpm2": turbo[13] * 100,
            "response2": turbo[14],
        }

    # Drivetrain, Clutch, LSD
    ifly, engbrake, iwf, iwr, ipf, ipr, _ = struct.unpack_from("<7h", drivetrain, 0)
    layout = DRIVE_LAYOUTS[drivetrain[16]]
    awd_df = drivetrain[20] if layout == "4WD" else None
    front_drive_fraction = {
        "FF": 1.0,
        "FR": 0.0,
        "MR": 0.0,
        "RR": 0.0,
        "4WD": round(awd_df / 100, 4) if awd_df and 0 < awd_df <= 100 else 0.5,
    }[layout]
    drivetrain_info = {
        "layout": layout,
        "front_drive_fraction": front_drive_fraction,
        "awd_type": drivetrain[17] if layout == "4WD" else None,
        "awd_front_min_pct": drivetrain[18] if layout == "4WD" else None,
        "awd_front_max_pct": drivetrain[19] if layout == "4WD" else None,
        "awd_front_default_pct": awd_df,
        "flywheel_inertia_raw": ifly,
        "engine_brake_raw": engbrake,
        "front_wheel_inertia_kg_m2": iwf / 100 if iwf > 0 else None,
        "rear_wheel_inertia_kg_m2": iwr / 100 if iwr > 0 else None,
        "prop_inertia_f_raw": ipf,
        "prop_inertia_r_raw": ipr,
        "clutch_torque_raw": clutch[7] if clutch is not None else None,
    }
    if lsd is not None:
        drivetrain_info["lsd_front"] = {
            "type": lsd[3], "initial": lsd[6], "accel": lsd[10], "decel": lsd[14],
        }
        drivetrain_info["lsd_rear"] = {
            "type": lsd[15], "initial": lsd[18], "accel": lsd[22], "decel": lsd[26],
        }

    # Tires
    ft_size = decode_tire_size(rows["TIRESIZE"][struct.unpack_from("<i", ft, 0)[0]])
    rt_size = decode_tire_size(rows["TIRESIZE"][struct.unpack_from("<i", rt, 0)[0]])
    ft_comp = rows["TIRECOMPOUND"].get(struct.unpack_from("<i", ft, 8)[0])
    rt_comp = rows["TIRECOMPOUND"].get(struct.unpack_from("<i", rt, 8)[0])
    ft_vol = rows["TIREFORCEVOL"].get(struct.unpack_from("<i", ft, 32)[0])
    rt_vol = rows["TIREFORCEVOL"].get(struct.unpack_from("<i", rt, 32)[0])
    tires_info = {
        "front": {
            **ft_size,
            "compound_mu": ft_comp[1] if ft_comp else None,
            "compound_wear": ft_comp[0] if ft_comp else None,
            "tarmac_force_vol": ft_vol[0] if ft_vol else None,
            "wet_force_vol": ft_vol[6] if ft_vol else None,
            "grass_force_vol": ft_vol[2] if ft_vol else None,
        },
        "rear": {
            **rt_size,
            "compound_mu": rt_comp[1] if rt_comp else None,
            "compound_wear": rt_comp[0] if rt_comp else None,
            "tarmac_force_vol": rt_vol[0] if rt_vol else None,
            "wet_force_vol": rt_vol[6] if rt_vol else None,
            "grass_force_vol": rt_vol[2] if rt_vol else None,
        },
    }

    # Transmission
    gear_info = decode_gears(gear, engine, drivetrain, ft_size, rt_size, crow[17])

    # Brakes
    brakes_info = {
        "front_brake_torque_nm": gt4_brake_torque(brake[3]) if brake[3] > 0 else None,
        "rear_brake_torque_nm": gt4_brake_torque(brake[4]) if brake[4] > 0 else None,
        "handbrake_torque_nm": gt4_brake_torque(brake[5]) if brake[5] > 0 else None,
        "abs_front_default": brakectrl[6] if brakectrl is not None else None,
        "abs_rear_default": brakectrl[10] if brakectrl is not None else None,
    }

    # Suspension (111 bytes in GT4)
    rh = struct.unpack_from("<6h", susp, 0)
    susp_info = {
        "ride_height_front_mm": {"min": rh[0], "max": rh[1], "default": rh[2]},
        "ride_height_rear_mm": {"min": rh[3], "max": rh[4], "default": rh[5]},
        "camber_front_deg": round(susp[17] / 10, 1),
        "camber_rear_deg": round(susp[20] / 10, 1),
        "toe_front_raw": susp[41],
        "toe_rear_raw": susp[44],
        "front_spring_rate_n_m": gt4_spring_rate(susp[54], susp[58]) if min(susp[54], susp[58]) > 0 else None,
        "rear_spring_rate_n_m": gt4_spring_rate(susp[57], susp[59]) if min(susp[57], susp[59]) > 0 else None,
        "front_lever_ratio": susp[58],
        "rear_lever_ratio": susp[59],
        "damper_bound_front": susp[75],
        "damper_rebound_front": susp[82],
        "damper_bound_rear": susp[89],
        "damper_rebound_rear": susp[96],
        "unsprung_mass_front": susp[100],
        "unsprung_mass_rear": susp[101],
        "stabilizer_front": susp[105],
        "stabilizer_rear": susp[109],
        "active_suspension_type": susp[110],
    }

    steering_info = {
        "steer_limit_deg": steer[37] if steer is not None and len(steer) > 37 else None,
        "has_ascc": tids["ASCC"] in keys and keys[tids["ASCC"]] in rows["ASCC"],
        "has_tcsc": tids["TCSC"] in keys and keys[tids["TCSC"]] in rows["TCSC"],
    }

    return {
        "gt4_label": label,
        "gt4_model_code": model_code,
        "gt4_name": name,
        "year": year if year > 0 else None,
        "price_cr": price,
        "category": crow[17],
        "supercharger_originally": bool(crow[23]),
        "chassis": chassis_info,
        "aero": aero_info,
        "engine": engine_info,
        "drivetrain": drivetrain_info,
        "transmission": gear_info,
        "brakes": brakes_info,
        "suspension": susp_info,
        "tires": tires_info,
        "steering_and_assists": steering_info,
    }


def load_specdb_context(src):
    table_names = (
        "GENERIC_CAR", "DEFAULT_PARTS", "CHASSIS", "RACINGMODIFY", "ENGINE",
        "DRIVETRAIN", "GEAR", "BRAKE", "BRAKECONTROLLER", "SUSPENSION",
        "CLUTCH", "LSD", "TURBINEKIT", "STEER", "ASCC", "TCSC",
        "FRONTTIRE", "REARTIRE", "TIRESIZE", "TIRECOMPOUND", "TIREFORCEVOL",
    )
    tables = {n: src.table(n) for n in table_names}
    tids = {n: t.table_id for n, t in tables.items()}
    rows = {n: t.by_id() for n, t in tables.items()}
    cars = tables["GENERIC_CAR"].by_label()
    locale = src.locale
    locale_str = src.strings(f"{locale}_StrDB.sdb")
    unistr = src.strings("UnistrDB.sdb")
    car_names = src.table(f"CAR_NAME_{locale}").by_label()
    car_vars = src.table(f"CAR_VARIATION_{locale}").by_label()
    var_rows = src.table(f"VARIATION{locale}").by_id()

    model_to_label = {}
    for label in cars:
        if label not in car_vars:
            continue
        vid = struct.unpack_from("<i", car_vars[label], 0)[0]
        model = locale_str[struct.unpack_from("<i", var_rows[vid], 0)[0]]
        model_to_label[model] = label

    return {
        "src": src,
        "tables": tables,
        "tids": tids,
        "rows": rows,
        "cars": cars,
        "locale_str": locale_str,
        "unistr": unistr,
        "car_names": car_names,
        "car_vars": car_vars,
        "var_rows": var_rows,
        "model_to_label": model_to_label,
    }


def extract_catalog_specs(iso_path, catalog_path, fallback_dir=None):
    catalog = json.loads(Path(catalog_path).read_text())["cars"]
    gt4_cars = [c for c in catalog if c["game"] == GT4]

    iso_src = open_iso_specdb(iso_path)
    iso_ctx = load_specdb_context(iso_src)
    fb_ctx = load_specdb_context(open_dir_specdb(fallback_dir, locale="british")) if fallback_dir else None

    vehicles = {}
    counts = {"iso_direct": 0, "iso_regional_alias": 0, "pal_fallback": 0}
    for car in sorted(gt4_cars, key=lambda c: c["id"]):
        code = car["code"].removeprefix("GT4_").lower()
        if code in iso_ctx["model_to_label"]:
            label = iso_ctx["model_to_label"][code]
            rec = decode_full_car(label, iso_ctx["cars"][label], iso_ctx)
            rec["source_disc"] = iso_src.disc_id
            rec["specdb_folder"] = iso_src.folder_name
            rec["match_kind"] = "iso_direct"
            counts["iso_direct"] += 1
        elif code in MODEL_CODE_TO_US_LABEL and MODEL_CODE_TO_US_LABEL[code] in iso_ctx["cars"]:
            label = MODEL_CODE_TO_US_LABEL[code]
            rec = decode_full_car(label, iso_ctx["cars"][label], iso_ctx)
            rec["source_disc"] = iso_src.disc_id
            rec["specdb_folder"] = iso_src.folder_name
            rec["match_kind"] = "iso_regional_alias"
            counts["iso_regional_alias"] += 1
        elif fb_ctx is not None and code in fb_ctx["model_to_label"]:
            label = fb_ctx["model_to_label"][code]
            rec = decode_full_car(label, fb_ctx["cars"][label], fb_ctx)
            rec["source_disc"] = "SCES_517.19_PAL_FALLBACK"
            rec["specdb_folder"] = fb_ctx["src"].folder_name
            rec["match_kind"] = "pal_fallback"
            rec["note"] = "Absent from NTSC-U SCUS_973.28 due to Esso/Exxon regional licensing; retained from PAL GT4_EU2560."
            counts["pal_fallback"] += 1
        else:
            raise ValueError(f"Unresolved GT4 catalog entry: {car['id']} ({code})")
        vehicles[car["id"]] = rec

    return {
        "schema_version": 1,
        "source_iso_disc_id": iso_src.disc_id,
        "source_specdb": iso_src.folder_name,
        "catalog_gt4_count": len(vehicles),
        "match_counts": counts,
        "iso_table_sha256": dict(sorted(iso_src.hashes.items())),
        "vehicles": vehicles,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", type=Path, default=REPO / "reference/gt4.iso")
    parser.add_argument("--catalog", type=Path, default=REPO / "assets/cars/catalog.json")
    parser.add_argument(
        "--fallback-specdb",
        type=Path,
        default=REPO.parent / "carmodels/games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560",
    )
    parser.add_argument("--output", type=Path, default=REPO / "assets/gt4_iso_specs.json")
    args = parser.parse_args()
    fallback = args.fallback_specdb if args.fallback_specdb and args.fallback_specdb.exists() else None
    result = extract_catalog_specs(args.iso, args.catalog, fallback_dir=fallback)
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        f"Extracted {result['catalog_gt4_count']} GT4 cars from {args.iso} ({result['source_iso_disc_id']} {result['source_specdb']}): "
        f"{result['match_counts']}"
    )


if __name__ == "__main__":
    main()

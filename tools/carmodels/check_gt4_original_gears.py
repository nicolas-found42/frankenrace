"""Run the original GT4 scalar gearbox routine on a bounded R5900 subset.

The CPU fetches raw instructions and readonly tables from the supplied local ELF.
Only the controlled equipment structure, output, stack, and return sentinel are host inputs.
"""

import argparse
import hashlib
import json
import math
import struct
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = Path(__file__).with_name("gt4_original_gears_sources.json")
ELF_SHA = "7d8359eb1e4807973c96e4a01d3a3abcb0aa5c2707bf18116f376585dbad5825"
ENTRY = 0x354FF8
STOP = 0x01000000
EQ = 0x800000
OUT = 0x801000
SP = 0x810000


def signed(v, n):
    return (v & ((1 << n) - 1)) - ((v >> (n - 1)) & 1) * (1 << n)


def fvalue(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def fbits_trunc(value):
    """Truncate a normal finite result to 24 significant bits, flushing subnormals."""
    if not value or abs(value) < 2**-126:
        return 0
    exponent = math.frexp(value)[1] - 1
    if not -126 <= exponent < 128:
        raise ValueError(f"out-of-domain float {value}")
    mantissa = math.trunc(math.ldexp(abs(value), 23 - exponent)) & 0x7F_FFFF
    return (int(value < 0) << 31) | ((exponent + 127) << 23) | mantissa


def add_bits(x, y):
    """R5900 add/sub model with a single guard bit on the aligned smaller input."""
    if not x & 0x7FFF_FFFF:
        return y
    if not y & 0x7FFF_FFFF:
        return x
    terms = sorted([x, y], key=lambda b: b & 0x7FFF_FFFF, reverse=True)
    exponent = (terms[0] >> 23) & 255
    fixed = []
    for bits in terms:
        shift = exponent - ((bits >> 23) & 255)
        significand = (bits & 0x7F_FFFF) + (1 << 23)
        magnitude = (significand * 2) >> shift
        fixed.append(-magnitude if bits >> 31 else magnitude)
    return fbits_trunc(math.ldexp(sum(fixed), exponent - 151))


class Machine:
    def __init__(self, elf):
        self.mem = bytearray(SP + 64)
        require(
            elf[:7] == b"\x7fELF\x01\x01\x01", "Expected a little-endian 32-bit ELF"
        )
        phoff = struct.unpack_from("<I", elf, 28)[0]
        entsize, count = struct.unpack_from("<HH", elf, 42)
        for off in range(phoff, phoff + entsize * count, entsize):
            kind, offset, va, _, file_len, mem_len = struct.unpack_from("<6I", elf, off)
            if kind == 1:
                require(va + mem_len < EQ, "ELF overlaps controlled input memory")
                self.mem[va : va + file_len] = elf[offset : offset + file_len]

        self.stock_writable_words = {
            address: self.get(address, 4) for address in (0x62030C, 0x620314)
        }

    def get(self, address, size):
        if not 0 <= address <= len(self.mem) - size:
            raise ValueError(f"original attempted an unexpected read at {address:#x}")
        return int.from_bytes(self.mem[address : address + size], "little")

    def put(self, address, size, value):
        if not (
            EQ <= address <= len(self.mem) - size
            or (address in self.stock_writable_words and size == 4)
        ):
            raise ValueError(f"original attempted an unexpected write at {address:#x}")
        self.mem[address : address + size] = (value & ((1 << (8 * size)) - 1)).to_bytes(
            size, "little"
        )

    def exec(self, pc, op):
        """Return a delayed branch target, or None for an ordinary instruction."""
        r, f = self.r, self.f
        code, s, t, d, sh, fn = (
            op >> 26,
            (op >> 21) & 31,
            (op >> 16) & 31,
            (op >> 11) & 31,
            (op >> 6) & 31,
            op & 63,
        )
        imm = op & 0xFFFF
        offset = signed(imm, 16)
        dest = pc + 4 + offset * 4
        addr = r[s] + offset
        if code == 0:
            if op == 0:
                return None
            if fn == 8:
                return r[s]
            if fn == 9:
                r[d] = pc + 8
                return r[s]
            if fn == 0:
                r[d] = signed(r[t] << sh, 32)
            elif fn == 2:
                r[d] = signed((r[t] & 0xFFFFFFFF) >> sh, 32)
            elif fn == 3:
                r[d] = signed(r[t], 32) >> sh
            elif fn == 10:
                if not r[t]:
                    r[d] = r[s]
            elif fn == 11:
                if r[t]:
                    r[d] = r[s]
            elif fn == 16:
                r[d] = self.hi
            elif fn == 18:
                r[d] = self.lo
            elif fn in (24, 25):
                product = (
                    (signed(r[s], 32) * signed(r[t], 32))
                    if fn == 24
                    else ((r[s] & 0xFFFFFFFF) * (r[t] & 0xFFFFFFFF))
                )
                self.lo, self.hi = signed(product, 32), signed(product >> 32, 32)
                r[d] = self.lo
            elif fn in (26, 27):
                x, y = (
                    (signed(r[s], 32), signed(r[t], 32))
                    if fn == 26
                    else (r[s] & 0xFFFFFFFF, r[t] & 0xFFFFFFFF)
                )
                self.lo = math.trunc(x / y)
                self.hi = x - y * self.lo
            elif fn in (32, 33):
                r[d] = signed(r[s] + r[t], 32)
            elif fn == 35:
                r[d] = signed(r[s] - r[t], 32)
            elif fn == 36:
                r[d] = r[s] & r[t]
            elif fn == 37:
                r[d] = r[s] | r[t]
            elif fn == 38:
                r[d] = r[s] ^ r[t]
            elif fn == 42:
                r[d] = int(r[s] < r[t])
            elif fn == 43:
                r[d] = int((r[s] & 0xFFFFFFFFFFFFFFFF) < (r[t] & 0xFFFFFFFFFFFFFFFF))
            elif fn in (44, 45):
                r[d] = signed(r[s] + r[t], 64)
            else:
                raise NotImplementedError(f"{pc:#x} {op:#010x} SPECIAL {fn}")
        elif code in (2, 3):
            if code == 3:
                r[31] = pc + 8
            return ((pc + 4) & 0xF0000000) | ((op & 0x3FFFFFF) << 2)
        elif code in (4, 5, 6, 7, 20, 21, 22, 23):
            condition = [r[s] == r[t], r[s] != r[t], r[s] <= 0, r[s] > 0][
                (code - 4) & 3
            ]
            if condition:
                return dest
            if code >= 20:
                return -1
        elif code == 1:
            if t not in (0, 1, 2, 3):
                raise NotImplementedError(f"REGIMM {t} at {pc:#x}")
            if (r[s] >= 0) == bool(t & 1):
                return dest
            if t & 2:
                return -1
        elif code in (8, 9, 24, 25):
            r[t] = signed(addr, 32 if code < 24 else 64)
        elif code in (10, 11):
            r[t] = (
                int(r[s] < offset)
                if code == 10
                else int((r[s] & ((1 << 64) - 1)) < (offset & ((1 << 64) - 1)))
            )
        elif code == 12:
            r[t] = r[s] & imm
        elif code == 13:
            r[t] = r[s] | imm
        elif code == 14:
            r[t] = r[s] ^ imm
        elif code == 15:
            r[t] = signed(imm << 16, 32)
        elif code in (32, 33, 35, 36, 37, 39, 55):
            sizes = {32: 1, 33: 2, 35: 4, 36: 1, 37: 2, 39: 4, 55: 8}
            val = self.get(addr, sizes[code])
            r[t] = signed(val, sizes[code] * 8) if code in (32, 33, 35, 55) else val
        elif code in (40, 41, 43, 63):
            self.put(addr, {40: 1, 41: 2, 43: 4, 63: 8}[code], r[t])
        elif code == 49:
            f[t] = self.get(addr, 4)
        elif code == 57:
            self.put(addr, 4, f[t])
        elif code == 17:
            if s == 0:
                r[t] = signed(f[d], 32)
            elif s == 4:
                f[d] = r[t] & 0xFFFFFFFF
            elif s == 8:
                if self.condition == bool(t & 1):
                    return dest
                if t & 2:
                    return -1
            elif s == 20 and fn == 32:
                f[sh] = fbits_trunc(signed(f[d], 32))
            elif s == 16:
                a, b = f[d], f[t]
                if fn == 0:
                    f[sh] = add_bits(a, b)
                elif fn == 1:
                    f[sh] = add_bits(a, b ^ 0x80000000)
                elif fn == 2:
                    f[sh] = fbits_trunc(fvalue(a) * fvalue(b))
                elif fn == 3:
                    f[sh] = fbits_trunc(fvalue(a) / fvalue(b))
                elif fn == 4:
                    f[sh] = fbits_trunc(math.sqrt(fvalue(a)))
                elif fn == 5:
                    f[sh] = a & 0x7FFFFFFF
                elif fn == 6:
                    f[sh] = a
                elif fn == 7:
                    f[sh] = a ^ 0x80000000
                elif fn == 36:
                    f[sh] = math.trunc(fvalue(a)) & 0xFFFFFFFF
                elif fn in (48, 50, 52, 54, 60, 62):
                    x, y = fvalue(a), fvalue(b)
                    self.condition = (x < y if fn & 4 else False) or (
                        x == y if fn & 2 else False
                    )
                else:
                    raise NotImplementedError(f"{pc:#x} {op:#010x} FP {fn}")
            else:
                raise NotImplementedError(f"{pc:#x} {op:#010x} COP1 fmt {s}")
        else:
            raise NotImplementedError(f"{pc:#x} {op:#010x} opcode {code}")
        return None

    def gears(self, sparse, speed, init=255):
        for address, value in self.stock_writable_words.items():
            self.put(address, 4, value)
        self.mem[EQ : EQ + 0x2000] = bytes(0x2000)
        self.mem[SP - 0x1000 : SP] = bytes(0x1000)
        self.mem[OUT : OUT + 24] = bytes([init]) * 24
        for address, value in sparse.items():
            offset = int(address, 16)
            raw = bytes.fromhex(value)
            self.mem[EQ + offset : EQ + offset + len(raw)] = raw
        self.r = [0] * 32
        self.f = [0] * 32
        self.lo = self.hi = 0
        self.condition = False
        self.r[4:8] = [EQ, speed, OUT, 1]
        self.r[29], self.r[31] = SP, STOP
        steps = self.run(ENTRY)
        return list(struct.unpack_from("<12h", self.mem, OUT)), steps

    def run(self, entry):
        pc, pending = entry, None
        steps = 0
        while pc != STOP and steps < 10000:
            if not 0x100000 <= pc < 0x617A14 or pc % 4:
                raise ValueError(f"unexpected instruction fetch {pc:#x}")
            outcome = self.exec(pc, self.get(pc, 4))
            self.r[0] = 0
            steps += 1
            if pending is not None:
                if outcome is not None:
                    raise ValueError(f"control transfer in delay slot at {pc:#x}")
                pc, pending = pending, None
            elif outcome == -1:
                pc += 8
            else:
                pc += 4
                pending = outcome
        if pc != STOP:
            raise RuntimeError("opcode budget exceeded")
        return steps

    def variator(self, mode, relative_minimum, angular_speed):
        self.mem[EQ:SP] = bytes(SP - EQ)
        self.put(EQ + 18, 1, mode)
        self.put(EQ + 2, 1, 2)
        self.put(EQ + 48, 2, 5800)  # Controlled target, not a stock calibration claim.
        struct.pack_into("<f", self.mem, EQ + 72, relative_minimum)
        struct.pack_into("<2f", self.mem, OUT, angular_speed, 1.0)
        self.r = [0] * 32
        self.f = [0] * 32
        self.lo = self.hi = 0
        self.condition = False
        self.r[4:7] = [EQ, OUT, OUT + 4]
        self.r[29], self.r[31] = SP, STOP
        self.run(0x3F1FB0)
        speed, multiplier = struct.unpack_from("<2f", self.mem, OUT)
        return self.r[2], speed, multiplier


def case_params(case):
    return {
        "0xbd": f"{case['redline']:02x}",
        "0x150": struct.pack("<H", case["final_ratio"]).hex(),
        "0x155": f"{case['count']:02x}",
        "0x1c8": bytes(
            [case["width"]] * 2 + [case["rim"]] * 2 + [case["sidewall"]] * 2
        ).hex(),
        "0x1e6": bytes([case["adjust"] & 255] * 2 + [case["percent"]] * 2).hex(),
    }


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def checked(path, expected):
    data = path.read_bytes()
    require(digest(data) == expected, f"SHA-256 mismatch for {path}")
    return data


def select_stock(directory, decoder, catalog):
    """Join the selected catalog by native variation ID and stock parts, without the extractor."""
    expected_sizes = {
        "GENERIC_CAR": 24,
        "DEFAULT_PARTS": 208,
        "GEAR": 45,
        "ENGINE": 113,
        "DRIVETRAIN": 21,
        "FRONTTIRE": 59,
        "REARTIRE": 57,
        "TIRESIZE": 4,
    }
    tables = {name: decoder.Table(directory, name) for name in expected_sizes}
    require(
        all(tables[name].row_size == size for name, size in expected_sizes.items()),
        "unexpected GT4_EU2560 engineering table sizes",
    )
    names = tables["GENERIC_CAR"].by_label()
    parts = tables["DEFAULT_PARTS"].by_id()
    variants = decoder.Table(directory, "CAR_VARIATION_british").by_label()
    records = decoder.Table(directory, "VARIATIONbritish").by_id()
    text = decoder.strings(directory / "british_StrDB.sdb")
    rows = {name: table.by_id() for name, table in tables.items()}

    variant_by_code = {}
    for label in names.keys() & variants.keys():
        (variant_index,) = struct.unpack_from("<i", variants[label])
        (text_index,) = struct.unpack_from("<I", records[variant_index])
        code = text[text_index]
        require(code not in variant_by_code, f"ambiguous stock variation {code}")
        variant_by_code[code] = label

    stock = {}
    variators = {}
    flag_counts = {0: 0, 1: 0}
    transmission_modes = dict.fromkeys(range(5), 0)
    gear_ids = set()
    selected = [car for car in catalog["cars"] if car["game"] == "gran-turismo-4"]
    require(len(selected) == 730, "expected 730 selected GT4 catalog identities")
    for car in selected:
        code = car["code"].removeprefix("GT4_").lower()
        label = variant_by_code[code]
        (part_id,) = struct.unpack_from("<i", names[label])
        part_keys = {
            kind: row for row, kind in struct.iter_unpack("<ii", parts[part_id])
        }

        def chosen(name, part_keys=part_keys):
            return rows[name][part_keys[tables[name].table_id]]

        def tire(name):
            (size_id,) = struct.unpack_from("<i", chosen(name))
            return rows["TIRESIZE"][size_id]

        gear = chosen("GEAR")
        mode, count, flag = gear[35:38]
        require(
            flag in flag_counts, f"unknown selected gear flag {flag} for {car['id']}"
        )
        require(
            mode in transmission_modes,
            f"unknown selected transmission mode {mode} for {car['id']}",
        )
        flag_counts[flag] += 1
        transmission_modes[mode] += 1
        if mode == 1:
            variators[car["id"]] = {
                "gear_id": part_keys[tables["GEAR"].table_id],
                "gear_record_hex": gear.hex(),
            }
        if flag == 0:
            continue
        require(
            not any(gear[:24]) and gear[41] == 0,
            f"unsupported flagged gearing for {car['id']}",
        )
        gear_id = part_keys[tables["GEAR"].table_id]
        require(gear_id not in gear_ids, f"duplicate flagged stock gear row {gear_id}")
        gear_ids.add(gear_id)
        engine = chosen("ENGINE")
        drive = chosen("DRIVETRAIN")
        front, rear = tire("FRONTTIRE"), tire("REARTIRE")
        lower, upper, final = struct.unpack_from("<3H", gear, 24)
        minimum, maximum, stock_speed = gear[38:41]
        require(
            minimum <= stock_speed <= maximum,
            f"out-of-range stock speed for {car['id']}",
        )
        require(
            lower <= final <= upper, f"out-of-range stock final gearing for {car['id']}"
        )
        stock[car["id"]] = {
            "count": count,
            "final_milli": final,
            "speed_kmh": stock_speed * 10,
            "input": {
                "0xbd": bytes([engine[81]]).hex(),
                "0x128": bytes([drive[16], drive[17], drive[20]]).hex(),
                "0x150": struct.pack("<H", final).hex(),
                "0x155": bytes([count]).hex(),
                "0x1c8": bytes(
                    [front[3], rear[3], front[2], rear[2], front[0], rear[0]]
                ).hex(),
            },
        }
    require(flag_counts == {0: 603, 1: 127}, f"stock flag counts differ: {flag_counts}")
    return stock, flag_counts, transmission_modes, variators


def compare_variators(variators, donor):
    exported = {
        car_id
        for car_id, profile in donor.items()
        if car_id.startswith("gran-turismo-4/") and "cvt" in profile
    }
    require(
        exported == variators.keys(), "the stock CVT export differs from native mode 1"
    )
    for car_id, row in variators.items():
        gear = bytes.fromhex(row["gear_record_hex"])
        maximum, minimum = struct.unpack_from("<2h", gear)
        reverse = struct.unpack_from("<h", gear, 22)[0]
        final = struct.unpack_from("<h", gear, 28)[0]
        profile = donor[car_id]
        require(
            profile["cvt"] == {"max_ratio": maximum / 1000, "min_ratio": minimum / 1000}
            and profile["final_drive"] == final / 1000
            and profile["reverse_ratio"] == reverse / 1000
            and "gears" not in profile,
            f"native mode-1 CVT export differs for {car_id}",
        )


def compare_original_variator(cpu, variators):
    controls = 0
    for mode in (0, 2, 3, 4):
        require(
            cpu.variator(mode, 0.17, 1200.0) == (0, 1200.0, 1.0),
            f"mode {mode} unexpectedly invoked the original type-1 variator",
        )
        controls += 1
    for car_id, row in variators.items():
        maximum, minimum = struct.unpack_from(
            "<2h", bytes.fromhex(row["gear_record_hex"])
        )
        relative_minimum = minimum / maximum
        for speed, expected in (
            (300.0, 1.0),
            (1200.0, 5800.0 * fvalue(0x3DD6774E) / 1200.0),
            (5000.0, relative_minimum),
        ):
            active, _, multiplier = cpu.variator(1, relative_minimum, speed)
            require(
                active == 1 and abs(multiplier - expected) < 1e-7,
                f"original mode-1 ratio differs for {car_id} at {speed}",
            )
            controls += 1
    return controls


def compare_play(cpu, play):
    cases = [case for case in play["cases"] if case["kind"] == "auto_gears"]
    require(len(cases) == 24, "expected 24 archived auto-gear controls")
    for case in cases:
        observed, _ = cpu.gears(case_params(case), case["speed"])
        expected = list(
            struct.unpack(
                "<12h",
                b"".join(
                    int(word, 16).to_bytes(4, "little") for word in case["output_bits"]
                ),
            )
        )
        require(
            observed == expected,
            f"Play output differs at n={case['count']} speed={case['speed']}",
        )
    return len(cases)


def compare_stock(cpu, stock, donor_asset):
    runs = {}
    steps = []
    for car, row in sorted(stock.items()):
        result, executed = cpu.gears(row["input"], row["speed_kmh"])
        count = row["count"]
        active = result[: count + 1]
        require(
            result[count + 1 :] == [-1] * (11 - count),
            f"unexpected tail write for {car}",
        )
        donor = donor_asset[car]
        projected = [donor["reverse_ratio"], *donor["gears"]]
        exact_ratios = [ratio / 1000 for ratio in active]
        require(
            donor["gear_count"] == count and projected == exact_ratios,
            f"generated ratios differ for {car}: {exact_ratios} vs {projected}",
        )
        require(
            donor["final_drive"] == row["final_milli"] / 1000,
            f"stock final differs for {car}",
        )
        runs[car] = active
        steps.append(executed)
    return runs, steps


def gearbox_projection(donor, generated, variators):
    generated = set(generated)
    variators = set(variators)
    require(
        len(generated) == 127 and len(variators) == 3 and not generated & variators,
        "Unexpected GT4 gearbox projection cohorts",
    )
    rows = {}
    for car_id in sorted(generated):
        row = donor[car_id]
        require(
            row["gear_count"] == len(row["gears"]),
            f"Wrong declared gear count for {car_id}",
        )
        rows[car_id] = {
            field: row[field]
            for field in ("gear_count", "gears", "reverse_ratio", "final_drive")
        }
    for car_id in sorted(variators):
        row = donor[car_id]
        require("gears" not in row, f"Fixed gear steps exported for CVT: {car_id}")
        rows[car_id] = {
            field: row[field] for field in ("cvt", "reverse_ratio", "final_drive")
        }
    return rows


def projection_digest(projection):
    return digest(
        json.dumps(projection, sort_keys=True, separators=(",", ":")).encode()
    )


def stock_catalog_projection(catalog):
    rows = {
        row["id"]: row["code"]
        for row in catalog["cars"]
        if row["game"] == "gran-turismo-4"
    }
    require(len(rows) == 730, "Unexpected GT4 catalog identity count")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--elf", required=True, type=Path, help="local retained original CORE.elf"
    )
    parser.add_argument(
        "--specdb", required=True, type=Path, help="local retail GT4_EU2560 SpecDB"
    )
    parser.add_argument(
        "--decoder",
        required=True,
        type=Path,
        help="local carmodels/tools/gt4_specdb.py",
    )
    parser.add_argument("--play-controls", required=True, type=Path)
    parser.add_argument("--m3-receipt", required=True, type=Path)
    parser.add_argument(
        "--catalog", default=ROOT / "assets/cars/catalog.json", type=Path
    )
    parser.add_argument(
        "--donor-stock", default=ROOT / "assets/gt_stock.json", type=Path
    )
    args = parser.parse_args()
    try:
        manifest = json.loads(MANIFEST.read_text())
        elf = checked(args.elf, ELF_SHA)
        play = json.loads(checked(args.play_controls, manifest["play_controls_sha256"]))
        receipt = json.loads(
            checked(args.m3_receipt, manifest["play_m3_receipt_sha256"])
        )
        decoder_source = checked(args.decoder, manifest["decoder_sha256"])
        for filename, sha256 in manifest["specdb_files"].items():
            checked(args.specdb / filename, sha256)
        decoder = ModuleType("fixture_specdb")
        # Load the bytes already checked against the manifest instead of reading a cached .pyc.
        exec(compile(decoder_source, str(args.decoder), "exec"), vars(decoder))  # noqa: S102
        catalog = json.loads(args.catalog.read_bytes())
        donor = json.loads(args.donor_stock.read_bytes())
        rows, flags, modes, variators = select_stock(args.specdb, decoder, catalog)
        cpu = Machine(elf)
        controls = compare_play(cpu, play)
        runs, steps = compare_stock(cpu, rows, donor)
        compare_variators(variators, donor)
        variator_controls = compare_original_variator(cpu, variators)
        m3_id = "gran-turismo-4/gt4_bmw_0003"
        expanded = bytes.fromhex(receipt["outputs"]["expanded"]["hex"])
        for address, content in rows[m3_id]["input"].items():
            offset = int(address, 16)
            length = len(content) // 2
            require(
                expanded[offset : offset + length].hex() == content,
                f"M3 input differs at {address}",
            )
        equipment = bytes.fromhex(receipt["outputs"]["equipment"]["hex"])
        require(
            runs[m3_id] == list(struct.unpack_from("<7h", equipment, 0x110)),
            "original-executed M3 stock ratios differ",
        )
        report = {
            "source_region": manifest["specdb_region"],
            "original_elf_sha256": ELF_SHA,
            "original_play_elf_sha256": play["target_sha256"],
            "stock_catalog_identities_sha256": projection_digest(
                stock_catalog_projection(catalog)
            ),
            "donor_transmission_fields_sha256": projection_digest(
                gearbox_projection(donor, rows, variators)
            ),
            "specdb_manifest_sha256": digest(MANIFEST.read_bytes()),
            "original_entry": hex(ENTRY),
            "stock_flag_counts": flags,
            "stock_transmission_mode_counts": modes,
            "stock_variator_records": dict(sorted(variators.items())),
            "original_variator_controls_equal": variator_controls,
            "play_controls_equal_all_12_words": controls,
            "archived_m3_equal_sparse_input_bytes": sum(
                len(value) // 2 for value in rows[m3_id]["input"].values()
            ),
            "archived_m3_equal_active_ratio_slots": len(runs[m3_id]),
            "stock_rows_equal_forward_and_reverse": len(runs),
            "stock_active_ratio_slots_equal": sum(map(len, runs.values())),
            "stock_generated_ids": sorted(runs),
            "stock_instruction_count_min_max": [min(steps), max(steps)],
            "stock_result_sha256": digest(
                json.dumps(runs, sort_keys=True, separators=(",", ":")).encode()
            ),
        }
        print(json.dumps(report, indent=2))
    except (
        KeyError,
        NotImplementedError,
        OSError,
        RuntimeError,
        ValueError,
        struct.error,
    ) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()

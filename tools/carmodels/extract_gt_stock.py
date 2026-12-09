#!/usr/bin/env python3
"""Generate assets/gt_stock.json from the local carmodels donor extracts.

GT4 CHASSIS.percentageF, TIRESIZE, and the older RACINGMODIFY chassis fields:
https://nenkai.github.io/gt-modding-hub/concepts/specdb/#chassis
https://nenkai.github.io/gt-modding-hub/concepts/specdb/#tiresize
https://github.com/Nenkai/PDTools/blob/ffe0bb26/PDTools.SpecDB/Core/Mapping/Tables/RacingModify.cs

Manufacturer tire, width, and track controls for BMW M3 '04, Acura NSX '91
and Mazda 787B '91:
https://myair-bdr.bmwgroup.com/static/manual/RadReif/RadReif/00/M-GmbH/MJ2004/e46m3_2004.htm
https://www.press.bmwgroup.com/italy/article/attachment/T0082320IT/125300#page=10
https://acuranews.com/en-US/releases/1991-acura-nsx-specifications
https://www.mazda.com/en/experience/mspr/motorsports/lemans/mazda787b/
"""

import argparse
import json
import math
import struct
import sys
from bisect import bisect_right
from pathlib import Path

from gt1_overhang import add_overhangs
from gt1_race_body import read_default_reverse_ratios, read_race_bodies
from gt1_race_powertrain import read_race_powertrain
from gt4_generated_gears import stock_gear_fields
from gt4_iso import (
    MODEL_CODE_TO_US_LABEL,
    load_specdb_context,
    open_dir_specdb,
    open_iso_specdb,
)
from gt4_overhang import RECEIPT as GT4_OVERHANG_RECEIPT, add_gt4_overhangs, read_receipt

REPO = Path(__file__).resolve().parents[2]
GT1 = "gran-turismo"
GT4 = "gran-turismo-4"
GT1_METADATA = Path("games/gran-turismo/cars/_metadata")
GT4_SPECDB = Path("games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560")
KW_PER_PS = 0.73549875
NM_PER_KGFM = 9.80665
DRIVE_LAYOUTS = ("FR", "FF", "4WD", "MR", "RR")
FRONT_DRIVE_FRACTIONS = {"FF": 1.0, "4WD": 0.5, "FR": 0.0, "MR": 0.0, "RR": 0.0}


def native_height_fields(height_mm, source):
    if height_mm <= 0:
        return {}
    return {"height_m": height_mm / 1000, "height_source": source}


def drive_fields(layout, awd_front_pct=None):
    if layout == "4WD":
        if awd_front_pct is not None and 0 < awd_front_pct <= 100:
            return {"front_drive_fraction": round(awd_front_pct / 100, 4)}
        return {"front_drive_fraction": 0.5, "front_drive_fraction_estimated": True}
    return {"front_drive_fraction": FRONT_DRIVE_FRACTIONS[layout]}


def gt1_render_wheelbase(archive, code):
    day = (archive / f"_{code}/day/model.car").read_bytes()
    night = (archive / f"_{code}/night/model.car").read_bytes()
    if (
        len(day) < 56 or len(night) < 56
        or day[:11] != b"@(#)GT-CAR\0"
        or night[:11] != b"@(#)GT-CAR\0"
        or day[16:56] != night[16:56]
    ):
        raise ValueError(f"GT1 CAR wheel header differs for {code}")
    # GTMAIN 0x8007144c and GTMENU 0x80033860 consume four Q12 anchors.
    wheel = struct.unpack_from("<16h", day, 16)
    if wheel[2] != wheel[6] or wheel[10] != wheel[14] or wheel[2] <= wheel[10]:
        raise ValueError(f"GT1 CAR wheel anchors differ for {code}")
    return round((wheel[2] - wheel[10]) / 4096, 6)


def read_gt1(carmodels):
    from gt_metadata import load_database

    folder = carmodels / GT1_METADATA
    database = load_database(folder)
    spec_rows = (folder / "sections/13.bin").read_bytes()
    reverse_ratios = read_default_reverse_ratios(folder)
    profiles = {}
    for code, spec in database["specs"].items():
        offset = 24 + 424 * spec["spec_index"]
        if spec_rows[offset:offset + 6] != code.encode("ascii") + b"\0":
            raise ValueError(f"GT1 SPEC identity mismatch for {code}")
        count = spec_rows[offset + 0x2A]
        *forward, final = struct.unpack_from("<8H", spec_rows, offset + 0x1A)
        if not (0 < count <= len(forward) and all(forward[:count]) and not any(forward[count:]) and final > 0):
            raise ValueError(f"Invalid GT1 SPEC ratio tuple for {code}")

        values = spec["specifications"]
        catalog_code = "GT_SIMULATION__" + code.upper().replace("-", "_")
        if catalog_code in profiles:
            raise ValueError(f"GT1 code collision for {code}")
        profile = {
            "source": "GT1 stock game data",
            "length_m": values["length_mm"] / 1000,
            "width_m": values["width_mm"] / 1000,
            **native_height_fields(values["height_mm"], "GT1 original native SPEC exterior height"),
            "wheelbase_m": values["wheelbase_mm"] / 1000,
            "front_track_m": values["front_tread_mm"] / 1000,
            "rear_track_m": values["rear_tread_mm"] / 1000,
            "rear_track_source": "GT1 native SPEC rear tread",
            "mass_kg": values["mass_kg"],
            "power_kw": round(values["power_raw"] * KW_PER_PS, 6),
            "power_rpm": values["power_rpm"],
            **drive_fields(values["drive"]),
            "gear_count": count,
            "gears": [value / 1000 for value in forward[:count]],
            "final_drive": final / 1000,
        }
        if code in reverse_ratios:
            profile["reverse_ratio"] = reverse_ratios[code]
        if values["torque_kgm"] > 0:
            profile["torque_nm"] = round(values["torque_kgm"] * NM_PER_KGFM, 6)
            if values["torque_rpm"] > 0:
                profile["torque_rpm"] = values["torque_rpm"]
        profiles[catalog_code] = profile
    # Body-only records retain their native render wheelbase. Add invariant
    # mechanical fields where original RACING equipment selects that body.
    race_bodies = read_race_bodies(folder)
    race_powertrains = read_race_powertrain(folder)
    for code in sorted(set(database["native_codes"]) - database["specs"].keys()):
        catalog_code = "GT_SIMULATION__" + code.upper().replace("-", "_")
        if catalog_code in profiles:
            raise ValueError(f"GT1 code collision for {code}")
        profile = {
            "source": "GT1 render wheelbase + class estimates",
            "wheelbase_m": gt1_render_wheelbase(folder.parent / "simulation", code),
        }
        if race_fields := race_bodies.get(code):
            profile["source"] = "GT1 native racing-modification chassis + estimates"
            if "mass_kg" in race_fields:
                profile["mass_kg"] = race_fields["mass_kg"]
            for output, original in (
                ("width_m", "width_mm"),
                ("front_track_m", "front_tread_mm"),
                ("rear_track_m", "rear_tread_mm"),
            ):
                if original in race_fields:
                    profile[output] = race_fields[original] / 1000
            if "rear_track_m" in profile:
                profile["rear_track_source"] = "GT1 native RACING rear tread"
            profile.update(race_powertrains[code])
        profiles[catalog_code] = profile
    return profiles


def calibrated_gt4_curve(engine, profile):
    # EU2560 ENGINE pairs signed kgf·m × 100 with RPM ÷ 100. The stored
    # simulation map can differ from the car's own displayed stock ratings.
    size = engine[84]
    if not 1 <= size <= 24 or engine[111] == 0:
        return None
    rev_limit = profile.get("redline_rpm", 0)
    rpms = [rpm * 100 for rpm in engine[85:109][:size]]
    torques = [
        raw * (NM_PER_KGFM / 100) * (engine[111] / 100)
        for raw in struct.unpack_from("<24h", engine, 30)[:size]
    ]
    if any(a >= b for a, b in zip(rpms, rpms[1:])) or any(torque < 0 for torque in torques):
        return None

    power_kw = profile.get("power_kw", 0)
    torque_nm = profile.get("torque_nm", 0)
    power_rpm = profile.get("power_rpm", 0)
    torque_rpm = profile.get("torque_rpm", 0)
    end_rpm = min(rpms[-1], rev_limit)
    if not (power_kw > 0 and torque_nm > 0 and rpms[0] <= torque_rpm < power_rpm <= end_rpm):
        return None
    power_torque = power_kw * 60_000 / (power_rpm * math.tau)
    if power_torque > torque_nm or torque_nm * torque_rpm * math.tau / 60_000 > power_kw:
        return None

    def donor_torque(rpm):
        upper = bisect_right(rpms, rpm)
        if upper == len(rpms):
            return torques[-1]
        fraction = (rpm - rpms[upper - 1]) / (rpms[upper] - rpms[upper - 1])
        return torques[upper - 1] + (torques[upper] - torques[upper - 1]) * fraction

    donor_at_torque_peak = donor_torque(torque_rpm)
    donor_at_power_peak = donor_torque(power_rpm)
    if min(donor_at_torque_peak, donor_at_power_peak) <= 0:
        return None
    torque_scale = torque_nm / donor_at_torque_peak
    power_scale = power_torque / donor_at_power_peak
    if not (0.70 <= torque_scale <= 1.30 and 0.70 <= power_scale <= 1.30):
        return None
    if abs(torque_scale - power_scale) > 0.05 * max(torque_scale, power_scale):
        return None

    knots = sorted(set([rpm for rpm in rpms if rpm <= end_rpm] + [torque_rpm, power_rpm, end_rpm]))
    curve = []
    for rpm in knots:
        blend = max(0.0, min(1.0, (rpm - torque_rpm) / (power_rpm - torque_rpm)))
        scale = torque_scale + (power_scale - torque_scale) * blend
        torque = scale * donor_torque(rpm)
        max_torque = min(torque_nm, power_kw * 60_000 / (max(rpm, 1) * math.tau))
        if torque > 1.06 * max_torque:
            return None
        curve.append([rpm, round(min(torque, max_torque), 6)])
    return curve


def gt4_mtrc_motor_map(engine):
    # The fuel-cell MTRC stock ENGINE has zero display ratings, but it has a
    # populated simulation map. Apply torquevol in percent before converting
    # hundredths of kgf·m to N·m. These are virtual shaft values from the donor.
    count = engine[84]
    multiplier = engine[111] * NM_PER_KGFM / 10_000
    knots = [
        (rpm * 100, raw_torque * multiplier)
        for rpm, raw_torque in zip(engine[85:109][:count], struct.unpack_from("<24h", engine, 30)[:count])
    ]
    if (
        len(knots) != 14
        or struct.unpack_from("<2h", engine, 26) != (0, 0)
        or [rpm for rpm, _ in knots[:3]] != [1000, 1500, 2000]
        or len({torque for _, torque in knots[:3]}) != 1
        or knots[-1][0] != engine[81] * 100
        or any(r0 >= r1 for (r0, _), (r1, _) in zip(knots, knots[1:]))
        or any(torque <= 0 for _, torque in knots)
    ):
        raise ValueError("Unexpected MTRC motor map")
    # The three lowest observed points sit on a plateau. Extend it to rest
    # since the donor table does not expose lower-speed data.
    knots.insert(0, (0, knots[0][1]))
    return {
        "source": "GT4 stock MTRC motor map + zero-speed torque estimate",
        **gt4_map_ratings(knots),
    }


def gt4_map_ratings(knots):
    power_candidates = [(rpm * torque, rpm) for rpm, torque in knots]
    for (r0, t0), (r1, t1) in zip(knots, knots[1:]):
        slope = (t1 - t0) / (r1 - r0)
        if slope < 0:
            peak_rpm = (slope * r0 - t0) / (2 * slope)
            if r0 < peak_rpm < r1:
                power_candidates.append((peak_rpm * (t0 + slope * (peak_rpm - r0)), peak_rpm))
    power, rpm = max(power_candidates)
    peak_torque = max(torque for _, torque in knots)
    return {
        "power_kw": round(power * math.tau / 60_000, 6),
        "power_rpm": round(rpm, 6),
        "torque_nm": round(peak_torque, 6),
        "torque_rpm": next(rpm for rpm, torque in knots if torque == peak_torque),
        "torque_curve": [[rpm, round(torque, 6)] for rpm, torque in knots],
    }


def gt4_unrated_engine_map(engine):
    """Return peak estimates over the stock ENGINE samples through the limiter."""
    count = engine[84]
    rev_limit = engine[81] * 100
    multiplier = engine[111] * NM_PER_KGFM / 10_000
    if not 2 <= count <= 24 or multiplier <= 0:
        return None

    knots = [
        (rpm * 100, torque * multiplier)
        for rpm, torque in zip(engine[85:85 + count], struct.unpack_from("<24h", engine, 30)[:count])
    ]
    if not 0 < knots[0][0] < rev_limit <= knots[-1][0]:
        return None
    if any(r0 >= r1 for (r0, _), (r1, _) in zip(knots, knots[1:])):
        return None
    if any(torque <= 0 for _, torque in knots):
        return None

    end = bisect_right([rpm for rpm, _ in knots], rev_limit)
    if knots[end - 1][0] < rev_limit:
        low_rpm, low_torque = knots[end - 1]
        high_rpm, high_torque = knots[end]
        fraction = (rev_limit - low_rpm) / (high_rpm - low_rpm)
        knots[end] = (rev_limit, low_torque + (high_torque - low_torque) * fraction)
        end += 1
    return gt4_map_ratings(knots[:end])


def gt4_truncate_f32(value):
    fraction, exponent = math.frexp(value)
    return math.ldexp(math.trunc(math.ldexp(fraction, 24)), exponent - 24)


def gt4_spring_rate(rate, lever):
    """0x360b60 multiplies three positive binary32 operands toward zero."""
    rate_n_m = gt4_truncate_f32(rate * float.fromhex("0x1.e9fffcp+9"))
    lever_factor = gt4_truncate_f32(lever * float.fromhex("0x1.47ae14p-7"))
    return gt4_truncate_f32(rate_n_m * lever_factor)


def gt4_brake_torque(value):
    """Per-wheel hardware gain from 0x362378–0x3623a0 and 0x36240c–44."""
    return gt4_truncate_f32(value * 10 * float.fromhex("0x1.399998p+3"))


def gt4_tire_radius(tire):
    """Nominal stock outer radius in metres (ordinary 0x34ba30 path)."""
    return round(
        (tire["rim_inches"] * 12.7 + tire["width_mm"] * tire["aspect"] / 100) / 1000,
        6,
    )


def gt4_gearset_reduction(gear):
    # The expanded drivetrain builder copies GEAR +30 and +41 into
    # +0x152/+0x154. The ratio resolver uses only modes 1, 2 and 3.
    layout = {1: "series", 2: "upper_gears", 3: "middle_gears"}.get(gear[41])
    secondary = struct.unpack_from("<h", gear, 30)[0]
    if layout is not None and secondary >= 500:
        return {"layout": layout, "ratio": secondary / 1000}
    return None


def gt4_cvt_fields(gear):
    # GEAR[35] becomes the runtime transmission mode at 0x441ed8.
    # Mode 1 consumes the stock forward endpoints as a variable ratio.
    if gear[35] != 1:
        return None
    maximum, minimum = struct.unpack_from("<2h", gear)
    reverse, final_min, final_max, final, secondary = struct.unpack_from("<5h", gear, 22)
    if (
        gear[36:38] != bytes((2, 0))
        or gear[41] != 0
        or secondary != 0
        or not (100 <= minimum < maximum and reverse >= 100)
        or not (final_min == final_max == final and final >= 500)
    ):
        raise ValueError("Unsupported GT4 stock variator")
    return {
        "cvt": {"min_ratio": minimum / 1000, "max_ratio": maximum / 1000},
        "reverse_ratio": reverse / 1000,
        "final_drive": final / 1000,
    }


def gt4_fixed_gear_fields(gear, count):
    # The native constructor at 0x34b0dc bounds the loop by GEAR[36].
    # At 0x34b190 a forward slot under 100 ends the set after first gear.
    first, *remaining = struct.unpack_from(f"<{count}h", gear)
    reverse = struct.unpack_from("<h", gear, 22)[0]
    if min(first, reverse) < 100:
        raise ValueError("Unsupported GT4 fixed first or reverse ratio")
    ratios = [first]
    for ratio in remaining:
        if ratio < 100:
            break
        ratios.append(ratio)
    return {
        "gear_count": len(ratios),
        "gears": [ratio / 1000 for ratio in ratios],
        "reverse_ratio": reverse / 1000,
    }


def gt4_rpm_value(label):
    """Parse a GT4 UnistrDB RPM string, including plateau ranges like '3500-5500'."""
    if label.isdigit():
        return int(label)
    parts = label.split("-")
    if len(parts) == 2 and all(p.isdigit() for p in parts):
        low, high = int(parts[0]), int(parts[1])
        if 0 < low < high:
            return (low + high) // 2
    return None


def gt4_native_engine_map(engine, profile):
    """Return GT4's own native ENGINE simulation torque curve (clipped at revlimit)."""
    estimate = gt4_unrated_engine_map(engine)
    if estimate is None:
        count = engine[84]
        multiplier = engine[111] * NM_PER_KGFM / 10_000
        if not 2 <= count <= 24 or multiplier <= 0:
            return None
        knots = [
            (rpm * 100, torque * multiplier)
            for rpm, torque in zip(engine[85:85 + count], struct.unpack_from("<24h", engine, 30)[:count])
            if rpm > 0 and torque > 0
        ]
        if len(knots) < 2 or any(r0 >= r1 for (r0, _), (r1, _) in zip(knots, knots[1:])):
            return None
        estimate = gt4_map_ratings(knots)
    result = {"torque_curve": estimate["torque_curve"]}
    for field in ("power_kw", "power_rpm", "torque_nm", "torque_rpm"):
        if field not in profile:
            result[field] = estimate[field]
    return result


def read_gt4(carmodels, published_ratings, gt4_iso=None):
    from gt4_specdb import Table, car_specs, strings

    folder = carmodels / GT4_SPECDB
    expected_sizes = {
        "GENERIC_CAR": 24, "DEFAULT_PARTS": 208, "ENGINE": 113,
        "DRIVETRAIN": 21, "GEAR": 45, "CHASSIS": 37, "RACINGMODIFY": 29,
        "SUSPENSION": 111, "BRAKE": 6,
    }
    tables = {name: Table(folder, name) for name in expected_sizes}
    if any(tables[name].row_size != size for name, size in expected_sizes.items()):
        raise ValueError("Unexpected GT4 EU2560 row layout")

    iso_ctx = load_specdb_context(open_iso_specdb(gt4_iso)) if gt4_iso is not None else None
    iso_source_tag = f" ({iso_ctx['src'].disc_id} ISO)" if iso_ctx is not None else ""

    try:
        return _read_gt4_with_context(tables, folder, published_ratings, iso_ctx, iso_source_tag, car_specs, strings)
    finally:
        if iso_ctx is not None:
            iso_ctx["src"].close()


def _read_gt4_with_context(tables, folder, published_ratings, iso_ctx, iso_source_tag, car_specs, strings):
    cars = tables["GENERIC_CAR"].by_label()
    parts = tables["DEFAULT_PARTS"].by_id()
    engines = tables["ENGINE"].by_id()
    drivetrains = tables["DRIVETRAIN"].by_id()
    gears = tables["GEAR"].by_id()
    chassis_parts = tables["CHASSIS"].by_id()
    racing_parts = tables["RACINGMODIFY"].by_id()
    suspensions = tables["SUSPENSION"].by_id()
    brakes = tables["BRAKE"].by_id()
    text = strings(folder / "UnistrDB.sdb")
    profiles = {}
    for code, spec in car_specs(folder).items():
        # Prefer the user's GT4 ISO SpecDB for every car directly present in it;
        # retain PAL SpecDB for PAL-only/regional-receipt rows where the US ISO
        # carries a different regional vehicle variant.
        use_iso = iso_ctx is not None and code in iso_ctx["model_to_label"] and code != "hond0010"
        if use_iso:
            iso_label = iso_ctx["model_to_label"][code]
            crow = iso_ctx["cars"][iso_label]
            dp_id = struct.unpack_from("<i", crow, 0)[0]
            keys = {tid: rid for rid, tid in struct.iter_unpack("<ii", iso_ctx["rows"]["DEFAULT_PARTS"][dp_id])}
            tids = iso_ctx["tids"]
            rows = iso_ctx["rows"]
            engine = rows["ENGINE"][keys[tids["ENGINE"]]]
            drivetrain = rows["DRIVETRAIN"][keys[tids["DRIVETRAIN"]]]
            gear = rows["GEAR"][keys[tids["GEAR"]]]
            chassis = rows["CHASSIS"][keys[tids["CHASSIS"]]]
            racing = rows["RACINGMODIFY"][keys[tids["RACINGMODIFY"]]]
            suspension = rows["SUSPENSION"][keys[tids["SUSPENSION"]]]
            brake = rows["BRAKE"][keys[tids["BRAKE"]]]
            ft_row = rows["FRONTTIRE"][keys[tids["FRONTTIRE"]]]
            tc_row = rows["TIRECOMPOUND"].get(struct.unpack_from("<i", ft_row, 8)[0])
            active_text = iso_ctx["unistr"]
            car_category = crow[19]
        else:
            default_parts_id = struct.unpack_from("<i", cars[spec["label"]])[0]
            keys = {table_id: row_id for row_id, table_id in struct.iter_unpack("<ii", parts[default_parts_id])}
            engine = engines[keys[tables["ENGINE"].table_id]]
            drivetrain = drivetrains[keys[tables["DRIVETRAIN"].table_id]]
            gear = gears[keys[tables["GEAR"].table_id]]
            chassis = chassis_parts[keys[tables["CHASSIS"].table_id]]
            racing = racing_parts[keys[tables["RACINGMODIFY"].table_id]]
            suspension = suspensions[keys[tables["SUSPENSION"].table_id]]
            brake = brakes[keys[tables["BRAKE"].table_id]]
            tc_row = None
            if iso_ctx is not None and code in MODEL_CODE_TO_US_LABEL and MODEL_CODE_TO_US_LABEL[code] in iso_ctx["cars"]:
                iso_label = MODEL_CODE_TO_US_LABEL[code]
                iso_dp = struct.unpack_from("<i", iso_ctx["cars"][iso_label], 0)[0]
                iso_keys = {tid: rid for rid, tid in struct.iter_unpack("<ii", iso_ctx["rows"]["DEFAULT_PARTS"][iso_dp])}
                ft_row = iso_ctx["rows"]["FRONTTIRE"][iso_keys[iso_ctx["tids"]["FRONTTIRE"]]]
                tc_row = iso_ctx["rows"]["TIRECOMPOUND"].get(struct.unpack_from("<i", ft_row, 8)[0])
            active_text = text
            car_category = cars[spec["label"]][19]
        layout = DRIVE_LAYOUTS[drivetrain[16]]
        awd_front_pct = drivetrain[20] if layout == "4WD" else None
        power, torque = struct.unpack_from("<2h", engine, 26)
        power_rpm_id, torque_rpm_id = struct.unpack_from("<2i", engine, 16)
        final_drive = struct.unpack_from("<h", gear, 28)[0]
        gear_count, gear_flag = gear[36:38]
        profile = {
            "source": f"GT4 stock game data{iso_source_tag}",
            "length_m": spec["length_mm"] / 1000,
            **native_height_fields(spec["height_mm"], "GT4 original default CHASSIS exterior height"),
            "wheelbase_m": spec["wheelbase_mm"] / 1000,
            "mass_kg": spec["mass_kg"],
            # The stock CHASSIS stores percentageF as a whole percent.
            "front_weight": chassis[28] / 100,
            **drive_fields(layout, awd_front_pct),
        }
        if tc_row is not None and tc_row[1] > 0 and tc_row[1] != 135:
            # Normalize GT4 stock tire compound Mu against street baseline (135 = 1.0).
            profile["tire_mu"] = round(tc_row[1] / 135.0, 4)
        # In this GT4 revision the default RACINGMODIFY carries the chassis
        # dimensions. CHASSIS tread and VARIATION model bounds are distinct.
        front_track_mm, rear_track_mm, width_mm = struct.unpack_from("<3h", racing, 2)
        profile["width_m"] = width_mm / 1000
        if front_track_mm > 0:
            profile["front_track_m"] = front_track_mm / 1000
        if rear_track_mm > 0:
            profile["rear_track_m"] = rear_track_mm / 1000
        standard_wheels = (
            chassis[31] == 0
            and min(front_track_mm, rear_track_mm) > 0
            and max(spec["front_tire"]["rim_inches"], spec["rear_tire"]["rim_inches"]) <= 24
        )
        if standard_wheels:
            # Native reads stock BRAKE bytes as torque gains per wheel. Pair
            # them with the nominal radius of the corresponding stock axle.
            front_brake, rear_brake, handbrake = brake[3:6]
            if min(front_brake, rear_brake, handbrake) > 0:
                profile.update(
                    front_brake_torque_nm=gt4_brake_torque(front_brake),
                    rear_brake_torque_nm=gt4_brake_torque(rear_brake),
                    handbrake_torque_nm=gt4_brake_torque(handbrake),
                    front_tire_radius_m=gt4_tire_radius(spec["front_tire"]),
                    rear_tire_radius_m=gt4_tire_radius(spec["rear_tire"]),
                )
            # DRIVETRAIN iwheelF/R are per-wheel inertia in hundredths of kg·m².
            # SUSPENSION default rates and lever factors form the per-wheel spring
            # coefficient used at each axle before nonlinear spring additions.
            front_inertia, rear_inertia = struct.unpack_from("<2h", drivetrain, 4)
            front_rate, rear_rate = suspension[54], suspension[57]
            front_lever, rear_lever = suspension[58:60]
            if min(front_inertia, rear_inertia) > 0:
                profile["front_wheel_inertia_kg_m2"] = front_inertia / 100
                profile["rear_wheel_inertia_kg_m2"] = rear_inertia / 100
            if min(front_rate, rear_rate, front_lever, rear_lever) > 0:
                profile["front_spring_rate_n_m"] = gt4_spring_rate(front_rate, front_lever)
                profile["rear_spring_rate_n_m"] = gt4_spring_rate(rear_rate, rear_lever)
        # The solver has one effective driven-wheel radius. Use the nominal radius
        # on the front axle for FF and on the rear axle for the other layouts.
        tire = spec["front_tire"] if layout == "FF" else spec["rear_tire"]
        if tire["rim_inches"] <= 24:
            # Standard tires: half the rim diameter plus section-width × aspect.
            # The two 1886 entries use exceptional whole-inch rim encodings.
            profile["tire_radius_m"] = gt4_tire_radius(tire)
        if power > 0:
            profile["power_kw"] = round(power * KW_PER_PS, 6)
            if (prpm := gt4_rpm_value(active_text[power_rpm_id])) is not None:
                profile["power_rpm"] = prpm
        if torque > 0:
            profile["torque_nm"] = round(torque * NM_PER_KGFM / 100, 6)
            if (trpm := gt4_rpm_value(active_text[torque_rpm_id])) is not None:
                profile["torque_rpm"] = trpm
        if engine[81] > 0:
            profile["redline_rpm"] = engine[81] * 100
        curve = calibrated_gt4_curve(engine, profile)
        if code == "toyt0030" and spec["label"] == "mtr_gmv_04":
            profile.update(gt4_mtrc_motor_map(engine))
        elif curve is not None:
            profile["source"] = f"GT4 stock game data{iso_source_tag} + calibrated donor torque shape"
            profile["torque_curve"] = curve
        elif (
            power == torque == 0
            and active_text[power_rpm_id] == active_text[torque_rpm_id] == "-"
            and code != "nike0001"  # Independent electric drivetrain donor.
            and code not in published_ratings
        ):
            estimate = gt4_unrated_engine_map(engine) or gt4_native_engine_map(engine, profile)
            if estimate is not None:
                profile.update(estimate)
                profile["source"] = f"GT4 stock game data{iso_source_tag} + native engine map peak estimates"
        elif code != "nike0001":
            fallback_map = gt4_native_engine_map(engine, profile)
            if fallback_map is not None:
                profile.update(fallback_map)
                profile["source"] = f"GT4 stock game data{iso_source_tag} + native engine map torque curve"
        if final_drive > 0:
            profile["final_drive"] = final_drive / 1000
        if not 1 <= gear_count <= 8:
            raise ValueError(f"Unsupported GT4 stock gear count for {code}")
        if cvt := gt4_cvt_fields(gear):
            profile.update(cvt)
            profile["source"] += " + native CVT"
        elif gear_flag != 0:
            if not standard_wheels or car_category == 6:
                raise ValueError(f"Unsupported GT4 stock gear radius for {code}")
            profile["gear_count"] = gear_count
            profile.update(stock_gear_fields(gear, engine, drivetrain, spec))
        else:
            profile.update(gt4_fixed_gear_fields(gear, gear_count))
            if reduction := gt4_gearset_reduction(gear):
                profile["gearset_reduction"] = reduction
        profiles["GT4_" + code.upper()] = profile
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--carmodels", type=Path, default=REPO.parent / "carmodels")
    parser.add_argument("--gt4-iso", type=Path, default=REPO / "reference/gt4.iso")
    parser.add_argument("--catalog", type=Path, default=REPO / "assets/cars/catalog.json")
    parser.add_argument("--published", type=Path, default=REPO / "assets/vehicle_specs.json")
    parser.add_argument("--bulk", type=Path, default=REPO / "assets/bulk_vehicle_specs.json")
    parser.add_argument("--gt1-overhang-receipt", type=Path)
    parser.add_argument("--output", type=Path, default=REPO / "assets/gt_stock.json")
    args = parser.parse_args()
    sys.path.insert(0, str(args.carmodels.resolve() / "tools"))

    published = json.loads(args.published.read_text())
    catalog = json.loads(args.catalog.read_text())["cars"]
    published_ratings = {
        car_id.removeprefix(f"{GT4}/gt4_")
        for car_id, profile in published.items()
        if car_id.startswith(f"{GT4}/gt4_")
        and any(profile.get(field, 0) > 0 for field in ("power_kw", "torque_nm"))
    }
    gt4_iso = args.gt4_iso if args.gt4_iso and args.gt4_iso.exists() else None
    source = {
        GT1: read_gt1(args.carmodels),
        GT4: read_gt4(args.carmodels, published_ratings, gt4_iso=gt4_iso),
    }
    profiles = {}
    for car in catalog:
        profile = source.get(car["game"], {}).get(car["code"])
        if profile is not None:
            if car["id"] in profiles:
                raise ValueError(f"Duplicate catalog ID: {car['id']}")
            profiles[car["id"]] = profile
    bulk = json.loads(args.bulk.read_text())
    receipt = add_overhangs(args.carmodels, catalog, profiles, bulk, published)
    add_gt4_overhangs(catalog, profiles, bulk, published, read_receipt(GT4_OVERHANG_RECEIPT))
    if args.gt1_overhang_receipt:
        args.gt1_overhang_receipt.write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")
    rows = [f"  {json.dumps(key)}: {json.dumps(row)}" for key, row in sorted(profiles.items())]
    args.output.write_text("{\n" + ",\n".join(rows) + "\n}\n", encoding="utf-8")


if __name__ == "__main__":
    main()

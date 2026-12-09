"""Stock GT4 0x354ff8 gear construction for the ordinary tire-size branch."""

import math
import struct

SPREAD = (
    (155, 165, 188, 190, 190, 200),
    (165, 175, 190, 192, 190, 200),
    (170, 180, 192, 194, 190, 200),
)


def _truncate(value):
    """Bounded R5900 scalar arithmetic for the normal finite inputs here."""
    fraction, exponent = math.frexp(value)
    return math.ldexp(math.trunc(math.ldexp(fraction, 24)), exponent - 24)


def _bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


def _add(first, second):
    # EE ADD.S aligns the smaller significand with one effective guard bit.
    if first == 0 or second == 0:
        return first + second
    large, small = sorted((first, second), key=abs, reverse=True)
    exponent = (_bits(large) >> 23) & 255
    smaller_exponent = (_bits(small) >> 23) & 255
    if exponent == smaller_exponent:
        return _truncate(first + second)
    shift = exponent - smaller_exponent
    significand = ((_bits(small) & 0x7F_FFFF) | 0x80_0000) << 3
    aligned = (significand >> shift) & ~3
    return _truncate(large + math.copysign(math.ldexp(aligned, exponent - 153), small))


def _multiply(first, second):
    return _truncate(first * second)


def _divide(first, second):
    return _truncate(first / second)


def tire_radius(width_units, rim_code, aspect_units):
    """0x34ba30 returns the stock axle radius before setup width adjustment."""
    width = _multiply(width_units * 5 or 10, float.fromhex("0x1.0624dcp-10"))
    if rim_code < 61:
        rim_units, half = rim_code, 0.5
    elif rim_code % 10 == 0:
        rim_units, half = rim_code // 10, 0.5
    else:
        rim_units, half = rim_code, float.fromhex("0x1.999998p-5")
    rim_radius = _multiply(_multiply(rim_units, float.fromhex("0x1.a02752p-6")), half)
    sidewall = _multiply(_multiply(width, aspect_units), float.fromhex("0x1.999998p-5"))
    return _add(rim_radius, sidewall)


def build_ratios(count, redline_100rpm, stock_speed_kmh, final_milli, radius):
    """Return reverse and forward ratios in the original signed-thousandth slots."""
    if not (
        2 <= count <= 9
        and min(redline_100rpm, stock_speed_kmh, final_milli, radius) > 0
    ):
        raise ValueError("Unsupported GT4 stock automatic gear inputs")
    spread = SPREAD[min(7, max(5, count)) - 5]
    blend = _divide(stock_speed_kmh - 150, 250)

    def interpolate(low, high):
        base = _divide(200, low)
        return _add(base, _multiply(blend, _add(_divide(200, high), -base)))

    spacing = interpolate(spread[1], spread[0])
    progression = interpolate(spread[3], spread[2])
    first_ratio_scale = interpolate(spread[5], spread[4])
    rim_speed = _multiply(
        _multiply(100 * redline_100rpm, float.fromhex("0x1.acee9cp-4")), radius
    )
    speed = _multiply(stock_speed_kmh, float.fromhex("0x1.1c71c6p-2"))
    final = _multiply(final_milli, float.fromhex("0x1.0624dcp-10"))
    ratio = _divide(_divide(rim_speed, speed), final)
    ratios = [0] * (count + 1)
    for gear in range(count, 0, -1):
        if gear == 1:
            ratio = _multiply(ratio, first_ratio_scale)
        ratios[gear] = math.trunc(_multiply(ratio, 1000))
        ratio = _multiply(ratio, spacing)
        spacing = _multiply(spacing, progression)
    ratios[0] = (3 * ratios[1] + ratios[2]) // 4
    if not all(100 <= value <= 32767 for value in ratios):
        raise ValueError("GT4 generated gear requires an unsupported native fallback")
    return ratios


def stock_gear_fields(gear, engine, drivetrain, spec):
    """Stock equipment pathway 0x444a88 → 0x443240, before any garage setup."""
    if gear[37] != 1 or gear[41] != 0 or gear[35] not in (0, 2):
        raise ValueError("Unsupported GT4 stock generated gearbox mode")

    # 0x34bc98 returns radius axle 0 for FF and selected ordinary AWD modes.
    mode, submode = drivetrain[16:18]
    if mode not in (0, 1, 2, 3, 4):
        raise ValueError("Unsupported GT4 stock drivetrain mode")
    front_axle = mode == 1 or (mode == 2 and submode in (0, 6))
    tire = spec["front_tire"] if front_axle else spec["rear_tire"]
    if not 9 <= tire["rim_inches"] <= 24:
        raise ValueError("GT4 stock gearing requires an ordinary tire radius")
    radius = tire_radius(
        tire["width_mm"] // 5, round(tire["rim_inches"] * 10), tire["aspect"] // 5
    )

    final_min, final_max, final_default = struct.unpack_from("<3H", gear, 24)
    speed_min, speed_max, speed_default = gear[38:41]
    final = min(final_max, max(final_min, final_default))
    speed = min(speed_max, max(speed_min, speed_default)) * 10
    ratios = build_ratios(gear[36], engine[81], speed, final, radius)
    return {
        "gears": [ratio / 1000 for ratio in ratios[1:]],
        "reverse_ratio": ratios[0] / 1000,
        "final_drive": final / 1000,
    }

#!/usr/bin/env python3
"""Pre-atlas 2x texture upscaling and material-gated normal/ORM atlas synthesis.

Pure Pillow C pipeline (no extra runtime dependencies) converting legacy PS1/PS2
car texture atlases into crisp `FR3DCAR2` `[albedo, normal, orm]` triplets.
"""

from __future__ import annotations

import math

from PIL import Image, ImageChops, ImageDraw, ImageFilter

BUCKET_FLAT = 0
BUCKET_PAINT = 1
BUCKET_DETAIL = 2

_SOBEL_X_KW = (1, 0, -1, 2, 0, -2, 1, 0, -1)
_SOBEL_Y_KW = (1, 2, 1, 0, 0, 0, -1, -2, -1)


def _replicate_pad_rgba(img: Image.Image, pad: int = 4) -> Image.Image:
    """Replicate-pads all 4 borders of an RGBA image before filtering/resampling."""
    src = img.convert("RGBA")
    w, h = src.size
    out = Image.new("RGBA", (w + 2 * pad, h + 2 * pad))
    out.paste(src, (pad, pad))

    top = src.crop((0, 0, w, 1)).resize((w, pad), Image.Resampling.NEAREST)
    bot = src.crop((0, h - 1, w, h)).resize((w, pad), Image.Resampling.NEAREST)
    left = src.crop((0, 0, 1, h)).resize((pad, h), Image.Resampling.NEAREST)
    right = src.crop((w - 1, 0, w, h)).resize((pad, h), Image.Resampling.NEAREST)
    out.paste(top, (pad, 0))
    out.paste(bot, (pad, pad + h))
    out.paste(left, (0, pad))
    out.paste(right, (pad + w, pad))

    tl = Image.new("RGBA", (pad, pad), src.getpixel((0, 0)))
    tr = Image.new("RGBA", (pad, pad), src.getpixel((w - 1, 0)))
    bl = Image.new("RGBA", (pad, pad), src.getpixel((0, h - 1)))
    br = Image.new("RGBA", (pad, pad), src.getpixel((w - 1, h - 1)))
    out.paste(tl, (0, 0))
    out.paste(tr, (pad + w, 0))
    out.paste(bl, (0, pad + h))
    out.paste(br, (pad + w, pad + h))
    return out


def _bleed_rgb_into_transparent(rgb: Image.Image, alpha: Image.Image) -> Image.Image:
    """Propagates opaque neighbor RGB into transparent pixels so resampling never bleeds black halos."""
    mask = alpha.point(lambda a: 255 if a >= 32 else 0)
    filled = Image.new("RGB", rgb.size, (0, 0, 0))
    for radius in (2, 1):
        for dx, dy in ((-radius, 0), (radius, 0), (0, -radius), (0, radius)):
            filled.paste(rgb, (dx, dy), mask)
    filled.paste(rgb, (0, 0), mask)
    return filled


def upscale_tile_2x(img: Image.Image, max_src_dim: int = 512) -> Image.Image:
    """Replicate-padded 2x Lanczos upscale with edge-aware RGB micro-sharpening.

    Bleeds opaque neighbor RGB into transparent pixels before filtering RGB so
    cutout wheel-arch borders never develop dark or chroma-key ringing halos.
    """
    src = img.convert("RGBA")
    w, h = src.size
    if w < 4 or h < 4 or max(w, h) > max_src_dim:
        return src

    pad = 4
    padded = _replicate_pad_rgba(src, pad=pad)
    r, g, b, a = padded.split()
    has_cutout = a.getextrema()[0] < 255
    rgb_src = Image.merge("RGB", (r, g, b))
    if has_cutout:
        rgb_src = _bleed_rgb_into_transparent(rgb_src, a)

    new_sz = ((w + 2 * pad) * 2, (h + 2 * pad) * 2)
    rgb_up = rgb_src.resize(new_sz, Image.Resampling.BILINEAR if has_cutout else Image.Resampling.LANCZOS)
    if not has_cutout:
        rgb_up = rgb_up.filter(ImageFilter.UnsharpMask(radius=1.0, percent=60, threshold=4))
    a_up = a.resize(new_sz, Image.Resampling.BILINEAR)

    crop_box = (2 * pad, 2 * pad, 2 * pad + 2 * w, 2 * pad + 2 * h)
    sr, sg, sb = rgb_up.crop(crop_box).split()
    sa = a_up.crop(crop_box)
    return Image.merge("RGBA", (sr, sg, sb, sa))


def palette_face_tile(
    image: Image.Image, uv: list[tuple[float, float]],
    tiles: dict[tuple[int, ...], tuple[int, Image.Image]], source: int,
) -> tuple[int | None, list[tuple[float, float]]]:
    """Give the wheel its own padded detail tile, without altering the shared body sheet."""
    if not uv:
        return None, uv
    w, h = image.size
    xs, ys = zip(*uv)
    x0, y0 = math.floor(min(xs) * w), math.floor(min(ys) * h)
    x1, y1 = math.ceil(max(xs) * w), math.ceil(max(ys) * h)
    if not (0 <= x0 < x1 <= w and 0 <= y0 < y1 <= h):
        return None, uv
    key = (source, x0, y0, x1, y1)
    if key not in tiles:
        crop = image.crop((x0, y0, x1, y1))
        # Filter straight RGB only after transparent pixels have borrowed
        # edge color. Sharpen luminance separately from coverage.
        alpha = crop.getchannel("A")
        rgb = _bleed_rgb_into_transparent(crop.convert("RGB"), alpha)
        size = (4 * crop.width, 4 * crop.height)
        y, cb, cr = rgb.resize(size, Image.Resampling.LANCZOS).convert("YCbCr").split()
        y = y.filter(ImageFilter.UnsharpMask(radius=2, percent=105, threshold=5))
        tile = Image.merge("YCbCr", (y, cb, cr)).convert("RGB")
        tile.putalpha(alpha.resize(size, Image.Resampling.BILINEAR))
        # GLB images have nonnegative indices. Keep generated faces disjoint.
        tiles[key] = (-1 - len(tiles), tile)
    index, tile = tiles[key]

    # Atlas rectangles already inset the outer texel centers.
    def remap(value, offset, length):
        return max(0.0, min(1.0, ((value - offset) * 4 - 0.5) / (length - 1)))

    mapped = [(remap(u * w, x0, tile.width), remap(v * h, y0, tile.height)) for u, v in uv]
    return index, mapped


def synthesize_normal_and_orm(
    albedo_atlas: Image.Image,
    tile_buckets: dict[int, int],
    uv_rects: dict[int, tuple[float, float, float, float]],
    pad_px: int = 8,
) -> tuple[Image.Image, Image.Image]:
    """Synthesizes tangent-space Normal (`RGB`) and `ORM` (`R=AO, G=RoughMult, B=MetalAdd`) atlases.

    - `BUCKET_PAINT`: smooth panels stay flat `(128, 128, 255)` while dark shutlines/panel seams
      receive subtle normal bevels and crevice AO.
    - `BUCKET_DETAIL`: grilles, vents, lamps, rubber, and trim receive stronger relief, AO, and
      micro-roughness variation.
    - `BUCKET_FLAT`: exact flat normals `(128, 128, 255)` and neutral ORM `(255, 128, 0, 255)`.
    """
    aw, ah = albedo_atlas.size
    paint_mask = Image.new("L", (aw, ah), 0)
    detail_mask = Image.new("L", (aw, ah), 0)
    paint_draw = ImageDraw.Draw(paint_mask)
    detail_draw = ImageDraw.Draw(detail_mask)

    for img_idx, rect in uv_rects.items():
        bucket = tile_buckets.get(img_idx, BUCKET_DETAIL)
        if bucket == BUCKET_FLAT:
            continue
        u0, v0, du, dv = rect
        x0 = max(0, int(u0 * aw) - pad_px)
        y0 = max(0, int(v0 * ah) - pad_px)
        x1 = min(aw - 1, int((u0 + du) * aw) + pad_px)
        y1 = min(ah - 1, int((v0 + dv) * ah) + pad_px)
        if bucket == BUCKET_PAINT:
            paint_draw.rectangle([x0, y0, x1, y1], fill=255)
        else:
            detail_draw.rectangle([x0, y0, x1, y1], fill=255)

    luma = albedo_atlas.convert("L")
    luma_blur = luma.filter(ImageFilter.GaussianBlur(radius=3.0))
    valley = ImageChops.subtract(luma_blur, luma).filter(ImageFilter.GaussianBlur(radius=0.8))

    # Height maps (paint tracks shutline valleys only; detail mixes albedo relief + valleys)
    h_paint = ImageChops.invert(valley)
    h_detail = ImageChops.add(
        luma.point(lambda p: int(p * 0.55)),
        h_paint.point(lambda p: int(p * 0.45)),
    )

    nx_paint = h_paint.filter(ImageFilter.Kernel((3, 3), _SOBEL_X_KW, scale=4.5, offset=128))
    ny_paint = h_paint.filter(ImageFilter.Kernel((3, 3), _SOBEL_Y_KW, scale=4.5, offset=128))
    nx_detail = h_detail.filter(ImageFilter.Kernel((3, 3), _SOBEL_X_KW, scale=2.4, offset=128))
    ny_detail = h_detail.filter(ImageFilter.Kernel((3, 3), _SOBEL_Y_KW, scale=2.4, offset=128))

    nx = Image.new("L", (aw, ah), 128)
    ny = Image.new("L", (aw, ah), 128)
    nx.paste(nx_paint, (0, 0), paint_mask)
    ny.paste(ny_paint, (0, 0), paint_mask)
    nx.paste(nx_detail, (0, 0), detail_mask)
    ny.paste(ny_detail, (0, 0), detail_mask)
    nz = Image.new("L", (aw, ah), 248)
    alpha_full = Image.new("L", (aw, ah), 255)
    normal_atlas = Image.merge("RGBA", (nx, ny, nz, alpha_full))

    # ORM channels: R=AO (255 neutral), G=RoughnessMult (128 neutral), B=MetallicAdd (0 neutral)
    ao_paint = valley.point(lambda v: max(155, 255 - int(v * 1.35)))
    ao_detail = ImageChops.subtract(
        luma.point(lambda p: 176 + int(p * 0.31)),
        valley.point(lambda v: int(v * 0.90)),
    )
    ao_ch = Image.new("L", (aw, ah), 255)
    ao_ch.paste(ao_paint, (0, 0), paint_mask)
    ao_ch.paste(ao_detail, (0, 0), detail_mask)

    r_paint = valley.point(lambda v: min(210, 128 + int(v * 0.70)))
    r_detail = ImageChops.add(
        ImageChops.invert(luma).point(lambda p: 104 + int(p * 0.34)),
        valley.point(lambda v: int(v * 0.55)),
    )
    rough_ch = Image.new("L", (aw, ah), 128)
    rough_ch.paste(r_paint, (0, 0), paint_mask)
    rough_ch.paste(r_detail, (0, 0), detail_mask)

    metal_detail = luma.point(lambda p: max(0, min(92, int((p - 178) * 1.15))))
    metal_ch = Image.new("L", (aw, ah), 0)
    metal_ch.paste(metal_detail, (0, 0), detail_mask)

    orm_atlas = Image.merge("RGBA", (ao_ch, rough_ch, metal_ch, alpha_full))
    return normal_atlas, orm_atlas

#!/usr/bin/env python3
"""Procedurally render RamGuard's logo into assets/ramguard.ico and assets/ramguard-256.png.

Uses only the Python 3 standard library (math, pathlib, struct, zlib).
Each icon size (16, 20, 24, 32, 40, 48, 64, 256) is rendered directly with
4x4 supersampling so small system-tray icons stay sharp.
"""

from __future__ import annotations

import math
from pathlib import Path
import struct
import zlib

ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
SUPERSAMPLE = 4

# Vertical gradient stops: teal #14B8A6 (top) -> deep blue #1E40AF (bottom)
GRAD_TOP = (0x14, 0xB8, 0xA6)
GRAD_BOTTOM = (0x1E, 0x40, 0xAF)
WHITE = (0xFF, 0xFF, 0xFF)


def gradient_color(v: float) -> tuple[float, float, float]:
    """Interpolate vertical teal-to-blue background color for v in [0, 1]."""
    t = 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)
    return (
        GRAD_TOP[0] + (GRAD_BOTTOM[0] - GRAD_TOP[0]) * t,
        GRAD_TOP[1] + (GRAD_BOTTOM[1] - GRAD_TOP[1]) * t,
        GRAD_TOP[2] + (GRAD_BOTTOM[2] - GRAD_TOP[2]) * t,
    )


def sdf_rounded_rect(
    x: float, y: float, cx: float, cy: float, hw: float, hh: float, radius: float
) -> float:
    """Signed distance to an axis-aligned rounded rectangle (negative inside)."""
    r = min(radius, hw, hh)
    dx = abs(x - cx) - (hw - r)
    dy = abs(y - cy) - (hh - r)
    outside = math.hypot(max(dx, 0.0), max(dy, 0.0))
    inside = min(max(dx, dy), 0.0)
    return outside + inside - r


def sdf_segment(
    px: float, py: float, ax: float, ay: float, bx: float, by: float
) -> float:
    """Unsigned distance from point (px, py) to line segment AB."""
    vx = bx - ax
    vy = by - ay
    wx = px - ax
    wy = py - ay
    denom = vx * vx + vy * vy
    if denom <= 1e-12:
        return math.hypot(wx, wy)
    t = (wx * vx + wy * vy) / denom
    t = 0.0 if t < 0.0 else (1.0 if t > 1.0 else t)
    return math.hypot(px - (ax + t * vx), py - (ay + t * vy))


def in_shield(x: float, y: float) -> bool:
    """Point-in-shape test for the centered classic shield (~62% of icon size)."""
    ax = abs(x - 0.5)
    half_w = 0.285
    if ax > half_w:
        return False

    # Gently arched top edge: slightly higher at the center, dipping toward corners.
    y_top_center = 0.185
    top_arch = 0.026
    y_top = y_top_center + top_arch * (ax / half_w) ** 2
    y_bottom = 0.820
    if y < y_top or y > y_bottom:
        return False

    # Subtle rounding on the two upper shield corners.
    r_corner = 0.018
    y_corner = y_top_center + top_arch
    if ax > half_w - r_corner and y < y_corner + r_corner:
        dx = ax - (half_w - r_corner)
        dy = (y_corner + r_corner) - y
        if dx > 0.0 and dy > 0.0 and (dx * dx + dy * dy) > (r_corner * r_corner):
            return False

    # Upper sides stay vertical, then converge smoothly to a point at the bottom.
    y_shoulder = 0.415
    if y <= y_shoulder:
        return True

    s = (y - y_shoulder) / (y_bottom - y_shoulder)
    max_ax = half_w * (1.0 - s**1.9)
    return ax <= max_ax


def in_chip_glyph(x: float, y: float, size: int) -> bool:
    """Point-in-shape test for the memory-chip body and optional side pins."""
    cx, cy = 0.50, 0.455
    simplified = size <= 20

    if simplified:
        # At 16-20 px drop the pins and enlarge the chip block slightly for clarity.
        return sdf_rounded_rect(x, y, cx, cy, 0.145, 0.145, 0.038) <= 0.0

    # Main chip package
    hw, hh = 0.122, 0.122
    if sdf_rounded_rect(x, y, cx, cy, hw, hh, 0.032) <= 0.0:
        return True

    # 3 short pins on each of the 4 sides of the memory chip
    pin_offsets = (-0.068, 0.0, 0.068)
    pin_half_thickness = 0.017
    pin_reach = hw + 0.044
    pin_radius = 0.010

    for offset in pin_offsets:
        # Left & right pins (single horizontal bar spanning across chip center)
        if sdf_rounded_rect(x, y, cx, cy + offset, pin_reach, pin_half_thickness, pin_radius) <= 0.0:
            return True
        # Top & bottom pins (single vertical bar spanning across chip center)
        if sdf_rounded_rect(x, y, cx + offset, cy, pin_half_thickness, pin_reach, pin_radius) <= 0.0:
            return True

    return False


def in_chip_checkmark(x: float, y: float, size: int) -> bool:
    """Point-in-shape test for the check-mark cutout inside the memory chip."""
    cx, cy = 0.50, 0.455
    scale = 1.16 if size <= 20 else 1.00
    stroke_r = 0.025 if size <= 20 else 0.020

    # Classic check mark vertices relative to chip center
    ax, ay = cx - 0.056 * scale, cy + 0.004 * scale
    bx, by = cx - 0.014 * scale, cy + 0.046 * scale
    cx2, cy2 = cx + 0.062 * scale, cy - 0.042 * scale

    d1 = sdf_segment(x, y, ax, ay, bx, by)
    d2 = sdf_segment(x, y, bx, by, cx2, cy2)
    return min(d1, d2) <= stroke_r


def sample_point(u: float, v: float, size: int) -> tuple[float, float, float, float]:
    """Return straight (R, G, B, A) in 0..255 at normalized coordinates (u, v)."""
    # Outer rounded square with ~22% corner radius
    if sdf_rounded_rect(u, v, 0.5, 0.5, 0.5, 0.5, 0.22) > 0.0:
        return (0.0, 0.0, 0.0, 0.0)

    bg_r, bg_g, bg_b = gradient_color(v)

    if not in_shield(u, v):
        return (bg_r, bg_g, bg_b, 255.0)

    if in_chip_glyph(u, v, size) and not in_chip_checkmark(u, v, size):
        return (bg_r, bg_g, bg_b, 255.0)

    return ( float(WHITE[0]), float(WHITE[1]), float(WHITE[2]), 255.0 )


def render_size(size: int) -> list[tuple[int, int, int, int]]:
    """Render an icon at `size x size` directly using 4x4 supersampling.

    Returns row-major top-to-bottom RGBA tuples (0..255).
    """
    pixels: list[tuple[int, int, int, int]] = []
    inv_size = 1.0 / size
    inv_sub = 1.0 / SUPERSAMPLE
    total_samples = float(SUPERSAMPLE * SUPERSAMPLE)

    for py in range(size):
        for px in range(size):
            sum_ra = 0.0
            sum_ga = 0.0
            sum_ba = 0.0
            sum_a = 0.0

            for sy in range(SUPERSAMPLE):
                v = (py + (sy + 0.5) * inv_sub) * inv_size
                for sx in range(SUPERSAMPLE):
                    u = (px + (sx + 0.5) * inv_sub) * inv_size
                    r, g, b, a = sample_point(u, v, size)
                    if a > 0.0:
                        alpha = a / 255.0
                        sum_ra += r * alpha
                        sum_ga += g * alpha
                        sum_ba += b * alpha
                        sum_a += a

            if sum_a <= 0.0:
                pixels.append((0, 0, 0, 0))
            else:
                alpha_sum_norm = sum_a / 255.0
                out_r = int(round(sum_ra / alpha_sum_norm))
                out_g = int(round(sum_ga / alpha_sum_norm))
                out_b = int(round(sum_ba / alpha_sum_norm))
                out_a = int(round(sum_a / total_samples))
                pixels.append((
                    max(0, min(255, out_r)),
                    max(0, min(255, out_g)),
                    max(0, min(255, out_b)),
                    max(0, min(255, out_a)),
                ))

    return pixels


def encode_png(size: int, pixels: list[tuple[int, int, int, int]]) -> bytes:
    """Encode RGBA pixels as a standard 32-bit RGBA PNG."""
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw_rows = bytearray()
    for y in range(size):
        raw_rows.append(0)  # Filter type 0 (None)
        row_start = y * size
        for r, g, b, a in pixels[row_start : row_start + size]:
            raw_rows.extend((r, g, b, a))

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    compressed = zlib.compress(bytes(raw_rows), level=9)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", compressed)
        + chunk(b"IEND", b"")
    )


def encode_ico_bmp(size: int, pixels: list[tuple[int, int, int, int]]) -> bytes:
    """Encode RGBA pixels as a 32-bit BGRA DIB (BITMAPINFOHEADER + XOR + AND mask)."""
    xor_mask = bytearray()
    and_row_bytes = ((size + 31) // 32) * 4
    and_mask = bytearray()

    # DIB scanlines in ICO are stored bottom-up (y = size - 1 down to 0).
    for y in range(size - 1, -1, -1):
        row_start = y * size
        and_row = bytearray(and_row_bytes)
        for x, (r, g, b, a) in enumerate(pixels[row_start : row_start + size]):
            xor_mask.extend((b, g, r, a))
            if a == 0:
                and_row[x >> 3] |= 0x80 >> (x & 7)
        and_mask.extend(and_row)

    image_bytes = len(xor_mask) + len(and_mask)
    bmp_header = struct.pack(
        "<IIIHHIIIIII",
        40,           # biSize (BITMAPINFOHEADER)
        size,         # biWidth
        size * 2,     # biHeight (doubled for XOR + AND masks)
        1,            # biPlanes
        32,           # biBitCount
        0,            # biCompression (BI_RGB)
        image_bytes,  # biSizeImage
        0,            # biXPelsPerMeter
        0,            # biYPelsPerMeter
        0,            # biClrUsed
        0,            # biClrImportant
    )
    return bmp_header + bytes(xor_mask) + bytes(and_mask)


def build_ico(entries: list[tuple[int, bytes]]) -> bytes:
    """Pack encoded icon images into a Windows .ico container."""
    header = struct.pack("<HHH", 0, 1, len(entries))
    directory = bytearray()
    payloads = bytearray()
    offset = 6 + 16 * len(entries)

    for size, data in entries:
        width_byte = 0 if size >= 256 else size
        height_byte = 0 if size >= 256 else size
        directory.extend(
            struct.pack(
                "<BBBBHHII",
                width_byte,
                height_byte,
                0,          # bColorCount
                0,          # bReserved
                1,          # wPlanes
                32,         # wBitCount
                len(data),  # dwBytesInRes
                offset,     # dwImageOffset
            )
        )
        payloads.extend(data)
        offset += len(data)

    return header + bytes(directory) + bytes(payloads)


def main() -> None:
    repo_root = Path(__file__).resolve().parent.parent
    assets_dir = repo_root / "assets"
    assets_dir.mkdir(parents=True, exist_ok=True)

    ico_entries: list[tuple[int, bytes]] = []
    png_256 = b""

    for size in ICO_SIZES:
        pixels = render_size(size)
        if size <= 64:
            ico_entries.append((size, encode_ico_bmp(size, pixels)))
        else:
            png_data = encode_png(size, pixels)
            ico_entries.append((size, png_data))
            if size == 256:
                png_256 = png_data

    ico_path = assets_dir / "ramguard.ico"
    png_path = assets_dir / "ramguard-256.png"

    ico_path.write_bytes(build_ico(ico_entries))
    png_path.write_bytes(png_256)
    print(f"Wrote {ico_path.relative_to(repo_root)} ({len(ico_entries)} sizes) and {png_path.relative_to(repo_root)}")


if __name__ == "__main__":
    main()

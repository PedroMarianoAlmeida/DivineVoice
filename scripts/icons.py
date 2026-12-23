#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
#
# icons.py: the mark, five bars of somebody talking, cut to every size we need.
#
#   python scripts/icons.py      (needs Pillow)
#
#   icons/app.ico         the exe, the taskbar, Explorer
#   icons/mic-256.rgba    the window's icon on Linux
#   icons/mic-512.png     README, packages
#   icons/mic_tiles.bin   by the clock: idle, recording, transcribing, typing (32x32 RGBA each)

from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "icons"
BARS = [6, 13, 16, 9, 5]              # heights; 2.5 wide, 2 apart: the same numbers the title bar draws
PINK, VIOLET, DARK = (255, 0, 93), (176, 112, 255), (36, 12, 22)
DOTS = [None, (255, 59, 59), (255, 176, 32), (59, 140, 255)]
SS = 8                                # draw big, shrink once


def bars(size: int, fill: float, snap: bool) -> Image.Image:
    """The mark, `fill` of the square wide. `snap`: whole pixels, for the sizes where it matters."""
    n = size * SS
    u = size * fill / 20.5
    w, pitch = 2.5 * u, 4.5 * u
    if snap:
        w, pitch = max(1, round(w)), max(2, round(pitch))
    left = (size - (pitch * 4 + w)) / 2
    if snap:
        left = round(left)
    mask = Image.new("L", (n, n), 0)
    d = ImageDraw.Draw(mask)
    for i, h in enumerate(BARS):
        h = h * u * 1.2                 # a small square forgives a taller mark
        if snap:
            h = max(2, round(h / 2) * 2)
        x, y = left + i * pitch, (size - h) / 2
        d.rounded_rectangle([x * SS, y * SS, (x + w) * SS - 1, (y + h) * SS - 1], radius=w * SS / 2, fill=255)
    ramp = Image.new("RGB", (n, 1))
    for x in range(n):
        t = max(0.0, min(1.0, (x / SS - left) / (pitch * 4 + w)))
        ramp.putpixel((x, 0), tuple(round(a + (b - a) * t) for a, b in zip(PINK, VIOLET)))
    im = ramp.resize((n, n)).convert("RGBA")
    im.putalpha(mask)
    return im


def app(size: int) -> Image.Image:
    small = size <= 48
    n = size * SS
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    ImageDraw.Draw(im).rounded_rectangle([0, 0, n - 1, n - 1], radius=n * 0.22, fill=DARK + (255,))
    im.alpha_composite(bars(size, 0.8 if small else 0.68, small))
    return im.resize((size, size), Image.LANCZOS)


def tile(dot) -> Image.Image:
    im = bars(32, 0.94, True)
    if dot:
        d = ImageDraw.Draw(im)
        c, r = 25.5 * SS, 6.5 * SS
        d.ellipse([c - r, c - r, c + r, c + r], fill=(0, 0, 0, 0))   # a gap, so it reads on any taskbar
        r = 5 * SS
        d.ellipse([c - r, c - r, c + r, c + r], fill=dot + (255,))
    return im.resize((32, 32), Image.LANCZOS)


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
cuts = [app(s) for s in sizes]
cuts[-1].save(OUT / "app.ico", sizes=[(s, s) for s in sizes], append_images=cuts[:-1])
(OUT / "mic-256.rgba").write_bytes(app(256).tobytes())
app(512).save(OUT / "mic-512.png", optimize=True)
(OUT / "mic_tiles.bin").write_bytes(b"".join(tile(d).tobytes() for d in DOTS))
print("icons:", ", ".join(f"{p.name} {p.stat().st_size}" for p in sorted(OUT.iterdir())))

#!/usr/bin/env python3
"""make_logo.py: this fork's own logo, drawn here, in every form the build
uses (the original Pocket Native logos are whovian's and are not used in
forks, see the end of LICENSE):

- assets/logo/colour.rgba   the kit's window (u16 width, u16 height, RGBA)
- assets/logo/mono.alpha    the in-game menu (u16 width, u16 height, alpha)
- assets/logo/logo.png      the README
- scripts/android/res/mipmap-*/ic_launcher(_foreground).png  the Android apps

A handheld with two screens, and a download arrow for the DLC and APKs.
Needs Pillow. Run from anywhere: python3 tools/make_logo.py
"""
import os
import struct
import sys

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BODY = (38, 50, 72, 255)
EDGE = (88, 108, 140, 255)
SCREEN = (46, 196, 182, 255)
SCREEN2 = (31, 140, 168, 255)
BADGE = (255, 159, 28, 255)
WHITE = (255, 255, 255, 255)


def draw(size, mono=False):
    """the logo on a square of size, drawn 4 times bigger and scaled down."""
    s = size * 4
    image = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    u = s / 100
    ink = WHITE if mono else None
    # the handheld, two halves
    d.rounded_rectangle([18 * u, 6 * u, 82 * u, 50 * u], radius=8 * u, fill=ink or BODY, outline=None if mono else EDGE, width=int(2 * u))
    d.rounded_rectangle([18 * u, 52 * u, 82 * u, 94 * u], radius=8 * u, fill=ink or BODY, outline=None if mono else EDGE, width=int(2 * u))
    # the screens: cut out when mono
    hole = (0, 0, 0, 0)
    d.rounded_rectangle([25 * u, 12 * u, 75 * u, 44 * u], radius=3 * u, fill=hole if mono else SCREEN)
    d.rounded_rectangle([31 * u, 58 * u, 69 * u, 86 * u], radius=3 * u, fill=hole if mono else SCREEN2)
    # the download badge on the corner
    cx, cy, r = 78 * u, 78 * u, 17 * u
    if mono:
        d.ellipse([cx - r - 3 * u, cy - r - 3 * u, cx + r + 3 * u, cy + r + 3 * u], fill=hole)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=ink or BADGE)
    arrow = hole if mono else WHITE
    d.rectangle([cx - 3 * u, cy - 10 * u, cx + 3 * u, cy + 1 * u], fill=arrow)
    d.polygon([(cx - 9 * u, cy), (cx + 9 * u, cy), (cx, cy + 10 * u)], fill=arrow)
    return image.resize((size, size), Image.LANCZOS)


def raw(path, image, alpha_only):
    w, h = image.size
    data = image.getchannel("A").tobytes() if alpha_only else image.tobytes()
    with open(path, "wb") as out:
        out.write(struct.pack("<HH", w, h) + data)


def main():
    logo = os.path.join(ROOT, "assets", "logo")
    os.makedirs(logo, exist_ok=True)
    raw(os.path.join(logo, "colour.rgba"), draw(128), False)
    raw(os.path.join(logo, "mono.alpha"), draw(112, mono=True), True)
    draw(400).save(os.path.join(logo, "logo.png"))
    res = os.path.join(ROOT, "scripts", "android", "res")
    for name, side in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
        folder = os.path.join(res, "mipmap-" + name)
        os.makedirs(folder, exist_ok=True)
        # the legacy icon: the logo on the background colour, rounded
        back = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        ImageDraw.Draw(back).rounded_rectangle([0, 0, side - 1, side - 1], radius=side // 6, fill=(13, 20, 32, 255))
        back.alpha_composite(draw(side * 3 // 4), (side // 8, side // 8))
        back.save(os.path.join(folder, "ic_launcher.png"))
        # the adaptive icon's foreground: 108 dp, the logo in its middle 66
        fore_side = side * 108 // 48
        fore = Image.new("RGBA", (fore_side, fore_side), (0, 0, 0, 0))
        inner = fore_side * 60 // 108
        fore.alpha_composite(draw(inner), ((fore_side - inner) // 2, (fore_side - inner) // 2))
        fore.save(os.path.join(folder, "ic_launcher_foreground.png"))
    return 0


if __name__ == "__main__":
    sys.exit(main())

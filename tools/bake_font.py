#!/usr/bin/env python3
"""Bakes the menu font into assets/fonts/menu.font.

    tools/bake_font.py MPLUSRounded1c-Medium.ttf assets/fonts/menu.font [GowunDodum-Regular.ttf]

M PLUS Rounded 1c comes from https://github.com/google/fonts (ofl/mplusrounded1c),
Gowun Dodum, for the Hangul the Korean menu uses (frontend/src/ko.rs), from
the same place (ofl/gowundodum). Both are under the SIL Open Font License.
The file holds one alpha atlas and, for each size, its glyphs:

    b"PNF1", u16 atlas width, u16 atlas height, u16 sizes
    per size: u16 pixels, u16 line height, u16 ascent, u16 glyphs
        per glyph: u32 code point, u16 x, u16 y, u16 width, u16 height,
                   i16 left, i16 top (from the baseline), u16 advance
    atlas width * atlas height alpha bytes
"""
import os
import re
import struct
import sys

from PIL import Image, ImageDraw, ImageFont

SIZES = (15, 13)
CHARACTERS = [chr(c) for c in range(32, 127)] + [chr(c) for c in range(160, 256)] + list("…←→↑↓")
WIDTH = 512


HANGUL_SCALE = 0.95


def korean_characters():
    """every letter the Korean menu text uses that the Latin set lacks."""
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    text = open(os.path.join(here, "frontend", "src", "ko.rs"), encoding="utf-8").read()
    return sorted({c for c in "".join(re.findall(r'"([^"]*)"', text)) if ord(c) > 0x2000 and c not in CHARACTERS})


def main(ttf, out, hangul_ttf=None):
    fonts = [ImageFont.truetype(ttf, size) for size in SIZES]
    extra = korean_characters() if hangul_ttf else []
    hangul = [ImageFont.truetype(hangul_ttf, round(size * HANGUL_SCALE)) for size in SIZES] if hangul_ttf else [None] * len(SIZES)
    placed, x, y, row = [], 1, 1, 0
    for font, korean in zip(fonts, hangul):
        glyphs = []
        for char in CHARACTERS + extra:
            face = korean if char in extra else font
            left, top, right, bottom = face.getbbox(char, anchor="ls")
            width, height = max(right - left, 0), max(bottom - top, 0)
            if x + width + 1 > WIDTH:
                x, y, row = 1, y + row + 1, 0
            glyphs.append((char, face, x, y, width, height, left, top, round(face.getlength(char))))
            x, row = x + width + 1, max(row, height)
        placed.append(glyphs)
    height = y + row + 1
    atlas = Image.new("L", (WIDTH, height), 0)
    draw = ImageDraw.Draw(atlas)
    out_bytes = bytearray(b"PNF1" + struct.pack("<HHH", WIDTH, height, len(fonts)))
    for font, size, glyphs in zip(fonts, SIZES, placed):
        ascent, descent = font.getmetrics()
        out_bytes += struct.pack("<HHHH", size, ascent + descent, ascent, len(glyphs))
        for char, face, gx, gy, w, h, left, top, advance in glyphs:
            if w and h:
                draw.text((gx - left, gy - top), char, font=face, fill=255, anchor="ls")
            out_bytes += struct.pack("<IHHHHhhH", ord(char), gx, gy, w, h, left, top, advance)
    out_bytes += atlas.tobytes()
    open(out, "wb").write(out_bytes)
    print(f"{out}: {WIDTH}x{height} atlas, {len(out_bytes)} bytes")


if __name__ == "__main__":
    main(*sys.argv[1:4])

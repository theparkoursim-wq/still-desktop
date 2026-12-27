"""Packs the outlines of a TrueType font into the small file that core/src/font.rs reads.

    python tools/font.py BarlowSemiCondensed-Regular.ttf core/font/regular.bin

Needs fonttools. Layout: a count, then for each glyph its character, advance and outline.
Every number is a zigzag varint, and points are stored as steps from the one before.
"""
import sys
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont

CHARS = [*range(0x20, 0x7F), 0xA1, 0xB0, 0xB7, 0xBF, *range(0xC0, 0x100), 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2026, 0x2212]

out = bytearray()


def put(n):
    n = n * 2 if n >= 0 else -n * 2 - 1
    while n > 127:
        out.append(n & 127 | 128)
        n >>= 7
    out.append(n)


font = TTFont(sys.argv[1])
assert font["head"].unitsPerEm == 1000
names, glyphs = font.getBestCmap(), font.getGlyphSet()
chars = [c for c in CHARS if c in names]
put(len(chars))
for c in chars:
    pen = DecomposingRecordingPen(glyphs)
    glyphs[names[c]].draw(pen)
    steps, at = [], (0, 0)
    for op, pts in pen.value:
        if op == "moveTo":
            steps.append((0, pts))
        elif op == "lineTo":
            steps.append((1, pts))
        elif op == "qCurveTo":
            # TrueType leaves out the points that lie halfway between two controls.
            for i, p in enumerate(pts[:-1]):
                q = pts[i + 1]
                end = q if i == len(pts) - 2 else (round((p[0] + q[0]) / 2), round((p[1] + q[1]) / 2))
                steps.append((2, (p, end)))
    put(c)
    put(glyphs[names[c]].width)
    put(len(steps))
    for op, pts in steps:
        put(op)
        for x, y in pts:
            put(round(x) - at[0])
            put(round(y) - at[1])
            at = round(x), round(y)
open(sys.argv[2], "wb").write(out)
print(len(chars), "glyphs,", len(out), "bytes; missing", [hex(c) for c in CHARS if c not in names])

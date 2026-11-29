"""Builds colr-test.ttf, a tiny COLR font for fastframe-emoji's tests.

    python3 colr-test.py colr-test.ttf

Needs fontTools. Every glyph is a square or two, so the tests can say which
colour lands where:

- U+1F600 is COLR v0: a red square with a blue square layered in its middle.
- U+1F7E0 is COLR v1: a square filled with a sweep gradient that turns from
  red through green and blue back to red around the square's centre.
- U+0041 (A) is an outline with no colour glyph, which the tests expect to
  be refused.

Units per em 1000, ascent 950 and descent 250, so the cell is 1.2 em tall
and one em wide. The squares stand on the baseline.
"""

import sys

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.otTables import PaintFormat


def rectangle(left, bottom, right, top):
    pen = TTGlyphPen(None)
    pen.moveTo((left, bottom))
    pen.lineTo((left, top))
    pen.lineTo((right, top))
    pen.lineTo((right, bottom))
    pen.closePath()
    return pen.glyph()


def main(output):
    order = [".notdef", "square", "dot", "face", "sweep", "A"]
    builder = FontBuilder(1000, isTTF=True)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap({0x1F600: "face", 0x1F7E0: "sweep", 0x41: "A"})
    square = rectangle(100, 0, 900, 800)
    glyphs = {
        ".notdef": TTGlyphPen(None).glyph(),
        "square": square,
        "dot": rectangle(300, 200, 700, 600),
        "face": rectangle(100, 0, 900, 800),
        "sweep": rectangle(100, 0, 900, 800),
        "A": rectangle(100, 0, 900, 800),
    }
    builder.setupGlyf(glyphs)
    # Each left side bearing is the outline's left edge, so the outlines
    # sit where their points say.
    builder.setupHorizontalMetrics(
        {name: (1000, getattr(glyphs[name], "xMin", 0)) for name in order}
    )
    builder.setupHorizontalHeader(ascent=950, descent=-250)
    builder.setupOS2(sTypoAscender=950, sTypoDescender=-250, usWinAscent=950, usWinDescent=250)
    builder.setupNameTable({"familyName": "COLR Test", "styleName": "Regular"})
    builder.setupPost()
    builder.font["CPAL"] = buildCPAL(
        [[(1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0), (0.0, 1.0, 0.0, 1.0)]]
    )
    stops = [
        {"StopOffset": 0.0, "PaletteIndex": 0, "Alpha": 1.0},
        {"StopOffset": 1 / 3, "PaletteIndex": 2, "Alpha": 1.0},
        {"StopOffset": 2 / 3, "PaletteIndex": 1, "Alpha": 1.0},
        {"StopOffset": 1.0, "PaletteIndex": 0, "Alpha": 1.0},
    ]
    builder.font["COLR"] = buildCOLR(
        {
            "face": [("square", 0), ("dot", 1)],
            "sweep": {
                "Format": PaintFormat.PaintGlyph,
                "Glyph": "square",
                "Paint": {
                    "Format": PaintFormat.PaintSweepGradient,
                    "ColorLine": {"Extend": "pad", "ColorStop": stops},
                    "centerX": 500,
                    "centerY": 400,
                    "startAngle": 0.0,
                    "endAngle": 360.0,
                },
            },
        }
    )
    builder.save(output)


if __name__ == "__main__":
    main(sys.argv[1])

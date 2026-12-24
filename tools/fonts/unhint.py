"""Takes the hinting out of TrueType fonts, so that every size keeps the shapes that were drawn.

usage: python unhint.py <font.ttf>...   (needs fontTools, writes the files in place)
"""
import sys
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import ttProgram

SMOOTH = 0x0002 | 0x0008  # gray, in both directions, and never fitted to the grid

for path in sys.argv[1:]:
    font = TTFont(path)
    for name in ("fpgm", "prep", "cvt "):
        if name in font:
            del font[name]
    for name in font.getGlyphOrder():
        glyph = font["glyf"][name]
        if hasattr(glyph, "program"):
            glyph.program = ttProgram.Program()
            glyph.program.fromBytecode(b"")
        if glyph.isComposite():
            for component in glyph.components:
                component.flags &= ~0x0100  # WE_HAVE_INSTRUCTIONS
    font["gasp"].gaspRange = {0xFFFF: SMOOTH}
    font["maxp"].maxSizeOfInstructions = 0
    font["head"].flags &= ~0x0014  # sizes and advances that depend on instructions
    font.save(path)
    print(path)

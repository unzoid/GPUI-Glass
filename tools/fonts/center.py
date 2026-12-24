"""Puts capital letters into the middle of a line, as they are in Inter. A control centers lines, not letters.

usage: python center.py <font.ttf>...   (needs fontTools, writes the files in place)
"""
import sys
from fontTools.ttLib import TTFont

for path in sys.argv[1:]:
    font = TTFont(path)
    lines, os2 = font["hhea"], font["OS/2"]
    height = lines.ascent - lines.descent
    ascent = (height + os2.sCapHeight + 1) // 2
    descent = height - ascent
    lines.ascent = os2.sTypoAscender = os2.usWinAscent = ascent
    os2.usWinDescent = descent
    lines.descent = os2.sTypoDescender = -descent
    lines.lineGap = os2.sTypoLineGap = 0
    font.save(path)
    print(path, ascent, descent)

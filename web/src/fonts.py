"""Cuts the two typefaces down to the characters that static/site.css names for them (unicode-range).

    uv run --with fonttools --with brotli python src/fonts.py

It reads the packages in node_modules and writes static/fonts. What is left is drawn exactly as before, to the pixel.
Inter holds what the pages show, and src/check.ts says when a character is missing. Visitors type into the editors,
which are set in mono, so accents stay there.
"""
import re
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parent.parent
css = (root / "static/site.css").read_text()
for name, package, file in [
    ("inter-latin", "inter", "inter-latin-opsz-normal"),
    ("mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"),
]:
    said = re.search(rf"{name}\.woff2.*?unicode-range:([^;]*);", css, re.S)[1]
    ranges = re.findall(r"U\+([0-9A-F]+)(?:-([0-9A-F]+))?", said)
    # The letters' boxes stay as the designers' tools wrote them. Measured anew, they move the smoothing of some edges.
    font = TTFont(root / f"node_modules/@fontsource-variable/{package}/files/{file}.woff2", recalcBBoxes=False)
    o = Options()
    # On screens with large pixels, Chrome fits a letter to them by its name.
    o.glyph_names = True
    o.layout_features = ["calt", "ccmp", "kern", "mark", "mkmk", "tnum"]
    o.name_IDs = [0, 1, 2, 13, 14]
    s = Subsetter(o)
    s.populate(unicodes={c for a, b in ranges for c in range(int(a, 16), int(b or a, 16) + 1)})
    s.subset(font)
    # Both are drawn at 400, the lightest weight in the styles. What leads to a lighter one is left out.
    axis = next(a for a in font["fvar"].axes if a.axisTag == "wght")
    assert axis.defaultValue == 400
    axis.minValue = 400
    shapes = font["gvar"].variations
    for glyph, ways in shapes.items():
        shapes[glyph] = [w for w in ways if w.axes.get("wght", (0, 0, 0))[1] >= 0]
    font.flavor = "woff2"
    font.save(root / f"static/fonts/{name}.woff2")

#!/usr/bin/env python3
"""Makes the two fonts of the drawn covers (src/book/cover/) from those of Google Fonts.

Needed only to change them; the results are in git. Literata is for the title, Inter for the authors.
Of each only one weight stays, and of the letters Latin, Cyrillic and Greek. Both are under the SIL
Open Font License without a reserved name, so the changed fonts may keep theirs. The licence goes with
the program: notices/font-<name>.txt.

Needs `fonttools` (4.69.1 was used) and the files of SOURCE in one folder:

    python3 -B tools/cover_fonts.py FOLDER
"""
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SOURCE = "https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/"
FONTS = {
    # literata/Literata[opsz,wght].ttf and inter/Inter[opsz,wght].ttf
    "Literata[opsz,wght].ttf": ("literata.ttf", {"wght": 600, "opsz": 36}),
    "Inter[opsz,wght].ttf": ("inter.ttf", {"wght": 400, "opsz": 18}),
}
LETTERS = [
    (0x20, 0x24F),  # Latin
    (0x300, 0x36F),  # accents of their own
    (0x370, 0x3FF),  # Greek
    (0x400, 0x52F),  # Cyrillic
    (0x1E00, 0x1EFF),  # Latin, with Vietnamese
    (0x2000, 0x206F), (0x20A0, 0x20BF), (0x2116, 0x2116), (0x2122, 0x2122),  # signs
    (0x2190, 0x2193), (0x2200, 0x22FF), (0x25A0, 0x26FF),
]


def main(folder):
    goal = Path(__file__).resolve().parent.parent / "src" / "book" / "cover"
    for name, (small, axes) in FONTS.items():
        font = TTFont(folder / name, recalcTimestamp=False)
        font = instantiateVariableFont(font, axes)
        options = Options()
        options.layout_features = ["ccmp", "kern", "liga", "locl", "mark", "mkmk"]
        options.hinting = False
        options.glyph_names = False
        options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
        # The signature, and a table that only programs for desktop publishing read.
        options.drop_tables += ["DSIG", "STAT"]
        subsetter = Subsetter(options)
        subsetter.populate(unicodes=[c for first, last in LETTERS for c in range(first, last + 1)])
        subsetter.subset(font)
        font.save(goal / small)
        print(f"{small}: {(goal / small).stat().st_size // 1024} KB, {len(font.getBestCmap())} characters")


if __name__ == "__main__":
    main(Path(sys.argv[1]))

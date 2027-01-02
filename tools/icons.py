#!/usr/bin/env python3
"""Draws the icons of the application from web/icon.svg: icons/BookWeave.icns, icons/BookWeave.ico and icon.png.

Only after a change of the picture, and only on a Mac: it uses sips and iconutil. The results are in git.

    python3 -B tools/icons.py
"""
import re
import struct
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# A quiet background in the violet of the web page.
TOP, BOTTOM = "#f8f4fd", "#ddd2f3"
# Of 1024: the edge around the tile, the radius of its corners, the width of the book.
# On a Mac all icons stand on a tile with this edge; on Windows a tile fills its square.
MAC = (100, 186, 612)
WINDOWS = (0, 160, 760)
# The lines would become too thin in small sizes.
WINDOWS_SMALL = (0, 160, 900)


def png(folder, size, look):
    """The icon in one size, drawn for this size and not made smaller."""
    edge, corner, width = look
    book = (ROOT / "web" / "icon.svg").read_text(encoding="utf-8")
    book, side = re.subn(r"^<svg ", f'<svg x="{512 - width / 2}" y="{524 - width / 2}" width="{width}" height="{width}" ', book)
    if side != 1:
        raise SystemExit("web/icon.svg has changed")
    tile = 1024 - 2 * edge
    source, goal = folder / "icon.svg", folder / f"{size}-{width}.png"
    source.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 1024 1024">'
        f'<defs><linearGradient id="tile" x2="0" y2="1"><stop stop-color="{TOP}"/>'
        f'<stop offset="1" stop-color="{BOTTOM}"/></linearGradient></defs>'
        f'<rect x="{edge}" y="{edge}" width="{tile}" height="{tile}" rx="{corner}" fill="url(#tile)"/>{book}</svg>',
        encoding="utf-8",
    )
    subprocess.run(["sips", "-s", "format", "png", source, "--out", goal], check=True, stdout=subprocess.DEVNULL)
    return goal


def mac(folder):
    icons = folder / "BookWeave.iconset"
    icons.mkdir()
    for points in (16, 32, 128, 256, 512):
        png(folder, points, MAC).rename(icons / f"icon_{points}x{points}.png")
        png(folder, 2 * points, MAC).rename(icons / f"icon_{points}x{points}@2x.png")
    subprocess.run(["iconutil", "-c", "icns", icons, "-o", ROOT / "icons" / "BookWeave.icns"], check=True)


def windows(folder):
    """An ICO is a list of pictures; Windows takes PNG since Vista."""
    sizes = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
    pictures = [png(folder, size, WINDOWS_SMALL if size <= 32 else WINDOWS).read_bytes() for size in sizes]
    head, start = struct.pack("<3H", 0, 1, len(sizes)), 6 + 16 * len(sizes)
    for size, picture in zip(sizes, pictures):
        head += struct.pack("<4B2H2I", size % 256, size % 256, 0, 0, 1, 32, len(picture), start)
        start += len(picture)
    (ROOT / "icons" / "BookWeave.ico").write_bytes(head + b"".join(pictures))


def root(folder):
    """The look of the Mac in the root of the repository, where other programs find it for the project."""
    (ROOT / "icon.png").write_bytes(png(folder, 512, MAC).read_bytes())


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as name:
        mac(Path(name))
        windows(Path(name))
        root(Path(name))

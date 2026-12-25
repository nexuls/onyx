#!/usr/bin/env python3
"""Writes every file of the logos of Onyx and Geode from `shapes.py` and `letters.py`.

Run it after a change to the shapes or colours: `python3 assets/brand/build.py`.
It needs `rsvg-convert` (librsvg) for the pictures and Pillow for the icons of
Windows and macOS. Do not edit the files it writes.
"""

import io
import subprocess
from functools import partial
from pathlib import Path

from PIL import Image

from letters import WORDS
from shapes import SIZE, crystal, stone

HERE = Path(__file__).parent
# By what lies behind the logo. The jade is also the accent of Strata.
INK = {"dark": "#f2eee6", "light": "#161412"}
JADE = {"dark": "#5fc9a2", "light": "#0f7355"}
TILE = {"dark": "#0c0b0a", "light": "#f2eee6"}


def num(value):
    text = f"{value:.2f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text


def path(*shapes):
    """The shapes as one path, with the corner of the square at zero."""
    middle = SIZE / 2
    return "".join(
        "".join(c + " ".join(f"{num(x + middle)} {num(y + middle)}" for x, y in points) for c, points in shape) + "Z"
        for shape in shapes)


def mark(name, ink, jade, small=False):
    """The mark alone. Small ones have a wider cut and a larger crystal, so that both stay visible."""
    if name == "onyx":
        return f'<path fill="{ink}" d="{path(*stone(17 if small else 9))}"/>'
    halves, grown = stone(17 if small else 9, apart=9), crystal(35 if small else 30)
    if ink == jade:
        return f'<path fill="{ink}" d="{path(*halves, grown)}"/>'
    return f'<path fill="{ink}" d="{path(*halves)}"/><path fill="{jade}" d="{path(grown)}"/>'


def file(name, width, height, body, shown=None):
    size = shown or (width, height)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {num(width)} {num(height)}" '
            f'width="{num(size[0])}" height="{num(size[1])}" role="img"><title>{name.title()}</title>{body}</svg>\n')


def word(name, ink, x=0.0, y=0.0, height=100.0):
    """The name in letters `height` high. Returns it with its width."""
    at, scale, body = 0.0, height / 100, ""
    for space, (letter, width) in WORDS[name]:
        at += space
        body += f'<path transform="translate({num(at)})" d="{letter}"/>'
        at += width
    place = f"translate({num(x)} {num(y)}) scale({scale:g})"
    return f'<g fill="{ink}" fill-rule="evenodd" transform="{place}">{body}</g>', at * scale


def lockup(name, ink, jade, stacked=False):
    """Mark and name together, side by side or below each other."""
    drawn = mark(name, ink, jade)
    if stacked:
        space, letter = 48, 46
        _, wide = word(name, ink, height=letter)
        width = max(wide, SIZE)
        letters, _ = word(name, ink, (width - wide) / 2, SIZE + space, letter)
        drawn = f'<g transform="translate({num((width - SIZE) / 2)})">{drawn}</g>'
        return file(name, width, SIZE + space + letter, drawn + letters)
    space, letter = 72, 88
    letters, wide = word(name, ink, SIZE + space, (SIZE - letter) / 2, letter)
    return file(name, SIZE + space + wide, SIZE, drawn + letters)


def icon(name, behind="dark", margin=64, small=False):
    """The mark on a tile of 1024. Without a margin the tile has no corners either."""
    side = 1024 - 2 * margin
    round_ = side * 0.225 if margin else 0
    body = f'<rect x="{margin}" y="{margin}" width="{side}" height="{side}" rx="{num(round_)}" fill="{TILE[behind]}"/>'
    if margin:  # keeps the tile apart from a panel of the same colour
        line = 24 if small else 6
        body += (f'<rect x="{margin + line // 2}" y="{margin + line // 2}" width="{side - line}" height="{side - line}" '
                 f'rx="{num(round_ - line / 2)}" fill="none" stroke="{INK[behind]}" stroke-opacity=".14" stroke-width="{line}"/>')
    # Launchers may cut a tile without corners to a circle, so its mark is smaller.
    size = side * (0.74 if small else 0.6 if margin else 0.5)
    drawn = mark(name, INK[behind], JADE[behind], small)
    corner = num(512 - size / 2)
    return file(name, 1024, 1024, f'{body}<g transform="translate({corner} {corner}) scale({num(size / SIZE)})">{drawn}</g>')


def picture(svg, width):
    """Draws an SVG with a width in pixels."""
    done = subprocess.run(["rsvg-convert", "-w", str(width)], input=svg.encode(), capture_output=True, check=True)
    return Image.open(io.BytesIO(done.stdout)).convert("RGBA")


def drawings(name):
    """Every SVG by its file name."""
    square = lambda body, shown=None: file(name, SIZE, SIZE, body, shown)
    svgs = {
        "symbolic": square(mark(name, "currentColor", "currentColor", small=True), (16, 16)),
        "icon": icon(name),
        "icon-on-light": icon(name, "light"),
        "icon-small": icon(name, margin=40, small=True),
        "icon-square": icon(name, margin=0),
    }
    for end, ink, jade in (("", INK["dark"], JADE["dark"]), ("-on-light", INK["light"], JADE["light"]),
                           ("-white", "#ffffff", "#ffffff"), ("-black", "#000000", "#000000")):
        letters, wide = word(name, ink)
        svgs["mark" + end] = square(mark(name, ink, jade))
        svgs["mark-small" + end] = square(mark(name, ink, jade, small=True))
        svgs["wordmark" + end] = file(name, wide, 100, letters)
        svgs["logo" + end] = lockup(name, ink, jade)
        svgs["logo-stacked" + end] = lockup(name, ink, jade, stacked=True)
    if name == "geode":  # apart, so that the app can give each its own colour
        part = partial(mark, name, small=True)
        svgs["symbolic-stone"] = square(part("currentColor", "none"), (16, 16))
        svgs["symbolic-crystal"] = square(part("none", "currentColor"), (16, 16))
    return svgs


def build(name):
    folder, svgs = HERE / name, drawings(name)
    (folder / "png").mkdir(parents=True, exist_ok=True)
    for title, svg in svgs.items():
        (folder / f"{title}.svg").write_text(svg)
        if not title.startswith(("icon", "symbolic")):
            picture(svg, 1024 if title.startswith("mark") else 2048).save(folder / "png" / f"{title}.png")

    def sizes(large, wanted):
        return [picture(svgs["icon-small"] if size <= 64 else large, size) for size in wanted]

    tiles = sizes(svgs["icon"], (16, 24, 32, 48, 64, 128, 256, 512, 1024))
    for tile in tiles:
        tile.save(folder / "png" / f"icon-{tile.width}.png")
    for title in ("icon-on-light", "icon-square"):
        picture(svgs[title], 1024).save(folder / "png" / f"{title}-1024.png")
    *rest, largest = [tile for tile in tiles if tile.width <= 256]
    largest.save(folder / f"{name}.ico", sizes=[t.size for t in [*rest, largest]], append_images=rest)
    # Apple leaves more room around the tile than the others do.
    *rest, largest = sizes(icon(name, margin=100), (16, 32, 64, 128, 256, 512, 1024))
    largest.save(folder / f"{name}.icns", append_images=rest)


if __name__ == "__main__":
    for each in WORDS:
        build(each)

"""The mark of Onyx and Geode: a stone with one cut through it.

The stone is a square with full, round sides. A cut from corner to corner and the
opening in its middle leave two halves, which are the same shape turned around.
Onyx is the closed stone. In Geode the halves have moved apart, and a crystal
shows between them.

Shapes are lists of `(command, points)` around the middle, 100 to each side.
"""

from math import sqrt

SIZE = 200
# One quarter of the outline, from the top to the right.
QUARTER = ((0, -100), (78, -100), (100, -78), (100, 0))
OPENING = 46  # from the middle to its straight sides
CHAMFER = 38  # how much two of its corners lose


def split(curve, t):
    """The first part of a curve, up to `t`."""
    between = lambda p, q: (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
    first, rest = [curve[0]], list(curve)
    while len(rest) > 1:
        rest = [between(p, q) for p, q in zip(rest, rest[1:])]
        first.append(rest[0])
    return first


def half(gap):
    """The upper left half, which ends `gap / 2` before the middle of the cut."""
    reach = gap / sqrt(2)  # the edge of the cut is where x + y = -reach
    low, high = 0.0, 1.0
    for _ in range(40):
        t = (low + high) / 2
        x, y = split(QUARTER, t)[-1]
        low, high = (t, high) if x + y < -reach else (low, t)
    start = split(QUARTER, low)
    end = [(y, x) for x, y in start]  # the stone is its own mirror image along the cut
    a, c = OPENING, CHAMFER
    return [
        ("M", [start[-1]]),
        ("C", start[-2::-1]),
        ("C", [(-x, y) for x, y in QUARTER[1:]]),
        ("C", end[1:]),
        ("L", [(-a, a - reach)]), ("L", [(-a, c - a)]), ("L", [(c - a, -a)]), ("L", [(a - reach, -a)]),
    ]


def moved(shape, by=0.0, times=1.0, turned=False):
    """A shape moved to the lower right, made larger, and then turned around if wished."""
    sign = -1 if turned else 1
    return [(c, [(sign * (x + by) * times, sign * (y + by) * times) for x, y in points]) for c, points in shape]


def stone(gap, apart=0.0):
    """Both halves, each moved `apart` from the middle. The whole keeps its size."""
    times = 100 / (100 + apart)
    return [moved(half(gap), -apart, times, turned) for turned in (False, True)]


def crystal(radius):
    points = [(0, -radius), (radius, 0), (0, radius), (-radius, 0)]
    return [("M" if i == 0 else "L", [p]) for i, p in enumerate(points)]

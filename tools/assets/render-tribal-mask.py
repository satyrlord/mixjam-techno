"""Render the high-resolution tribal mask of the Visualizer from its vector outline.

The outline redraws `assets/app/mixjam-techno.png` in the same 256-unit frame:
smooth Catmull-Rom outlines, arcs, bands, and capsules, mirrored on the
vertical axis at x = 128. The helper fills each shape on an 8x supersampled
canvas and box-filters it, so each edge is sharp at the output size.
"""
from __future__ import annotations

import argparse
from io import BytesIO
import math
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "local-data" / "icon-renderer"))

from PIL import Image, ImageDraw


FRAME = 256.0
AXIS = FRAME / 2
SIZE = 1024
SUPERSAMPLE = 8
DESTINATION = ROOT / "assets/app/1024/mixjam-techno.png"
CURVE_STEPS = 12
ARC_STEPS = 16

DARK = (1, 36, 51)
MINT = (178, 235, 214)
TEAL = (1, 142, 175)
BLUE = (2, 111, 162)
RAY = (8, 94, 119)

Point = tuple[float, float]


def mirror(points: list[Point]) -> list[Point]:
    return [(FRAME - x, y) for x, y in points]


def symmetric(left: list[Point]) -> list[Point]:
    """A closed outline from its left half, which starts and ends on the axis."""
    return left + mirror(left[::-1])[1:-1]


def smooth(points: list[Point], corners: tuple[int, ...] = ()) -> list[Point]:
    """A closed Catmull-Rom spline through the points; a corner keeps its point sharp."""
    count = len(points)
    tangents = []
    for index in range(count):
        if index in corners:
            tangents.append((0.0, 0.0))
            continue
        (x0, y0), (x1, y1) = points[index - 1], points[(index + 1) % count]
        tangents.append(((x1 - x0) / 2, (y1 - y0) / 2))
    flat = []
    for index in range(count):
        (ax, ay), (bx, by) = points[index], points[(index + 1) % count]
        (tax, tay), (tbx, tby) = tangents[index], tangents[(index + 1) % count]
        c1 = (ax + tax / 3, ay + tay / 3)
        c2 = (bx - tbx / 3, by - tby / 3)
        for step in range(CURVE_STEPS):
            t = step / CURVE_STEPS
            u = 1 - t
            flat.append((
                u * u * u * ax + 3 * u * u * t * c1[0] + 3 * u * t * t * c2[0] + t * t * t * bx,
                u * u * u * ay + 3 * u * u * t * c1[1] + 3 * u * t * t * c2[1] + t * t * t * by,
            ))
    return flat


def smooth_open(points: list[Point]) -> list[Point]:
    """The spline from the second point to the next-to-last; the end points only steer it."""
    closed = smooth(points)
    return closed[CURVE_STEPS:(len(points) - 2) * CURVE_STEPS + 1]


def arc(cx: float, cy: float, r: float, start: float, end: float) -> list[Point]:
    return [
        (cx + r * math.cos(math.radians(start + (end - start) * step / ARC_STEPS)),
         cy + r * math.sin(math.radians(start + (end - start) * step / ARC_STEPS)))
        for step in range(ARC_STEPS + 1)
    ]


def rounded_rect(x0: float, y0: float, x1: float, y1: float, top: float, bottom: float) -> list[Point]:
    """A rectangle with one corner radius on the top and one on the bottom."""
    return (
        arc(x0 + top, y0 + top, top, 180, 270)
        + arc(x1 - top, y0 + top, top, 270, 360)
        + arc(x1 - bottom, y1 - bottom, bottom, 0, 90)
        + arc(x0 + bottom, y1 - bottom, bottom, 90, 180)
    )


def ellipse(cx: float, cy: float, rx: float, ry: float) -> list[Point]:
    steps = ARC_STEPS * 8
    return [
        (cx + rx * math.cos(2 * math.pi * step / steps), cy + ry * math.sin(2 * math.pi * step / steps))
        for step in range(steps)
    ]


def capsule(a: Point, b: Point, r: float) -> list[Point]:
    angle = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
    return arc(b[0], b[1], r, angle - 90, angle + 90) + arc(a[0], a[1], r, angle + 90, angle + 270)


def area(points: list[Point]) -> float:
    return sum(x0 * y1 - x1 * y0 for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1])) / 2


def band(points: list[Point], width: float) -> tuple[list[Point], list[Point]]:
    """The outer and inner edges of a closed line of constant width."""
    count = len(points)
    sides = ([], [])
    for index, (x, y) in enumerate(points):
        (x0, y0), (x1, y1) = points[index - 1], points[(index + 1) % count]
        length = math.hypot(x1 - x0, y1 - y0)
        nx, ny = (y1 - y0) / length * width / 2, (x0 - x1) / length * width / 2
        sides[0].append((x + nx, y + ny))
        sides[1].append((x - nx, y - ny))
    return tuple(sorted(sides, key=lambda side: -abs(area(side))))


def paired(points: list[Point]) -> list[list[Point]]:
    return [points, mirror(points)]


# The dark silhouette: plume, horns, and face, from the top of the plume down
# the left side to the bottom of the chin.
SILHOUETTE = symmetric([
    (128, 9.4), (118, 9.5), (114.5, 10.5), (112, 12.5), (110.3, 15.5), (109.8, 20),
    (110.3, 26), (110.8, 35), (111.2, 45), (111.5, 55), (111.4, 62), (110.6, 65.4),
    (108.8, 67.3), (106.8, 67.2), (105.4, 64.8), (104.8, 61), (104, 57), (102.8, 52),
    (101.8, 47), (100.8, 42), (100, 37), (99, 34), (97.8, 31.4), (95.5, 29.7), (91, 29.2),
    (86, 29.8), (79.5, 31.4), (74, 33.6), (70.5, 35.8), (68.7, 39), (68.6, 43), (69.8, 46.5),
    (72, 49.3), (75, 51.2), (77.5, 53), (78.8, 56), (79.5, 60), (79.6, 66), (79, 70.5),
    (77.5, 73), (74, 75), (70, 76.8), (66.5, 78.3), (63.5, 80), (61.5, 82.2), (60, 85),
    (59.3, 89), (58.6, 93), (57.8, 98), (57, 104), (56.2, 110), (55.6, 116), (54.9, 122),
    (54.3, 128), (53.8, 134), (53.3, 140), (53.2, 146), (53.6, 152), (54, 158), (54.6, 162),
    (55.6, 166), (56.8, 170), (58.2, 174), (59.7, 178), (61.2, 182), (62.7, 186), (64.2, 190),
    (65.3, 193.5), (66.4, 197), (67.6, 200.5), (68.9, 204), (70.3, 207.5), (71.8, 211),
    (73.2, 214.5), (74.6, 218), (76.2, 221.3), (78, 224.5), (80.2, 228), (82.8, 231.4),
    (85.6, 234.4), (88.6, 236.9), (91.8, 239), (95.5, 240.9), (100, 242.6), (105.5, 244.2),
    (112, 245.5), (120, 246.3), (128, 246.6),
])

# The center line of the mint band around the face.
FACE_BAND = symmetric([
    (128, 79.75), (112, 79.75), (100, 80.1), (90, 81), (82.5, 82.7), (76.5, 85), (72, 88.2),
    (69, 91.8), (67.2, 96), (66, 100.5), (65.1, 105), (64.3, 110.5), (63.6, 116),
    (63.1, 122), (62.6, 128), (62.2, 136), (62.4, 144), (63.2, 152), (64.4, 159),
    (66, 165.5), (68, 171.5), (70, 177.5), (72, 183.5), (74, 189.5), (76.2, 195.5),
    (78.6, 201.5), (81.2, 207.5), (84.2, 213.5), (87.2, 218.5), (90.6, 222.8), (94.6, 226.6),
    (99.5, 230), (105.5, 232.8), (113, 234.6), (120, 235.3), (128, 235.5),
])

PLUME = symmetric([
    (128, 15.2), (121.2, 15.3), (119.2, 15.8), (118, 17.2), (117.6, 19.5), (117.8, 25),
    (118.3, 31), (118.7, 38), (119.1, 43), (119.6, 48), (120.3, 55), (120.8, 60),
    (121.4, 64), (121.8, 68), (122.1, 72), (121.7, 74.8), (120.3, 76.3), (117.8, 77.3),
    (114, 77.8), (112, 79.5), (128, 80),
])

HORN = [
    (77, 38.6), (80, 37.6), (84, 37), (88, 36.4), (91, 36.8), (93.3, 38), (94.3, 40.5),
    (94.8, 44), (95.6, 48), (96.3, 52), (96.8, 56), (97.3, 60), (97.6, 64), (97.6, 68),
    (97, 70.5), (95.5, 72), (92, 72.6), (89, 72.4), (87.6, 71), (87.2, 67), (86.6, 63),
    (86.3, 59), (85.6, 55.5), (84.6, 52.5), (83, 49.8), (80.5, 47.8), (77.5, 46), (75.6, 43.5),
    (75.2, 41), (75.8, 39.4),
]

BROW = [
    (71, 107.6), (70.4, 105), (70.9, 102), (72, 99.6), (74, 97.2), (77, 94.6), (80.5, 92.4),
    (85, 90.4), (90, 89.2), (98, 88.4), (106, 88.4), (112, 89.2), (116, 90.5), (118.6, 92),
    (119.8, 94.6), (120.2, 97.5), (119.8, 101), (119.6, 105), (119.5, 108.5), (119.3, 111),
    (118.4, 112.9), (117.4, 111.6), (116.6, 109.5), (115.8, 107.5), (114.9, 105.6),
    (113.6, 103.6), (111.5, 101.9), (108.5, 100.6), (104, 99.7), (97, 99.5), (90, 99.5),
    (85, 99.8), (81.5, 100.7), (78, 102.2), (75.4, 103.6), (73.5, 105.3), (72.2, 107.2),
]

EYE = (91.5, 128.0)
PUPIL = (91.5, 129.2)

# The teal strand from below the eye, around the nose, to the axis.
STRAND_OUTER = [
    (118.3, 129.6), (116.8, 132), (115.6, 136), (114.6, 140), (113.6, 142), (112.6, 144),
    (111.6, 146), (110, 148), (108.6, 150), (107, 152), (105.6, 154), (104.5, 156),
    (102.8, 158), (101.6, 160), (100.5, 162.5), (99.6, 165), (98.6, 168), (97.6, 171),
    (97.5, 180), (97.8, 183), (98.9, 185.3), (100.8, 186.9), (104, 187.6), (110, 187.65),
    (128, 187.65),
]
STRAND_INNER = [
    (118.3, 129.6), (118.6, 134), (118.3, 140), (117.8, 146), (117.4, 150), (116.6, 152.5),
    (114.8, 154.5), (110.3, 156.2), (107.6, 158), (105.6, 160), (103.8, 163), (102.5, 166),
    (101.6, 169), (101.5, 180), (102.3, 182.5), (104.2, 184.3), (108, 185.2), (116, 185.3),
    (128, 185.3),
]
STRAND = STRAND_OUTER + mirror(STRAND_OUTER[::-1])[1:] + mirror(STRAND_INNER)[1:-1] + STRAND_INNER[::-1][:-1]
STRAND_TIPS = (0, 2 * len(STRAND_OUTER) - 2)

CHEEK_UPPER = [
    (70.3, 151.4), (74, 152.3), (80, 154.2), (86, 155.9), (90, 157.5), (92.6, 159.2),
    (93.8, 161.5), (94, 164), (93.4, 166.3), (91.3, 167.3), (88, 167), (84, 165.8),
    (79, 164.4), (74, 162.7), (71, 161.3), (69.6, 159.5), (69.4, 155), (69.6, 152.3),
]
CHEEK_LOWER = [
    (76.2, 171.3), (80, 171.2), (85, 171.3), (89, 172.1), (92, 173.3), (93.7, 175),
    (93.6, 177.2), (92.3, 178.8), (89, 180.4), (85, 181.1), (80, 181.8), (77, 181.3),
    (75.2, 179.6), (74.5, 177), (74.6, 173.6), (75.2, 172),
]

NOSE_BRIDGE = [
    (130, 92.6), (128, 92.5), (126, 92.8), (124.6, 94), (124, 96.5), (123.4, 104),
    (122.7, 112), (122, 120), (121.6, 126), (121.5, 132), (121.5, 140),
]
NOSE = symmetric(
    smooth_open(NOSE_BRIDGE)
    + [(121.5, 159.5), *arc(112, 165.5, 6, 270, 180), *arc(107.5, 179.5, 1.5, 180, 90), (128, 181)]
)

NOSTRIL = rounded_rect(111.5, 169.5, 120.5, 183, 2.5, 0.001)

CHIN = symmetric([
    (128, 220.3), (122, 219.6), (116, 218.5), (111, 217.6), (107.8, 217.6), (106.2, 218.6),
    (106.6, 220.3), (108.3, 222.1), (111, 224.2), (114.5, 226.2), (119, 227.6),
    (124, 228.3), (128, 228.5),
][::-1])

RAYS = [
    (RAY, (40.05, 100.73), (48.14, 106.88), 5.85),
    (MINT, (33.07, 120.53), (46.34, 126.07), 6.15),
    (RAY, (29.85, 142.94), (45.67, 144.48), 6.0),
    (MINT, (32.10, 166.17), (46.48, 165.56), 6.05),
    (RAY, (37.65, 187.05), (48.09, 180.15), 6.1),
]


def layers() -> list[tuple[tuple[int, int, int], list[list[Point]], list[list[Point]]]]:
    """Each layer: a color, closed outlines to fill, and closed outlines to cut out after."""
    out = []
    for color, a, b, r in RAYS:
        out.append((color, paired(capsule(a, b, r)), []))
    out.append((DARK, [smooth(SILHOUETTE)], []))
    out.append((TEAL, paired(smooth(HORN)), []))
    outer, inner = band(smooth(FACE_BAND), 4.4)
    out.append((MINT, [outer], [inner]))
    out.append((MINT, [smooth(PLUME)], []))
    out.append((BLUE, paired(smooth(BROW)), []))
    out.append((MINT, paired(ellipse(*EYE, 22.5, 22.5)), []))
    out.append((BLUE, paired(ellipse(*EYE, 17.8, 17.8)), []))
    out.append((DARK, paired(ellipse(*PUPIL, 12.1, 11.7)), []))
    out.append((TEAL, [smooth(STRAND, STRAND_TIPS)] + paired(smooth(CHEEK_UPPER)) + paired(smooth(CHEEK_LOWER)), []))
    out.append((MINT, [NOSE], []))
    out.append((DARK, paired(NOSTRIL), []))
    out.append((MINT, [rounded_rect(92.5, 191.5, 163.5, 213.5, 9, 9)], []))
    out.append((DARK, [rounded_rect(98.5, 196.8, 157.5, 207.3, 1, 3.5)], []))
    out.append((MINT, paired(rounded_rect(110.5, 195, 116.8, 204.6, 0.001, 1.5))
                + [rounded_rect(124.4, 195, 131.6, 204.6, 0.001, 1.5)], []))
    out.append((BLUE, [smooth(CHIN)], []))
    return out


def render() -> Image.Image:
    canvas = SIZE * SUPERSAMPLE
    scale = canvas / FRAME
    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    for color, fills, holes in layers():
        coverage = Image.new("L", (canvas, canvas), 0)
        draw = ImageDraw.Draw(coverage)
        for outline in fills:
            draw.polygon([(x * scale, y * scale) for x, y in outline], fill=255)
        for outline in holes:
            draw.polygon([(x * scale, y * scale) for x, y in outline], fill=0)
        layer = Image.new("RGBA", (SIZE, SIZE), color + (0,))
        layer.putalpha(coverage.reduce(SUPERSAMPLE))
        image.alpha_composite(layer)
    return image


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare with the committed PNG")
    args = parser.parse_args()
    output = BytesIO()
    render().save(output, format="PNG", optimize=True)
    data = output.getvalue()
    if args.check:
        if DESTINATION.read_bytes() != data:
            raise ValueError(f"{DESTINATION.relative_to(ROOT)} differs from the vector outline")
    else:
        DESTINATION.parent.mkdir(parents=True, exist_ok=True)
        DESTINATION.write_bytes(data)
    print(f"Tribal mask rendered at {SIZE} by {SIZE} from the vector outline")


if __name__ == "__main__":
    main()

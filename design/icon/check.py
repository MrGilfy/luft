#!/usr/bin/env python3
"""Measures each icon draft against what Flathub's quality guidelines can measure: the footprint
against Flathub's grid (a 103 px square, a 119 px circle, both centred on 128), the margin to the
canvas edge, the contrast of the colours at the silhouette's edge against GNOME's light and dark
backgrounds, and semi-transparent pixels (a baked-in shadow or glow would show as those).

    python3 design/icon/check.py
"""

import io
import math
import subprocess
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
BACKS = {"light": (250, 250, 250), "dark": (36, 36, 36)}
SQUARE, CIRCLE = 103.0, 119.0


def lum(rgb):
    def ch(c):
        c /= 255
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = rgb[:3]
    return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)


def contrast(a, b):
    la, lb = lum(a), lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def straight_edges(svg: Path, size: int):
    """The straight edges of rects and of horizontal or vertical stroked segments, scaled to
    size; returns (on whole pixels, all)."""
    import re
    own = svg.with_name(f"{svg.stem}@{size}.svg")
    src = own if own.exists() else svg
    text = src.read_text()
    canvas = float(re.search(r'viewBox="0 0 (\S+) ', text).group(1))
    k = size / canvas
    edges = []
    for r in re.finditer(r"<rect\b([^>]*)>", text):
        attrs = dict(re.findall(r'(\w[\w-]*)="([^"]*)"', r.group(1)))
        if "width" not in attrs or attrs.get("fill") in ("#fff", "#000"):
            continue
        x, y = float(attrs.get("x", 0)), float(attrs.get("y", 0))
        w, h = float(attrs["width"]), float(attrs["height"])
        edges += [x, x + w, y, y + h]
    for g in re.finditer(r'stroke-width="([\d.]+)"[^>]*>(.*?)</g>', text, re.S):
        half = float(g.group(1)) / 2
        for d in re.findall(r'd="([^"]*)"', g.group(2)):
            for m in re.finditer(r"M\s*([\d.]+)\s+([\d.]+)\s*H\s*([\d.]+)", d):
                edges += [float(m.group(2)) - half, float(m.group(2)) + half]
    on = sum(1 for e in edges if abs(e * k - round(e * k)) < 1e-6)
    return on, len(edges), src.name


def main():
    for svg in sorted(p for p in HERE.glob("?-*.svg") if not p.stem.endswith("-symbolic") and "@" not in p.stem):
        png = subprocess.run(["rsvg-convert", "-w", "128", "-h", "128", str(svg)], check=True, capture_output=True).stdout
        img = Image.open(io.BytesIO(png)).convert("RGBA")
        px = img.load()
        opaque = [(x, y) for y in range(128) for x in range(128) if px[x, y][3] > 0]
        xs, ys = [p[0] for p in opaque], [p[1] for p in opaque]
        x0, x1, y0, y1 = min(xs), max(xs) + 1, min(ys), max(ys) + 1
        margin = min(x0, y0, 128 - x1, 128 - y1)
        far = max(math.hypot(x + 0.5 - 64, y + 0.5 - 64) for x, y in opaque)
        coverage = len(opaque) / (128 * 128)
        in_square = x0 >= 64 - SQUARE / 2 - 0.5 and x1 <= 64 + SQUARE / 2 + 0.5 and y0 >= 64 - SQUARE / 2 - 0.5 and y1 <= 64 + SQUARE / 2 + 0.5
        in_circle = far <= CIRCLE / 2 + 0.5
        # Edge: opaque pixels with a transparent neighbour (anti-aliased rim left out).
        edge = []
        for x, y in opaque:
            if px[x, y][3] < 250:
                continue
            if any(not (0 <= x + dx < 128 and 0 <= y + dy < 128) or px[x + dx, y + dy][3] < 128
                   for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2))):
                edge.append(px[x, y][:3])
        colours = sorted(set(edge), key=lambda c: -edge.count(c))[:3]
        semi = sum(1 for x, y in opaque if 0 < px[x, y][3] < 255)
        rim = 2 * (x1 - x0 + y1 - y0) * 2  # about what anti-aliasing alone gives
        print(f"## {svg.stem}")
        print(f"- bounding box {x1 - x0}×{y1 - y0} px at ({x0},{y0}); margin to the edge {margin} px; covers {coverage:.0%} of the canvas")
        print(f"- inside Flathub's square (103): {'yes' if in_square else 'no'}; inside its circle (119): {'yes' if in_circle else 'no'} (farthest point {far:.1f} px from the centre)")
        for c in colours:
            share = edge.count(c) / len(edge)
            print(f"- edge colour #{c[0]:02x}{c[1]:02x}{c[2]:02x} ({share:.0%} of the edge): contrast {contrast(c, BACKS['light']):.2f} on light, {contrast(c, BACKS['dark']):.2f} on dark")
        sharp = []
        for size in (16, 32, 64):
            on, n, name = straight_edges(svg, size)
            sharp.append(f"{size} px {on}/{n} ({name})")
        print("- straight edges on whole pixels: " + ", ".join(sharp))
        print(f"- semi-transparent pixels: {semi} (anti-aliasing alone gives about {rim}); no shadow or glow" if semi <= rim * 1.5 else f"- semi-transparent pixels: {semi}: check for a shadow or glow")
        print()


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Renders the icon drafts for comparison: each at 16, 32, 64 and 128 px on a light and a dark
background, the symbolic version at 16 px (and 4x enlarged), into previews/<draft>.png, and all
drafts into previews/overview.png. Needs rsvg-convert and Pillow.

    python3 design/icon/render.py
"""

import io
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "previews"
SIZES = [16, 32, 64, 128]
# GNOME's light and dark window backgrounds (libadwaita), where the icons are seen.
BACKS = {"light": (250, 250, 250), "dark": (36, 36, 36)}
SYMBOLIC_INK = {"light": "#2e3436", "dark": "#eeeeec"}
GAP = 24


def render(svg: Path, size: int, recolor: str | None = None) -> Image.Image:
    # A drawing made for this size (<draft>@16.svg, <draft>@32.svg) wins over the 128 one.
    own = svg.with_name(f"{svg.stem}@{size}.svg")
    data = (own if own.exists() else svg).read_bytes()
    if recolor:
        data = data.replace(b"#2e3436", recolor.encode())
    png = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size)], input=data,
                         check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def font(size):
    for f in ("/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/dejavu/DejaVuSans.ttf"):
        if Path(f).exists():
            return ImageFont.truetype(f, size)
    return ImageFont.load_default()


def sheet(draft: Path) -> Image.Image:
    symbolic = draft.with_name(draft.stem + "-symbolic.svg")
    width = GAP + sum(s + GAP for s in SIZES) + (16 + GAP) + (64 + GAP)
    row_h = 128 + 2 * GAP
    img = Image.new("RGB", (width, row_h * 2 + 30), (128, 128, 128))
    d = ImageDraw.Draw(img)
    d.text((GAP, 8), f"{draft.stem}: 16 · 32 · 64 · 128 · symbolic 16 · symbolic ×4",
           fill=(255, 255, 255), font=font(13))
    for r, (name, bg) in enumerate(BACKS.items()):
        y0 = 30 + r * row_h
        d.rectangle([0, y0, width, y0 + row_h], fill=bg)
        x = GAP
        for s in SIZES:
            img.paste(render(draft, s), (x, y0 + GAP + (128 - s)), render(draft, s))
            x += s + GAP
        if symbolic.exists():
            sym = render(symbolic, 16, SYMBOLIC_INK[name])
            img.paste(sym, (x, y0 + GAP + 112), sym)
            x += 16 + GAP
            big = sym.resize((64, 64), Image.NEAREST)
            img.paste(big, (x, y0 + GAP + 64), big)
    return img


def main():
    OUT.mkdir(exist_ok=True)
    drafts = sorted(p for p in HERE.glob("?-*.svg") if not p.stem.endswith("-symbolic") and "@" not in p.stem)
    sheets = []
    for draft in drafts:
        s = sheet(draft)
        s.save(OUT / f"{draft.stem}.png")
        sheets.append(s)
        print(f"previews/{draft.stem}.png")
    if sheets:
        w = max(s.width for s in sheets)
        overview = Image.new("RGB", (w, sum(s.height for s in sheets)), (128, 128, 128))
        y = 0
        for s in sheets:
            overview.paste(s, (0, y))
            y += s.height
        overview.save(OUT / "overview.png")
        print("previews/overview.png")


if __name__ == "__main__":
    sys.exit(main())

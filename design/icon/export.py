#!/usr/bin/env python3
"""Exports the chosen app icon (2-wind) into the packages:

- packaging/icons/io.github.mrgilfy.luft.svg (scalable) and -symbolic.svg;
- packaging/icons/hicolor/<n>x<n>/apps/io.github.mrgilfy.luft.png for 16 and 32 from their own
  drawings and 64, 128, 256, 512 from the 128 px drawing: only sizes whose edges land on whole
  pixels (24 and 48 would not; the scalable SVG covers them);
- app/src-tauri/icons/icon.png (128) and icon.ico (16, 32, 64, 128, 256, each from its drawing).

Needs rsvg-convert and Pillow.   python3 design/icon/export.py
"""

import io
import re
import shutil
import subprocess
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
ICONS = ROOT / "packaging" / "icons"
TAURI = ROOT / "app" / "src-tauri" / "icons"
APP_ID = "io.github.mrgilfy.luft"
PNG_SIZES = [16, 32, 64, 128, 256, 512]
ICO_SIZES = [16, 32, 64, 128, 256]


def source(size: int) -> Path:
    own = HERE / f"2-wind@{size}.svg"
    return own if own.exists() else HERE / "2-wind.svg"


def png(size: int) -> Image.Image:
    data = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(source(size))],
                          check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(data)).convert("RGBA")


def clean_svg(src: Path, dst: Path):
    """Copies an SVG without its design comments."""
    text = re.sub(r"\s*<!--.*?-->", "", src.read_text(), flags=re.S)
    dst.write_text(text)


def main():
    clean_svg(HERE / "2-wind.svg", ICONS / f"{APP_ID}.svg")
    clean_svg(HERE / "2-wind-symbolic.svg", ICONS / f"{APP_ID}-symbolic.svg")
    hicolor = ICONS / "hicolor"
    if hicolor.exists():
        shutil.rmtree(hicolor)
    for size in PNG_SIZES:
        out = hicolor / f"{size}x{size}" / "apps" / f"{APP_ID}.png"
        out.parent.mkdir(parents=True)
        png(size).save(out, optimize=True)
        print(out.relative_to(ROOT), "from", source(size).name)
    png(128).save(TAURI / "icon.png", optimize=True)
    images = [png(s) for s in ICO_SIZES]
    images[-1].save(TAURI / "icon.ico", format="ICO", sizes=[(s, s) for s in ICO_SIZES], append_images=images[:-1])
    print((TAURI / "icon.png").relative_to(ROOT), "and icon.ico", ICO_SIZES)


if __name__ == "__main__":
    main()

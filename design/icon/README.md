# App icon (2026-12-09)

We chose variant 2 "Wind" from round 2 and asked for three lines of air, in the manner of the classic wind symbol:
- **top:** a medium line that ends in a curl upwards;
- **middle:** the longest line, also curling upwards;
- **bottom:** a medium line that curls downwards.

The lines flow into the curls without a kink, are of equal weight, have round ends, and every curl keeps an open eye. It is our own drawing; no template was copied.

In the packages since 2026-12-10: `export.py` writes `packaging/icons/` and the Tauri icons (`app/src-tauri/icons/icon.png`, `icon.ico`). Brand colours are in the metainfo. Rounds 1 and 2 (the other drafts) are in the git history.

![overview](previews/overview.png)

| File | What |
|---|---|
| `2-wind@32.svg` | **the source drawing**, on the 32 px grid |
| `2-wind.svg` | the 128 px icon: the 32 px drawing ×4, moved down 2 px. Every straight edge lands on a whole pixel at 128, 64 and 32 |
| `2-wind@16.svg` | drawn for 16 px: the board and two straight lines |
| `2-wind-symbolic.svg` | the symbolic icon, 16×16, one colour |
| `previews/overview.png` | 16, 32, 64 and 128 px on GNOME's light and dark background, then the symbolic icon at 16 px and ×4 |
| `previews/app-icon-preview.png` | the icon in GNOME's *App Icon Preview* (3.5.1) |
| `previews/branding.png` | brand colour candidates behind the icon |
| `previews/sidebar.png` | the sidebar mark in the app, dark and light, at 1× and 2× |
| `render.py`, `check.py` | render the previews; measure footprint, edge contrast, whole-pixel edges, shadows |

## Geometry (32 px units; ×4 for the 128 px icon)

- **The tile:** 24×24 at (4, 3), radius 4, with a 1 px front profile in `#b97a26`. Two walnut squares (top right, bottom left), two amber.
- **The lines:** 2 px wide (8 at 128), centred on whole pixels at y 11, 15 and 19. That leaves 2 px between the lines.

  | Line | x | Curl | Visible length |
  |---|---|---|---|
  | top | 8 → 13 | up | 9.5 |
  | middle | 7 → 22 | up | 19.5, the longest |
  | bottom | 11 → 18 | down | 11.5 |

- **Optical centring**: horizontally the air runs from 6 to 25.5. That leaves 2 px of tile to the left and 2.5 px right of the curls; the extra half pixel balances the heavier curls. The ink's centre of mass lies exactly on the tile's centre (x 16.00, measured on a 640 px render). Vertically it runs from 5 to 25, 2 px from top and bottom. Its centre of mass sits 0.4 px above the middle, which is optically right above the front profile. The first version had only 1 px on the left and 2.5 px on the right.
- **The curls:**
  - Each is a circle of radius 2.5 (10 at 128). The straight line is its tangent at the bottom (top for the downward curl), so there is no kink.
  - Each runs 250° and stops 20° short of three quarters. The tail then stays 1.4 px clear of its own line, and the eye (3 px across at 32) stays open.
  - The top and middle curls are 2.85 px apart at their closest point, more than a line width.
- **At 16 px:**
  - Curls do not survive, so the icon is the board with two straight 1 px lines.
  - The symbolic icon keeps three lines: a hook up in the light top-left square, the longest line straight through the gap between the dark squares, and a hook down in the light bottom-right square. All edges are on whole pixels.

## Checks

**Measured by `check.py`:**
- **Footprint:** 96×100 px, inside Flathub's 103 px square, 14 px from every edge.
- **Edge contrast on light / dark:**
  - amber: 2.1 / 7.0;
  - walnut: 4.4 / 3.4;
  - the front profile: 3.4 / 4.3.

  No dark colour is at the edge.
- **Straight edges on whole pixels:** 16 px 28/28, 32 px 26/26, 64 px 26/26.
- **No shadow or glow:** only anti-aliasing is semi-transparent.

**[Flathub's quality guidelines](https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines/quality-guidelines):**
- square SVG ✓;
- reasonable footprint ✓;
- contrast on light and dark ✓;
- not too simple (two colours of squares, three lines) nor too detailed (no element under 2 px at 32) ✓;
- no baked-in shadows ✓.

**[GNOME HIG](https://developer.gnome.org/hig/guidelines/app-icons.html):**
- 2 px grid ✓;
- front profile of 4 px ✓;
- flat colours on straight surfaces ✓;
- legible at 32 ✓;
- symbolic version ✓.

**App Icon Preview** (GNOME's tool, run headless through GTK's Broadway backend, `previews/app-icon-preview.png`):
- The icon sits at 32, 64 and 128 px on light and dark, next to GNOME and third-party icons.
- Its weight and size match theirs, and it reads in the app grid on both wallpapers.
- The tool scales the 128 px file down; the installed 32 and 16 px drawings are sharper than its 32 px view.

## Brand colours (chosen: Taubenblau)

For `<branding>` in the metainfo. Flathub puts the icon on this colour, so it should be colourful, clearly different from the icon, and its dark variant a darker, muted version of the light one. Flathub names blue as the complementary choice for a yellow icon.

| | Light | Dark |
|---|---|---|
| **A Taubenblau (chosen)** | `#b9cfde` | `#2c4656` |
| B Schiefer | `#c3ccd6` | `#353f4b` |
| C Petrol | `#a9cdcc` | `#24484a` |

- **A** is the complement of amber and clearly blue, not grey.
- **B** is closer to grey, which Flathub advises against.
- **C** leans green; green is better kept away from anything that could recall a chess platform.

On the dark variant, amber reaches 4.5:1. On the light one, the walnut squares and the profile carry the outline (2.9:1), while amber against the light blue differs by hue (1.4:1).

```xml
<branding>
  <color type="primary" scheme_preference="light">#b9cfde</color>
  <color type="primary" scheme_preference="dark">#2c4656</color>
</branding>
```

## Sidebar mark

`app/src/components/BrandMark.svelte` is the 32 px drawing moved onto its 26 px canvas without scaling, so every straight edge is on a whole pixel. Its colours are new design-system tokens, identical in both modes like the icon: `--brand-amber`, `--brand-side`, `--brand-walnut` and `--brand-air`. See `previews/sidebar.png`.

## In the packages

| Where | What |
|---|---|
| `packaging/icons/io.github.mrgilfy.luft.svg` | `2-wind.svg`, without comments, installed as `hicolor/scalable` |
| `packaging/icons/io.github.mrgilfy.luft-symbolic.svg` | `2-wind-symbolic.svg`, installed as `hicolor/symbolic` |
| `packaging/icons/hicolor/` | PNG 16 (from `@16`), 32 (from `@32`), 64, 128, 256, 512 (from the 128 px drawing). 24 and 48 are left out, because no drawing lands on whole pixels there; the scalable SVG covers them |
| `app/src-tauri/icons/icon.png` | 128 px, the window icon |
| `app/src-tauri/icons/icon.ico` | 16, 32, 64, 128, 256, each from its own drawing (checked: the 16 and 32 frames are byte-identical to the PNGs). For the Windows port, whether 24 and 48 need their own drawings for Explorer is checked in the VM |
| metainfo `<branding>` | Taubenblau `#b9cfde` / `#2c4656` |

Run `python3 design/icon/export.py` after any change to the drawings.

# Changelog

## 0.1.0 (2026-12-11)

The first release.

**Review.** Finished games from chess.com, Lichess and PGN files are analysed with Stockfish on
your computer: an accuracy per game and per phase, a class for each move, the key moments with a
short explanation of what a move won or lost and what was better, the engine's lines, an
evaluation graph and an analysis board. A moment can be played again to see how another move
would have done.

**Puzzles** from your own mistakes, repeated after a few days until they stick, and from the
Lichess puzzle database if you download it; timed runs and themed sets.

**Openings.** A library of common openings with their idea and main line, a list of lines to
learn, and drills in which Luft plays the other side.

**Endgames.** Basic mates and the key pawn, rook and queen endings against perfect defence from
endgame tables (downloaded on request; the Lichess tablebase for 6 and 7 pieces is optional).

**Insights.** Results, openings, accuracy by phase, time use and the motifs that cost the most,
each leading to the games behind it.

**Play.** chess.com and Lichess open in plain browser views inside Luft; finished games come in
after a sync. Luft never reads these pages and never shows analysis next to them.

**Everywhere.** Light and dark themes, keyboard shortcuts, scalable text, move classes shown by
shape as well as colour. All data stays on your computer; see `PRIVACY.md`.

**Packages.** A Flatpak bundle (with its own Stockfish), a package in the AUR, and a Windows
installer (with the official Stockfish build). On Windows, Luft asks on the first start whether
it may check GitHub for a new version once a day.

**Known limits**

- The Windows installer is not signed yet; SmartScreen warns before the first start.
- Luft is not on Flathub yet; the Flatpak bundle is installed by hand and updated the same way.
- English only.

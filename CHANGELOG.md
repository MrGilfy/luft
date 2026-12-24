# Changelog

## 0.3.0 (2026-12-23)

**Learn from a mistake on the board.** In the review, Show best move (B) plays the better move and the
moves that follow, step by step. Then Play on from here (P) lets you play it on yourself against
Stockfish for 8 moves. A move that would be another mistake is taken back, and you try again.

**What if they play something else?** Every opening lesson has a third step: the moves opponents really
play instead of the lesson's, and your best answer to each, with the reason.

**Easier to read, everywhere.** One typeface, stronger contrast, and orange only for the main button and
what is chosen. Boards are bigger, most of all in small windows. The review shows the moves of the whole
game, the game list fits twice as many games, and Insights starts with your biggest issues.

**Moves rated more fairly.** Brilliant now goes to good moves that offer a piece. Missing your own quick
mate is a Miss, and walking into one a Mistake. After the update Luft rates your newest 20 analyzed
games again in the background, unless Analyze automatically is off. Older ones follow when you open
them, or all at once with Update all in Insights, which counts only games with the new rating.

**Burl and Mila have more to say.** Hundreds of new lines, none twice in a game, and the ones you have not
heard for longest come first.

**Drawing on the board.** Drag with the right mouse button for an arrow, right-click to mark a square.
Ctrl, Alt and Shift change the color, and a left click clears everything.

**Play without a network.** When chess.com or Lichess can't be reached, Play says so and what works
offline, with a button to try again.

**No sound?** Settings → Sound now says where to look.

**Small fixes.** The opening search finds names typed without apostrophes, hyphens or accents. The board
lines up exactly with its evaluation bar, names and clocks at every window size. Nothing is cut off in
narrow panels any more.

Before the update changes your data, Luft puts a backup copy of it into the same folder.

## 0.2.0 (2026-12-18)

**A second coach, Mila,** for players new to chess: friendly and patient, at most three short
sentences a move, the better move after a mistake as a move you can click, and every chess term
explained once a game in a small box. Choose Burl, Mila or no coach on the welcome screen or in
Settings → Review. Existing installations keep their choice; new ones start with Burl.

**A shorter first start:** three small steps (coach, accounts, engine), each optional, with
"Skip setup".

**More room for Play.** Ctrl+Shift+F hides the sidebar so the site gets the window's full width;
F11 puts the window in full screen with only the play bar and the site (Esc or F11 leaves it).
Both only in Play; leaving Play brings the sidebar back.

**Opening lessons.** A library opening's page has **Learn now** beside **Add to my list**: watch
the main line move by move with one sentence on why each move is played, in your coach's voice,
then try your side's moves as practice; at the end Luft asks whether the line goes on your list.

**An opening explorer, offline.** Below a lesson, on an opening's page and in the analysis board:
how often each move is played from the position by Lichess players of your rating band, in blitz
or rapid, with White wins, draws and Black wins. Built from a month of Lichess's open games and
downloaded only when you ask (about 20 MB, Settings → Openings); Luft looks for newer data only
when you click "Check for new data". Nothing is shown while Play is open.

**Calmer puzzles.** The task now stands right below the title. The settings sit behind one button
beside it, which names what runs and how many filters are set.
Your weak motifs are the first choices of the theme list.

**One look for filters and settings.** Puzzles, the game list's filters and Insights use the same
rows: labels on the left, the choices side by side, the chosen one highlighted. Every filter
starts with All and lets you pick several. Only what you have games for is offered. The period is
the same everywhere: 30 days, 3 months, 12 months, All or a custom range. Insights can count games
against people, against computers or all of them. The game list's filter
box always stays inside the window, and the list says what the filters keep. The other switches
(Openings, Endgames, Insights' charts) have the same quieter look, and Play's bar is calmer:
one height for everything, no frames, no note while all is well.

**Ratings never mixed.** The rating line above the game list and the rating in Insights show
one platform and time control at a time (say chess.com Rapid); click its name to switch to
another, and Luft remembers your pick. It starts with the one you played most lately and
follows the filters when they leave just one.

**Settings** use the same rows as the filters, and the sidebar and Play's bar now frame the
site as one.

**Your color as a small pawn** in the game list and elsewhere, instead of a square that looked
like a checkbox.

## 0.1.0 (2026-12-11)

The first release.

**Review.** Finished games from chess.com, Lichess and PGN files are analyzed with Stockfish on
your computer: an accuracy per game and per phase, a class for each move, the key moments with a
short explanation of what a move won or lost and what was better, the engine's lines, an
evaluation graph and an analysis board. A moment can be played again to see how another move
would have done.

**Puzzles** from your own mistakes, repeated after a few days until they stick, and from the
Lichess puzzle database if you download it; timed runs and themed sets.

**Openings.** A library of common openings with their idea and main line, a list of lines to
learn, and drills in which Luft plays the other side.

**Endgames.** Basic mates and the key pawn, rook and queen endings against perfect defense from
endgame tables (downloaded on request; the Lichess tablebase for 6 and 7 pieces is optional).

**Insights.** Results, openings, accuracy by phase, time use and the motifs that cost the most,
each leading to the games behind it.

**Play.** chess.com and Lichess open in plain browser views inside Luft; finished games come in
after a sync. Luft never reads these pages and never shows analysis next to them.

**Everywhere.** Light and dark themes, keyboard shortcuts, scalable text, move classes shown by
shape as well as color. All data stays on your computer; see `PRIVACY.md`.

**Packages.** A Flatpak bundle (with its own Stockfish), a package in the AUR, and a Windows
installer (with the official Stockfish build). On Windows, Luft asks on the first start whether
it may check GitHub for a new version once a day.

**Known limits**

- The Windows installer is not signed yet; SmartScreen warns before the first start.
- Luft is not on Flathub yet; the Flatpak bundle is installed by hand and updated the same way.
- English only.

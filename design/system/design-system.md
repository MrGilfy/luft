# Design system: Walnut

Chosen from three variants: **A · Walnut** as the base, with three additions from the other variants (see "Decisions"). Every screen follows this system. If a screen needs something the system lacks, extend the system here first, then use it.

- Tokens: [`tokens.css`](tokens.css) (single source of truth)
- Components: [`components.css`](components.css)

## Principles

1. **The board is the center.** Everything else is arranged around it and stays quieter than it.
2. **Warm and calm.** Warm near-black (or warm paper in light mode), one accent (amber), no gradients, no glass, no decorative shadows. The only shadow in the system is under the board.
3. **Familiar conventions, own identity.** Navigation left, large board with eval bar, review panel right, big clear buttons, like the chess platforms people know. But no colors, pieces, symbols, sounds or logos from chess.com or any other platform.
4. **Progressive disclosure.** The basics are visible at once; detail (engine lines, eval and time per move) is one click away and remembered per user.
5. **Meaning never by color alone.** Move quality is encoded by the glyph first, color second.
6. **Dense where it helps, generous where it matters.** Panels are tidy lists separated by hairlines, not cards. One card per metric is not allowed.

## Decisions

| Decision | Source |
|---|---|
| Base: colors, typography, density, navigation of variant A (Walnut) | A |
| Move table with eval and time per move (in the review's **Analysis** tab) | C |
| Engine lines one level deeper (in the review's **Analysis** tab) | C |
| Eval change in the explanation headline, e.g. `−0.6 → −3.4` | B |
| Keyboard hints on buttons, **subtle** (small, muted, can be turned off) | C |
| One typeface for everything but the wordmark, no capitals set for looks, small text AA everywhere (2026-12-23) | 0.3.0 |

## Color

All colors are tokens. Never hard-code a color in a component.

### Surfaces and text

| Token | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#171513` | `#f3eee5` | app background, stage |
| `--surface` | `#1f1c19` | `#fbf8f2` | navigation, panels, bars |
| `--raised` | `#2a2622` | `#ebe4d7` | buttons, clocks, chips, hover |
| `--line` | `#36312b` | `#ddd3c3` | hairlines, borders |
| `--line-strong` | `#4a433a` | `#c7baa5` | hover borders, dashed edges |
| `--text` | `#ede6d9` | `#221e19` | primary text |
| `--text-2` | `#d9d1c3` | `#3b342c` | body text in explanations |
| `--muted` | `#aaa193` | `#5b5246` | secondary text |
| `--faint` | `#a0968a` | `#655c50` | meta and labels, the quietest text there is (AA on every surface) |
| `--accent` | `#e3a23b` | `#dc9a2e` | fills: primary button, selection tint |
| `--accent-text` | `#e8ac4a` | `#8a5506` | accent as text, lines, focus ring |
| `--accent-ink` | `#1d1407` | `#1d1407` | text on accent fills |

The accent means one of two things: the main action (one primary button per area) or what is chosen right now (the current navigation item, tab, move), besides focus rings. Not for links, names, tags or decoration. A link in a text (`.link-btn`, `.lib-link`) is underlined in the text's color; `.quiet` for a way back, whose arrow says what it is.

### Move quality

Eleven classes, drawn as round badges. The glyph alone tells a class apart; the color repeats it.

| Class | Glyph | Fill dark | Fill light | Text dark | Text light |
|---|---|---|---|---|---|
| Brilliant | `!!` | `#c49be6` | `#a874d6` | `#c49be6` | `#7a3fae` |
| Great | `!` | `#9cc0e0` | `#5a90c8` | `#9cc0e0` | `#2f679f` |
| Best | hit target (ring with a dot) | `#74c69d` | `#3faa76` | `#74c69d` | `#1f7a50` |
| Excellent | double check | `#b5d98a` | `#8cbf4f` | `#b5d98a` | `#4f7a1f` |
| Good | check | `#a9b8ad` | `#9fb7a2` | `#a9b8ad` | `#4e6555` |
| Book | open book (own drawing) | `#d2ab80` | `#c4965f` | `#d2ab80` | `#7a5530` |
| Forced | arrow → | `#a39a8c` | `#b3a999` | `#a39a8c` | `#655c50` |
| Inaccuracy | `?!` | `#e9c46a` | `#d9a92c` | `#e9c46a` | `#8a6a00` |
| Mistake | `?` | `#ee964b` | `#e07f2c` | `#ee964b` | `#a8520c` |
| Miss | slashed target (the chance left unused) | `#f08fa8` | `#e0688a` | `#f08fa8` | `#a8304f` |
| Blunder | `??` | `#e05d4f` | `#e3654f` | `#ec7568` | `#b03526` |

**Round badges:** every class is the same filled circle; the glyph carries the meaning, so the classes stay apart in grayscale. `--c-<class>` is the fill, `--c-<class>-text` the variant for colored text (`--c-great` replaces the former `--c-strong`, which stays as an alias). Glyphs use `--badge-ink`; the annotation signs are drawn as paths (not text), so `!!`, `?!` and `??` stay crisp at the smallest size. In light mode the circle gets a 1.3 px outline (`--badge-ring`, the same at every size), because several fills alone are below 3:1 against light surfaces. The glyphs are the standard annotation signs or plain pictograms; no platform's set: Brilliant stays violet, Best is a target (not a star), Miss a slashed target (not ×) (rule 4). Glyphs: `app/src/lib/board/badges.ts`.

**Sizes:** `--badge-sm` (22 px at the default text size, the minimum) in move lists, key moments and the summary table; `--badge-md` / `--badge-lg` in headlines; `--badge-xl` (44 px) for the current move in the review panel. All in rem, so they follow the text-size setting. On the board a symbol takes about a third of a square, in the top-right corner of the target square, and grows with the board. Next to a label the badge is centered on the line with a gap of `--space-3`.

### Board (content, identical in both modes)

Light squares `#e7dcc6`, dark squares `#8e7861`, last-move highlight `#e9cf8a` / `#b99b55`, arrows: threat red, better move green (shape: see "Arrows"). Board and piece themes become user-selectable later (themes as files, see below); these are the defaults.

### Board size

A board is a multiple of eight device pixels wide (`--board-step`, set for the display scaling by `app/src/lib/board/size.ts`), so every square is sharp. In the review names and clocks are 28 px high, so the board takes the window's whole height but 96 px. **The frame is rounded, not only the board in it:** `.board-col` gives the board such a width, and names, clocks, eval bar, rings and everything placed on the board end on its edges. While the window is resized the board changes in whole steps and never moves to and fro.

### Arrows

Two kinds with the same geometry, never to be mistaken for each other: **the app's arrows** (better move, threat, hint, what an opening move aims at) are slim and have a light contour (`--arrow-contour`); **the user's own** are broader, in one plain strong color. The app's stay until the app takes them away; the user's never touch them.

- **Straight arrows** for every move except knight jumps: from 0.36 squares off the center of the start square, measured along the arrow and the same in every direction (a circle around the center, not the edge of the square), to the center of the target square. An L starts the same way along its long leg.
- **Knight moves are L-shaped**, never straight: first along the long leg (two squares), then a right-angle turn along the short leg (one square) into the target square, so the arrow follows the way the knight jumps and does not cut across the squares between. The rule is geometric: every arrow whose start and target are a knight's jump apart is drawn as an L, whether it comes from the engine or from the user.
- Geometry in square units: shaft width 0.13, head length 0.4, head width 0.5 (the user's: 0.21, 0.44, 0.62), square (miter) corner on the L. To the next square the head is smaller (0.72), so a shaft is left.
- Each arrow is **one closed outline** (a single polygon), so the translucent fill never doubles up where the legs meet.
- Colors of the app's arrows: `--arrow-threat` (red), `--arrow-better` (green), `--arrow-yellow` (opening lessons).
- **Drawing (right mouse button), on every board but the small ones:** drag for an arrow, click for a square. **Nothing shows before the button is released.** An arrow is orange (`--draw-orange`), a square red (`--sq-draw-red`); Ctrl swaps the two, Alt is blue, Shift green, and the keys held at the release count. The same again removes it, another color recolors it. A marked square is tinted whole, under its piece; no circles. A left click on the board (which still picks up a piece) and another position clear everything drawn; a release beside the board draws nothing. No context menu on a board.
- Implementation: `arrowPoints()` in `app/src/lib/board/arrows.ts`; the user's drawings in `app/src/lib/board/drawings.ts`, a layer of our own in `Board.svelte`. chessground's drawing is off: it always shows a preview while the button is down.

### Charts

Results in charts are **muted green / grey / red** (`--chart-won`, `--chart-drawn`, `--chart-lost`, with `--chart-*-ink` for a letter on them); `--chart-dot` marks one game. Each mode has its own steps, separated by lightness as well as hue, and both pass the color-vision-deficiency and normal-vision checks on `--bg` (2026-12-03). The grey is under 3:1 on purpose, so a result color never stands alone: it always comes with its letter (W / ½ / L), its count or a fixed order with a legend. A single own series (running mean, rating) is drawn in the text's color (`--text-2`), not the accent: orange is the main action and what is chosen (0.3.0).

### Contrast (WCAG 2.x, checked 2026-11-28; muted and faint 2026-12-23)

| Pair | Dark | Light |
|---|---|---|
| text on surface | 13.7 | 15.6 |
| muted on surface (on raised) | 6.6 (5.9) | 7.2 (6.1) |
| faint on surface (on raised) | 5.8 (5.2) | 6.2 (5.2) |
| accent-ink on accent (primary button) | 8.2 | 7.5 |
| accent-text on surface | 8.4 | 5.9 |
| badge ink on blunder fill (lowest of the five) | 5.1 | 5.4 |
| move-class text colors on surface (lowest) | 5.9 | 4.8 |
| badge outline on surface (light) | – | 11.6 |

All body text ≥ 4.5:1, all meaningful graphics ≥ 3:1. Known exception: board coordinates on dark squares reach 3.7:1 (light squares 5.9:1). The board colors are content, and coordinates can be switched off.

## Typography

| Role | Font | Use |
|---|---|---|
| Wordmark | **Fraunces** (serif, optical sizes), 600 (`--font-brand`) | the word "Luft" beside the mark, nothing else |
| UI | **Figtree**, 400–800 | everything else, headings and moves too (600 for headings) |
| Numbers | **Figtree bold** (700) with `tabular-nums` (`--font-num`) | every number on its own: accuracy, rating, score, clocks, evals, counts, times, the big numbers in Insights. A heading that contains a number ("2 lines due") stays a heading |
| Code | system monospace | technical notes only |

All three are under the SIL Open Font License. The app bundles them locally (no requests to Google).

Scale (rem, root = 15px, the user's font-size setting changes the root):

| Token | px | Use |
|---|---|---|
| `--text-2xs` | 12 | keyboard hints |
| `--text-xs` | 13 | section labels, table heads |
| `--text-sm` | 13 | meta |
| `--text-md` | 14 | secondary text, tables |
| `--text-base` | 15 | UI and body |
| `--text-lg` | 16 | navigation, player names |
| `--text-xl` | 21 | headings |
| `--text-2xl` | 28 | page titles, the current move |
| `--text-3xl` | 34 | not used in the app |
| `--text-4xl` | 40 | big stats |

Rules: nothing is set in capitals or letter-spaced; a label is told from its text by size, weight and color. Text is never smaller than 13 px at the default text size, keyboard hints 12 px (inside a chart bar 10 px).

### Structure instead of separators

Pieces of information are **not strung together with "·"** (or "|", "/", "–") in one line. Instead, the line gets structure:

- **Hierarchy, not a list.** The main fact is set at normal size. Secondary facts are smaller (`--text-sm`) and muted (`--muted`/`--faint`), below the main fact or beside it. Example: the opponent is the title, and the rating follows in brackets, muted: "vs quietrook (746)".
- **Space or a line of its own, not a separator character.** Items in one line are set apart by a gap (`--space-3` or more). Long text such as an opening name gets a line of its own and may wrap; it is not cut off.
- **Categories become chips.** Result, time control, platform and rating pool are shown as a small chip (`.cat`: 22 px high, radius 4, a 1 px outline; the result filled in the W/D/L chart colors, with its word, so it never relies on color alone).
- **A label and its value form a pair.** The label sits small and faint above the value, as in "Rapid" over "10+5" (`.kv`). In a row of counts, the number is bold and the word muted, as in **41** won  **6** drawn  **35** lost.
- **A name with a topic.** The topic sits small above the name ("Rook v pawn" over "Cut off along the rank"); it is not a prefix joined with a dot.
- **Progress** is shown as a small bar with "3/12", not as "month 3 of 12" inside a list of facts.
- **Exceptions:** running sentences use commas and semicolons, as text does. Tooltips and `aria-label`s are read as a sentence, so a comma list is fine there; they never use "·" either. A page `<title>` follows the same rule.

## Spacing, sizes, radii

- 4px grid: `--space-1` (4) to `--space-12` (48). Panels use 24px horizontal padding, sections 20px vertical.
- Controls: 48px (`--control-lg`, default), 40px (`.md`), 32px (`.sm`). Every button has one of these three heights; the buttons in a panel's foot are 48px.
- Layout: navigation 228px; below 1200px window width an icon rail of 72px (`--nav-width-collapsed`): icons only, the labels as tooltips and `aria-label`, the analysis queue as dot, bar and buttons with its status in the tooltip. Side panel 420px, eval bar 26px. Board column `min(100%, 100vh − 190px)`.
- Radii: 4 (chips, eval bar), 6 (board, clocks, inputs), 8 (buttons, nav items), pill (tabs, toggles).

## Motion

| Token | Duration | Use |
|---|---|---|
| `--dur-fast` | 120ms | hover, press |
| `--dur-move` | 160ms | piece movement |
| `--dur-base` | 180ms | panels, disclosures |
| `--dur-eval` | 240ms | eval bar |

Easing `--ease-out`. Nothing bounces or loops. `prefers-reduced-motion` sets all durations to 0.

## Light and dark mode

- Dark is the default. Setting: System / Light / Dark. "System" is resolved via `matchMedia("(prefers-color-scheme: light)")` and written to `data-theme` on `<html>`, so each mode is defined exactly once in `tokens.css`.
- Both modes are designed, not inverted: light mode uses warm paper tones, darker text variants of the move colors, outlined badges, and a darker accent for lines and text.

## Components

| Component | Class | Notes |
|---|---|---|
| App shell | `.app`, `.nav`, `.panel`, `.stage` | nav left, board stage center, panel right |
| Navigation item | `.nav-item` | icon + label, `aria-current="page"` for the active one |
| Button | `.btn` + `.primary` / `.ghost` / `.danger` / `.icon` / `.md` / `.sm` / `.grow` | one primary per area; `.danger` only to confirm removing data |
| Keyboard hint | `.kbd` inside a button | 12px, muted, hidden with `data-kbd-hints="off"`; icon buttons show it in the tooltip instead |
| Choice rows | `.crows` (`.two`) > `.crow` (`.wide`) > `.lab` + `.ctl`; `.opts` (`Choice.svelte`) | filters and settings in a panel, a popover, a page head or Settings (the framed segmented control `.seg` is gone from the app): the labels muted and smaller in a column on the left, every control from the same edge; each row a subgrid of the whole, so its hairline runs through and label and option text share a baseline; the options of a row equally wide over the full width, no frames, only the chosen one on the accent's soft surface. A filter starts with **All** and allows several options (all of them, or All, is All). Only what there are games for is offered, and a row with a single choice is left out. The period is the same row everywhere: 30 days, 3 months, 12 months, All, Custom (two dates below). Keyboard: a radio group (arrows choose) or a group of toggles (arrows move, Space/Enter toggle) |
| Rating pool switch | `.pool` > `.cat` (chevron) + `.menu` of `menuitemradio`s (`PoolSwitch.svelte`) | a rating is shown for one pool only (a platform and a time control are different scales, never mixed): the chip names it in full ("chess.com Rapid") and opens a menu of the pools there are rated games for, each with its latest rating and its games; preset to the pool played most of the last 60 rated games, the pool picked remembered across restarts (`lib/ratingPool.ts`; without games any more, the preset again); when the filters leave one pool the chip is plain and the line follows. Review's rating line (`RatingSpark.svelte`, `games_rating_lines`, only the platform and time filters narrow it) and Insights' rating tile. Keys: Down opens, arrows move, Enter chooses, Esc closes |
| Inline choice | `.opts.inline` (`<Choice inline>`, an `item` snippet for a pawn or a count) | the same look outside a row: a chart's view (Insights), the side of the library and Learn as (Openings), the chapters (Endgames, a due count beside a name), the platform in the play bar, the update question in the first start; as wide as it needs, the options as wide as the longest |
| Settings page | `.settings` > `.st-side` (`.st-search`, `.st-cats`) + `.st-scroll` > `.st-body` (`Settings.svelte`) | the categories on the left, the chosen one in the accent tint without a stripe; its settings at the left of the rest, at most 720 px wide, so the eye never crosses an empty middle. A hairline per row; a checkbox stands before its label; a choice with a hint below its words, one without beside its label; a subheading in the text's color at `--text-lg` |
| Settings button | `.pz-title` > `.pz-cats` + `.btn.md.filter-btn.pz-set-btn` (`.badge-count`) | settings behind a button (Puzzles): in the title row at its right, the look of Review's Filters, the sliders icon, what runs as its label (Practice, 3 min, 5 min, Three lives, Theme set) and the number of filters set; what is set as a sentence on hover. In a panel below 31rem the titles stand closer, so the button always fits. Open it looks pressed; Done, the button again or Esc fold the settings |
| Text field | `.field` (`.num` for numbers) | usernames, engine values; `aria-invalid="true"` marks an error |
| Checkbox, radio | plain `input[type=checkbox]` / `input[type=radio]` | drawn by the system (18 px, `--faint` border, `--accent` fill with an `--accent-ink` tick or dot), never by the platform's form theme: WebKitGTK scales its tick badly |
| Status text | `.status-ok`, `.status-error` | result of a check (account, engine); always with words, never color alone |
| Pill tabs | `.pills` > `.pill` | puzzle modes |
| Toggle | `.toggle` with `aria-pressed` | e.g. "Eval & time" |
| Chip | `.chip` | themes, tags |
| Category chip, pair | `.cat` (`.win`/`.draw`/`.loss`, `.k` for its label), `.kv` (`.k` over `.v`, `.end`), `.kvs`, `.over`, `.dim` | structure instead of separators (2026-12-09, section above): a category as an outlined chip, the result filled in the W/D/L colors with its word; a label over its value; a topic over a name; a muted aside |
| Section | `.section`, `.section-head`, `.label` | hairline-separated, no cards |
| Player bar | `.player`, `.avatar`, `.clock` (`.low`) | above and below the board. **Player names never wrap**, here or anywhere (game list, review head, comparison table, key-moment line, endgame topic, mini boards): one line, a long name ends in "…" with the full name as tooltip; counters such as "Key moment 2 of 4", ratings and clocks keep their room and never break |
| Eval bar | `.evalbar` (board.js) | Lichess-style winning chances |
| Eval graph | `.graph` (board.js) | markers use the move-quality shapes |
| Arrows | `.arrows` > `.arrow` + `.arrow-<kind>` (board.js) | engine and user arrows; knight moves as L-shaped arrows, see "Arrows" below |
| Opening lesson | `.lesson-top` (`.lib-back`, `.lesson-steps`), `.lesson-name`, `.lesson-move` (`.lesson-san`, `.lesson-who`), `.lesson-start`, `.lesson-why`, `.lesson-moves` (`.ahead`), `.lesson-note`, `.lesson-foot` (`.lesson-skip`), `.lesson-ask` | An opening's lesson beside the board: back and the steps Watch, Try and What if …? in one row, the current one in the accent tint; below them the opening's name and "Move 5 of 17"; the move large with its side square and whose move it is; one sentence on why it is played, in the coach's bubble (Burl, Mila; Mila's terms in `.coach-terms`) or plain without a coach; where nothing specific is found only the move; a yellow arrow for what the sentence names; the line's moves with those not yet shown faint. The buttons fill the foot and carry their keys (→, T, H, S, Enter). Try is the drill as practice; after a wrong move the coach's word as the heading ("Not quite!") and the lesson's sentence for the move asked for below it in the text's color, after a second one the arrow. What if asks with `.lesson-task` ("Find your answer"). The end asks whether the line goes on the list (`.lesson-ask`) |
| Playing on (review) | `.po-count`, `.po-bar` (`.done`, `.now`), `.po-goal`, `.po-result` (`.ok`), `.po-why` (`PlayOn.svelte`) | Playing a better move on against Stockfish: the goal as the heading, against whom and how long below it, "Move 3 of 8" over a bar of eight parts (made filled in `--muted`, since progress is information and not the main action; the current one outlined), a move taken back in `.pz-feedback.bad` with the coach's bubble below. The ring of a variation around the board; the eval bar's room stays, empty, so the board does not move. Shapes, not color alone: the end has a check or none |
| Opening explorer | `.ex`, `.ex-head` (`.ex-title`, `.ex-select`), `.ex-note` (`.fallback`), `.ex-bands`, `.ex-table` (`.ex-san`, `.ex-tag`, `.ex-pct`, `.ex-n`, `.is-mark`), `.ex-bar` (`.w`, `.d`, `.b`), `.ex-foot`, `.ex-toggle` (the folding heading in the analysis board), `.ex-missing`; `.an-explorer`; tokens `--wdl-*` | How often each move is played from the position by Lichess players of a band and time control: the move, its share, its games, a White / draw / Black bar in an edge with hairlines (`--wdl-edge` per mode, so the black part stands off a dark panel); a marked move (the line's or the game's) as a row in the accent tint, bold, with a small tag; the foot is short, where the numbers come from is its tooltip; "Few games at your level, showing all ratings." above the rows when the band has too few. Below the lesson, on an opening's page and in the analysis board; nothing while Play is open. In the analysis board the heading folds it away (remembered; in a window under 760 px high it starts folded, and it scrolls before the move list loses its last rows), and the game's move is always named, below the rows when the band has too few games for it ("e5 (game): too few games") |
| Chess notation | `.san` | Every move in the interface sits in a `.san`; notation is never transformed |
| Promotion picker | `.promo-scrim`, `.promo` (Board.svelte) | A pawn reaching the last rank opens a column of four squares (queen, knight, rook, bishop, the queen on the promotion square) over that file, on `--sq-light` with a `--line-strong` ring, the board under `--scrim`; hover and focus in the accent tint with an inset accent ring. Keys Q, N, R, B, arrows and Enter; Esc or a click beside it takes the pawn back. Everywhere a board takes moves: Review, Puzzles, Endgames |
| Stat | `.stats`, `.stat`, `.stat-label`, `.aside` | big display number |
| Tally | `.tally` | move-quality counts per player |
| Explanation | `.explain-head`, `.eval-delta`, `.callout`, `.actions` | headline with badge and `before → after` |
| Disclosure | `details.disclosure` | engine lines, collapsed by default |
| Scroll area | `.scroll-edge` (set by `lib/scrollEdge.ts`), global scrollbar style (`--scroll-thumb`) | every scrolling panel and list. **No fades or masks over content**, neither at the top nor at the bottom, nor at the end of a cut line (that ends in "…"): text never turns half transparent. The only scroll cue is a 1 px `--line` hairline at the top edge that appears once the area is scrolled. Scrollbars narrow and visible in both modes. A list with a current item keeps it in view (`scroll-margin` clear of a sticky head) |
| Move list | `.moves` (simple), `.move-table` (detailed) in `.moves-wrap` | `.detailed` switches; long thinks (≥ 9 s in the sample) highlighted |
| Puzzle panel | `.pz-head` (`.pz-title`), `.pz-settings`, `.pz-sess-foot` (`.pz-count`, `.pz-rating`) | the task right below the title: the settings behind the button in the title row; unfolded (remembered, Esc folds) they take the task's place as choice rows (Mode: Practice, Run, Theme set; Run: 3 min, 5 min, Three lives; From; Level; Goal, Side, Phase; Theme with your weak motifs as its first group, their counts in the option), so the task is never half in view. At the foot of the panel (`.pz-session`) this session's results, once there are some, with the counts (to repeat, new, coming back; none that is 0) and the puzzle rating ("about 1500" while it is provisional). `.pz-foot`: the buttons as wide as their words need; after a puzzle only where it comes from (Open the game, Open on Lichess) and Next, no Hint, no Solution and no "Try again" |
| Puzzle prompt | `.prompt`, `.prompt-sub`, `.pz-origin`, `.pz-result` (`.ok` / `.bad`), `.history` | "White to move" as the largest line (no side mark: the text says the side), below it the task and, for a puzzle of your own, "From your game against …"; when it is over the result takes the heading's place, with its symbol and color; session history |
| Embedded page area | `.play`, `.play-bar`, `.embed`; `.app.bare`, `.app.playing` | nothing is ever drawn over `.embed`. When the page cannot be reached the native page is hidden and `.embed.off` shows our own words on the plain background (`.page-empty`): what happened, what works offline, Try again as the main button with the keyboard on it, "Trying …" while it loads. The sidebar and the bar are one frame around the page: no line between them (`.app.playing`), one line where the frame meets the page (under the bar, and beside the page as a shadow outside its area, which the native page covers). The bar has one height and one look: the platform as an inline choice, back, reload and start as frameless icon buttons (`.btn.sm.icon-sm.ghost.play-btn`), all `--control-sm` high; something on (the platform, sidebar hidden, full screen) on the accent's soft surface. No note while all is well, only a status after an import or the hint to link an account. Its own buttons at its right end: hide the sidebar (Ctrl+Shift+F; `.app.bare` leaves it out) and full screen (F11). Both only in Play, nothing remembered |
| Game list screen | `.list-screen.list-col`, `.games-head`, `.summary`, `.feed` > `.feed-row` (`.tc`, `.when` > `.date`) | one column of two-line rows, at most 1080 px wide, 15 games in sight at 1920 × 1080: result, opponent and opening, time control, platform and date (the time of day as its tooltip), rating change, accuracy. **The date stands in every row, no day headings**; the day is still read out for its group. A list narrower than 58rem has tighter columns. Sync now is an ordinary button once there are games; the line under a game is drawn on its own (`.feed-row::after`), straight to its ends, never the bottom border of the rounded row |
| Filter bar | `.toolbar`, `.search`, `.filter-btn` (`.badge-count`), `.say.filter-say`, `.popover` | Review's game list: the search, the Filters button with the number of filters set (the period among them), the rating line at the right end, and, only while a filter is set, in a row of its own what the filters keep as a sentence ("Blitz and rapid games, as Black, last 30 days.") with Reset filters. The popover holds choice rows (Period first, then Source, Time, Result, Color, Rated) and Reset filters / Done; it sits under its button but always inside the window (it moves left as far as it must, is never wider than the window and scrolls inside when the window is low, Done sticky at its foot) |
| Game table | `.game-table` (`col.c-*`), `tr.day`, `tr.game`, `.game-cell`, `.opening`, `.delta` | fixed layout, 56px rows with opponent and opening on two lines, day separators instead of a date column; selected row: accent tint + 3px accent edge |
| Result square | `.res-sq.win` / `.draw` / `.loss` / `.none` (`button.res-sq` opens the game) | game list and Insights since 2026-12-03: muted green / grey / red (`--chart-*`) with the letter W / ½ / L, which carries the meaning without the color. The older shape marker `.result` (solid, half, outline) remains only in the mockups The letter in a `span`, optically centred on its cap height (trimmed with `text-box` to cap and baseline, its baseline a whole number of pixels above the foot, so it is centred in every row in WebKit); no result is a short bar in the exact middle |
| Side pawn | `.side-pawn.white` / `.black` (`.sm`, `.lg`; `SidePawn.svelte`; font `fonts/luft-pawn.woff`) | which color the user played: a small pawn (our own drawing), never a square, which read as a checkbox. **A letter of our own pawn font** (U+E000 hollow, U+E001 full), placed inside the text's own element, so it is set like the text and stands on its baseline in every engine, pixel for pixel (an inline SVG was up to a pixel off in WebKit); never a flex item of its own; in a two-line entry beside the first line. It always looks like its color, in the text's color: in light White hollow and Black full, in dark the other way round. About as high as the text with its descenders. The one side-color mark everywhere: the game list, the review (accuracy table; `.sm` in the phase row), the Train list and the library ("As White" as its label), Learn as |
| Status bar | `.statusbar`, `.sync-item` (`.busy`, `.paused`, `.error`), `.notice`, `.progress` | bottom of the list, only while there is something to report: sync state per account (dot shape + words), import results. That PGN files can be dropped is the tooltip of Import PGN |
| Nothing here | `.page-empty` | a view with nothing to show: a heading, one sentence, one button, in the middle |
| Drop zone | `.dropzone` | covers only the list; never over the play view |
| Dialog | `.scrim`, `.dialog`, `.dialog-head/-body/-foot`, `.choices`, `.choice` | training area only, never over the play view |
| Review layout | `.rv`, `.rv-panel`, `.rv-head`, `.rv-topline`, `.rv-name`, `.rv-date`, `.rv-chips`, `.rv-opening`, `.rv-tabline`, `.rv-tools`, `.panel-body.mv-body` | No row under the board; tabs, flip and "…" menu in the panel head. Back and "vs opponent (rating)" as the title with the date at the right, below it in one row the result (the only one with a field), time control, platform and opening as text set apart by space. Below 1200 px window width the panel is narrower (`clamp(340px, 22.7rem, 40vw)`), the platform only its letter, the opening shortened with its name in the tooltip |
| Tabs | `.tabs` > `[role=tab]` with `aria-selected` | underline tabs; the selected one has a 3 px accent line |
| Menu | `.menu-wrap`, `.menu` > `[role=menuitem]` | a few actions behind an icon button ("…"); closes on Esc and outside click; training area only |
| Switch | `.switch[role=switch]` with `aria-checked`, `.track` | on/off with words next to it (live engine) |
| Step foot | `.rv-foot` (`.steps`), `.foot-note` | 48 px buttons (40 px in the review below 1200 px), always the same three places: Back, Next, and Next mistake or, with none left, Summary. One main button at a time: Start review; at a mistake "Show best move" in the panel, once it was seen Next mistake |
| Comparison table | `.compare`, `.acc-big`, `tr.problem-first`, `tr.clickable` | accuracy of both players at its head, every move class below, problems after a hairline; zero counts muted; always open at the head of the overview, then the coach's closing line, then the key moments; the whole scrolls, Start review stays in sight |
| Key moment row | `.moment` (`.theirs`; `.m-san`, `.m-what` with `.m-line` > `.them`, `.m-cls`, and `.m-sum`, `.m-delta`) | every Mistake, Miss, Blunder, Brilliant and Great, in game order, except plain recaptures; under the class a short summary of the explanation (`.m-sum`, wraps, never cut off). Yours at full strength; the opponent's (`.theirs`) muted, a smaller badge, their name before the class (shortened, whole in the tooltip) |
| Current move | `.cur` (`.tight`), `.cur-top`, `.cur-head`, `.cur-ev`, `.best-now`, `.actions` | review mode: the graph, "← Summary" and "Key moment 8 of 15"; in one row symbol (`--badge-xl`), move with its class word (the opponent's name beside it) and eval before → after; the explanation; then the buttons: after a mistake or an Excellent or Good move "Show best move" (B), which plays it on the board (see Variation), and "Show how" (S). "Back to game" leaves everything as it was before. Nothing that repeats the class (no "first choice", "only move" or "forced" notes); a Book move names its opening. No Retry. A Mistake, Miss or Blunder the coach has no words for gets the plain reason, without portrait and name, and only a proven one (mate, promotion, material); else nothing. The green arrow and the line `.best-now` only with Settings → Review "Best move: Right away"; the red arrow always. In a small window the graph gives way (`.tight`) where a long explanation needs the room |
| Move list (review) | `.ml` > `.ml-row` > `.no`, `.ml-mv` (`aria-current`) with `.ev` (`MoveList.svelte`) | the whole game below the current move, in the room that is left, scrolling on its own: two columns, the evaluation after each move, badges for problems and highlights only. The current move stays in sight and the list does not move while it is; at least four rows in any window |
| Arrow tip | `.arrow-tip` (`label` of an `Arrow` in `Board.svelte`) | what an arrow shows ("The reply after gxh6"), beside the mouse while it is on the arrow; no legend. The same sentence stands in the panel for screen readers |
| Variation | `.board-row.variation`, `.var-head` (`.var-tag`, `.var-of`), `.line.steps` | moves on the board that were not played: the best move and its line (B), an explanation's line (S), your own moves. A 3 px ring in the accent around the board, in the panel the tag "Variation" on the tint of what is chosen and what it belongs to ("instead of 21. Qb6", "after 21. Qb6"), the current move, the line's moves with the current one marked; "Back to game" (Esc) below them, as the main button in a variation of your own; the foot keeps its three places. No class symbol and no arrows on the board |
| Line of moves | `.line` > `.line-mv` (`aria-current`) | better line, engine lines, variations, explanation lines (`.key`: the move that wins the material, underlined) |
| Move explanation | `.cur-why` (`.main`, `.unsure`), `.why-mv` (`.key`) | The main sentence larger, a second one quieter; moves in a sentence are buttons that open the line, the deciding move underlined; never color alone. A positional remark (`.unsure`) is muted and starts with the `.label` "Less certain" |
| Coach | `.coach` (`.quiet`), `.coach-portrait`, `.bubble`, `.coach-name`, `.closing-line`; `.term`, `.coach-terms`, `.coach-term`; `.coach-choice` (`.compact`), `.coach-option` | A coach as the voice of the explanations (Settings → Review, the welcome screen): Burl or Mila, or no coach. **Mila** (Open Peeps, CC0: a bun with a ribbon and a top in dove blue, `#6f93ad`) speaks in the same bubble; her chess terms are underlined (`.term`, dotted in the accent) and explained once a game below her sentences (`.coach-terms`: the term, then its meaning, nothing framed inside the bubble, at most two a move); after a mistake of yours she says the idea of the better move, never the move. **The choice**: a radio group of cards (`.coach-option`, the chosen one on the accent tint, no outline), with description and sample in Settings, a short line and 64 px portraits on the welcome screen (`.compact`). **Burl**: his portrait (`--coach-portrait`, 96 px everywhere: the explanations, his line after a good move, the closing line, his card in Settings) beside a speech bubble with his sentences: the raised surface, a thin `--line-strong` line, a small tail towards him, no shadow; his name as a small accent label at the top. The portrait (Open Peeps, CC0: short gray hair, a gray beard, round glasses, an amber top in the light mode's accent) stands on `--sq-light` in both modes, like the board. Everything he says is set alike: Figtree regular at `--text-base`, line height 1.5 (`--coach-words`), in the explanations, his line after a good move, the overview's closing line (`.closing-line`, before in the display face) and the sample on his card in Settings. His name as the card's heading stays in the display face, like every heading. Never in the key moments |
| Square marks | `square.mark-target` / `.mark-by` + `.mark-lost` / `.mark-won` (Board) | the squares an explanation names: solid ring = the piece at stake, dashed ring = the piece that wins it; `--sq-mark-lost` red, `--sq-mark-won` green (also for what a Brilliant or Great move wins) |
| Analysis tab | `.an-engine`, `.an-line`, `.engine-src`, `.an-variation`, `.an-moves`, `.phase-tag` | engine lines (saved or live), the variation, the full move table |
| Insights page | `.ins`, `.ins-head`, `.ins-bar`, `.popover.ins-pop`, `.ins-dates`, `.ins-coverage`, `.ins-tabs`, `.ins-panel`, `.ins-sub-head` | One row: the title, the period as an inline choice (its two dates below when Custom), and the Filters button with the number set; the other filters (Platform, Time, Color, Opponents: All, People, Computers) as choice rows in its popover, as in the game list; Esc or Done closes it. They and the coverage line scope every tab; while games still have an earlier version's rating, a second quiet line says what the numbers rest on, with Update all and its time (`UpdateLine.svelte`), and a tab without any updated game says so in one sentence instead of an empty chart; underline tabs; no cards |
| Big numbers | `.ins-stats` > `.ins-stat` (`.big-row`, `.big`, `.sub`, `.trend`), `.ins-spark` | three in a row divided by hairlines; the sparkline in the accent |
| Last games | `.ins-last` > `.run` > `button.res-sq` | colored squares with W / ½ / L, newest on the right; a run of one result sits together as a block |
| W·D·L bar | `.ins-wdl` (`.won`, `.drawn`, `.lost`), `.ins-legend` | fixed order green, grey, red with 2 px gaps; counts in its label |
| Score with range | `.ins-score` (`.few`), `.ins-counts`, `.ins-tag` | under 5 games only the counts; 5 to 9 faded with "few games"; from 10 the score with its 95 % range |
| Insights table | `.ins-table` (`tr.group`, `tr.row`, `tr.var`, `td.name .sub`, `td.score`, `.caret`) | every row opens its games; variations indented under their family; the name column keeps at least 11em, so in narrow windows the "few games" tag goes under the score |
| Rating curve | `.ins-chart` (`.grid`, `.tick`, `.curve`, `.curve.early`, `.end`) | one per pool, never mixed, one step per game with dates under five of them; pools under 10 games named in one line; a provisional start is dashed and faint, and the axis fits the settled rest |
| Accuracy over time | `.ins-chart` (`.pt`, `.hit`, `.curve`), `.ins-chart-head`, `.ins-legend` (`.key-dot`, `.key-line`) | a dot per game in `--chart-dot`, one step per game with dates under five of them; the running mean of 10 in the accent; a dot opens the review |
| Phase strip | `.ins-phases` > `.ins-strip` (`.tk`, `.band`, `.m`), `.ins-axis` | mean, every game as a faint tick, the mean's 95 % range as an accent band (only from 10 games) |
| Time per move | `.ins-tpm` (`.iqr`, `.med`, `.at-start`) | median as a line, the middle half as a bar, the clock left at the phase's start on the right |
| Facts | `.ins-facts` > `.ins-fact` (`.label`, `.v`, `.s`) | a few numbers in a row, no tiles; a faded value (`.few`) for 5 to 9 games |
| Mistake columns | `.ins-two` > `.ins-cols` (`.col`, `.range`, `.col-hit`, `.cap`, `.col-label`, `.col-n`, `.few`), `.ins-note` | rate in `--chart-against` with a thin 95 % range; under 30 moves faded; a column opens its moves |
| Finding | `.ins-finding` (`.quiet`) | a tab's first sentence: the one comparison the numbers carry clearly, or quieter, why none is clear yet |
| Issues | `.ins-issues` > `.ins-issue` (`.ins-issue-n`, `h3`, `p`, `.evidence`, `.ins-issue-foot`) | the overview's three biggest issues: flat blocks with a hairline, no shadow; sample sizes faint, they open the games or moves; Train … is a button, the way to the details a link. Below them the latest mistakes, then the last games |
| Small boards | `.ins-mboards` > `.ins-mb` (`.ins-mb-board`, `figcaption .who`, `.meta`), `Board` with `mini` | five in a row; no coordinates, not movable; the class symbol half a square on the move's target square; red arrow for the reply that used a mistake, green for the move the user had; a board opens the review at the move |
| Motif multiples | `.ins-motifs` > `.ins-motif` (`h3`, `.tot`, `.train`), `.ins-chart .against` / `.for`, `.ins-legend .key-line.against` / `.for` | the top five motifs per 10 games over time on one shared scale: allowed solid in `--chart-against`, missed dashed in `--chart-for` |
| Puzzle run head | `.pz-run` > `.pz-run-stat` (`.label`, `.pz-clock`, `.pz-clock.low`, `.pz-score`, `.pz-lives .on` / `.off`), `.pz-run-over`, `.pz-new-best` | In a run clock, solved and lives large in one row, nothing else in the head (your best only once there is one); under 10 s the clock in `--c-blunder-text`; lives as hearts that go from filled (the text's color) to outline (faint); after the run its result as the heading instead; the run's results in the existing `.history` strip |
| Run strip and history | `.history.pz-history` with `button` (`aria-pressed` for the one played again), `.pz-replay`, `.pz-replay-hint`, `.pz-runs-head` (label and `.ins-spark`), `.pz-runs` (`li` > `.when` + text) | After a run or set its result squares are buttons that put the puzzle back on the board, the one played again outlined in the accent; the last runs or sets as a two-column list (date, result) with the Insights trend line, oldest to newest |
| Category switch | `.pz-cats` > `[role=tab]` with `aria-selected` | The Puzzles panel's title is the switch Puzzles / Endgames (`--text-lg`); the one shown in `--text` with the Tabs' 3 px accent line, the other `--faint`; arrow keys switch |
| Endgame drill | `.eg-name`, `.eg-count` (`.pz-run-stat`, `.eg-of`), `.eg-line`, `.eg-aim` | The drill's name as a `.label` above the puzzle prompt; your moves against the limit (or the moves held) in the run head's face; after the drill the moves and what to aim for in `.pz-after` |
| Drill list | `.eg-drills` > `button` (`aria-current` for the one on the board), `.eg-res` (`.solved` / `.mistake` / `.hint` / `.failed` / `.none`), `.eg-drill-name`, `.eg-drill-meta`, `.eg-tag`, `.eg-goal` | A topic's drills as rows; the last result as the history's square with its symbol (an empty outline when never tried), due as a word, your best in moves, the goal only where a topic mixes goals; the current row in the accent tint, no stripe beside it. After a drill the button says Next exercise. The topic switch (a choice row) uses short names with the number due as `.eg-due` (accent tint, the full name and count in its title). Your positions ("Yours") are named after the game; how the scan went shows in a section of `.pz-due` lines above the list |
| Openings page | `.lib-page` > `.lib-wrap` (`.tr-wrap` for Train), `.lib-head` (`.tabs`, an inline choice), `.tab-count`, `.lib-search` | Library and Train are a page over the full width: the title, the Tabs Library / Train (the number of lines due as `.tab-count` in the accent tint) and, in the Library, the search and the side switch "As White / As Black" in one row, up to 1692 px wide |
| Library grid | `.lib-h`, `.lib-grid` > `.lib-card` (`Board mini`, `.lib-card-name`, `.lib-card-sub`), `.lib-none` | plain headings by the first move (as Black: "Against 1.e4" …); a card is a small board with the opening's position and its name, nothing else: no frame, no shadow, no ECO, no moves; hover underlines the name, focus rings the board. Search results use the same cards, openings then variations (a variation's card names its opening below, an opening of the other side says "as Black") |
| One opening | `.op` (board at full height), `.op-panel`, `.lib-back`, `.lib-title`, `.lib-text` (`.none`), `.lib-line-head` (`.lib-line-name`, `.op-path-tools`), `.lib-moves` > `button` (`.mine`, `aria-current`), `.lib-vars`, `.lib-foot` (`.lib-learned`) | beside the board: back to the list (Esc), the name, one short paragraph (or a muted line for the data's families without a text); the line to step through (start, back, forward, flip; the moves of the side you learn it as bold, the current one in the accent tint; a small side square of the side that chooses the line before its name); the variations unfolded, the one shown in the accent tint, no stripe beside it, with a link back to the main line. At the foot of the panel, always in sight: Learn now as the primary button and Add to my list, then "In your list" with a check in the Best color and Remove |
| Learn as, your answer | `.lib-learn-as` (`.lib-learn-as-label`, an inline choice with the side pawn in each option), `.lib-moves button.answer` with `.lib-answer` | "Learn as White / Black" under the line: a line opens as the side that chooses it, the switch turns the board and bolds the other side's moves. When the line then ends with the other side's move, your answer (checked with Stockfish) follows as the last move, underlined in the accent text with the small caps tag "your answer" |
| Variations | `.lib-vars` (a `details`, closed by default) > `summary` (`.n`), `.lib-rows` > `.lib-row` (`.sub`, `.n`, `aria-current`) | an opening's named variations grouped by the name up to its first comma, the most-named first, with the number of names; the group of the line shown opens its other lines below it, indented; every row starts with the small side square of the side that chooses its line (`.lib-row-name`). The search results' cards carry the same square before their name, their board turned to that side |
| Train list | `.tr-top` (`.tr-due-count` with `.info`, the Train button), `.tr-list` > `button` (`.side-pawn`, `.name`, `.var`, `.when` / `.when.now`); empty: `.page-empty` | "n lines due" with the repetition rule as the (i) tooltip, the big Train button; a row is the side pawn, the opening's name (a variation's short name after "·" only when the opening has two lines on the list) and when it is due, "Today" bold in the text's color. The row plays its line (then the ones due); a small book (`.tr-show`) at its end opens the line in the Library, where Remove is |
| Drill | `.op` with the board from your side; `.tr-name`, `.prompt`, `.prompt-sub`, `.history.tr-cards` > `span` (`.solved`, `.mistake`, `.hint`, `.failed`, `.now`, `.pending`), `.pz-feedback`, `.tr-moves` (`.mine`, `.auto`, `.engine`), `.tr-foot` (`.tr-next`) | beside the board: back to Train (Esc), the opening and line ("1 of n" in a session), "White to move", "Your move k of n" (or "Against Stockfish: move k of 5"); one card per move of yours in one row, in a second one when the moves do not fit, never cut off (the puzzle history's colors; a card still to come is an outline), the feedback as in Puzzles, the moves so far (yours bold, the line's other moves faint, Stockfish's in italics; gone when the line is done). Footer: Hint and Show move with their keys; when playing on, Hint and Stop here; at the end, Again and "Next line · n due" (or back to the list) |
| Selection from Insights | `.sel-line` in the `.toolbar` | the game list showing games picked in Insights: the button ← Insights goes back, beside it what was picked, bold, and how many moves and games |
| Queue | `.queue` (`.busy`), `.q-head`, `.q-bar`, `.q-foot` | background analysis in the sidebar above Settings: "Analyzing n games" or "Paused · n games", progress of the running game, pause/resume and stop as icon buttons; hidden when nothing waits |
| Update hint | `.update` (`UpdateHint.svelte`), `.u-head`, `.u-title`, `.u-foot`, `.u-link` (`.u-label`, `.u-ext`, `.u-rail-icon`) | **Windows only** (the Flatpak and the Linux packages leave updates to their package manager: no hint, no switch). When GitHub's latest release is newer: the queue's quiet block in the sidebar, directly above Settings (below the queue when both show), faded in once. "Update available: 0.2.0" with the version in the accent, below it the link "Release page ↗" (opens the system browser) and × ("Hide until the next version"). In the icon rail an up-arrow in the accent is the link, the title in its tooltip and aria-label, × below it. Never a pop-up or toast, never over the board or the play view, no download. Off until the user agrees: the welcome screen asks once, "Check for updates once a day?" with its explanation and an inline choice Yes / No under the label "Updates" (before it is answered nothing is asked); Settings → Data has the switch "Check for updates" with its sentence, and under Version a second line "Version 0.2.0 is available: Release page" (also after ×). |
| File path | `.file-path` (`FilePath.svelte`) | every path in Settings (folders, engine, endgame tables): a long path wraps after a separator (`\` or `/`), never inside a name or after the drive; the full path is its tooltip, copying gives it unchanged |

## Keyboard shortcuts (shown as hints)

| Key | Action |
|---|---|
| ← / → | previous / next move |
| Home / End | first / last move |
| F | flip board |
| N | next mistake |
| B | play the best move instead of the game's, then step through its line with ← and → |
| S | show how: play the explanation's line, then step through it with ← and → |
| E | live engine on/off (opens the Analysis tab) |
| T | Review / Analysis tab |
| Enter | start review (summary) |
| Esc | close the menu, end a line or a variation (back to the game), else back to the games; in Play, leave full screen |
| H / S / Space | puzzle hint / solution / skip |
| Ctrl+Shift+F | Play: hide / show the sidebar |
| F11 | Play: full screen on / off |

## Rules for the play view

From the fair-play rules (docs/fair-play.md, rules 1 and 2):

- The play view shows only the embedded page and its bar (platform switch, back, reload, home, sidebar, full screen). No eval bar, no analysis, no training tools beside it.
- Play's keys are caught natively on the window before the page sees them, and only combinations no site uses for typing (Ctrl+Shift+F, F11, Esc only in full screen); nothing in the page is read.
- Nothing is drawn over the embedded area: no menus, toasts or palettes. Overlays go next to it. (There is no command palette.)

## Themes as files (later)

Users and the community will be able to share themes as files. A theme file will override a defined subset of tokens: board colors, piece set, accent, and optionally the surface palette. Move-quality colors stay fixed by default to keep the meaning stable, with an accessibility option for alternative palettes. Format and validation are decided when the settings are built.

## Logo

The mark is the app icon (`design/icon/2-wind*.svg`): a 2×2 board of amber and walnut squares with three lines of air across it. It is drawn on whole pixels for each size; in the app, `BrandMark.svelte` is the icon's 32 px drawing on a 26 px canvas (no scaling). Its colors are `--brand-amber`, `--brand-side` (the board's front edge), `--brand-walnut` and `--brand-air`, identical in both modes like the icon itself. The mark is never recolored, outlined or put on the accent.

## Sound

Short and dry, never in the way: wood knocks for move, capture (a little heavier) and castling (two knocks), quiet interface sounds for check, promotion, game end, and right or wrong in puzzles and drills. One file per event in `app/src/assets/sounds/` (built into the bundle, played with the Web Audio API) (sources in `THIRD-PARTY-NOTICES.md`), so a sound can be swapped by replacing its file. Only while stepping through moves in review and analysis; a held arrow key plays only the last move. Off switch, volume and a sound test in the settings.

## Not decided yet

- Theme files: format and validation (see "Themes as files").

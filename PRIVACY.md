# Privacy

Luft keeps everything on your computer: your games, analyses, puzzles, settings and statistics.
There is no account with Luft, no telemetry, no crash reporting and no server of ours.

## Connections Luft makes

Luft only connects to other systems for the purposes below, and each of them starts with
something you do or turn on.

**Your games** (when you link an account, and on each sync: by hand, or when the app starts if
you leave that on, at most once an hour)

- chess.com Published-Data API (`api.chess.com`): your public profile and the monthly archives
  of your finished games.
- Lichess API (`lichess.org/api`): your public profile and your finished games.

The request names your username and Luft's version (as the User-Agent). Only public data is read;
Luft never asks for a password or a token.

**Playing** (when you open the play view)

- The chess.com and Lichess pages are shown in a plain browser view inside Luft, like a browser
  would show them. Whatever you do there goes directly to that site, under its privacy policy;
  its cookies and logins are kept in Luft's own folder on your computer. Luft does not read
  these pages, run scripts in them or listen to their traffic.

**Downloads from Lichess** (only when you start them)

- The Lichess puzzle database (`database.lichess.org`), from Puzzles or Settings → Puzzles.
- Endgame tables for up to 5 pieces (`tablebase.lichess.ovh`), in Settings → Endgame tables.

**The opening explorer's data** (only when you start it, in Settings → Openings or below a lesson)

- A file of move counts built from Lichess's open games, from Luft's own release on GitHub
  (`github.com/MrGilfy/luft/releases`, tag `explorer-data`), with a small description of it
  (month, size, checksum). Luft asks for that description again only when you click "Check for
  new data"; it never looks on its own. Looking up a position happens on your computer.

**The Lichess tablebase** (off unless you turn it on, in Settings → Endgame tables)

- For positions from your own games with 6 or 7 pieces that no table on your computer covers,
  Luft sends the position to `tablebase.lichess.ovh` and keeps the answer, so each position is
  asked only once.

**Updates** (Windows only, and only if you agree)

- The welcome screen asks once whether Luft may check for updates; Settings → Data changes it
  later. If yes, Luft asks GitHub's API (`api.github.com`) once a day for its latest release,
  sending only its version as the User-Agent. A newer version shows a note with a link to its
  release page; nothing is downloaded or installed. Before you answer, nothing is asked. The
  Flatpak and the Linux packages never ask: their package manager brings updates.

## What Luft does not do

- It does not send your games, analyses, puzzles or statistics anywhere.
- It does not collect usage data, crash reports or identifiers of your computer.
- It does not read, change or record anything in the play pages, and does not look at games
  in progress.
- It does not show ads and has no third-party trackers.

## The services' own policies

Connections to these services fall under their privacy policies:
[chess.com](https://www.chess.com/legal/privacy), [Lichess](https://lichess.org/privacy) and
[GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Removing your data

Everything Luft stores is in two folders, shown in Settings → Data (the Flatpak keeps them under
`~/.var/app/io.github.mrgilfy.luft/`). Deleting them removes all of it, including the play
pages' cookies and logins.

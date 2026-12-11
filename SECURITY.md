# Security

## Reporting a vulnerability

Please report security problems privately, through GitHub: **Security → Report a
vulnerability** on this repository. Do not open a public issue for them.

Helpful in a report: the Luft version (Settings → Data), the system (Linux distribution and how
Luft was installed, or the Windows version), what happens, and the steps to make it happen.

You get an answer within a week. Once a fix is out, the advisory is published, with your name if
you like.

## What counts

Anything that lets a page, a file or another program do more than it should through Luft, for
example:

- a play page (chess.com or Lichess) reaching the app, its files or the other views;
- a PGN file, a settings or theme file, or an answer from one of the APIs that makes Luft run
  code, write outside its own folders or crash in a way that can be repeated;
- a signed Windows build or installer that does something other than what its source says.

The rules for the play pages are described in [`docs/fair-play.md`](docs/fair-play.md).

## Supported versions

Only the latest release gets fixes.

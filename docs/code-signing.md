# Code signing policy

**Status: planned.** The Windows releases of Luft are not signed yet: Windows SmartScreen warns
before the first start (see the [README](../README.md#installation)). Signing through the
SignPath Foundation is planned; this page describes how it will work, and says so where a step
is not in place yet.

Once the SignPath Foundation has accepted the project, signed releases carry this statement:
Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

## What will be signed

Only files built from this repository: `luft.exe` and the installer that contains it.

- **Planned:** both are built by GitHub Actions from a release tag, and SignPath checks that the
  files came from that build. How the release is meant to work: [`releasing.md`](releasing.md).
- **Today:** the Windows release is built by the maintainer from the tagged source, with the
  steps in [`building.md`](building.md), and is not signed. Its SHA-256 checksum is listed in
  `SHA256SUMS` on the release page.

The installer also carries the official Stockfish build (`stockfish.exe`), unchanged and not
signed by this project. Its license and source are listed next to it.

## Team

| Role | Members |
| --- | --- |
| Committers and reviewers | [MrGilfy](https://github.com/MrGilfy) |
| Approvers | [MrGilfy](https://github.com/MrGilfy) |

Changes from anyone outside the team come in as pull requests and are reviewed before they are
merged. Once signing is in place, every signing request is approved by hand, and everyone on the
team must use multi-factor authentication for GitHub and SignPath.

## Privacy

Luft keeps all its data on the user's computer and sends nothing unless the user asks for it.
The connections it makes, and what it does not do, are listed in [`PRIVACY.md`](../PRIVACY.md).
On Windows the daily update check is off until the user agrees to it.

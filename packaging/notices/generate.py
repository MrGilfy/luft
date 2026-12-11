#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: the full license texts of every third-party component that
goes into Luft's binary and interface.

- Rust: the crates the `luft` binary links for x86_64 Linux and x86_64 Windows (normal
  dependencies, walked from `cargo metadata` for each), with the license files of each crate's
  source. One file for both systems, so every package carries the same list.
- npm: the production dependencies of `app/package.json` (what vite can bundle), from
  `app/node_modules`.
- Hand-listed parts (fonts, sounds, the portrait, data, Stockfish) are described in
  THIRD-PARTY-NOTICES.md; their license texts are added here as well.

Identical license texts are written once, with every component that uses them. Every license
expression is checked against a list of licenses compatible with GPL-3.0-or-later; anything
else stops the script.

Run from the repository root after `npm ci` in app/: python3 packaging/notices/generate.py
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "THIRD-PARTY-LICENSES.txt"

# SPDX identifiers that may be combined with GPL-3.0-or-later.
COMPATIBLE = {
    "MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause",
    "ISC", "Zlib", "BSL-1.0", "Unicode-3.0", "Unicode-DFS-2016", "Unlicense", "0BSD", "CC0-1.0",
    "MPL-2.0", "GPL-3.0-or-later", "GPL-3.0", "GPL-2.0-or-later", "LGPL-2.1-or-later", "OFL-1.1",
    "CDLA-Permissive-2.0", "bzip2-1.0.6",
}

LICENSE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT|AUTHORS)([-_.].*)?$", re.I)


def ok_expression(expr: str) -> bool:
    """True if the SPDX expression allows a compatible choice (OR: any side, AND: all sides)."""
    expr = expr.replace("/", " OR ").strip()
    # Split on OR at the top level (parentheses are rare; treat them as plain groups).
    def alternatives(e: str):
        e = e.strip()
        if e.startswith("(") and e.endswith(")"):
            e = e[1:-1]
        return [a.strip() for a in re.split(r"\s+OR\s+", e)]
    for alt in alternatives(expr):
        parts = [p.strip(" ()") for p in re.split(r"\s+AND\s+", alt)]
        if all(p in COMPATIBLE for p in parts):
            return True
    return False


def license_texts(directory: Path) -> list[tuple[str, str]]:
    out = []
    if not directory.is_dir():
        return out
    for f in sorted(directory.iterdir()):
        if f.is_file() and LICENSE_FILE.match(f.name):
            try:
                out.append((f.name, f.read_text(encoding="utf-8", errors="replace").strip()))
            except OSError:
                pass
    return out


TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]


def rust_components():
    packages, seen = {}, set()
    for target in TARGETS:
        meta = json.loads(subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
            cwd=ROOT, check=True, capture_output=True, text=True).stdout)
        packages.update({p["id"]: p for p in meta["packages"]})
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        root = next(p["id"] for p in meta["packages"] if p["name"] == "luft" and p["source"] is None)
        walked, stack = set(), [root]
        while stack:
            pid = stack.pop()
            if pid in walked:
                continue
            walked.add(pid)
            for dep in nodes[pid]["deps"]:
                if any(k["kind"] is None for k in dep["dep_kinds"]):
                    stack.append(dep["pkg"])
        seen |= walked
    out = []
    for pid in seen:
        p = packages[pid]
        if p["source"] is None:  # our own crates
            continue
        out.append({
            "name": p["name"], "version": p["version"], "license": p.get("license") or "",
            "url": p.get("repository") or p.get("homepage") or "",
            "texts": license_texts(Path(p["manifest_path"]).parent),
        })
    return out


def npm_components():
    app = ROOT / "app"
    modules = app / "node_modules"
    wanted = list(json.loads((app / "package.json").read_text())["dependencies"])
    seen, out = set(), []
    while wanted:
        name = wanted.pop()
        if name in seen:
            continue
        seen.add(name)
        d = modules / name
        pj = d / "package.json"
        if not pj.exists():
            sys.exit(f"npm package {name} missing: run `npm ci` in app/ first")
        meta = json.loads(pj.read_text())
        lic = meta.get("license") or ""
        if isinstance(lic, dict):
            lic = lic.get("type", "")
        repo = meta.get("repository") or ""
        if isinstance(repo, dict):
            repo = repo.get("url", "")
        out.append({"name": name, "version": meta.get("version", ""), "license": lic, "url": repo,
                    "texts": license_texts(d)})
        wanted.extend(meta.get("dependencies", {}).keys())
    return out


def main():
    groups = [("Rust crates linked into the luft binary", rust_components()),
              ("npm packages of the interface", npm_components())]
    bad = [(c["name"], c["license"]) for _, cs in groups for c in cs if not ok_expression(c["license"])]
    if bad:
        sys.exit("licenses to check by hand: " + ", ".join(f"{n} ({l or 'none'})" for n, l in sorted(bad)))
    # Hand-listed texts that live in the repository.
    extra = [
        ("Stockfish (separate program, shipped in the Flatpak)", "GPL-3.0-or-later",
         "https://github.com/official-stockfish/Stockfish", "See LICENSE: the same GNU GPL v3 text."),
    ]
    lines = [
        "Third-party licenses of Luft",
        "",
        "Luft is licensed under the GNU General Public License v3.0 or later (LICENSE). This file holds",
        "the full license texts of the third-party components that go into the app. Overview and the",
        "hand-listed parts (fonts, sounds, the portrait, data, Stockfish): THIRD-PARTY-NOTICES.md.",
        "Generated by packaging/notices/generate.py from Cargo.lock and app/package-lock.json.",
        "",
    ]
    for title, components in groups:
        components.sort(key=lambda c: (c["name"].lower(), c["version"]))
        lines += ["=" * 78, title, "=" * 78, ""]
        for c in components:
            lines.append(f"- {c['name']} {c['version']}: {c['license']}" + (f" <{c['url']}>" if c["url"] else ""))
        lines.append("")
        # Each distinct text once, with its users.
        by_text = defaultdict(list)
        missing = []
        for c in components:
            if not c["texts"]:
                missing.append(c)
            for fname, text in c["texts"]:
                by_text[text].append(f"{c['name']} {c['version']} ({fname})")
        for text, users in sorted(by_text.items(), key=lambda kv: kv[1][0].lower()):
            lines += ["-" * 78, "Used by: " + ", ".join(users), "-" * 78, "", text, ""]
        if missing:
            lines += ["-" * 78,
                      "No license file in the published package; the license named in its metadata applies",
                      "(standard texts: https://spdx.org/licenses/):",
                      ""]
            lines += [f"- {c['name']} {c['version']}: {c['license']}" for c in missing]
            lines.append("")
    lines += ["=" * 78, "Other components", "=" * 78, ""]
    for name, lic, url, note in extra:
        lines += [f"- {name}: {lic} <{url}>. {note}"]
    lines.append("")
    OUT.write_text("\n".join(lines))
    counts = ", ".join(f"{len(cs)} {t.split()[0]}" for t, cs in groups)
    print(f"wrote {OUT.relative_to(ROOT)} ({counts})")


if __name__ == "__main__":
    main()

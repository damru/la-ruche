#!/usr/bin/env python3
"""Removes every comment the lint rules refuse.

Run from the repository root after a rule change:

    python3 scripts/strip_comments.py --dry-run
    python3 scripts/strip_comments.py

Kept: Rust `///` and `//!` documentation, which documents items. Everything else
is removed — a `//` line, a trailing comment at the end of a line, a `/* */`
block. A line that held nothing but a comment disappears entirely.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

GENERATED = {"frontend/src/types/auto-imports.d.ts", "frontend/src/types/components.d.ts"}
RUST_GLOBS = ("backend/src/**/*.rs",)
TS_GLOBS = ("frontend/src/**/*.ts", "frontend/src/**/*.vue")

RUST_DOC = re.compile(r"^\s*//[/!]")
LINE_ONLY = re.compile(r"^\s*//")
TRAILING = re.compile(r"\s+//(?![/!]).*$")
BLOCK = re.compile(r"\s*/\*(?!\*).*?\*/\s*", re.S)
BLOCK_START = re.compile(r"^\s*/\*(?!\*)")


def strip_rust(text: str) -> str:
    out: list[str] = []
    in_block = False
    for line in text.splitlines():
        if in_block:
            if "*/" in line:
                in_block = False
            continue
        if RUST_DOC.match(line):
            out.append(line)
            continue
        if BLOCK_START.match(line):
            if "*/" not in line:
                in_block = True
            continue
        if LINE_ONLY.match(line):
            continue
        cleaned = re.sub(r"\s*/\*(?!\*).*?\*/", "", line)
        cleaned = TRAILING.sub("", cleaned).rstrip()
        out.append(cleaned)
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")


def strip_vue_template(text: str) -> str:
    text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
    lines = [line for line in text.splitlines() if line.strip()]
    return "\n".join(lines) + ("\n" if text.endswith("\n") else "")


def strip_ts(text: str) -> str:
    out: list[str] = []
    in_block = False
    for line in text.splitlines():
        if in_block:
            if "*/" in line:
                in_block = False
            continue
        if BLOCK_START.match(line):
            if "*/" not in line:
                in_block = True
            continue
        if LINE_ONLY.match(line):
            continue
        cleaned = re.sub(r"\s*/\*.*?\*/", "", line)
        cleaned = TRAILING.sub("", cleaned).rstrip()
        out.append(cleaned)
    return "\n".join(out) + ("\n" if text.endswith("\n") else "")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    touched = 0
    removed = 0
    for globs, fn in ((RUST_GLOBS, strip_rust), (TS_GLOBS, strip_ts), (("frontend/src/**/*.vue",), strip_vue_template)):
        for pattern in globs:
            for path in sorted(REPO.glob(pattern)):
                if not path.is_file():
                    continue
                if path.relative_to(REPO).as_posix() in GENERATED:
                    continue
                before = path.read_text(encoding="utf-8")
                after = fn(before)
                if after == before:
                    continue
                touched += 1
                removed += len(before.splitlines()) - len(after.splitlines())
                if not args.dry_run:
                    path.write_text(after, encoding="utf-8")
                print(f"{path.relative_to(REPO)}")
    print(f"\n{touched} fichier(s), {removed} ligne(s) {'seraient' if args.dry_run else ''} retirées")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

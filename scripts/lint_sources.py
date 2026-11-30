#!/usr/bin/env python3
"""Source linter for the repository.

Rules live in RULES below; each one owns its scope and its message. Run from
the repository root:

    python3 scripts/lint_sources.py           # report and fail on any finding
    python3 scripts/lint_sources.py --list    # list the rules

Exit code: 0 when every rule passes, 1 when at least one finding is reported.
Adding a rule means appending an entry to RULES — no other edit is expected.
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Iterable, Iterator

REPO = Path(__file__).resolve().parent.parent


@dataclass(frozen=True)
class Finding:
    path: Path
    line: int
    message: str

    def render(self) -> str:
        return f"{self.path.relative_to(REPO)}:{self.line}: {self.message}"


@dataclass(frozen=True)
class Rule:
    """A single source rule.

    `scope` is the glob pair used to select files; `check` yields the findings
    for one file. Keeping the two apart lets a rule stay readable while the
    file walk stays shared.
    """

    name: str
    description: str
    globs: tuple[str, ...]
    check: Callable[[Path], Iterable[Finding]]


GENERATED = ("frontend/src/types/auto-imports.d.ts", "frontend/src/types/components.d.ts")


def _walk(globs: tuple[str, ...]) -> Iterator[Path]:
    seen: set[Path] = set()
    for glob in globs:
        for path in sorted(REPO.glob(glob)):
            if path in seen or not path.is_file():
                continue
            if path.relative_to(REPO).as_posix() in GENERATED:
                continue
            seen.add(path)
            yield path


# --------------------------------------------------------------------------
# Rules
# --------------------------------------------------------------------------

RUST_DOC = re.compile(r"^\s*//[/!]")
RUST_COMMENT = re.compile(r"^\s*//")
RUST_TRAILING = re.compile(r"\S\s+//(?![/!])")
RUST_BLOCK = re.compile(r"/\*(?!\*)")


def no_rust_line_comments(path: Path) -> Iterable[Finding]:
    """A `//` comment is only allowed when it documents an item.

    The repository keeps documentation (`///`, `//!`) and forbids narration.
    Inline explanations belong in the code, in a test, or in an ADR.
    """
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if RUST_COMMENT.match(line) and not RUST_DOC.match(line):
            yield Finding(path, number, "inline comment — document the item with `///` or delete")
        elif RUST_TRAILING.search(line) and not RUST_DOC.match(line):
            yield Finding(path, number, "trailing comment — move the reason into the code or an ADR")
        elif RUST_BLOCK.search(line):
            yield Finding(path, number, "block comment — use `///` on the item instead")


TS_COMMENT = re.compile(r"^\s*//")
TS_BLOCK = re.compile(r"/\*(?!\*)")


def _outside_strings(line: str) -> str:
    """Drops quoted literals so a `'*/*'` accept type is not read as a comment."""
    return re.sub(r"'[^'\\]*(?:\\.[^'\\]*)*'|\"[^\"\\]*(?:\\.[^\"\\]*)*\"|`[^`]*`", "", line)


def no_typescript_line_comments(path: Path) -> Iterable[Finding]:
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if TS_COMMENT.match(line):
            yield Finding(path, number, "inline comment — name the intent instead")
        elif TS_BLOCK.search(_outside_strings(line)):
            yield Finding(path, number, "block comment — name the intent instead")


TS_HTML_COMMENT = re.compile(r"<!--")


def no_vue_template_comments(path: Path) -> Iterable[Finding]:
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if TS_HTML_COMMENT.search(line):
            yield Finding(path, number, "template comment — name the intent instead")


RULES: tuple[Rule, ...] = (
    Rule(
        name="no-rust-inline-comments",
        description="Rust sources may only carry `///` and `//!` documentation",
        globs=("backend/src/**/*.rs",),
        check=no_rust_line_comments,
    ),
    Rule(
        name="no-vue-template-comments",
        description="Vue templates may not carry `<!-- -->` comments",
        globs=("frontend/src/**/*.vue",),
        check=no_vue_template_comments,
    ),
    Rule(
        name="no-ts-inline-comments",
        description="TypeScript and Vue sources may not carry comments",
        globs=("frontend/src/**/*.ts", "frontend/src/**/*.vue"),
        check=no_typescript_line_comments,
    ),
)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="list the rules and exit")
    parser.add_argument("--rule", action="append", help="run only this rule (repeatable)")
    args = parser.parse_args(argv)

    if args.list:
        for rule in RULES:
            print(f"{rule.name:32} {rule.description}")
        return 0

    selected = [r for r in RULES if not args.rule or r.name in args.rule]
    unknown = {r for r in (args.rule or []) if r not in {rule.name for rule in RULES}}
    if unknown:
        print(f"unknown rule(s): {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2

    findings: list[Finding] = []
    for rule in selected:
        for path in _walk(rule.globs):
            findings.extend(rule.check(path))

    for finding in findings:
        print(finding.render())

    if findings:
        rules = sorted({f.message for f in findings})
        print(f"\n{len(findings)} finding(s):", file=sys.stderr)
        for message in rules:
            count = sum(1 for f in findings if f.message == message)
            print(f"  {count:4}  {message}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

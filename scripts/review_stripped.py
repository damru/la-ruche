#!/usr/bin/env python3
"""Lists the comment removals that may have cost an explanation.

The rule is: complex code is extracted into a named function whose doc comment
carries the reason. A removed comment that sat above a dense block is therefore
a signal — either the block deserved extraction, or the comment was narration.

Heuristic, deliberately narrow: a removed inline comment is reported when the
next non-empty line opens a block (`if`, `for`, `while`, `match`, `let mut`, or a
continuation) and the file already has doc comments elsewhere, which shows the
codebase does document its items.

    python3 scripts/review_stripped.py <before-dir> [<after-dir>]
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
COMMENT = re.compile(r"^\s*//(?![/!])")
BLOCK = re.compile(r"^\s*(if |for |while |match |let mut |return |\{|.*=>)")
DOC = re.compile(r"^\s*//[/!]")


def report(before_dir: Path) -> int:
    hits = 0
    for pattern in ("backend/src/**/*.rs", "frontend/src/**/*.ts", "frontend/src/**/*.vue"):
        for after in sorted((REPO).glob(pattern)):
            rel = after.relative_to(REPO)
            before = before_dir / rel
            if not before.is_file():
                continue
            old = before.read_text(encoding="utf-8").splitlines()
            new = set(after.read_text(encoding="utf-8").splitlines())
            has_doc = any(DOC.match(line) for line in old)
            if not has_doc:
                continue
            for number, line in enumerate(old):
                if not COMMENT.match(line) or line in new:
                    continue
                following = next((l for l in old[number + 1:] if l.strip()), "")
                if BLOCK.match(following):
                    print(f"{rel}:{number + 1}: {line.strip()[:110]}")
                    hits += 1
    return hits


def main(argv: list[str]) -> int:
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    hits = report(Path(argv[0]))
    print(f"\n{hits} comment(s) removed above a block — check whether the block deserved a function")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

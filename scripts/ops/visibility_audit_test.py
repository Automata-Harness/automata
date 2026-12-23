#!/usr/bin/env python3
"""Self-test for visibility audit: a public repo or missing repo fails."""

from __future__ import annotations

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import visibility_audit as visibility


def main() -> int:
    clean = [{"name": name, "visibility": "private"} for name in visibility.REPOS]
    if visibility.public_repos(clean):
        print("visibility self-test: private repo flagged", file=sys.stderr)
        return 1
    bad = clean[:-1] + [{"name": "automata-staging", "visibility": "public"}]
    if visibility.public_repos(bad) != ["automata-staging"]:
        print("visibility self-test: public repo missed", file=sys.stderr)
        return 1
    print("visibility self-test ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())

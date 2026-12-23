#!/usr/bin/env python3
"""Visibility audit: every Automata repository must remain PRIVATE."""

from __future__ import annotations

import argparse
import json
import pathlib
import shutil
import subprocess
import sys

REPOS = [
    "automata",
    "automata-base",
    "automata-daemon",
    "automata-tui",
    "automata-gui",
    "automata-plugin-sdk",
    "automata-plugin-goal",
    "automata-plugin-todo",
    "automata-plugin-ui-panels",
    "automata-repl-tool-git",
    "automata-repl-tool-knowledge",
    "automata-repl-tool-todo",
    "automata-repl-tool-workspace",
    "automata-staging",
]


def public_repos(repos: list[dict[str, object]]) -> list[str]:
    """Return names that are not explicitly private."""
    return [
        str(repo.get("name"))
        for repo in repos
        if str(repo.get("visibility", repo.get("private", ""))).lower()
        not in {"private", "true"}
    ]


def main() -> int:
    """Audit visibility from a JSON fixture or the GitHub CLI."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--fixture", type=pathlib.Path)
    parser.add_argument("--org", default="")
    args = parser.parse_args()
    if args.fixture:
        repos = json.loads(args.fixture.read_text(encoding="utf-8"))
    else:
        if not args.org:
            print("visibility: --org or --fixture required", file=sys.stderr)
            return 2
        gh = shutil.which("gh")
        if gh is None:
            print("visibility: gh missing", file=sys.stderr)
            return 2
        result = subprocess.run(
            [
                gh,
                "repo",
                "list",
                args.org,
                "--limit",
                "200",
                "--json",
                "name,visibility,isPrivate",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode != 0:
            print(f"visibility: {result.stderr}", file=sys.stderr)
            return 2
        repos = json.loads(result.stdout)
        repos = [
            {
                "name": item["name"],
                "visibility": item.get("visibility")
                or ("private" if item.get("isPrivate") else "public"),
            }
            for item in repos
        ]
    found = {str(repo.get("name")) for repo in repos}
    missing = [name for name in REPOS if name not in found]
    public = public_repos(repos)
    problems: list[str] = []
    if public:
        problems.append("not private: " + ", ".join(sorted(public)))
    if missing:
        problems.append("missing repositories: " + ", ".join(missing))
    if problems:
        for problem in problems:
            print(f"visibility: {problem}", file=sys.stderr)
        return 1
    print(f"visibility: all {len(REPOS)} repositories are private")
    return 0


if __name__ == "__main__":
    sys.exit(main())

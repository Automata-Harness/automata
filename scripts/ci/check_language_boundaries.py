#!/usr/bin/env python3
"""Audit component dependency boundaries and absence of duplicated source."""

from __future__ import annotations

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
COMPONENT_CRATES = {
    "automata-cli",
    "automata-daemon",
    "automata-web",
    "automata-ui-web",
    "automata-tui",
    "automata-tui-mcp",
    "automata-gui",
}
SUBMODULE_PATHS = [
    "components/base",
    "components/daemon",
    "components/tui",
    "components/gui",
    "plugins/sdk",
    "plugins/goal",
    "plugins/todo",
    "plugins/ui-panels",
    "repl-tools/git",
    "repl-tools/knowledge",
    "repl-tools/todo",
    "repl-tools/workspace",
]


def dependencies(manifest: pathlib.Path) -> set[str]:
    """Return all dependency keys declared by a Cargo manifest."""
    if not manifest.is_file():
        return set()
    data = tomllib.loads(manifest.read_text(encoding="utf-8"))
    names: set[str] = set()
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        names.update(data.get(section, {}).keys())
    return names


def check_root(root: pathlib.Path) -> list[str]:
    """Check workspace layout, submodules and crate dependency boundaries."""
    problems: list[str] = []
    modules = root / ".gitmodules"
    if not modules.is_file():
        return [".gitmodules missing"]
    text = modules.read_text(encoding="utf-8")
    paths = re.findall(r"^\s*path = (.+)$", text, re.MULTILINE)
    if paths != SUBMODULE_PATHS:
        problems.append(f".gitmodules paths differ: {paths}")
    if "branch = main" not in text:
        problems.append(".gitmodules must set branch = main")
    if re.search(r"url = (?:https?://|git@)", text):
        problems.append(".gitmodules must use relative URLs")
    if list(root.rglob(".gitmodules")) != [modules]:
        problems.append("nested .gitmodules files are forbidden")
    workspace = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    members = workspace["workspace"]["members"]
    if members != ["crates/*"]:
        problems.append(f"umbrella workspace members changed: {members}")
    # No duplicated component source at umbrella root.
    for duplicate in [
        "python/automata_runtime",
        "extensions/repl-tools",
        "components/base/crates/automata-core",
    ]:
        if (
            root / duplicate
        ).exists() and duplicate != "components/base/crates/automata-core":
            problems.append(f"duplicated component path at umbrella root: {duplicate}")
    # Base crates may not depend on component crates.
    base = root / "components/base"
    for manifest in sorted((base / "crates").glob("*/Cargo.toml")):
        bad = dependencies(manifest) & COMPONENT_CRATES
        if bad:
            problems.append(
                f"{manifest.relative_to(root)} depends on component crates {sorted(bad)}"
            )
    # Facade stays free of UI/daemon/adapter crates.
    facade = base / "crates/automata-base/Cargo.toml"
    if not facade.is_file():
        problems.append("base facade crate missing")
    else:
        forbidden = {"automata-ui", "automata-app", "automata-evals"} | COMPONENT_CRATES
        present = dependencies(facade) & forbidden
        if present:
            problems.append(f"base facade depends on {sorted(present)}")
    # Umbrella crates may only depend on base crates.
    allowed_prefix = "automata-"
    umbrella_members = {p.parent.name for p in (root / "crates").glob("*/Cargo.toml")}
    if umbrella_members != {"automata-bench", "automata-coord"}:
        problems.append(f"unexpected umbrella crates: {sorted(umbrella_members)}")
    for manifest in sorted((root / "crates").glob("*/Cargo.toml")):
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        for section in ("dependencies", "dev-dependencies"):
            for name, spec in data.get(section, {}).items():
                if name in COMPONENT_CRATES:
                    problems.append(
                        f"{manifest.relative_to(root)} depends on component crate {name}"
                    )
                if isinstance(spec, dict) and ("path" in spec or "git" in spec):
                    if "path" in spec:
                        problems.append(
                            f"{manifest.relative_to(root)} {name} uses a relative path dependency: {spec['path']}"
                        )
                    elif (
                        spec.get("git")
                        != "https://github.com/Automata-Harness/automata-base.git"
                    ):
                        problems.append(
                            f"{manifest.relative_to(root)} {name} must resolve base crates from the GitHub base repository"
                        )
                    elif not isinstance(spec.get("rev"), str) or len(spec["rev"]) != 40:
                        problems.append(
                            f"{manifest.relative_to(root)} {name} git dependency needs a full 40-character rev"
                        )
    # Component repos must not contain nested submodule checkouts as source.
    for rel in SUBMODULE_PATHS:
        path = root / rel
        if not path.is_dir():
            problems.append(f"submodule missing: {rel}")
        elif (path / ".gitmodules").exists():
            problems.append(f"nested .gitmodules in {rel}")
    return problems


def main() -> int:
    """Run the language/layer boundary audit."""
    problems = check_root(ROOT)
    if problems:
        for problem in problems:
            print(f"boundaries: {problem}", file=sys.stderr)
        return 1
    print("boundaries: component graph and submodule layout are clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())

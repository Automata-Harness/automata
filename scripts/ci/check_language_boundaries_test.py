#!/usr/bin/env python3
"""Self-test for the boundary audit: a duplicated root or facade dep fails."""

from __future__ import annotations

import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check_language_boundaries as gate


def fixture(root: pathlib.Path, extra_facade: str = "") -> None:
    (root / "crates").mkdir(parents=True)
    (root / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\n')
    (root / ".gitmodules").write_text(
        "".join(
            f'[submodule "x"]\n\tpath = {path}\n\turl = ../x.git\n\tbranch = main\n'
            for path in gate.SUBMODULE_PATHS
        )
    )
    for rel in gate.SUBMODULE_PATHS:
        directory = root / rel
        directory.mkdir(parents=True, exist_ok=True)
        if rel.startswith("components/") or rel.startswith("plugins/"):
            pass
    base = root / "components/base/crates"
    (base / "automata-core").mkdir(parents=True)
    (base / "automata-core/Cargo.toml").write_text(
        '[package]\nname = "automata-core"\n'
    )
    (base / "automata-base").mkdir(parents=True)
    (base / "automata-base/Cargo.toml").write_text(
        '[package]\nname = "automata-base"\n[dependencies]\n' + extra_facade
    )
    for name in ("automata-bench", "automata-coord"):
        directory = root / "crates" / name
        directory.mkdir(parents=True)
        (directory / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\n[dependencies]\n'
            'automata-core = { git = "https://github.com/Automata-Harness/automata-base.git", '
            'rev = "30072ca77b619db47f8545f6ac3b6e27855bfc04" }\n'
        )


def main() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        clean = pathlib.Path(tmp) / "clean"
        fixture(clean)
        if gate.check_root(clean):
            print("boundary self-test failed: clean fixture refused", file=sys.stderr)
            return 1
        bad = pathlib.Path(tmp) / "bad"
        fixture(bad, 'automata-ui = { path = "../automata-ui" }\n')
        problems = gate.check_root(bad)
        if not any("facade depends" in problem for problem in problems):
            print(
                "boundary self-test failed: facade dependency accepted", file=sys.stderr
            )
            return 1
        dup = pathlib.Path(tmp) / "dup"
        fixture(dup)
        (dup / "python/automata_runtime").mkdir(parents=True)
        problems = gate.check_root(dup)
        if not any("duplicated" in problem for problem in problems):
            print("boundary self-test failed: duplicate path accepted", file=sys.stderr)
            return 1
        rel = pathlib.Path(tmp) / "relative"
        fixture(rel)
        manifest = rel / "crates/automata-bench/Cargo.toml"
        manifest.write_text(
            manifest.read_text().replace(
                "automata-core = { git = \"https://github.com/Automata-Harness/automata-base.git\", "
                "rev = \"30072ca77b619db47f8545f6ac3b6e27855bfc04\" }",
                'automata-core = { path = "../../components/automata-base/crates/automata-core" }',
            )
        )
        problems = gate.check_root(rel)
        if not any("relative path dependency" in problem for problem in problems):
            print("boundary self-test failed: relative path accepted", file=sys.stderr)
            return 1
    print("check_language_boundaries self-test ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())

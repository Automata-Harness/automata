#!/usr/bin/env python3
"""CI-config and submodule policy checker (gate of gates), stdlib only."""

from __future__ import annotations
import pathlib, re, subprocess, sys, tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
SHA = re.compile(r"^[0-9a-f]{40}$")


def fail(msg: str) -> int:
    print(f"ci-config: {msg}", file=sys.stderr)
    return 1


def workflows(root: pathlib.Path) -> list[pathlib.Path]:
    return sorted((root / ".github" / "workflows").glob("*.yml"))


def check_workflow(path: pathlib.Path) -> list[str]:
    text = path.read_text()
    problems: list[str] = []
    if "pull_request_target" in text:
        problems.append(f"{path.name}: pull_request_target is forbidden")
    if "continue-on-error: true" in text:
        problems.append(f"{path.name}: continue-on-error in workflow")
    if "timeout-minutes:" not in text:
        problems.append(f"{path.name}: jobs need timeout-minutes")
    if "permissions:" not in text:
        problems.append(f"{path.name}: top-level permissions required")
    for use in re.findall(r"uses:\s*([^\s#]+)", text):
        if use.startswith("./"):
            continue
        if "@" not in use or not SHA.match(use.rsplit("@", 1)[1]):
            problems.append(f"{path.name}: action not pinned to 40-char SHA: {use}")
    if "ci-required:" not in text:
        problems.append(f"{path.name}: missing fail-closed ci-required aggregate job")
    for match in re.finditer(r"^\s*timeout-minutes:\s*(\d+)\s*$", text, re.M):
        if int(match.group(1)) > 120:
            problems.append(f"{path.name}: timeout over 120 minutes")
    return problems


def check_versions(root: pathlib.Path) -> list[str]:
    problems: list[str] = []
    versions = root / "versions.toml"
    if not versions.is_file():
        return ["versions.toml missing"]
    data = tomllib.loads(versions.read_text())
    for path, entry in data.get("components", {}).items():
        sub = root / path
        if not sub.is_dir():
            problems.append(f"submodule path missing: {path}")
            continue
        actual = subprocess.run(
            ["git", "-C", str(sub), "rev-parse", "HEAD"], capture_output=True, text=True
        )
        if actual.returncode != 0:
            problems.append(f"submodule not initialized: {path}")
        elif actual.stdout.strip() != entry.get("commit"):
            problems.append(
                f"{path}: gitlink {actual.stdout.strip()} != versions.toml {entry.get('commit')}"
            )
        if list((sub / ".gitmodules").glob("**/*")):
            problems.append(f"{path}: nested .gitmodules forbidden")
    return problems


def main() -> int:
    problems: list[str] = []
    wfs = workflows(ROOT)
    if not wfs:
        return fail("no workflows found")
    for wf in wfs:
        problems.extend(check_workflow(wf))
    problems.extend(check_versions(ROOT))
    # every component repo has its baseline gate scripts
    for path in [
        "components/base",
        "components/daemon",
        "components/tui",
        "components/gui",
    ]:
        repo = ROOT / path
        if repo.is_dir() and not (repo / "scripts/ci/gates.sh").is_file():
            problems.append(f"{path}: missing scripts/ci/gates.sh")
    if problems:
        for problem in problems:
            print(f"ci-config: {problem}", file=sys.stderr)
        return 1
    print(f"ci-config: {len(wfs)} workflow(s), submodule pins and gates clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())

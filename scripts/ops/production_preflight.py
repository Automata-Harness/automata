#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Read-only production activation preflight for EX-01 owner-gated checks.

This script never mutates GitHub state and never reads secret values. It checks
the organization 2FA/public-repo settings, Actions policy, feature-gated
rulesets, repository privacy, workflow enablement and secret names, reporting
every owner-gated blocker so activation is never claimed from a partial setup.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import shutil
import subprocess
import sys
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/ops"))
import org_audit  # noqa: E402


def check(checks: list[dict[str, object]], name: str, ok: bool, detail: str) -> None:
    """Append one pass/fail check."""
    checks.append({"id": name, "ok": bool(ok), "detail": detail})


def evaluate(
    org: dict[str, Any],
    actions: dict[str, Any],
    workflow: dict[str, Any],
    rulesets: tuple[int, str],
    repo: dict[str, Any],
    workflows: list[dict[str, Any]],
    secrets: list[dict[str, Any]],
) -> dict[str, object]:
    """Evaluate redacted read-only snapshots without performing network calls."""
    checks: list[dict[str, object]] = []
    check(
        checks,
        "org.2fa_required",
        org.get("two_factor_requirement_enabled") is True,
        "organization 2FA requirement enabled",
    )
    check(
        checks,
        "org.public_repo_creation_blocked",
        org.get("members_can_create_public_repositories") is False,
        "members cannot create public repositories while private",
    )
    for problem in org_audit.action_problems(actions, workflow):
        check(checks, "actions.policy", False, problem)
    if not org_audit.action_problems(actions, workflow):
        check(checks, "actions.policy", True, "SHA-pinned selected actions, read token")
    ruleset_ok = rulesets[0] == 200
    check(
        checks,
        "org.rulesets_available",
        ruleset_ok,
        "organization rulesets readable" if ruleset_ok else rulesets[1][:200],
    )
    check(
        checks,
        "repo.private",
        repo.get("private") is True and repo.get("visibility") == "private",
        "repository is private",
    )
    disabled = [
        str(item.get("name", item.get("path", "workflow")))
        for item in workflows
        if item.get("state") != "active"
    ]
    check(
        checks,
        "workflows.enabled",
        not disabled and bool(workflows),
        "all workflows active" if not disabled else "disabled workflows: " + ", ".join(disabled),
    )
    names = {str(item.get("name")) for item in secrets if isinstance(item, dict)}
    check(
        checks,
        "secrets.submodule_token_present",
        "AUTOMATA_SUBMODULE_TOKEN" in names,
        "AUTOMATA_SUBMODULE_TOKEN secret name present (value not read)",
    )
    security = repo.get("security_and_analysis")
    check(
        checks,
        "repo.secret_scanning",
        isinstance(security, dict)
        and (security.get("secret_scanning") or {}).get("status") == "enabled",
        "secret scanning enabled for repository",
    )
    manual = [
        "Confirm AUTOMATA_SUBMODULE_TOKEN was replaced with a least-privilege GitHub App or fine-grained PAT and record its rotation/expiry owner.",
        "Confirm owner decision for any public visibility/release publication before changing private mode.",
    ]
    return {
        "schema": "automata.production-preflight.v1",
        "scope": "read-only preflight; never mutates GitHub and never reads secret values",
        "checks": checks,
        "manual_owner_confirmations": manual,
        "ok": all(item["ok"] for item in checks),
    }


def gh_api(endpoint: str) -> tuple[int, Any, str]:
    """Run a read-only gh api GET, returning status/payload/error text."""
    if shutil.which("gh") is None:
        raise RuntimeError("gh missing")
    result = subprocess.run(
        ["gh", "api", endpoint],
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        return result.returncode, None, result.stderr.strip()
    return 200, json.loads(result.stdout), ""


def live(org: str) -> dict[str, object]:
    """Collect snapshots through read-only GET endpoints."""
    status, org_data, error = gh_api(f"orgs/{org}")
    if status != 200 or not isinstance(org_data, dict):
        raise RuntimeError(error or "organization request failed")
    status, actions, error = gh_api(f"orgs/{org}/actions/permissions")
    if status != 200 or not isinstance(actions, dict):
        raise RuntimeError(error or "actions permissions request failed")
    status, workflow, error = gh_api(
        f"orgs/{org}/actions/permissions/workflow"
    )
    if status != 200 or not isinstance(workflow, dict):
        raise RuntimeError(error or "workflow permissions request failed")
    ruleset_status, ruleset_data, ruleset_error = gh_api(f"orgs/{org}/rulesets")
    if ruleset_status == 200 and isinstance(ruleset_data, list):
        rulesets = (200, f"{len(ruleset_data)} ruleset(s)")
    else:
        rulesets = (ruleset_status, str(ruleset_error or ruleset_data or ""))
    status, repo, error = gh_api(f"repos/{org}/automata")
    if status != 200 or not isinstance(repo, dict):
        raise RuntimeError(error or "repository request failed")
    status, workflow_data, error = gh_api(
        f"repos/{org}/automata/actions/workflows?per_page=100"
    )
    if status != 200 or not isinstance(workflow_data, dict):
        raise RuntimeError(error or "workflows request failed")
    status, secret_data, error = gh_api(
        f"repos/{org}/automata/actions/secrets"
    )
    if status != 200 or not isinstance(secret_data, dict):
        raise RuntimeError(error or "secrets metadata request failed")
    return evaluate(
        org_data,
        actions,
        workflow,
        rulesets,
        repo,
        list(workflow_data.get("workflows") or []),
        list(secret_data.get("secrets") or []),
    )


def main() -> int:
    """Run fixture evaluation or the read-only live preflight."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--org", default="Automata-Harness")
    parser.add_argument("--fixture", type=pathlib.Path)
    args = parser.parse_args()
    if args.fixture:
        fixture = json.loads(args.fixture.read_text(encoding="utf-8"))
        report = evaluate(**fixture)
    else:
        if shutil.which("gh") is None:
            print("production-preflight: gh missing", file=sys.stderr)
            return 2
        try:
            report = live(args.org)
        except RuntimeError as error:
            print(f"production-preflight: {error}", file=sys.stderr)
            return 2
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())

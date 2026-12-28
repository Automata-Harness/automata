#!/usr/bin/env python3
"""Self-test for ruleset policy: no bypass, required checks, tag protection."""

from __future__ import annotations

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rulesets


def main() -> int:
    policy = rulesets.load_policy()
    dev = rulesets.build_ruleset(policy, "dev")
    main = rulesets.build_ruleset(policy, "main")
    tags = rulesets.build_ruleset(policy, "tags")
    if dev["bypass_actors"] or main["bypass_actors"]:
        print("ruleset self-test: bypass actors must be empty", file=sys.stderr)
        return 1
    main_checks = next(
        rule for rule in main["rules"] if rule["type"] == "required_status_checks"
    )["parameters"]["required_status_checks"]
    contexts = {item["context"] for item in main_checks}
    if contexts != {"ci-required", "source-is-release", "owner-approval"}:
        print(f"ruleset self-test: unexpected main checks {contexts}", file=sys.stderr)
        return 1
    if not any(rule["type"] == "non_fast_forward" for rule in dev["rules"]):
        print("ruleset self-test: dev must block force pushes", file=sys.stderr)
        return 1
    if {rule["type"] for rule in tags["rules"]} != {"update", "deletion"}:
        print("ruleset self-test: tags must block update and deletion", file=sys.stderr)
        return 1
    print("rulesets self-test ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())

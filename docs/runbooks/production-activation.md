# Production repository activation runbook (owner-gated)

Pre-production state remains **private repositories, single squashed `main`,
workflows committed but disabled, direct pushes allowed**. Do not flip any
visibility, workflow, ruleset or release protection without an explicit owner
decision recorded in `/tmp/opencode/evidence/EX-01/owner-decision.md` and a
matching entry in GOVERNANCE/README/MIGRATION.

## Owner actions required before EX-01 can be marked complete

1. **2FA and access**: require 2FA for the organization, confirm owner account
   and recovery codes, create a least-privilege GitHub App (or fine-grained PAT
   with minimum repo contents/metadata/actions/packages scopes and expiry), and
   replace temporary `AUTOMATA_SUBMODULE_TOKEN` secrets in every repo. Verify
   expiry/rotation and confirm no secret values appear in logs.
2. **Rulesets and required checks**: review `ops/rulesets.toml`, then dry-run
   `python3 scripts/ops/rulesets.py --dry-run`; apply with `--org <org> --apply`
   when ready. Required check is `ci-required`; `main` requires owner approval
   plus extra checks; tag protection and no bypass except documented break-glass
   owner path. Verify drift with `python3 scripts/ops/org_audit.py --org <org>`
   and `python3 scripts/ops/visibility_audit.py --org <org>`.
3. **Workflows/security**: enable CI/security workflows after rulesets; confirm
   pinned action SHAs, cache only trusted events, no `pull_request_target`, no
   `continue-on-error`; enable secret scanning/push protection, Dependabot,
   CodeQL/GHAS where plan permits; schedule nightly cold-cache/mutation/fuzz/
   perf/live-eval jobs with cost caps. Record remote CI run showing required
   `ci-required` on PR, blocked force-push/tag for non-owner and merge queue.
4. **Release dry-run and rollback**: tag a component, open umbrella pin PR,
   run release dry-run/signed bundle, install smoke and rollback drill using
   `scripts/ci/compat_rollback_drill.sh` and packaging scripts; record
   artifact digests and rollback proof.
5. **Visibility decision**: keep all repos private until an explicit owner
   decision; record approve/deny for public docs/release artifacts and update
   MIGRATION/README/GOVERNANCE branch/release model accordingly.

## Offline checks that do not require owner credentials

```sh
python3 scripts/ops/rulesets.py --dry-run > /tmp/opencode/evidence/EX-01/rulesets.json
python3 scripts/ops/rulesets_test.py
python3 scripts/ops/owner_approval_test.py
python3 scripts/ops/visibility_audit_test.py
python3 scripts/ops/source_is_release_test.py
python3 scripts/ops/production_preflight_test.py
python3 scripts/ops/org_audit.py --self-test
python3 scripts/ops/production_preflight.py --org Automata-Harness > /tmp/opencode/evidence/EX-01/production-preflight.json
python3 scripts/ops/visibility_audit.py --fixture <private-repo-fixture.json>
```

Any non-owner or unauthenticated run must stop at the corresponding owner
action; absence of `gh`/token is exit 2 (never green).

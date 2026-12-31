# Runbook: bootstrap private development (historical)

> Historical private bootstrap. ADR-0001 makes the 13 component/umbrella
> repositories public; use `docs/runbooks/production-activation.md`. Do not run
> `visibility_audit.py`; the public policy is `visibility_policy.py`.

1. Confirm the private organization `Automata-Harness` and teams (`owners` =
   owner only, `maintainers` write, `triage` read); verify every repository reports
   `PRIVATE` with `python3 scripts/ops/visibility_audit.py --org Automata-Harness`.
   Free-plan private repositories cannot enable rulesets or branch protection; see
   `docs/migration/github-capability-matrix.md` for required owner actions.
2. Clone each repo on `dev` from `Automata-Harness` (or clone
   `git@github.com:Automata-Harness/automata.git` and run
   `AUTOMATA_SUBMODULE_TOKEN=<read-only-token> bash scripts/ci/checkout-submodules.sh`).
3. Run `bash scripts/bootstrap-dev.sh` to initialize pinned submodules and
   install each repository's `commit-msg` hook.
4. Run `bash scripts/gates/config.sh` and `bash scripts/ci/gates.sh` in every
   repo, then `bash scripts/ci/integration_gate.sh` in the umbrella.
5. Never push to `main` directly; open PRs into `dev`.

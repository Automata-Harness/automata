# Governance

- **Owner** (`owners` team, currently the repository owner): final authority
  for `dev`, `main`, releases, visibility (including the ADR-0001 public flip),
  secrets, rulesets, crates.io and security responses.
- **Maintainers** (`maintainers` team): maintain the public repositories through
  PRs into `dev`. Feature and fix PRs are squash-merged; release PRs go from
  `dev` to `main` with a merge commit. Zero approving reviews are required;
  the fail-closed `ci-required` and `source-is-release` checks are enforced by
  rulesets. Direct pushes are disabled.
- **Contributors**: follow Angular commits, DCO sign-off and the gate contract;
  open PRs into `dev`; the same gates run locally and in CI.
- Decisions land as commits/PRs and ADRs in `docs/adr/`.
- ADR-0001 records the public visibility and crates.io publication decision.
  Published crates are the 65 `automata-base` crates plus `automata-cli`,
  `automata-tui` and `automata-tui-mcp`. GUI/Web/daemon crates stay unpublished.
- Break-glass is owner-only, documented in the incident/PR and reviewed
  afterwards. There is no standing bypass; an owner may temporarily disable a
  ruleset through the GitHub API when a gate is broken, then restore it.

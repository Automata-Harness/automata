# Runbook: Renovate

## Install (owner)

1. Install the Mend Renovate app on the `Automata-Harness` organization and
   grant it all 13 repositories.
2. Merge the onboarding PR into `dev`.
3. Keep the dependency dashboard issue; it is the queue for blocked updates.
4. After the public flip (C5.4), set `allow_auto_merge=true` on every
   repository. GitHub Free accepts the PATCH on a private repository but does
   not apply it.

## Policy

- `baseBranches: ["dev"]`; Renovate never targets `main` directly.
- Patch and minor updates automerge after `ci-required`; the merge strategy is
  squash. Major, digest and pin updates are manual. `minimumReleaseAge` is
  3 days for ordinary updates; vulnerability alerts bypass it.
- External dependencies are grouped by manager (`cargo`, `go`, `python`,
  `github-actions`).
- `automata-*` internal packages are disabled: internal pins are updated by
  `bump-component-pins` (C3.4), which also refreshes `Cargo.lock`,
  `versions.toml` and the umbrella gitlinks.
- Dependabot version PRs are disabled; GitHub vulnerability alerts stay on.

## Validate

```sh
npx --yes --package renovate@45.60.4 renovate-config-validator
```

The app installation and the `allow_auto_merge` flip are owner-only manual
steps; the committed config is the source of truth.

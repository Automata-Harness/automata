# Runbook: release a component

1. Merge the release-plz version/changelog PR into `dev` (publish disabled;
   dry-run only while private).
2. Owner merges the release PR `dev -> main` (owner-only ruleset +
   `source-is-release` + `owner-approval` checks).
3. The umbrella release workflow (`v*` tag or explicit owner dispatch) builds the
   signed per-OS/arch release matrix and protected release environment job; see
   `docs/runbooks/release-umbrella.md`. Component workflows remain private dry-run
   only; no crates.io/PyPI/npm/docs.rs upload or public package registry publication
   is performed.
4. Update the umbrella pin and `versions.toml` via a reviewed PR.

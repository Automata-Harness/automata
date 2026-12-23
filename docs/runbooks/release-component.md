# Runbook: release a component

1. Merge the release-plz version/changelog PR into `dev` (publish disabled;
   dry-run only while private).
2. Owner merges the release PR `dev -> main` (owner-only ruleset +
   `source-is-release` + `owner-approval` checks).
3. Pushing the `v*` tag triggers `.github/workflows/release.yml` in the protected
   `release` environment: verify tag, run `scripts/gates/release.sh <tag>`,
   create a private GitHub Release with checksums; no crates.io/PyPI/npm/docs.rs
   upload is performed.
4. Update the umbrella pin and `versions.toml` via a reviewed PR.

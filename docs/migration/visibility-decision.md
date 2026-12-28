# Visibility and publication decision

- All 13 component/umbrella repositories and any staging repository remain
  **private** until a separate written owner decision changes visibility.
- No crates.io publish token or trusted publisher is configured, no PyPI/npm
  package exists, no GitHub Pages site is enabled, no public release or mirror
  is created. `cargo package` / publish checks are dry-run only; release
  workflows only attach artifacts to private GitHub Releases.
- `scripts/ops/visibility_audit.py` asserts every expected repository reports
  `PRIVATE`; drift (public or missing repository) exits 1. The owner runs it at
  each release/phase gate.
- Future visibility change is documented, not executed:
  `docs/migration/public-release-unlock-checklist.md`.

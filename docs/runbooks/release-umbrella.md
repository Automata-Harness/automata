# Runbook: release the umbrella bundle

1. Ensure every component pin in `versions.toml` matches its expected release
   tag/commit and the full component matrix is green.
2. Run `bash scripts/ci/gates.sh` (includes integration gate) and
   `bash packaging/install_smoke_test.sh` cold-cache, plus
   `python3 packaging/release_test.py`.
3. Tag the umbrella `v*`. The release workflow builds the target matrix
   (`linux-x86_64`, `linux-aarch64`, `macos-arm64`, `macos-x86_64`) on native
   runners with locked toolchains, producing deterministic archives, CycloneDX
   SBOMs, SLSA provenance, optional Linux `.deb` packages and fragments.
4. The protected `release` environment job assembles the fragments, signs
   `SHA256SUMS` with `AUTOMATA_RELEASE_SIGNING_KEY`, verifies the directory
   with `packaging/verify_release.py` and attaches GitHub build provenance.
   Tag pushes and `workflow_dispatch` default to `dry_run: true` (no GitHub
   Release). Creating a GitHub Release requires an explicit owner
   `workflow_dispatch` with `dry_run: false` in the protected environment. The
   release publishes the eligible crates to crates.io; GUI/Web/daemon crates
   remain unpublished.
5. Local dry-run evidence:
   `python3 packaging/release.py build --tag v0.1.0 --target linux-x86_64
--out-dir dist --ephemeral-key --dry-run` then
   `python3 packaging/verify_release.py --release-dir dist
--public-key dist/release-pubkey.pem --allow-dry-run`.
6. Post-release: verify with the pinned public key, install into a scratch prefix
   with `packaging/install-release.sh`, run `automata --version` and
   `automata doctor`, exercise `automata-update check` / `rollback`, uninstall,
   and run `scripts/ops/visibility_policy.py`.

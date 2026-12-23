# Runbook: release the umbrella bundle

1. Ensure every component pin in `versions.toml` matches its expected private
   release tag/commit and the full component matrix is green.
2. Run `bash scripts/ci/gates.sh` (includes integration gate) and
   `bash packaging/install_smoke_test.sh` cold-cache.
3. Tag the umbrella `v*`; release workflow builds `dist/` (component binaries,
   REPL-Tools, Go plugins, source archives) and attaches SHA256SUMS to a
   private GitHub Release.
4. Post-release: verify checksum/attestation in a scratch prefix, run
   `install.sh --verify`, and run `scripts/ops/visibility_audit.py`.

# Compatibility and replay policy

The compatibility gate (`scripts/gates/compat.sh`) pins the public wire and
storage contracts while the repositories remain private.

- **JSON-RPC protocol** — `crates/automata-proto/tests/compat.rs` owns a v1
  golden frame snapshot (`tests/fixtures/protocol-v1.jsonl`). Every frame must
  parse and serialize back byte-for-byte; a shape or key-order change requires
  a protocol version bump and a new fixture.
- **Event store** — migrations are forward-only, numbered from one without
  gaps. A database with a newer `user_version` is refused rather than
  downgraded. Rollback means restoring the previous binary and its snapshot
  from `state/backups/`; there is no destructive down-migration.
- **Plugin and REPL-Tool manifests** — plugin `plugin.toml` and REPL-Tool
  `tool.toml` contract tests run against the pinned submodules. Legacy plugin
  manifests (version omitted or `manifest_version = 1`) remain accepted and
  normalize to runtime plus per-surface UI contributions; version 2 manifest
  parts use closed capability sets. Unknown fields, invalid targets, empty or
  duplicate declarations, legacy/v2 conflicts or unresolved entries fail the
  same gate.

# Signed plugin registry index

Status: the index schema, verification layer and atomic lifecycle manager are
implemented in <code>components/base/crates/automata-plugins/src/registry.rs</code>
and <code>manager.rs</code> (base commit <code>6d82108</code>), with CLI commands
in <code>automata-daemon</code> commit <code>eac9030</code>: preview, install,
update, disable/enable and rollback against a signed local fixture. UI surfaces
and the curated starter registry/vetting flow remain follow-up work. No public
registry publication is enabled while repositories are private.

## Index schema

The local registry document is JSON with schema identifier
<code>automata.registry.v1</code>. Unknown fields are refused.

    {
      "schema": "automata.registry.v1",
      "packages": [
        {
          "name": "acme/demo",
          "publisher": "acme",
          "description": "Signed local demo plugin",
          "docs": "docs/plugins/demo.md",
          "screenshots": ["screenshots/demo.png"],
          "capabilities": ["tool:register"],
          "compatibility": {
            "min_host_version": "0.1.0",
            "max_host_version": "1.0.0",
            "manifest_versions": [2],
            "schema_versions": [1]
          },
          "versions": [
            {
              "version": "0.2.0",
              "digest": "<64-hex BLAKE3 artifact digest>",
              "signature": "<128-hex Ed25519 signature>",
              "manifest_version": 2,
              "schema_version": 1,
              "yanked": false
            }
          ]
        }
      ],
      "revoked": {
        "publishers": {},
        "keys": {},
        "packages": {},
        "versions": {}
      }
    }

Each version signature covers the canonical JSON payload from
<code>version_signing_payload</code>: protocol tag, schema, package
name/publisher, description, docs, screenshots, capabilities, compatibility,
version, digest, manifest version and schema version. Signature, yank and
revocation fields are excluded so revocation can be applied independently.

## Trust, revocation and compatibility

- Publisher keys and trust revocation use the operator
  <code>plugin-trust.toml</code> format (<code>[keys]</code> and
  <code>[revoked]</code>); unknown publishers and unsigned entries are refused
  because no trusted key can verify them.
- Index-level revocation refuses publishers, key hexes, packages and exact
  <code>name@version</code> keys; inline version revocation and
  <code>yanked: true</code> are also refused. Selection skips yanked/revoked
  versions when choosing the newest.
- Capabilities must belong to the closed runtime/UI capability catalogs, and
  duplicate or unknown capabilities are refused.
- Host semver range, manifest version and schema version must match the
  request; incompatible hosts/versions are refused with a typed registry error.
- Artifact bytes supplied during verification must match the signed BLAKE3
  digest; missing/malformed digests and signatures are refused.

## Local fixture tests

<code>crates/automata-plugins/tests/registry.rs</code> builds a signed local
index and trust file in a temporary directory and exercises:

- signature verification, exact/newest version selection and artifact digest;
- tampered metadata, capabilities, digest, signature and artifact refusal;
- revoked publisher, key, package, exact version, inline version and trust
  revocation, plus yanked-version fallback;
- incompatible host range, manifest/schema versions, unknown versions and
  malformed index documents.

Run targeted checks from <code>automata-base</code>:

    cargo test --locked --offline -p automata-plugins --test registry
    cargo clippy --locked --offline -p automata-plugins --all-targets -- -D warnings

See [plugin-authoring.md](plugin-authoring.md) and
[permissions.md](permissions.md) for manifest capabilities and trust boundaries.

## CLI lifecycle

The CLI verifies the local index/trust pair, caches immutable artifacts and swaps
the discovered plugin directory atomically; workspace config is preserved.

    automata plugins preview acme/demo --index index.json --trust plugin-trust.toml --json
    automata plugins install acme/demo --index index.json --trust plugin-trust.toml --version 0.1.0
    automata plugins update acme/demo --index index.json --trust plugin-trust.toml
    automata plugins disable acme/demo
    automata plugins enable acme/demo
    automata plugins rollback acme/demo --index index.json --trust plugin-trust.toml

State and immutable artifact copies live under
<code>.automata/state/registry/</code>; installed plugins live under
<code>.automata/plugins/&lt;manifest-name&gt;/</code>. Rollback requires prior
history and re-verifies revocation/signature metadata, and updates refuse
downgrades. CLI end-to-end coverage in <code>automata-daemon</code>
<code>tests/registry.rs</code> exercises signed install/update/disable/enable/
rollback plus tampered, revoked, incompatible and capability-escalated packages.

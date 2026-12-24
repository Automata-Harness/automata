# Configuration

Automata reads TOML only; JSON is used for machine-readable command output and
schemas. Defaults live in the compiled `automata-config` crate.

## Files and layers

Each layer contains two files:

- `config.toml` - settings (`workspace`, `tools`, `git`, `providers`, `routing`,
  `browser`, `network`, `extensions`, `mcp.servers`, ...).
- `permissions.toml` - `[permissions]` policy (`mode`, `allow`, `ask`, `deny`).

Layers in widening-to-narrowing order:

1. built-in defaults (not on disk);
2. legacy global `$XDG_CONFIG_HOME/automata` (or `~/.config/automata`), read
   only as a fallback below the canonical global layer with a deprecation
   warning; `AUTOMATA_HOME` suppresses it;
3. global `~/.automata` (override with absolute `AUTOMATA_HOME`);
4. every existing ancestor `.automata` directory;
5. active workspace/repository `.automata`;
6. session `--set key=value`;
7. organization managed policy: `/etc/automata/managed` on Linux,
   `/Library/Application Support/Automata/managed` on macOS, and
   `%ProgramData%\Automata\managed` on Windows.

The managed layer is applied last, above session flags, and its path is fixed
by the OS rather than an environment variable. Its directory and TOML files
must be real files (not symlinks) and not group/other writable; in the
production location they must also be owned by root on Unix. The managed layer
may set ordinary settings and `[managed]`; every other layer that writes
`[managed]` is refused with a typed error naming the file.

Legacy extension roots (`$XDG_CONFIG_HOME/automata/tools`, `/plugins`,
`/skills`) are searched below the canonical global layer with the same
precedence rule. `automata config migrate --legacy-global` merges missing values
from the legacy config pair into `~/.automata` (existing canonical values win),
backs up each migrated legacy file under the legacy layer's `state/backups/`,
and leaves legacy extension directories for the operator to move.

Startup bootstrap (`automata-config::bootstrap::ensure_startup`) creates or
migrates the global and active workspace layers, and only migrates ancestor
`.automata` directories that already exist. It never creates `.automata` in an
arbitrary parent directory.

Generated `config.toml` and `permissions.toml` are minimal commented skeletons
carrying `schema_version = 1`; only overrides are written. Existing files are
migrated in place with comments/values preserved through `toml_edit`, with the
previous bytes copied to `<layer>/state/backups/`. A newer `schema_version` is a
typed refusal. Legacy split files (`workspace.toml`, `tools.toml`, `git.toml`,
`providers.toml`, `routing.toml`, `browser.toml`, `network.toml`) are merged into
the canonical pair and their originals are backed up and removed. A legacy
`repl-mcp.toml` is migrated into `config.toml [mcp.servers]` with the same
backup rule; if the canonical layer already has an `[mcp]` table the legacy
file is left untouched and a warning is emitted instead of merging the two
sources. Registry files owned by other crates (`projects.toml`, `labels.toml`,
`addons.toml`, `coverage.toml`) are left untouched.

Tracked layer contents: config, permissions, tools, plugins, skills, registry
files and generated `.gitignore`. Runtime state, caches, sessions, backups,
locks and resolved credentials are under ignored `state/` and related paths.

## Managed policy controls

The managed layer may set the `[managed]` table. An absent allowlist is open; a
present list allows only its entries and `*` allows all; an empty list allows
nothing. Allowlists prune the effective configuration and are re-checked at
runtime before a request or plugin launch.

| Key                    | Effect                                                         |
| ---------------------- | -------------------------------------------------------------- |
| `allowed_providers`    | provider names admitted by headless, daemon and models verbs   |
| `allowed_models`       | model ids admitted before calls or model switches              |
| `allowed_tools`        | configured tool backends and extension tool package names      |
| `allowed_plugins`      | plugin names allowed to load; other manifests are skipped      |
| `allowed_mcp_servers`  | MCP server names allowed to mount                              |
| `blocked_interceptors` | interceptor ids or points omitted from registration/invocation |
| `allow_bypass`         | false refuses daemon operator auto-answer (`--answer`)         |
| `allow_auto_build`     | false forces source plugins to a prebuilt executable (no auto) |
| `require_sandbox`      | true refuses the `AUTOMATA_SANDBOX_EXEC` launcher override     |
| `require_audit`        | true refuses `AUTOMATA_GUARDRAILS=off`                         |
| `allow_telemetry`      | reserved policy flag for opt-in telemetry hosts                |

Network and sandbox restrictions use the ordinary keys in the managed layer
(`[providers] network = "off"`, empty `[network] allow`, empty
`[browser] net_allow`). `config explain` reports a winning managed value as
`[managed policy <path>]`. Deployment examples and diagnostics are in
`docs/runbooks/managed-enterprise-policy.md`.

## Writing configuration

`automata config set` uses the canonical writer: every non-policy key is
written to `config.toml` and every `permissions.*` key to `permissions.toml`,
preserving comments and formatting through the surgical writer. A layer that
still contains a legacy split file (`git.toml`, `providers.toml`, ...) is refused
with a message to migrate first; `automata init` performs that migration into
the canonical pair with backups under `state/backups/`.

## Commands

- `automata config check` (aliases `validate`, `doctor`) resolves every layer
  and prints the files read and keys in force; `--unknown-key-fails` proves an
  unknown key is refused with file, line and key.
- `automata config explain <key>` prints the winning value, its source layer
  and the lower values it overrode. Absent children of open maps report their
  canonical write target.
- `automata config set <key> <value>` writes one value through the canonical
  writer (`--global` targets `~/.automata`).
- `automata config generate [--global]` creates the minimal canonical
  `config.toml` + `permissions.toml` pair for the workspace (or global) layer.
- `automata config migrate` runs the startup bootstrap: migrates legacy split
  files with backups under `state/backups/`, generates missing canonical files,
  and only touches ancestor `.automata` directories that already exist.
  `--legacy-global` explicitly migrates the deprecated XDG global layer into the
  canonical `~/.automata`.
- `automata config diff` lists keys the layers override against built-in
  defaults.
- `automata config schema --json [--permissions]` prints the versioned JSON
  Schema (draft 2020-12) for `config.toml` or `permissions.toml` for editor and
  `taplo` validation. TOML remains the configuration format.
- `automata permissions explain <action> <resource> [--json]` asks the shared
  broker policy for one request and prints the decision, winning rule, scope,
  default, considered rules, and each layer's `mode`/`allow`/`ask`/`deny`
  table. `--set permissions.…=…` adds a session layer; `--root`/`--project`
  select the workspace and project layers.

`[mcp.servers.<name>]` in `config.toml` is the canonical REPL-MCP declaration
(transport/command/args/url/env names/credential broker key/tools). A layer with
that table wins over its legacy `repl-mcp.toml`; the legacy file is ignored with
a warning when both exist and the two are never merged silently.

## Secrets and trust

Configuration files hold references only. Provider entries may set
`credential = "PROVIDER_API_KEY"` (an environment variable name) or a lowercase
dotted broker key such as `provider.synthetic`; MCP servers use the dotted
broker key form and list only environment variable names in `env`. Values,
tokens, private keys, URL userinfo and credential-shaped query parameters are
refused with the offending key path and never echoed in the error. A credential
over cleartext `http` is refused except for loopback `kind = "local"` provider
endpoints.

A provider catalogue entry, `providers.json` or `models.json` declared in a
checkout layer (workspace, project, or an existing parent `.automata` layer) is
a trust artifact, as is any checkout `[routing]` override
(`route:routing@<path>`). Until
`automata trust accept provider:<name>@<path>` and
`automata trust accept route:routing@<path>` pin the current bytes,
`automata run` refuses the run, a headless daemon refuses to start, and a
client-started daemon does not admit that provider, so a global credential is
never resolved or sent to an unaccepted endpoint. The canonical and legacy
global layers are the operator's own and are trusted.

`automata extensions plugins list --surface tui|web|gui` shows manifest
`targets`, the effective targets after configuration narrowing (or `disabled`)
and the originating layer/path; `plugins validate` reports configuration
overrides that name a surface absent from the manifest.

## Reload and diagnostics

`automatad serve` watches each active layer directory (global, ancestors,
workspace, project) plus extension directories with a debounced watcher. A
burst of writes is coalesced, and the daemon re-resolves the complete layer set
from atomically replaced files. Invalid TOML or a resolver refusal never
replaces the running effective configuration: the last accepted generation
stays in force and a `config.diagnostic` workspace event names the failure.
Successful reloads publish `config.changed` with the generation and
`config`/`permissions`/`extensions` change flags, plus `permissions.changed`
and `extensions.reloaded` when their inputs changed. `config.set` refreshes the
same cache after writing.

## Plugin build cache

A plugin layer may contain source files (`plugin.toml`, `go.mod`, `.go`) instead
of a built executable. `[extensions.plugins.<name>] build = "auto" | "always" |
"never"` controls resolution: `auto` uses a verified prebuilt executable when
present and otherwise builds from source, `always` rebuilds from source, and
`never` refuses a source-only plugin. `automata plugins build [name]` (also
`automata extensions plugins build [name]`) compiles into the ignored plugin
cache under `workspace.cache_dir/plugins/<name>/<hash>/` keyed by the source
tree hash, host platform and Go version. Each artifact has a `metadata.json`
recording the source hash, platform, Go version, entry and BLAKE3 digest; the
tracked plugin layer is never modified. A checkout-controlled plugin that would
be compiled from source, or whose `entry` is absolute, is refused until its
`plugin.toml` is accepted through the trust record
(`automata trust accept plugin:<name>@.automata/plugins/<name>/plugin.toml`);
bundled and user-global layers are trusted. Prebuilt executables are verified
against an optional `digest` pin before spawn.

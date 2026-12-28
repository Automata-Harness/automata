# Extensions: Skills, REPL-Tools, Go plugins and REPL-MCP

Automata has four independent extension surfaces. Each has one job, one trust
model and one file format.

| Surface        | Purpose                                            | Format                                                            | In a cell                                   | Grants access                     |
| -------------- | -------------------------------------------------- | ----------------------------------------------------------------- | ------------------------------------------- | --------------------------------- |
| **Skills**     | Instructions, references, scripts and assets       | Agent Skills `SKILL.md`                                           | Catalog + activated body; resources by path | Never                             |
| **REPL-Tools** | Session-local typed Python functions               | `tool.toml` + Python package                                      | `automata.<namespace>.<tool>(...)`          | Declares needs; policy intersects |
| **Go plugins** | Out-of-process UI, control, hooks and plugin tools | `plugin.toml` + Go executable                                     | Plugin host/UI surfaces                     | Plugin capabilities               |
| **REPL-MCP**   | External MCP servers                               | `config.toml` `[mcp.servers.*]` (legacy `repl-mcp.toml` fallback) | `ai.mcp.<server>.<tool>(...)`               | MCP gate + policy                 |

Native capabilities under `ai.*` (`ai.fs`, `ai.search`, `ai.knowledge`,
`ai.lsp`) remain the core host surface and are not REPL-Tools. Go is never used
for REPL-Tools; REPL-Tools are Python only.

## Discovery layers

Workspace, parent-folder and global declarations follow one deterministic
precedence chain. For a workspace at `/work/team/project`, the layers are:

1. `/work/team/project/.automata` (workspace, highest precedence)
2. `/work/team/.automata` (nearest existing parent)
3. `/work/.automata` (farther existing parents up to the filesystem root)
4. `~/.automata` (`AUTOMATA_HOME` overrides; global)
5. deprecated `$XDG_CONFIG_HOME/automata` (or `~/.config/automata`) as a
   lowest-precedence legacy fallback, suppressed by `AUTOMATA_HOME` and moved by
   `automata config migrate --legacy-global`
6. bundled assets installed from the pinned umbrella submodules
   (`repl-tools/<name>` and `plugins/<name>`, lowest precedence)

Legacy `repl-tools` roots and legacy standalone reads are accepted below the canonical `~/.automata`/layer roots
only for migration. Within one layer the canonical paths are:

| Surface         | Layer path                                                                        |
| --------------- | --------------------------------------------------------------------------------- |
| REPL-Tools      | `<layer>/tools/<name>/tool.toml`                                                  |
| Go plugins      | `<layer>/plugins/<name>/plugin.toml`                                              |
| REPL-MCP        | `<layer>/config.toml` `[mcp.servers.*]` (legacy `<layer>/repl-mcp.toml` fallback) |
| Skills (native) | `<layer>/skills/<name>/SKILL.md`                                                  |
| Settings        | `<layer>/config.toml`                                                             |
| Policy          | `<layer>/permissions.toml`                                                        |

For the global layer the equivalent paths are
`~/.automata/tools/<name>/tool.toml`, `~/.automata/plugins/<name>/plugin.toml`,
`~/.automata/config.toml` and `~/.automata/skills/<name>/SKILL.md`. Legacy
`repl-mcp.toml` files are migrated into `[mcp.servers]` by `config migrate` and
ignored with a warning when the canonical `[mcp]` table already exists.
Runtime state (sessions, caches, backups, plugin builds) lives under the
ignored `<layer>/state/` directory; config, permissions, tools, plugins and
skills are tracked with a generated `.gitignore`.

A higher-precedence declaration wins for the same package, plugin or server
name, and the shadowed lower copy is recorded by the catalog and shown by
`automata extensions ... list` / `validate`. A malformed package, plugin file
or MCP file is isolated and reported; it does not hide a healthy lower layer.
MCP files merge per server name, so one layer can add a server while another
overrides a different one. Bundled REPL-Tools and plugins are ordinary entries
at the bottom of the chain and can be shadowed by user packages of the same
name.

## Skills: standard Agent Skills

A skill is a directory with a `SKILL.md` file and optional supporting files.
Nothing in the skill declares code, MCP servers or permissions.

```text
.agents/skills/git-review/       # cross-client convention
.automata/skills/git-review/     # Automata-native layered convention
  SKILL.md
  scripts/
  references/
  assets/
```

`SKILL.md` is YAML frontmatter plus Markdown. The specification fields are
`name` and `description` (required), and `license`, `compatibility`, `metadata`
and `allowed-tools` (optional). Unknown fields are tolerated and preserved so a
skill written for another harness remains usable. `allowed-tools` is advisory
and never becomes a permission grant.

Specification limits are enforced: name 1-64 characters, lowercase ASCII
letters/digits/hyphens with no leading/trailing or consecutive hyphens and
matching the directory; description 1-1024 characters; `compatibility` at most
500 characters. Long bodies are allowed. Existing compatibility quirks are
tolerated with a recorded warning: a display-label `name` that slugifies to the
directory keeps the directory slug as identity, an `allowed-tools` YAML list is
accepted as its space-joined spelling, and unquoted-colon frontmatter falls back
to a scalar-only reader.

Native `.automata/skills` roots follow the layered chain above. Cross-client
roots remain available at the workspace and user scopes: `.agents/skills`,
`.claude/skills`, `.opencode/skills` and their user equivalents. Grouped skill
directories are searched to depth 6; hidden directories, `node_modules` and
`target` are skipped.

Activation is explicit: the catalog lists name and description only, activating
a skill returns its body once and is idempotent, and deactivation removes it.
Resources are read without following symlinks outside the skill directory.

## REPL-Tools: Python only

A REPL-Tool package contains its manifest and its real Python source in the
same directory:

```text
.automata/tools/git-review/
  tool.toml
  git_review.py
  helpers.py              # optional helper modules inside the package
```

```toml
[package]
name = "git-review"
namespace = "git_review"          # optional; derived from name if omitted
version = "0.1.0"
description = "Review commit ranges with typed helpers."
prompt = """
### automata.git_review
Namespace: automata.git_review
Available tools: review_range

Purpose:
  Review the commits between two refs and report findings.
"""
requirements = ["click==8.1.7"]   # pinned distribution==version only

[tools.review_range]
entry = "git_review:review_range" # module:attribute inside this package
description = "Review the commits between two refs."

[permissions]
filesystem = ["read:.", "write:docs/**"]
network = false
subprocess = true
```

The manifest is declarative so the host can validate the package and its
permissions before executing the Python code. Rules enforced by
`automata-repl-tools`:

- unknown keys are refused; `name` is kebab-case and equals the directory;
- `namespace` must be a free Python identifier and is exposed as
  `automata.<namespace>`;
- at least one public Python-identifier tool is required;
- every `module:attribute` entry resolves to a `.py` file or package inside the
  package directory after symlink resolution;
- tool descriptions are one non-empty line;
- requirements are pinned `distribution==version`;
- filesystem grants are `read:<path>` or `write:<path>` relative to the
  workspace and may not contain parent traversal;
- `network` and `subprocess` default to `false` and are declarations of need,
  intersected with the session profile, never grants.

The session exposes the package as `automata.<namespace>.<tool>`. Each call runs
in a worker process in the package's declared audit scope, with JSON arguments
and result capped by the kernel frame limits. The optional `prompt` field is
the package's hand-written module guide: it is injected into the compiled
system prompt's `--- repl ---` section for the session and exposed as
`automata.<namespace>.__prompt__`. When it is omitted, the one-line
`description` is used as the fallback. Bundled packages in this tree:

- `todo` — session-scoped evidence-gated todolist;
- `workspace` — workspace marker/vault init, project registry validation and
  project add/update/remove/attribution;
- `git` — safe local Git reads and writes, including managed worktrees under
  `.automata/worktrees`.

## Go plugins

A Go plugin is a standalone executable described by `plugin.toml`; it is not a
REPL-Tool and does not appear under `automata.*` (the retired `tools.*` namespace returns `tool.removed`).

```text
.automata/plugins/my-plugin/
  plugin.toml
  my-plugin                 # built executable named by entry
```

Legacy version-1 manifests declare one `capabilities` list and optional
`targets`; both remain accepted for backwards compatibility:

```toml
name = "my-plugin"
version = "0.1.0"
description = "Adds a pane and an observer hook."
entry = "my-plugin"          # relative to this directory, or absolute
capabilities = ["ui:pane", "hook:observe"]
targets = ["tui", "web"]     # optional; "all" or omitted means all surfaces
digest = "hex-blake3"        # optional pinned executable digest
```

Version-2 manifests separate the surface-independent runtime part (tools,
commands, events/hooks, automations, storage) from explicit per-surface UI
contributions. Runtime capabilities are the closed set `tool:register`,
`command:register`, `hook:observe`, `automation:register` and `storage:use`;
UI capabilities are `ui:pane`, `ui:block`, `ui:theme`, `ui:control` and
`ui:keys`. Runtime declarations are non-empty unique lists; UI parts are keyed
by `tui`, `web` or `gui` with non-empty unique capability lists. Unknown
parts, surfaces, capabilities, duplicates, empty declarations and mixing
legacy fields with version 2 are refused atomically. A legacy manifest is
normalized to the same model: its non-UI capabilities form the runtime part
and each declared target receives its UI capabilities.

```toml
name = "my-plugin"
version = "0.1.0"
description = "Runtime tool plus a Web-only pane."
entry = "my-plugin"
manifest_version = 2

[runtime]
capabilities = ["tool:register", "hook:observe"]

[ui.web]
capabilities = ["ui:pane", "ui:control"]
```

The plugin process owns its runtime part once per workspace whenever the
plugin is enabled; configuration `targets` narrowing only filters per-surface
UI projections and never widens manifest UI declarations. A plugin can
therefore serve runtime tools/events headlessly or through a surface that has
no UI contribution, while its pane/control/keybinding contributions appear only
on surfaces listed under `[ui.<surface>]`. The SDK exports the same capability
sets and manifest validation/projection helpers in Go.

Go source normally lives in the author's repository (for bundled plugins:
`plugins/<name>/` with `main.go` and `go.mod`); a runtime layer may also hold
only the manifest and source. `automata plugins build [name]` compiles source
plugins into the ignored cache (`workspace.cache_dir/plugins`, overridable with
`AUTOMATA_CACHE_DIR`) keyed by source tree hash, platform and Go version, and
records `metadata.json` with the artifact digest; it never writes a binary into
the tracked layer. `[extensions.plugins.<name>] build = "auto" | "always" |
"never"` selects prebuilt-first, source-only or prebuilt-only resolution. A
prebuilt `entry` is resolved before the plugin is spawned, the optional digest
is verified, and capabilities are checked during the `plugin.register`
handshake. A checkout-controlled source build or absolute `entry` requires an
accepted trust pin for `plugin.toml`; bundled and user-global layers are
trusted.

Each client announces its surface (`tui`, `web` or `gui`): the daemon handshake
carries `client.surface` for older clients as `None`, and the HTTP snapshot
and action routes accept `X-Automata-Surface`, rejecting an unknown value or a
`gui`/`web` claim on the TUI route. Effective targets are the manifest `targets`
intersected with `[extensions.plugins.<name>] targets`; `enabled = false` masks
the plugin entirely. Plugin panes, controls, keybindings and tools are attached
only for matching surfaces, and a cross-surface plugin action is refused. A
headless session with no surface identity loads no target-scoped plugin
contributions (`Catalog::for_headless` is empty). A plugin cannot register a tool, pane, block, theme, control or
keybinding without declaring the matching capability, and a crashed or
malformed plugin is isolated behind the plugin host boundary.

### Plugin signing, confinement and trust labels

A plugin manifest may add `publisher` and `signature` (Ed25519 over the
canonical payload in `automata_plugins::security::signing_payload`: manifest
semantics plus the executable's BLAKE3 digest, excluding `signature`), an
`env` allowlist (at most 16 uppercase host variable names), and
`require_sandbox = true`. The operator trust file lives beside the trust
record, `$XDG_CONFIG_HOME/automata/plugin-trust.toml` or
`~/.config/automata/plugin-trust.toml` (never inside a workspace):

```toml
version = 1
require_signed = false
[keys]
acme = "<64 hex chars: raw Ed25519 public key>"
[revoked]
old-publisher = "key rotated"
```

Verification happens on load and reload before any process starts: an unknown
publisher, malformed signature, digest mismatch, revoked publisher/key, or an
unsigned plugin when `require_signed = true` is refused with a typed
`PluginError::Signature`/`Revoked`/`Trust` diagnostic and the plugin is
inactive. Signed plugins from project/ancestor/custom layers additionally need
an accepted checkout trust pin for `plugin.toml`; changing capabilities,
signature or other manifest fields changes the pin and therefore requires
renewed explicit consent (`automata trust accept plugin:<name>`), while a
revoked publisher is refused immediately on reload. Projection rows expose
`trust_label`/`publisher`/`signature`/`signing_key_id`/`trust_warning`
and the CLI, TUI, Web and GUI render those trust labels and warnings.

Every plugin launches in a per-workspace runtime directory
`<state_root>/plugins/runtime/<name>/` (mode 0700, used as cwd/HOME/TMPDIR).
The environment is cleared and rebuilt from a minimal safe set plus manifest
`env` entries that are not secret-shaped; provider keys and credential-like
names are never forwarded even if listed. On a supported backend the process
runs through `automata-sandbox-exec` with a minimal profile: plugin
directory read-only, executable read-execute, runtime directory read-write,
network off, and no host home/workspace/tmp grants. On Linux when
`prlimit` is available the launcher applies numeric process/file and CPU
ceilings (`--nproc=64 --nofile=256 --cpu=600`). If no sandbox backend/launcher is
available the plugin is marked `unsandboxed` with an explicit warning in
projections/CLI/TUI/Web/GUI unless `require_sandbox = true` or
`AUTOMATA_PLUGIN_REQUIRE_SANDBOX=1` refuses launch. Stderr is captured with
bounded redacted log lines (tokens, `sk-`/`ghp_/`bearer/secret assignments become
`[redacted]`) rather than leaking to the host terminal. Projection rows carry
`isolation` (`sandbox:<backend>` or `unsandboxed`), `isolation_warning` and
`resource_limits`; the same labels are rendered by the daemon CLI, TUI plugin
footer/modal, Web plugins panel and GUI plugins panel. The Go SDK validates the
new manifest fields and exports `signature_protocol` in its schema fixture.

Bundled plugins are `automata-ui` (styles, themes, panes, plugin tools and
controls), `todo` (session todolist panel) and `goal` (the `/goal` command and
the session goal sidebar panel). The plugin host keeps timeouts,
capability checks, restart and observer-hook delivery; plugin tools stay on the
plugin protocol and are never bound as Python REPL-Tools.

## Plugin runtime, durable KV and projections

The daemon owns one workspace `PluginRuntime` (automata-plugins) shared by all
hosted surfaces. It starts each enabled plugin host once, tracks lifecycle
status (`running`, `restarting`, `failed`, `capability_denied`), counts
RPC calls, failures, timeouts and restarts, and restarts crashed or hung hosts
with the host's bounded timeout and exponential backoff. Last-good pane,
control document and keybinding contributions stay cached while a plugin is
failing or reloading; only explicit tool, control or action calls lock and
speak to a plugin process, so snapshots and client render/hover/scroll paths
read cached projections without per-frame plugin RPC.

The runtime exposes bounded per-plugin KV storage rooted at the workspace
ignored state directory (`state/plugins/kv/<plugin>/<key>.json`). Plugin and
key names use 1..=64 safe ASCII identifier bytes without path traversal;
values are JSON up to 16 KiB; each plugin namespace holds at most 128 keys.
Writes use a temporary file, fsync and atomic rename with owner-only file and
directory permissions on Unix. One plugin cannot address another plugin's
namespace.

Snapshots carry `plugin_projections`: a monotonic revision bumped on plugin
load/reload/failure/recovery, control-cache changes and KV mutations, runtime
metrics, and bounded per-plugin projections (maximum 32 plugins, 64 KiB total,
512-byte diagnostic text). Two clients on different surfaces read the same
cached projection revision and shared action results; a reload or crash updates
all clients on their next snapshot without blocking input.

## Plugin commands, events and typed host effects

A version-2 plugin with the runtime `command:register` capability may
register commands alongside its tools and panes. Each command name matches
`^[a-z0-9._-]{1,64}$`, carries a non-empty title and description, declares one
or more contexts from `global`, `conversation`, `palette` and `slash`,
at least one surface from its declared UI targets, and optional `palette`,
`slash` (leading `/` plus a short safe name) and key declarations. Duplicate
command ids, duplicate keys, unknown contexts, undeclared surfaces and
malformed slash spellings are refused atomically during registration.

Subscriptions with `hook:observe` select one topic from the closed catalog
(`session.created`, `session.started`, `session.finished`,
`turn.started`, `turn.finished`, `message.appended`, `tool.called`,
`tool.completed`, `permission.requested`, `plugin.action`,
`command.invoked` and `automation.triggered`), optional equality filters on
payload fields (dotted paths) and `ordered` or `best_effort` delivery.
Unknown topics or delivery names, oversized values and duplicate subscriptions
are refused.

Command and keybinding invocations return a closed set of typed host effects:
`notify`, `apply_style`, `apply_theme`, `open_pane`, `palette_command`,
`dispatch_command`, `new_session`, `select_session`, `cancel` and the typed
goal action. Effects parse and validate atomically before any is applied;
unknown types, empty identifiers, invalid names and oversized text refuse the
whole response. `dispatch_command` re-enters a registered command on the same
surface under a bounded recursion depth; session effects delegate to the host's
normal action path.

`PluginRuntime::dispatch_event` enqueues a typed event and returns
immediately. Delivery runs off the render/input path with at most 16 in-flight
events, 16 KiB payloads, per-plugin host timeouts, cancellation between
deliveries and restart/failure isolation per subscriber. Completed dispatches
receive monotonic sequence numbers, an event cursor and ordered replay entries
(`events_since(cursor)`); pending events can be cancelled. Runtime snapshots
include bounded `plugin_commands` for the requested surface and the audit
records, which contain only kind, plugin, action and decision without command
context or event payload secrets.

The TUI, Web and GUI clients expose plugin commands in their command palette,
slash input and declared keybindings where the surface and capabilities allow.
Precedence is built-in keys, then user overrides, then plugin declarations.
Sending `{"type":"plugin_command","id":...,"context":...}` invokes the
matching command for that surface, applies the returned `plugin_effects` and
includes `plugin_command` plus the effects in the response. The bundled
`automata-ui` plugin registers `automata-ui.status` with `/status` and the
`alt+y` command key while its legacy `alt+v` action binding remains.

## Policy interceptors and extension-point governance

Version-2 plugins with the runtime `interceptor:register` capability may
register up to 16 bounded interceptors. Observation hooks continue to use the
separate `hook:observe` capability and event subscriptions; interceptors are
transform or veto points with typed inputs and mutable outputs. Each
declaration has a safe namespaced id, a point from the closed non-security
catalog and a priority in `-1000..=1000`. Unknown points, protected points,
duplicate ids, out-of-range priorities and malformed declarations are refused
atomically.

The closed interceptable points are:

| Point                    | Input                                  | Mutable output   | Failure policy |
| ------------------------ | -------------------------------------- | ---------------- | -------------- |
| `session_naming`         | `workspace`, `topic`, `template`       | `template`       | fail-open      |
| `prompt_augmentation`    | `session`, `prompt`, `mode`, `surface` | `prompt`         | fail-closed    |
| `presentation_policy`    | `style`, `theme`, `surface`            | `style`, `theme` | fail-open      |
| `plugin_command_routing` | `id`, `surface`, `context`             | `id`             | fail-closed    |

Interceptors return `allow`, `modify` with a non-empty subset of the point's
mutable output fields, or `deny` with a bounded reason. Inputs and outputs are
validated atomically (unknown fields, unsafe identifiers, oversized data and
wrong types are refused). Modified values flow to the next interceptor in
deterministic order: higher priority first, then plugin name and interceptor id
ascending. The runtime exposes the ordered registry with tie `conflict`
diagnostics for equal point/priority declarations.

A plugin timeout, crash or malformed response follows the point policy. Fail-open
points skip that interceptor and keep the current host value; fail-closed points
refuse the host action with a typed interceptor error. An explicit `deny`
always refuses the action regardless of point policy. Every decision is
recorded in the bounded runtime audit stream without input or output payloads,
and runtime metrics expose counts per decision plus p50/p95 call latency in
microseconds. Snapshots include `plugin_interceptors` and
`plugin_interceptor_metrics`.

The daemon wires the four points into explicit action paths only (session
naming, prompt submission, style/theme presentation and plugin command
routing); snapshots and render paths never call plugin processes. Security
authority is not interceptable: the protected deny list is
`permissions.decide`, `permissions.answer`, `trust.evaluate`,
`auth.verify`, `audit.enforce`, `sandbox.exec`, `policy.answer` and
`secret.access`. Attempts to call or register those points are refused before
any plugin receives a request, so permissions, trust, approvals, audit,
sandboxing and policy answers stay host decisions.

## Plugin authoring and conformance

See [plugin-authoring.md](plugin-authoring.md) for the v2 quickstart, typed
SDK helpers, conformance kit, validator CLI, examples and legacy migration
matrix.

## Custom pane escape hatch

Declarative UI documents cover ordinary plugin regions; a bespoke widget that
cannot be expressed with intrinsics uses the bounded `custom_pane` payload
returned by `ui.pane` (capability `ui:pane`). The shared schema lives in
`automata_ui::custom_pane` and is validated by every adapter before rendering;
the plugin process is never on the render path.

A custom pane declares `schema_version = 1`, a lowercase stable `id`, a
title, explicit `targets` (`tui`, `web`, `gui`), optional closed safe
`actions`, `update_rate_hz` (1..=30), `max_width` (4..=64),
`max_height` (2..=24), a non-empty `fallback`, and one render payload:

- `canvas`: bounded rows (at most 64x24 cells, exact declared height, rows
  no wider than declared width) drawn by TUI as a cell grid, Web as an escaped
  preformatted figure and GUI as monospace labels in the Plugins inspector.
- `scene`: at most 64 `text`/`rect`/`line` primitives within declared bounds,
  drawn host-side as cell/text primitives on TUI, escaped SVG on Web and egui
  shapes with AccessKit-visible text labels on GUI.
- `html` (Web target required): a self-contained static fragment of at most
  16 KiB with no scripts, event attributes, forms, frames, external URLs, CSS
  `url()` or `@import`. Web renders it in an iframe with `sandbox=""`,
  an opaque origin, `referrerpolicy="no-referrer"` and a host-owned
  Content-Security-Policy (`default-src 'none'; style-src 'unsafe-inline';
img-src data:`). Unsafe or oversized fragments fail closed to the error
  fallback and never reach the host DOM.

Each pane has `fallback` text when a surface is not targeted, HTML is opened on
a non-Web surface, or validation fails. The sample `ui-panels` pane carries an
activity bar chart as a `canvas` targetable on all three surfaces.

Pane actions use a strict bridge: the host issues a nonce, the embedded resource
may post only `{"type":"automata.pane.action","pane":id,"action":action,"nonce":nonce,"sequence":n}`,
with no extra fields and only closed non-authority actions declared by the pane.
`PaneBridge` checks frame source, origin, nonce, message size, action membership,
the closed authority deny list and update/message rate ceilings, and records audit
entries with pane id, action and stable reason only (never tokens or payloads).
Forged actions, cross-origin/source messages, nonce mismatches, oversized messages
and rate floods are refused and audited. Adapters render only declared action
buttons in host-controlled DOM/egui controls; protected authority actions
(permission answer, rename/delete session, trust, auth, policy and audit) can
never be emitted by a pane.

## Protected authority and capability transparency

Plugin document validation refuses protected authority region segments and
authority action names, spoofed authority labels (including homoglyphs and
zero/bidi formatting characters), oversized geometry props and unknown
fields. Host permission, trust, auth, approval and audit controls stay in
host-rendered UI; client adapters render a typed document error/fallback while
keeping those controls operable. Plugin runtime snapshots report version,
manifest digest, discovery scope, consent state, declared capabilities,
runtime capabilities and per-surface UI capability lists so operators see
exactly what an installed/enabled plugin can contribute.

## Durable automations

Scheduled, interval, typed-event and manual automations are schema-v1 durable
records under `.automata/state/automations/state.json` with typed triggers,
closed plugin/host-effect/prompt actions, approval gates, bounded retries,
quota and token-budget admission, deterministic catch-up, idempotent occurrence
ids and crash recovery. See [automations.md](automations.md) for the schema,
guarantees, limits, CLI and sample automations.

## REPL-MCP: MCP servers for a session

MCP declarations live in `config.toml` under `[mcp.servers.<name>]` at the
layers above. A legacy `repl-mcp.toml` (`[servers.<name>]`) is still read with
a warning only when the same layer has no canonical `[mcp]` table; the two are
never merged silently, and `automata config migrate` moves the legacy table
into `config.toml` with a backup. The legacy standalone form is:

```text
.automata/repl-mcp.toml
~/.automata/repl-mcp.toml
```

```toml
[servers.notes]
transport = "stdio"
command = "notes-mcp"
args = ["--vault", "notes"]
env = ["HOME"]                    # names only, never values
tools = ["search", "read_note"]   # optional allowlist

[servers.docs]
transport = "http"
url = "https://docs.example/mcp"
credential = "mcp.docs"           # broker key, never a token
```

Rules enforced by `automata-repl-mcp`:

- server names are kebab-case; unknown keys are refused;
- `stdio` requires `command`, allows `args` and `env`, and refuses `url` and
  `credential`;
- `http` requires `url`, allows `credential` and refuses `command`, `args` and
  `env`;
- `env` lists variable names only: `*`, values containing `=`, NUL and invalid
  names are refused, and duplicates are refused;
- `credential` is a lowercase dotted broker key (at least two segments), never a
  token; a credential over cleartext `http` is refused;
- URLs refuse userinfo and credential-looking query parameters;
- tool allowlists contain non-empty, unique, whitespace-free names.

Workspace/parent/global files merge per server name with nearest-layer wins and
the shadowed declaration recorded. A malformed higher file does not hide a
healthy lower file. Exposed tools remain `configured ∩ listed ∩ profile` once
the runtime mounts the server; the client speaks MCP protocol `2025-06-18`.
Runtime exposure is `ai.mcp.<server>.<tool>`.

## CLI

```sh
automata extensions skills  list|show <name>|validate [--root <dir>]
automata extensions tools   list|show <name>|validate [--root <dir>]
automata extensions plugins list|show <name>|validate [--root <dir>] [--surface tui|web|gui]
automata extensions mcp     list|show <name>|validate [--root <dir>]
automata extensions migrate <legacy-skill-dir> [--root <dir>]
```

Listings print the source layer, trust label, signature state and isolation
state (with warnings in `show`), and shadowed/refused entries are reported
separately. `validate` marks trust/signature/launch-policy refusals invalid.
Exit codes: `0` all read declarations parsed, `1` a declaration was
refused or `show` named nothing, `2` usage error.

`migrate` is one-way. It reads a legacy `SKILL.toml` once and writes
`.agents/skills/<name>/SKILL.md`, `.automata/tools/<name>/` (legacy `.automata/repl-tools/<name>/` fallback) when Python
tools exist, and `[servers.<name>]` in `.automata/repl-mcp.toml`. The split
runtime never reads `SKILL.toml`.

## Trust boundary

- Provider endpoints and route overrides declared in a checkout layer are trust
  artifacts (`provider:<name>@<path>` and `route:routing@<path>`); a global
  credential is never sent to an unaccepted `base_url` or routed by an
  unaccepted routing table.

- Skills are instructions: they carry no permissions. Project skills are
  untrusted prompt input until the workspace is trusted.
- REPL-Tools are Python code: trust precedes execution; requirements install
  only into a session overlay; declared filesystem/network/subprocess needs are
  checked by the runtime audit scope and session profile.
- Go plugins are executables: trust precedes spawning; capabilities gate what
  the host accepts from the registration; publisher signatures/revocation,
  operator trust pins, launch sandbox/env/limits and the plugin host timeout
  and crash isolation bound the process (see the signing and confinement
  section above).
- REPL-MCP servers are processes or network endpoints: trust and approval are
  required before starting a project/ancestor/global-declared server, and every
  call passes the MCP gate and policy.

## Legacy compatibility

`automata skills` and `crates/automata-skills` still implement the old
`SKILL.toml` format as a compatibility bridge for the existing daemon, kernel
overlay and tests. It is legacy, not the contract for new extensions. New work
uses the four crates below:

- `crates/automata-agent-skills`
- `crates/automata-repl-tools`
- `crates/automata-plugins`
- `crates/automata-repl-mcp`

See [install.md](install.md) for machine installation, bundled assets and
authoring/installing user extensions at each layer.

## Plugin targets and config narrowing

Each Go plugin `plugin.toml` declares `targets` as a non-empty unique subset of
`"tui"`, `"web"` and `"gui"`, or the `"all"` shorthand (missing defaults to all
for legacy manifests; empty/duplicate/unknown values are refused). Each client
announces its surface in the protocol `hello` handshake (`ClientInfo.surface`).
A layer's `config.toml` may narrow or disable an extension under
`[extensions.plugins.<name>]` (`enabled = false`, `targets = [...]`); the
effective set is the intersection with the manifest targets, so configuration
can never add a surface. Targets are applicability, never permission: the broker
still decides every capability through `plugin.call` and the rest of the action
vocabulary. The plugin host exposes `Catalog::for_surface(surface,
overrides)`; the stable `Catalog::for_target` remains the manifest-only filter.
`automata extensions plugins list --surface <surface>` and `plugins show` apply
the same intersection and show the effective targets and layer; `validate`
reports a config override naming a surface the manifest does not declare.

## Terminal binding, REPL-Tool reload and environment profiles

REPL-Tools are session-local typed Python functions loaded from `tool.toml` plus
a Python package and exposed under the pre-bound `automata.<namespace>.<tool>(...)`
surface with implicit caller identity and permission filtering. The retired
`tools.<namespace>` namespace is not a compatibility alias and returns a typed
`tool.removed` refusal naming the canonical replacement. JSON terminal twin names
and Python `automata.terminal.<method>` calls share journal spans, ordering,
idempotency and authorization.

REPL-Tool reload is generationed and atomic: the daemon stages a new immutable
snapshot of manifests, content hashes, signatures, prompts and generated stubs,
rejects invalid manifests/syntax/imports/contracts while keeping the previous
generation callable, and swaps only on commit. Existing Python terminals keep
running and call the new generation without restart; removed tools return
`tool.removed` with replacement hints; journal records carry the tool generation/
hash used. Package bytecode caches are invalidated so same-second same-size module
rewrites cannot serve stale code. Classic environment profiles in
`.automata/environments.toml` are staged/reloaded the same way; changes apply to
new terminals only and never mutate an existing terminal's environment. Go plugin
reload stages build/health checks, keeps the old instance on failure and drains
old calls after commit. See [hot-reload.md](hot-reload.md).

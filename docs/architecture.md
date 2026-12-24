# Architecture

Automata is a local-first, event-sourced harness split into private repositories
pinned by the umbrella. The model gets one capability surface (`repl`) and
writes Python; native capabilities are Rust behind Python namespaces.

## Dependency direction

```text
automata (umbrella: docs, coord/bench crates, gates, packaging, pin manifest)
  +-- components/base    automata-base facade + 63 headless crates + Python runtime
  +-- components/daemon  automata CLI, automatad, automata-web (WASM/web)
  |     +-- depends on base (path in umbrella, pinned git tag when private)
  +-- components/tui     TUI client + TUI-MCP
  |     +-- depends on base/client
  +-- components/gui     egui client
  |     +-- depends on base/ui + daemon web (dev)
  +-- plugins/sdk        Go plugin SDK and targets contract
  +-- plugins/*          Go plugins (goal, todo, ui-panels)
  +-- repl-tools/*       Python REPL-Tools (git, knowledge, todo, workspace)
```

`automata-base` is the headless embedding facade. It re-exports configuration,
permissions, events, sessions, agents, kernels, providers, storage, tools,
plugins, protocol and client modules, and has no dependency on UI, daemon, web,
CLI or desktop adapter crates. `automata-ui`, `automata-app` and
`automata-evals` live in the base repository for their own consumers but are not
facade dependencies; `scripts/ci/check_layers.py` and the umbrella boundary
audit enforce this.

## Embedding quickstart

```rust
use automata_base::HarnessBuilder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let harness = HarnessBuilder::new()
        .with_root(".")
        .set("git.history", "squash")
        .resolve()?;
    println!("{}", harness.config().workspace.name);
    Ok(())
}
```

`automata_base::RuntimeAssets::locate(installed_root)` resolves the Python
runtime, bundled REPL-Tools and bundled plugins from explicit configuration,
environment overrides (`AUTOMATA_PYTHON_RUNTIME`, `AUTOMATA_BUNDLED_TOOLS`,
`AUTOMATA_BUNDLED_PLUGINS`) or an installed library root, never a source
checkout layout.

## Configuration, permissions and state

- Two TOML files per layer: `config.toml` (settings) and `permissions.toml`
  (policy). Defaults are compiled into `automata-config`; generated files are
  minimal skeletons carrying `schema_version`. Legacy split TOML files are
  migrated in place with backups under `.automata/state/backups/`.
- Layers: global `~/.automata` (`AUTOMATA_HOME` overrides), existing ancestor
  `.automata` directories, active workspace `.automata`, session overrides.
  Missing ancestor layers are never created.
- Permission policies compose by intersection across layers: a narrower layer
  can only deny/ask more, never widen. Manifest needs are declarations, never
  grants. Typed actions include `tool.call`, `plugin.call`, `provider.tool`.
- Tracked under `.automata`: config, permissions, tools, plugins, skills,
  registry files and generated `.gitignore`. Runtime state (`state/`,
  `sessions/`, caches, backups, plugin builds) is ignored.

## Plugin targets and client surfaces

`plugin.toml` version 1 declares `targets = [..]` as a non-empty unique subset
of `tui`, `web`, `gui` (or `"all"`); version 2 declares a surface-independent
`[runtime]` capability list plus explicit `[ui.tui]` / `[ui.web]` /
`[ui.gui]` contribution parts, and legacy manifests normalize to the same
runtime/UI model. Clients announce their surface in the protocol `hello`
handshake (`ClientInfo.surface`). Configuration under
`[extensions.plugins.<name>]` may disable an extension or narrow its UI
targets, intersected with the manifest; targets are applicability, never
permission, and runtime ownership stays active whenever the plugin is enabled.

The daemon owns one PluginRuntime per workspace (created by automatad serve and
shared with hosted clients). It supervises plugin processes with timeouts,
restart/backoff and last-good contributions, persists namespace-isolated
plugin KV under ignored workspace state, and publishes revisioned bounded
plugin_projections in snapshots. Render/input paths read cached projections;
only explicit actions lock plugin processes. Plugins may also register typed
commands and event subscriptions: commands project to palettes, slash input
and keybindings per surface; typed host effects are validated atomically before
execution; and event delivery runs asynchronously on a bounded queue with
cancellation, ordered replay cursors and secret-free audit records. Built-in
keys and user overrides keep precedence over plugin declarations. Bounded
interceptors may transform only the closed non-security points (session naming,
prompt augmentation, presentation policy, plugin command routing) with
deterministic priority/name/id ordering and declared fail-open/fail-closed
policies; security authority points are on a protected deny list.

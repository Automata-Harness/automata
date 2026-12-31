# Automata

Automata is a local-first agent harness for a repository. One daemon owns
durable sessions, permissions, sandboxed tools and the protocol; the CLI, TUI,
Web and GUI clients share that same session and event log. It is designed for
inspectable local work: explicit trust and permission boundaries, replayable
logs, redacted support bundles and opt-in telemetry.

Public pre-1.0 target: the 13 component/umbrella repositories become public
in the coordinated ADR-0001 wave; `dev` is the default integration branch and
`main` is release-only. CI,
security workflows, rulesets, Renovate and release-plz are active. The 65
`automata-base` crates, `automata-cli`, `automata-tui` and `automata-tui-mcp`
are published to crates.io; GUI/Web/daemon crates are experimental and
unpublished. See [GOVERNANCE.md](GOVERNANCE.md) and
[ADR-0001](docs/adr/0001-public-visibility-and-publishing.md).

## Five-minute quickstart

Prerequisites and installation details live in [docs/install.md](docs/install.md).
From a checkout with the pinned toolchains installed:

```sh
./install.sh --prefix "$HOME/.local"
export PATH="$HOME/.local/bin:$PATH"
git init -q ~/project
automata init --root ~/project
automata config check --root ~/project
automata run "say hi" --provider mock --root ~/project
automata support --root ~/project --out /tmp/automata-support --json
```

The mock provider needs no credentials. The support bundle contains version,
environment names/presence, doctor findings and log paths with secret-shaped
values redacted. Continue with the screenshot-guided
[docs/tutorial.md](docs/tutorial.md); the same flow is exercised against a built
binary by scripts/docs/quickstart_smoke.sh in CI. Common issues and limits are
in [docs/troubleshooting.md](docs/troubleshooting.md) and
[docs/faq.md](docs/faq.md).

## Agent surface

The model works in daemon-owned persistent Python and program terminals. Chat
Sessions own terminals (default reserved id `main`); Python calls use the
pre-bound `automata` package and canonical `automata.<module>.<tool>(...)`.
The retired `tools.*` namespace and `rrepl` return a typed `tool.removed`
refusal. Program terminals accept direct argv only (no shell interpreters or
scripts). See docs/repl-terminals.md, docs/hot-reload.md and docs/tui.md.

## Repository map

| Mount                                       | Repository             | Contents                                                                                                                 |
| ------------------------------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `components/base`                           | `automata-base`        | Headless engine and `automata-base` facade, protocol/client, config, permissions, plugin/REPL-Tool hosts, Python runtime |
| `components/daemon`                         | `automata-daemon`      | `automata` CLI, `automatad`, `automata-web` WASM and web client/tests                                                    |
| `components/tui`                            | `automata-tui`         | TUI and TUI-MCP plus TUI tests                                                                                           |
| `components/gui`                            | `automata-gui`         | GUI desktop client and tests                                                                                             |
| `plugins/sdk`                               | `automata-plugin-sdk`  | Go plugin SDK and targets contract                                                                                       |
| `plugins/{goal,todo,ui-panels}`             | `automata-plugin-*`    | Automata UI plugins                                                                                                      |
| `repl-tools/{git,knowledge,todo,workspace}` | `automata-repl-tool-*` | Python REPL-Tools                                                                                                        |

The 13 repositories are public. The 65 `automata-base` crates plus
`automata-cli`, `automata-tui` and `automata-tui-mcp` are published to
crates.io; GUI, Web, daemon and umbrella-tooling crates remain unpublished.
No PyPI, npm, GitHub Pages or public mirror is enabled.

## Branches, commits and gates

- `dev` is the default and integration branch; `main` is release-only. Feature
  and fix PRs target `dev` and are squash-merged; release PRs target `main`
  from `dev` and use a merge commit. Direct pushes, force pushes and deletions
  are disabled; `v*` tags are protected.
- Commits and PR titles use Angular format (`type(scope): lowercase imperative
description`, no `type!:`), with a `Signed-off-by:` DCO trailer; breaking
  changes use `BREAKING CHANGE:`.
- `ci-required` is the fail-closed required check. `main` additionally requires
  `source-is-release`; review count is zero and conversation resolution and
  up-to-date branches are required.
- Local gates: `bash scripts/ci/gates.sh`; metadata/config: `bash
scripts/gates/config.sh`; integration: `bash scripts/ci/integration_gate.sh`;
  install smoke: `bash packaging/install_smoke_test.sh`.
- Gate exit codes: `0` clean, `1` violation, `2` cannot run. A missing tool is
  never green.

## Development bootstrap

```sh
git clone https://github.com/Automata-Harness/automata.git
cd automata
bash scripts/ci/checkout-submodules.sh
bash scripts/bootstrap-dev.sh
```

`.gitmodules` uses relative URLs (`../automata-*.git`) and tracks `dev` for
update tooling; CI and releases always use the pinned gitlink commits recorded
in `versions.toml`. Never run `git submodule update --remote` in CI.

## Standalone Cargo builds and local overrides

Component Cargo manifests resolve sibling Automata crates through pinned
GitHub git dependencies until the crates.io publication lands; after that they
use versioned crates.io dependencies. Relative sibling path dependencies are
not committed. A fresh clone of automata-tui, automata-daemon or automata-gui
builds with cargo check --locked without checking out sibling repositories.
Git authentication uses the developer's SSH key or credential helper; never
embed tokens in manifests or lockfiles. Release bumps update the dependency
version or git rev in the manifest and commit the regenerated Cargo.lock in
the same change.

For cross-repository local development, component repositories provide
scripts/cargo-local-override.sh. It writes an untracked .cargo/config.toml
containing a Cargo [patch] table keyed by the exact GitHub repository URLs,
backing up Cargo.lock, and updates the lockfile for local path resolution.
Disable restores the committed lockfile and removes the override. Never commit
.cargo/config.toml or sibling paths.

```sh
scripts/cargo-local-override.sh enable ../automata-base ../automata-daemon
cargo check --locked -p automata-tui
scripts/cargo-local-override.sh disable
```

scripts/ci/check_clean_clones.sh clones repositories into an isolated temp
directory and verifies locked Cargo checks with no sibling checkouts; pass
--override to exercise the local patch workflow in the same isolated layout.
Offline development uses the Cargo git/registry cache or a local vendor mirror
optionally configured in .cargo/config.toml; generated target and vendor
output stays untracked.

## Configuration

Canonical configuration is two TOML files per layer: `config.toml` and
`permissions.toml` (defaults live in the binary). Layers are `~/.automata`
(override with `AUTOMATA_HOME`), every existing ancestor `.automata`, the
active workspace `.automata`, and the session. Startup creates/migrates the
global and active layers and only migrates ancestor layers that already exist;
legacy split TOML files are migrated into the canonical pair with backups under
`.automata/state/backups/`. Tracked state is config, permissions, tools,
plugins, skills and generated `.gitignore`; runtime state lives under ignored
`.automata/state/`.

- Architecture and embedding: `docs/architecture.md`
- Terminal model and hot reload: `docs/repl-terminals.md`, `docs/hot-reload.md`
- Terminal integration findings: `docs/findings-terminal-integration.md`
- Terminal-first UI demo and review: `docs/ui-demo.md`, `docs/ui-accessibility-review.md`, `docs/launch/ui-rework-release-notes.md`
- Clients and parity: `docs/clients.md`, `docs/tui.md`, `docs/ui-regions.md`
- IDE platforms: `docs/platforms.md`
- Integrations and releases: `docs/integrations.md`, `docs/install.md`
- Permissions and extensions: `docs/permissions.md`, `docs/extensions.md`
- Signed plugin registry schema and verification: `docs/registry.md`
- Enterprise identity/RBAC model: `docs/enterprise/identity.md`
- Session search and memory model: `docs/session-search.md`
- Community, support, triage and roadmap: `SUPPORT.md`, `MAINTAINERS.md`, `ROADMAP.md`, `docs/support/`, `docs/contributing/`, `docs/community/`
- Documentation site preview and reference generation: `docs/docs-site.md`
- Runbooks: `docs/runbooks/`
- Migration and owner blockers: `docs/migration/` and
  `~/workspace/automata/MIGRATION.md`

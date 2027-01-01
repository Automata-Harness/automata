# replen

Replen is a local-first agent harness for a repository: one daemon owns durable sessions, permissions, sandboxed tools and the protocol, and the CLI, TUI, Web and GUI clients share the same session and event log.

## Status

Pre-1.0 public source. `dev` is the default integration branch and `main` is release-only. Feature and fix PRs target `dev` and are squash-merged; release PRs target `main` from `dev` with a merge commit.

The crates.io publication set is the 65 `replen-base` crates plus `replen-cli`, `replen-tui` and `replen-tui-mcp` (68 crates total). The `replen-gui`, `replen-daemon`, `replen-web` and `replen-ui-web` crates are experimental and unpublished. Go plugins and Python REPL-Tools are source-only. GitHub Actions workflows run the same gates as the local scripts.

## Migrating from the `automata` name

Before 0.1.0 the project was named `automata`. Repositories, crates, binaries,
Python modules, configuration directories and environment variables now use the
`replen` prefix with no aliases: the CLI is `replen`, the daemon is
`replend`, configuration lives under `~/.replen` and `.replen`, and
`AUTOMATA_*` variables become `REPLEN_*`. The old-to-new mapping and local
migration steps are in [docs/migration/replen-rename.md](docs/migration/replen-rename.md).

## Install and build

Prerequisites are Rust 1.100, Python 3.14 and `uv`; Go 1.22 is optional for the bundled Go plugins. Full prerequisites, prefix layout and extension setup are in [docs/install.md](docs/install.md).

From a checkout:

```sh
git clone https://github.com/replen-harness/replen.git
cd replen
bash scripts/ci/checkout-submodules.sh
bash scripts/bootstrap-dev.sh
./install.sh --prefix "$HOME/.local"
export PATH="$HOME/.local/bin:$PATH"
```

`install.sh` builds and installs `replen`, `replend`, `replen-tui`, `replen-gui`, `replen-coord` and `replen-sandbox-exec`, together with the Python runtime, bundled REPL-Tools, bundled Go plugins (when Go is available), licenses and the install manifest.

Inside any component checkout, plain `cargo run --release --bin replen*` or
`--bin replend` builds the local path crates and any required sibling checkout
binary (such as `replend`, `replen-sandbox-exec` or `replen-tui`) with the same
profile, and refreshes generated web, Go plugin and Python runtime artifacts
from sibling checkouts when their toolchains are available. Installed binaries
never auto-build; set `REPLEN_NO_AUTOBUILD=1` to disable checkout auto-build.

## Repository and package map

| Repository                                                                                 | Contents                                                                                                   | Distribution                                                              |
| ------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| `replen`                                                                                   | Umbrella docs, `install.sh`, cross-repo gates, release pins in `versions.toml` and examples                | Not published                                                             |
| `replen-base`                                                                              | 65 headless engine, protocol, configuration, permissions, plugin/REPL-Tool host crates and CPython runtime | All 65 crates on crates.io                                                |
| `replen-daemon`                                                                            | `replen` CLI, `replend`, `replen-web` WASM and web client/tests                                            | `replen-cli` on crates.io; daemon/web crates unpublished and experimental |
| `replen-tui`                                                                               | TUI client and `replen-tui-mcp`                                                                            | Both crates on crates.io                                                  |
| `replen-gui`                                                                               | Pure-Rust egui desktop client                                                                              | Source-only, experimental                                                 |
| `replen-plugin-sdk`, `replen-plugin-goal`, `replen-plugin-todo`, `replen-plugin-ui-panels` | Go plugin SDK and UI plugins                                                                               | Source-only                                                               |
| `replen-tool-git`, `replen-tool-knowledge`, `replen-tool-todo`, `replen-tool-workspace`    | Python REPL-Tools                                                                                          | Source-only                                                               |

## Quickstart

```sh
git init -q ~/project
replen init --root ~/project
replen config check --root ~/project
replen run "say hi" --provider mock --root ~/project
```

The mock provider needs no credentials. Continue with the screenshot-guided [docs/tutorial.md](docs/tutorial.md); common issues and limits are in [docs/troubleshooting.md](docs/troubleshooting.md) and [docs/faq.md](docs/faq.md).

## Documentation

- Getting started: [docs/install.md](docs/install.md), [docs/tutorial.md](docs/tutorial.md), [docs/configuration.md](docs/configuration.md)
- Architecture and runtime: [docs/architecture.md](docs/architecture.md), [docs/permissions.md](docs/permissions.md), [docs/repl-terminals.md](docs/repl-terminals.md), [docs/hot-reload.md](docs/hot-reload.md), [docs/tui.md](docs/tui.md)
- Extensions and clients: [docs/extensions.md](docs/extensions.md), [docs/plugin-authoring.md](docs/plugin-authoring.md), [docs/clients.md](docs/clients.md), [docs/protocol.md](docs/protocol.md), [docs/automations.md](docs/automations.md)
- Security and operations: [docs/security.md](docs/security.md), [docs/registry.md](docs/registry.md), [docs/integrations.md](docs/integrations.md)
- Community: [GOVERNANCE.md](GOVERNANCE.md), [SUPPORT.md](SUPPORT.md), [MAINTAINERS.md](MAINTAINERS.md), [ROADMAP.md](ROADMAP.md), [docs/contributing/README.md](docs/contributing/README.md)

## Contributing

Use Angular commit messages (`type(scope): lowercase imperative description`) with a DCO `Signed-off-by:` trailer (`git commit -s`), and open PRs against `dev`. See [CONTRIBUTING.md](CONTRIBUTING.md), [GOVERNANCE.md](GOVERNANCE.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [docs/contributing/README.md](docs/contributing/README.md).

Install the commit hook with `bash scripts/install-hooks.sh`. Run the local gates before review: `bash scripts/ci/gates.sh`, `bash scripts/gates/config.sh`, `bash scripts/ci/integration_gate.sh` and `bash packaging/install_smoke_test.sh`. Gate exit codes are 0 clean, 1 violation and 2 cannot-run; a missing tool is never green.

## Security

Follow [SECURITY.md](SECURITY.md) to report vulnerabilities; do not open a public issue for an exploitable defect.

## License

Licensed under MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

# automata

Automata is a local-first agent harness for a repository: one daemon owns durable sessions, permissions, sandboxed tools and the protocol, and the CLI, TUI, Web and GUI clients share the same session and event log.

## Status

Pre-1.0 public source. `dev` is the default integration branch and `main` is release-only. Feature and fix PRs target `dev` and are squash-merged; release PRs target `main` from `dev` with a merge commit.

The crates.io publication set is the 65 `automata-base` crates plus `automata-cli`, `automata-tui` and `automata-tui-mcp` (68 crates total). The `automata-gui`, `automata-daemon`, `automata-web` and `automata-ui-web` crates are experimental and unpublished. Go plugins and Python REPL-Tools are source-only. GitHub Actions workflows are currently disabled; run the local gates.

## Install and build

Prerequisites are Rust 1.100, Python 3.14 and `uv`; Go 1.22 is optional for the bundled Go plugins. Full prerequisites, prefix layout and extension setup are in [docs/install.md](docs/install.md).

From a checkout:

```sh
git clone https://github.com/Automata-Harness/automata.git
cd automata
bash scripts/ci/checkout-submodules.sh
bash scripts/bootstrap-dev.sh
./install.sh --prefix "$HOME/.local"
export PATH="$HOME/.local/bin:$PATH"
```

`install.sh` builds and installs `automata`, `automatad`, `automata-tui`, `automata-gui`, `automata-coord` and `automata-sandbox-exec`, together with the Python runtime, bundled REPL-Tools, bundled Go plugins (when Go is available), licenses and the install manifest.

## Repository and package map

| Repository                                                                                                          | Contents                                                                                                   | Distribution                                                                |
| ------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `automata`                                                                                                          | Umbrella docs, `install.sh`, cross-repo gates, release pins in `versions.toml` and examples                | Not published                                                               |
| `automata-base`                                                                                                     | 65 headless engine, protocol, configuration, permissions, plugin/REPL-Tool host crates and CPython runtime | All 65 crates on crates.io                                                  |
| `automata-daemon`                                                                                                   | `automata` CLI, `automatad`, `automata-web` WASM and web client/tests                                      | `automata-cli` on crates.io; daemon/web crates unpublished and experimental |
| `automata-tui`                                                                                                      | TUI client and `automata-tui-mcp`                                                                          | Both crates on crates.io                                                    |
| `automata-gui`                                                                                                      | Pure-Rust egui desktop client                                                                              | Source-only, experimental                                                   |
| `automata-plugin-sdk`, `automata-plugin-goal`, `automata-plugin-todo`, `automata-plugin-ui-panels`                  | Go plugin SDK and UI plugins                                                                               | Source-only                                                                 |
| `automata-repl-tool-git`, `automata-repl-tool-knowledge`, `automata-repl-tool-todo`, `automata-repl-tool-workspace` | Python REPL-Tools                                                                                          | Source-only                                                                 |

## Quickstart

```sh
git init -q ~/project
automata init --root ~/project
automata config check --root ~/project
automata run "say hi" --provider mock --root ~/project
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

Install the commit hook with `bash scripts/install-hooks.sh`. Run the local gates before review: `bash scripts/ci/gates.sh`, `bash scripts/gates/config.sh`, `bash scripts/ci/integration_gate.sh` and `bash packaging/install_smoke_test.sh`. Gate exit codes are 0 clean, 1 violation and 2 cannot-run; a missing tool is never green. GitHub Actions workflows are currently disabled.

## Security

Follow [SECURITY.md](SECURITY.md) to report vulnerabilities; do not open a public issue for an exploitable defect.

## License

Licensed under MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

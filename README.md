# automata (umbrella, private)

Private umbrella superproject for Automata. It owns documentation, prompts,
examples, cross-component integration checks, release pin manifests, packaging
and `install.sh`; component source lives in pinned git submodules and is never
duplicated here.

## Repository map

| Mount                                       | Private repository     | Contents                                                                                                                 |
| ------------------------------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `components/base`                           | `automata-base`        | Headless engine and `automata-base` facade, protocol/client, config, permissions, plugin/REPL-Tool hosts, Python runtime |
| `components/daemon`                         | `automata-daemon`      | `automata` CLI, `automatad`, `automata-web` WASM and web client/tests                                                    |
| `components/tui`                            | `automata-tui`         | TUI and TUI-MCP plus TUI tests                                                                                           |
| `components/gui`                            | `automata-gui`         | GUI desktop client and tests                                                                                             |
| `plugins/sdk`                               | `automata-plugin-sdk`  | Go plugin SDK and targets contract                                                                                       |
| `plugins/{goal,todo,ui-panels}`             | `automata-plugin-*`    | Go UI plugins                                                                                                            |
| `repl-tools/{git,knowledge,todo,workspace}` | `automata-repl-tool-*` | Python REPL-Tools                                                                                                        |

All repositories stay **private**. No crates.io, PyPI, npm, GitHub Pages or
public release uploads are enabled; package checks are dry-run only.

## Branches, commits and gates

- Pre-production: `main` is the active/default branch with direct pushes and
  one squashed root commit `chore: init v0.1` per repository; production
  branch protection and release gating activate later.
- Commits and PR titles use Angular format (`type(scope): lowercase imperative
description`, no `type!:`), with a `Signed-off-by:` DCO trailer; breaking
  changes use `BREAKING CHANGE:`.
- Production readiness activates the fail-closed aggregate required check
  `ci-required` and branch rulesets; local gates remain available now.
- Local gates: `bash scripts/ci/gates.sh`; metadata/config: `bash
scripts/gates/config.sh`; integration: `bash scripts/ci/integration_gate.sh`;
  install smoke: `bash packaging/install_smoke_test.sh`.
- Gate exit codes: `0` clean, `1` violation, `2` cannot run. A missing tool is
  never green.

## Development bootstrap

```sh
git clone git@github.com:Automata-Harness/automata.git
cd automata
AUTOMATA_SUBMODULE_TOKEN=<read-only-token> bash scripts/ci/checkout-submodules.sh
bash scripts/bootstrap-dev.sh
```

`.gitmodules` uses relative URLs (`../automata-*.git`) and tracks `dev` for
update tooling; CI and releases always use the pinned gitlink commits recorded
in `versions.toml`. Never run `git submodule update --remote` in CI.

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
- Permissions and extensions: `docs/permissions.md`, `docs/extensions.md`
- Runbooks: `docs/runbooks/`
- Migration and owner blockers: `docs/migration/` and
  `~/workspace/automata/MIGRATION.md`

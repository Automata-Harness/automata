# Repository list

GitHub organization: **Automata-Harness** (Free plan, owner `flouffy0`).
The 13 component/umbrella repositories are public after the coordinated
ADR-0001 flip; `automata-staging` remains private. Module paths, repository
links and CODEOWNERS use
`github.com/Automata-Harness/...` and `@Automata-Harness/owners`.

Target branch model: `dev` is the default integration branch; `main` is
release-only. The table records the target state; `dev` is created and set as
default in C2.1.

| Local path                     | Repo                           | Visibility | Default branch | Purpose                                                                                                              | Required check                    |
| ------------------------------ | ------------------------------ | ---------- | -------------- | -------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| `automata`                     | `automata`                     | public     | `dev`          | Umbrella: docs, migration, prompts, examples, fixtures, packaging, install.sh, cross gates, pin manifest, submodules | `ci-required`                     |
| `automata-base`                | `automata-base`                | public     | `dev`          | Headless engine, `automata-base` facade, config/migrations/permissions/plugin host/REPL-Tool host, Python runtime    | `ci-required`                     |
| `automata-daemon`              | `automata-daemon`              | public     | `dev`          | daemon, CLI, web backend, WASM web frontend, web tests                                                               | `ci-required`                     |
| `automata-tui`                 | `automata-tui`                 | public     | `dev`          | TUI + TUI-MCP + TUI tests                                                                                            | `ci-required`                     |
| `automata-gui`                 | `automata-gui`                 | public     | `dev`          | GUI client + GUI tests                                                                                               | `ci-required`                     |
| `automata-plugin-sdk`          | `automata-plugin-sdk`          | public     | `dev`          | Go plugin SDK/manifest/targets contract                                                                              | `ci-required`                     |
| `automata-plugin-goal`         | `automata-plugin-goal`         | public     | `dev`          | Go plugin goal                                                                                                       | `ci-required`                     |
| `automata-plugin-todo`         | `automata-plugin-todo`         | public     | `dev`          | Go plugin todo                                                                                                       | `ci-required`                     |
| `automata-plugin-ui-panels`    | `automata-plugin-ui-panels`    | public     | `dev`          | Go plugin ui-panels + design                                                                                         | `ci-required`                     |
| `automata-repl-tool-git`       | `automata-repl-tool-git`       | public     | `dev`          | REPL-Tool git                                                                                                        | `ci-required`                     |
| `automata-repl-tool-knowledge` | `automata-repl-tool-knowledge` | public     | `dev`          | REPL-Tool knowledge                                                                                                  | `ci-required`                     |
| `automata-repl-tool-todo`      | `automata-repl-tool-todo`      | public     | `dev`          | REPL-Tool todo                                                                                                       | `ci-required`                     |
| `automata-repl-tool-workspace` | `automata-repl-tool-workspace` | public     | `dev`          | REPL-Tool workspace                                                                                                  | `ci-required`                     |
| `automata-staging`             | `automata-staging`             | private    | `dev`          | Private policy and release-flow validation repository                                                                | `main-policy` checks              |

Each repository carries MIT OR Apache-2.0 licence files, governance/community
docs, CODEOWNERS (`@Automata-Harness/owners`), issue/PR templates,
labels/labeler, Renovate, release-plz, security scan workflow and repo-local
hooks. `main` additionally requires `source-is-release`; review count is zero;
`dev` is linear and `main` allows the release merge commit. Public repositories
get rulesets, secret scanning, CodeQL, dependency review and Scorecard on the
Free plan. See `docs/adr/0001-public-visibility-and-publishing.md` and
`docs/runbooks/production-activation.md`.
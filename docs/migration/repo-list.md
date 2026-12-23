# Repository list (all private)

GitHub organization: **Automata-Harness** (Free plan, owner `flouffy0`).
All 13 planned repositories plus the private `automata-staging` repository live
under this organization. Module paths, repository links and CODEOWNERS use
`github.com/Automata-Harness/...` and `@Automata-Harness/owners`.

| Local path                     | Repo                           | Visibility | Default branch | Purpose                                                                                                              | Required check     |
| ------------------------------ | ------------------------------ | ---------- | -------------- | -------------------------------------------------------------------------------------------------------------------- | ------------------ |
| `automata`                     | `automata`                     | private    | `dev`          | Umbrella: docs, migration, prompts, examples, fixtures, packaging, install.sh, cross gates, pin manifest, submodules | `ci-required`      |
| `automata-base`                | `automata-base`                | private    | `dev`          | Headless engine, `automata-base` facade, config/migrations/permissions/plugin host/REPL-Tool host, Python runtime    | `ci-required`      |
| `automata-daemon`              | `automata-daemon`              | private    | `dev`          | daemon, CLI, web backend, WASM web frontend, web tests                                                               | `ci-required`      |
| `automata-tui`                 | `automata-tui`                 | private    | `dev`          | TUI + TUI-MCP + TUI tests                                                                                            | `ci-required`      |
| `automata-gui`                 | `automata-gui`                 | private    | `dev`          | GUI client + GUI tests                                                                                               | `ci-required`      |
| `automata-plugin-sdk`          | `automata-plugin-sdk`          | private    | `dev`          | Go plugin SDK/manifest/targets contract                                                                              | `ci-required`      |
| `automata-plugin-goal`         | `automata-plugin-goal`         | private    | `dev`          | Go plugin goal                                                                                                       | `ci-required`      |
| `automata-plugin-todo`         | `automata-plugin-todo`         | private    | `dev`          | Go plugin todo                                                                                                       | `ci-required`      |
| `automata-plugin-ui-panels`    | `automata-plugin-ui-panels`    | private    | `dev`          | Go plugin ui-panels + design                                                                                         | `ci-required`      |
| `automata-repl-tool-git`       | `automata-repl-tool-git`       | private    | `dev`          | REPL-Tool git                                                                                                        | `ci-required`      |
| `automata-repl-tool-knowledge` | `automata-repl-tool-knowledge` | private    | `dev`          | REPL-Tool knowledge                                                                                                  | `ci-required`      |
| `automata-repl-tool-todo`      | `automata-repl-tool-todo`      | private    | `dev`          | REPL-Tool todo                                                                                                       | `ci-required`      |
| `automata-repl-tool-workspace` | `automata-repl-tool-workspace` | private    | `dev`          | REPL-Tool workspace                                                                                                  | `ci-required`      |
| `automata-staging`             | `automata-staging`             | private    | `dev`          | Private policy and release-flow validation repository                                                                | main-policy checks |

Each repository carries MIT OR Apache-2.0 licence files, governance/community
docs, CODEOWNERS (`@Automata-Harness/owners`), issue/PR templates,
labels/labeler, Renovate, release-plz (private dry-run), security scan workflow,
main-policy workflow and repo-local hooks. Every `dev` branch starts as the
default branch and `main` is release-only. Ruleset and branch-protection APIs
require GitHub Team on private repositories; the capability matrix and active
fallbacks are in `docs/migration/github-capability-matrix.md`.

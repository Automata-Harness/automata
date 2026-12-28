# Component dependency graph

Generated from frozen snapshot manifests.

## Internal crate edges

- `automata-addons` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-agent` (automata-base): `automata-budget`, `automata-context`, `automata-core`, `automata-errors`, `automata-provider`, `automata-secrets`
- `automata-agent-skills` (automata-base): `automata-core`, `automata-testkit`
- `automata-app` (automata-base): `automata-core`, `automata-proto`, `automata-testkit`
- `automata-bench` (automata): `automata-budget`, `automata-core`, `automata-events`, `automata-store`, `automata-telemetry`, `automata-testkit`
- `automata-bridge` (automata-base): `automata-core`, `automata-embed`, `automata-errors`, `automata-graph`, `automata-kernel`, `automata-knowledge`, `automata-labels`, `automata-research`, `automata-testkit`
- `automata-budget` (automata-base): `automata-core`, `automata-errors`
- `automata-canvas` (automata-base): `automata-core`, `automata-graph`
- `automata-cli` (automata-daemon): `automata-addons`, `automata-agent`, `automata-agent-skills`, `automata-bridge`, `automata-budget`, `automata-canvas`, `automata-client`, `automata-config`, `automata-core`, `automata-coverage`, `automata-errors`, `automata-evals`, `automata-events`, `automata-events`, `automata-graph`, `automata-index`, `automata-kernel`, `automata-knowledge`, `automata-labels`, `automata-lsp`, `automata-mcp`, `automata-net`, `automata-permissions`, `automata-plan`, `automata-plugins`, `automata-provider`, `automata-repl-mcp`, `automata-repl-tools`, `automata-routing`, `automata-sandbox`, `automata-secrets`, `automata-session`, `automata-skills`, `automata-store`, `automata-store`, `automata-telemetry`, `automata-testkit`, `automata-tools`, `automata-ui`, `automata-vault`, `automata-vault-tools`, `automata-workflow-host`, `automata-workspace`
- `automata-client` (automata-base): `automata-config`, `automata-core`, `automata-proto`, `automata-testkit`
- `automata-config` (automata-base): `automata-core`, `automata-errors`, `automata-permissions`, `automata-testkit`
- `automata-context` (automata-base): `automata-core`, `automata-errors`, `automata-provider`
- `automata-coord` (automata): `automata-core`, `automata-errors`, `automata-graph`, `automata-plan`, `automata-scheduler`, `automata-testkit`
- `automata-coverage` (automata-base): `automata-core`, `automata-errors`, `automata-graph`, `automata-plan`, `automata-testkit`, `automata-vault`
- `automata-daemon` (automata-daemon): `automata-agent`, `automata-app`, `automata-bridge`, `automata-budget`, `automata-cli`, `automata-config`, `automata-context`, `automata-core`, `automata-errors`, `automata-events`, `automata-events`, `automata-graph`, `automata-kernel`, `automata-knowledge`, `automata-lsp`, `automata-mcp`, `automata-net`, `automata-orchestrator`, `automata-permissions`, `automata-plan`, `automata-proto`, `automata-provider`, `automata-questions`, `automata-repl-mcp`, `automata-repl-tools`, `automata-roles`, `automata-sandbox`, `automata-secrets`, `automata-skills`, `automata-store`, `automata-testkit`, `automata-tools`, `automata-vault`, `automata-vault-tools`, `automata-web`, `automata-workflow-host`
- `automata-decide` (automata-base): `automata-core`, `automata-errors`, `automata-policy`
- `automata-delegates` (automata-base): `automata-core`, `automata-errors`, `automata-kernel`, `automata-permissions`, `automata-roles`, `automata-testkit`
- `automata-docs` (automata-base): `automata-graph`, `automata-net`, `automata-scip`, `automata-testkit`
- `automata-embed` (automata-base): `automata-core`, `automata-errors`
- `automata-errors` (automata-base): `automata-core`, `automata-testkit`
- `automata-evals` (automata-base): `automata-agent`, `automata-budget`, `automata-core`, `automata-errors`, `automata-provider`, `automata-testkit`
- `automata-events` (automata-base): `automata-core`
- `automata-extract` (automata-base): `automata-core`, `automata-errors`, `automata-graph`, `automata-scip`, `automata-testkit`
- `automata-git` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-graph` (automata-base): `automata-core`, `automata-errors`, `automata-plan`, `automata-testkit`
- `automata-gui` (automata-gui): `automata-ui`, `automata-web`
- `automata-index` (automata-base): `automata-core`, `automata-errors`, `automata-extract`, `automata-graph`, `automata-testkit`, `automata-workspace`
- `automata-instructions` (automata-base): `automata-core`, `automata-errors`
- `automata-kernel` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-knowledge` (automata-base): `automata-bridge`, `automata-core`, `automata-errors`, `automata-extract`, `automata-graph`, `automata-kernel`, `automata-labels`, `automata-permissions`, `automata-testkit`, `automata-vault`
- `automata-labels` (automata-base): `automata-core`, `automata-embed`, `automata-errors`, `automata-graph`
- `automata-lsp` (automata-base): `automata-bridge`, `automata-config`, `automata-core`, `automata-errors`, `automata-kernel`, `automata-testkit`
- `automata-mcp` (automata-base): `automata-core`, `automata-errors`, `automata-net`, `automata-permissions`, `automata-sandbox`, `automata-secrets`, `automata-testkit`
- `automata-merge` (automata-base): `automata-core`, `automata-errors`, `automata-git`, `automata-testkit`
- `automata-net` (automata-base): `automata-core`, `automata-errors`, `automata-permissions`, `automata-secrets`, `automata-testkit`
- `automata-orchestrator` (automata-base): `automata-core`, `automata-decide`, `automata-errors`, `automata-plan`
- `automata-permissions` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-plan` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-plugins` (automata-base): `automata-core`, `automata-testkit`
- `automata-policy` (automata-base): `automata-core`
- `automata-proto` (automata-base): `automata-core`, `automata-errors`
- `automata-provider` (automata-base): `automata-core`, `automata-errors`, `automata-net`, `automata-testkit`
- `automata-questions` (automata-base): `automata-core`, `automata-errors`, `automata-roles`, `automata-testkit`
- `automata-repl-mcp` (automata-base): `automata-core`, `automata-testkit`
- `automata-repl-tools` (automata-base): `automata-core`, `automata-testkit`
- `automata-research` (automata-base): `automata-bridge`, `automata-core`, `automata-kernel`, `automata-net`, `automata-permissions`, `automata-testkit`
- `automata-resolve` (automata-base): `automata-core`, `automata-errors`, `automata-graph`
- `automata-roles` (automata-base): `automata-core`, `automata-errors`
- `automata-routing` (automata-base): `automata-budget`, `automata-config`, `automata-core`, `automata-errors`, `automata-provider`
- `automata-sandbox` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-sandbox-exec` (automata-base): `automata-sandbox`, `automata-testkit`
- `automata-scheduler` (automata-base): `automata-budget`, `automata-core`, `automata-graph`, `automata-plan`
- `automata-scip` (automata-base): `automata-core`, `automata-errors`, `automata-extract`, `automata-graph`, `automata-testkit`
- `automata-secrets` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-session` (automata-base): `automata-core`, `automata-events`, `automata-store`
- `automata-shell` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`
- `automata-skills` (automata-base): `automata-core`, `automata-errors`, `automata-events`, `automata-testkit`
- `automata-store` (automata-base): `automata-core`, `automata-errors`, `automata-events`, `automata-testkit`
- `automata-telemetry` (automata-base): `automata-core`, `automata-events`
- `automata-testkit` (automata-base): `automata-config`, `automata-core`
- `automata-tools` (automata-base): `automata-bridge`, `automata-core`, `automata-errors`, `automata-extract`, `automata-kernel`, `automata-lsp`, `automata-mcp`, `automata-net`, `automata-permissions`, `automata-secrets`, `automata-shell`, `automata-testkit`, `automata-workspace`
- `automata-tui` (automata-tui): `automata-ui`, `automata-web`
- `automata-tui-mcp` (automata-tui): `automata-mcp`
- `automata-ui-web` (automata-daemon): `automata-ui`
- `automata-vault` (automata-base): `automata-core`, `automata-errors`, `automata-graph`, `automata-labels`, `automata-permissions`, `automata-testkit`
- `automata-vault-tools` (automata-base): `automata-bridge`, `automata-kernel`, `automata-permissions`, `automata-testkit`, `automata-vault`
- `automata-wasm` (automata-base): `automata-addons`, `automata-core`, `automata-errors`, `automata-testkit`
- `automata-web` (automata-daemon): `automata-core`, `automata-plugins`, `automata-proto`, `automata-provider`, `automata-secrets`, `automata-testkit`, `automata-ui`
- `automata-workflow-host` (automata-base): `automata-agent`, `automata-budget`, `automata-config`, `automata-core`, `automata-kernel`, `automata-orchestrator`, `automata-plan`, `automata-proto`, `automata-provider`, `automata-questions`, `automata-roles`, `automata-testkit`
- `automata-workspace` (automata-base): `automata-core`, `automata-errors`, `automata-testkit`

## Repo-level edges

- `automata` -> `automata-base`
- `automata-daemon` -> `automata-base`
- `automata-gui` -> `automata-base`, `automata-daemon`
- `automata-tui` -> `automata-base`, `automata-daemon`

Base has no cross-component dependency edges.

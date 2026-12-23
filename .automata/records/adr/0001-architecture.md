---
id: ADR-0001
title: Headless event-sourced daemon, clients, one repl tool, supervised CPython
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0001: Headless event-sourced daemon, clients, one repl tool, supervised CPython

## Context

Every agent harness in the field is a program the user sits inside: the loop,
the UI and the capability surface are one process. That shape forces three
costs. The UI cannot be replaced without forking. A crash in model-run code
takes the session with it. And each capability added to the request grows the
tool schema the model pays for on every turn.

The design session had a fourth constraint: state must be auditable and
replayable, which means state cannot live in the process that serves the UI.

## Decision

1. **One daemon per workspace.** `aih-daemon` owns sessions, agent runs, the
   plan and policy, the budget, the audit log and event log, the code and
   knowledge graph, the vault, coverage, skills, addons and MCP connections.
2. **The daemon is headless.** The TUI, the CLI, an editor over ACP, an MCP
   client and a future web or desktop client are all clients of the same
   protocol. None of them owns state.
3. **One model-facing capability tool: `repl`.** The model writes Python into a
   persistent kernel. Native capabilities are Python namespaces backed by Rust
   (`ai.fs`, `ai.search`, `ai.knowledge`, ...). The request carries one tool
   schema; the catalog of capabilities is documented on demand.
4. **The kernel is a supervised CPython subprocess**, not an embedded
   interpreter. The daemon spawns it, confines it with a landlock ruleset,
   snapshots and restores it, and kills and restarts it without losing the
   session.
5. **State is an event log.** Every mutation is an event; projections are
   derived; replay reconstructs state from the log alone.

## Consequences

- The daemon and the kernel have a process boundary, so every capability call
  costs a typed RPC hop. Accepted: the hop is what makes crash isolation,
  snapshotting and confinement possible at all.
- Supervision is real work: restart policy, snapshot and restore, orphan
  reaping, and a kernel protocol that must stay backward compatible with
  snapshots. `R2.1` and `R2.2` exist for that.
- Multiple clients come nearly free, and a client cannot corrupt state.
- The one-schema choice moves cost from the prompt to the documentation of
  namespaces, which is only paid when the model reads it.

## Alternatives considered

- **Embedded CPython through PyO3.** Rejected. The GIL contends with the async
  runtime, the build matrix grows a Python toolchain, a segfault in user code
  takes the daemon with it, and confinement becomes in-process, which is not a
  boundary.
- **One tool per capability.** Rejected. It is the shape we are trying to
  leave: 20-40 tool schemas per request, 5k-15k tokens of schema before any
  work happens, and a capability catalog that cannot grow.
- **Library only, no daemon.** Rejected. It makes every client an owner of
  state and makes replay a per-client concern.
- **An HTTP server instead of a local socket.** Rejected for v1. The daemon is
  loopback and single-owner (SPEC section 1, non-goals); a socket keeps the
  authentication surface at zero.

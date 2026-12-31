---
id: ADR-0003
title: Six customization layers, and permission is intersected never unioned
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0003: Six customization layers, and permission is intersected never unioned

## Context

"100% customizable" is usually a claim about one extension point: a plugin
API, or a config file, or a skill format. Each of those claims is cheap to make
and expensive to keep, because a single extension point at one privilege level
forces the most powerful extension to define the least powerful one. A plugin
that can do anything makes a theme plugin as dangerous as the plugin that
cannot be trusted.

The harness needs four different kinds of change: tune behaviour (config),
change the look (declarative UI), add instructions and tools (skills), add
code (addons), and replace the whole frontend (clients) - plus compile-time
replacement of a backend.

## Decision

There are exactly six layers. Each declares its artifact, what it may change,
what it may not, and how it fails. A seventh layer is a plan amendment.

| Layer            | Artifact                               | May change                                                                                        | May not change                        | Failure mode                            |
| ---------------- | -------------------------------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------- | --------------------------------------- |
| 1 Config         | TOML under `.ai/` and `~/.config/aih/` | models, routing, budgets, gates, permissions, coverage policy, tool backends, git policy, keymaps | safety invariants                     | an unknown key is an error              |
| 2 Declarative UI | theme, layout or keymap addon          | panes, colours, bindings, density                                                                 | the state model                       | falls back to the default layout        |
| 3 Skills         | `SKILL.toml`                           | instructions, Python tools, MCP servers, permissions, activation                                  | capabilities beyond the calling agent | skill is not installed; typed notice    |
| 4 Addons         | WASM component plus `addon.toml`       | tools, slash commands, render hooks, event reactions                                              | ambient filesystem, network, secrets  | component refused and logged            |
| 5 Clients        | any process speaking the protocol      | the whole UI, alternate frontends                                                                 | daemon state                          | client disconnects; state is unaffected |
| 6 Crates         | compile time                           | a backend implementation                                                                          | the protocol                          | build-time only                         |

Four rules make the table enforceable rather than aspirational:

1. **A higher layer cannot widen a lower layer's permission.** Addons and
   skills intersect with the calling agent's profile; they never add to it.
   Permission is a meet, not a join: the effective decision is the most
   restrictive of every applicable scope.
2. **Every layer is versioned and hashed**, and a load manifest records what is
   active in a session.
3. **No layer fetches code at runtime.** Vendored and pinned only. This is what
   makes layers 3, 4 and 6 reviewable.
4. **Config is data.** `aih config explain <key>` prints the effective value and
   the layer that set it, so "why is this on" is a lookup and not an
   investigation.

## Consequences

- Layer 4 needs a real WASM component host with declared capabilities (`X7.3`),
  not a scripting escape hatch. That is more work than a plugin API and it is
  the only version that keeps rule 1 true.
- The load manifest and the hashes are extra state that must be recorded in the
  event log, so a session can be replayed against the same layer set.
- `config explain` is not a convenience; it is the mechanism that keeps a
  six-layer precedence order debuggable, so it is part of the layer contract.

## Alternatives considered

- **A single plugin API at full privilege** (the common shape). Rejected: it
  collapses five layers into one privilege level and makes a theme able to
  exfiltrate secrets.
- **Fork the daemon per customization.** Rejected: the fork stops tracking
  upstream, which is the opposite of the goal.
- **Fetch addons and skills from a registry at load time.** Rejected by rule 3:
  a runtime fetch is an unaudited code path, and it is unreviewable.
- **Let a skill declare permissions on behalf of the user.** Rejected: a skill
  may declare what it needs; only the profile and the broker decide what it
  gets.

---
id: ADR-0005
title: Four item states, derived readiness, and why ready is not a state
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0005: Four item states, derived readiness, and why ready is not a state

## Context

A work item is tracked by a script and by humans at the same time. Boards
routinely grow a `ready` state, a `blocked` state and a `failed` state, because
each one is a convenient place to write down an answer. Each is a cache, and
each goes stale the moment the thing it summarised changes: a dependency
closes, a finding is fixed, a budget is topped up. The board then reports a
truth nobody can act on, and the two ways to fix it are both bad - recompute
(which means the state was never the truth) or trust it (which means shipping
work whose premise moved).

## Decision

1. **Exactly four states:** `open`, `in-progress`, `in-review`, `closed`. A
   fifth state is a plan amendment.
2. **Readiness is derived, every time it is asked for, never stored.** An item
   is ready when every dependency is closed with outcome `done`, its scope is
   disjoint from everything running, and budget is available.
3. **Everything else is a field, not a state:** `blocked_by` (why an open item
   cannot be dispatched), `verdict` (`pass`, or absent), `outcome` (`done`,
   `cancelled`, `superseded`), `commit` (the frozen sha), `worktree` (the lane
   held), `findings` (what a failing review asked for).
4. **A failing verdict is not stored as a verdict.** It returns the item to
   `in-progress` with a finding attached, so the item cannot be in a state that
   says "reviewed and rejected" while nobody is working on it.
5. **Field and state must stay coherent**, and `validate` enforces it: an
   `outcome` outside `closed`, a `verdict` outside `in-review`, an `in-review`
   item without a commit, an `in-progress` item without a worktree, and an
   `open` item still naming a worktree are each a transition bug made visible.
6. **A cancelled or superseded dependency blocks its dependents** and says the
   plan must be amended. Silently unblocking them would ship work whose premise
   was withdrawn.

## Consequences

- The board recomputes on every query, which is cheap (98 items) and is the
  whole point: there is one source of truth, the dependency graph plus the
  fields.
- `validate` carries real weight. It is not a linter over formatting; it is the
  check that catches a hand-edited field before it misleads a wave.
- A human who wants to say "this is blocked" writes `blocked_by`, not a state.
  That is a longer sentence and a more useful one.
- The four-state graph is small enough to draw, which is why `INDEX.md` can
  print every transition and every refusal in one block.

## Alternatives considered

- **`ready` as a state.** Rejected, and this is the decision the record exists
  for. Readiness is a pure function of the dependency graph; storing it makes
  the board a cache of a graph it already has, and a stale cache here dispatches
  work that cannot be reviewed. It also invites the follow-on bug: `ready` is
  set on dispatch but not unset when a dependency reopens.
- **`blocked` as a state.** Rejected: a blocked item is still open, and the
  reason is data. A state named `blocked` forces a second field to say why, at
  which point the state carried nothing.
- **`failed` as a state.** Rejected: a fail is a finding, and a finding returns
  the item to work. A terminal `failed` state makes rework look like a new item
  and loses the history of what was asked for.
- **Readiness stored as a snapshot in the board file, refreshed by the
  coordinator.** Rejected: it is the same cache with an extra step, and it
  makes a correct answer depend on someone having run the refresh.

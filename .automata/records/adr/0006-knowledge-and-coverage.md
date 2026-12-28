---
id: ADR-0006
title: The vault is the source of truth, the index is disposable, coverage is a compiler
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0006: The vault is the source of truth, the index is disposable, coverage is a compiler

## Context

Documentation drifts because nothing tells you it drifted. The usual answers
are a prompt ("review the docs"), a timestamp ("this was edited in March"), or a
generated site. None of them answers the question that matters: which prose
claims to describe code that has since changed. A timestamp is wrong on a
refactor that does not touch the claim and wrong again on a claim that was
never true.

There is a second, quieter problem: any tool that writes its own status back
into the note makes the note a merge conflict and makes the git history of the
prose untrustworthy.

## Decision

1. **The vault is Markdown in git and it is the source of truth.** A user can
   leave with their knowledge intact, read it without the harness, and diff it.
2. **The index is derived and disposable.** A SQLite graph under `.ai/index/`,
   gitignored, rebuildable from the vault and the code at any time. Losing it
   costs a rebuild, not knowledge.
3. **Coverage is a deterministic compiler.** A note makes a claim about a code
   region; the compiler computes a semantic hash over what the claim names,
   compares it against a git-tracked lockfile, and emits a status. No model is
   involved in deciding staleness (ADR-0002, rung 3).
4. **The lockfile is git-tracked.** Status is shared, reviewable in a diff, and
   reproducible for a given tree.
5. **Derived status never goes into a source note.** It lives in the lockfile
   and in generated cards. A note stays a note.
6. **`unknown` is a real status.** Where hashing cannot be trusted (macros,
   generated code, a claim that names nothing resolvable) the compiler says
   `unknown`. It never guesses.

## Consequences

- The semantic hash is per-language work (`V4.7`) and its quality is the
  quality of the whole feature. A hash that is too coarse reports false
  staleness; one that is too fine reports churn.
- The lockfile is a merge conflict surface. It needs a deterministic merge
  story, and it is the one generated artifact that is committed.
- Rebuilding the index is a routine operation, so it must be fast enough to be
  routine, and the index format must be migration-friendly (`K3.2`).
- A note cannot be the place a tool records "checked on Tuesday". That
  constraint is what keeps prose diffable.

## Alternatives considered

- **Write status into the note** (frontmatter or an inline marker). Rejected:
  churn on every recompile, merge conflicts in prose, and it makes the note
  assert something only the compiler knows.
- **Judge staleness with a model.** Rejected: non-deterministic, costs tokens
  per note per run, and it is exactly the rung-3 decision ADR-0002 forbids
  delegating.
- **Timestamp or last-commit heuristics.** Rejected: measures editing, not
  correspondence. A reformat marks a note stale; a real behaviour change in
  untouched code marks it fresh.
- **The index as the source of truth** (Obsidian with a database as primary).
  Rejected: it makes the durable artifact a binary, which defeats point 1.

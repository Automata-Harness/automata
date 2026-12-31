---
id: ADR-0007
title: A node's project is stored, a cross-project edge is not, and resolution is HEAD-only
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0007: A node's project is stored, a cross-project edge is not, and resolution is HEAD-only

## Context

The graph spans several projects. Three questions follow, and each has a wrong
answer that looks reasonable.

**Which project does this node belong to?** For code the answer is already
stored: `symbols.project_id` and `files.project_id` are `NOT NULL`, and
`occurrences` reach a project through two `NOT NULL` foreign keys, so an
occurrence cannot claim a project that disagrees with the file it is in. The
temptation is to add a `project_id` everywhere "for symmetry". That would
duplicate a fact and create a way for the copy to be wrong.

**Does an edge belong to a project?** The temptation is to add
`edges.project_id`. That is the one column that must not exist. A
cross-project edge is the thing being represented; a project column on an edge
either repeats `src`'s project, in which case it is redundant, or contradicts
it, in which case the graph has two answers to one question. The absence is
deliberate.

**What does "resolve across repositories" mean?** Sourcegraph resolves a
symbol to the repository containing that package and version, because it reads
published package identities. This harness indexes checkouts. It has no
registry, no package version, and no published artefact. It can therefore
resolve only against what is present in the workspace, at whatever commit that
checkout is on.

## Decision

1. **Project attribution is stored on nodes, never on edges.** `symbols` and
   `files` carry `project_id NOT NULL`; `occurrences` derive it through foreign
   keys; `edges` carry none, because an edge is where two projects meet.

2. **Notes are workspace-scoped and carry no project.** One vault per
   workspace. A note describing two projects is one note. `note_links` and
   `coverage_claims` reach a project through `symbol_id` when they target a
   symbol, and are resolved against the tree when they target a path or a glob
   - which is `aih-coverage`'s work, not the graph's.

3. **Cross-project resolution follows a declared dependency and nothing else.**
   A name match across two projects with no declared edge between them is never
   resolved. Ambiguity is returned as a candidate list. Fewer edges, none of
   them false, is the trade this harness makes everywhere.

4. **A declared dependency resolves at HEAD, and says so.** The registry
   declares `depends_on` between projects. Because there is no package version
   to read, a constraint can only be checked against the checkout that is
   present. Resolution that depends on a version is therefore either refused or
   marked `unresolved`; it is never reported as `exact`.

5. **The confidence lattice does the work.** `exact` comes only from a SCIP
   index, enforced by a schema `CHECK` (`confidence <> 'exact' OR provenance =
'scip'`). A resolver edge is at best `resolved`. This is why the harness can
   afford to resolve less than Sourcegraph: what it does report, it can defend.

## Alternatives considered

- **Store `project_id` on every node, including edges and notes.** Rejected: a
  project column on an edge either repeats `src`'s project, in which case it is
  redundant, or contradicts it, in which case the graph has two answers to one
  question. A project column on a note is wrong for a different reason - one
  vault per workspace, so a note describing two projects is one note.
- **Resolve a cross-project reference by unique name match when no dependency is
  declared.** Rejected: it is the one resolution rule that cannot be defended.
  Two projects that happen to share a name would acquire an edge nobody declared,
  and the confidence lattice could not express how little it meant.
- **Pin a dependency to a revision and resolve only when the checkout matches.**
  Deferred rather than refused: it is more honest and needs a git reader the
  workspace crate does not have. `depends_on` refuses a table with a pinned `rev`
  today, naming the reason, so the stronger form can arrive without changing what
  a caller sees.

## Consequences

- **What this harness cannot do, and will not claim:** version-aware resolution
  against published packages, indexing of external dependencies, and
  org-scale cross-repository search. Sourcegraph is better at all three and
  that is not a gap to close by pretending.
- **What it does better:** a cross-project edge is never invented from a name
  match, so a wrong answer is not available. Prose and code share one graph, so
  a claim can be checked against the code it names. Resolution is deterministic
  - stable ordering, no hash iteration - so two runs agree.
- **K3.6 depends on this.** Its rule "follows declared dependencies only" has
  no data source without `depends_on`, which is why K3.1b exists and why K3.6
  cannot start until it lands.
- **A future package-aware resolver is additive.** If a registry-backed
  resolution arrives later, it produces `exact` edges from a real package
  identity and slots into the same lattice without changing this decision.

---
id: ADR-0013
title: The implementer's report is derived by the loop, and the model writes only the closing
status: accepted
date: 2026-11-22
supersedes: []
superseded_by: []
---

# ADR-0013: The implementer's report is derived by the loop, and the model writes only the closing

## Context

A6.6 turned the implementer into a loop: the role admits the work, the worker
runs the repl and the gates through the role's own grant, and the report is a
schema-checked structure whose files, commit, evidence, outcome and deviations
are facts the loop observed. A model that wrote those facts would be asserting
what it did, in the one place the harness can check instead.

## Decision

- The loop derives `files`, `commit`, `evidence`, `outcome` and `deviations`
  from the work it performed and the tree it leaves.
- The model writes only the closing: `summary`, `suggestions` and `questions`.
- The report is validated against the schema after the loop fills it; a report
  the loop cannot fill is a failed run, not a model question.

## Consequences

- The implementer's prompt describes the closing, not the whole JSON object;
  the pinned prompt fingerprint moves with it.
- A model cannot claim a commit, a file or an evidence line it did not produce.
- A6.6b extends the same one-read rule to the dispatcher, which builds the
  `Task` and the `Brief` from one item so the loop and the brief cannot
  disagree.

## Alternatives considered

- **The model writes the whole report.** Rejected: the files, the commit and
  the evidence are facts the loop observed; a model that writes them asserts
  what it did in the one place the harness can check instead.
- **The loop writes the facts and the model writes the outcome.** Rejected:
  the outcome is the loop's verdict on its own steps; leaving it to the model
  makes the same assertion in one field.
- **The loop derives everything and the model writes only the closing.**
  Chosen: the model's judgement stays where the harness cannot compute it
  (summary, suggestions, questions), and every checkable field is derived.

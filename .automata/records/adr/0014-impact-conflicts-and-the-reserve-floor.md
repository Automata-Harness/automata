---
id: ADR-0014
title: Impact conflicts come from the graph, and a reservation has a floor
status: accepted
date: 2026-11-22
supersedes: []
superseded_by: []
---

# ADR-0014: Impact conflicts come from the graph, and a reservation has a floor

## Context

A6.8's scheduler serializes jobs whose declared scopes overlap. Two disjoint
scopes can still collide through the graph: one job edits a symbol, the other
reads a caller that the edit moves. The scope globs cannot see that, and a
scheduler that only compares paths will dispatch both.

The same scheduler reserves budget before it dispatches. A reservation smaller
than the job's size weight spends without a ceiling; a zero reservation makes
the ledger refuse and, in the current code, drops the queue on the error path.

## Decision

- The scheduler computes a job's **impact** from the graph's reverse edges and
  serializes an impact conflict even when the declared paths are disjoint.
- A dispatch's reservation is at least `max(budget_reserve, size weight)`; a
  zero reservation is refused with a typed code, before the ledger sees it.
- A ledger error restores the pending queue before returning; a queue is never
  the casualty of a refusal.

## Consequences

- The scheduler needs the graph, not only the item's scope; the impact is a
  property of the job, computed once from its scope.
- A budget refusal is deferred and handed back, not dropped; the same is true
  of a ledger error.
- The reserve floor is the size weight where the budget reserve is smaller, so
  a one-credit job cannot ride a zero reservation.

## Alternatives considered

- **Path-only conflicts.** Rejected: the graph collision is real and silent.
- **A fixed reservation.** Rejected: a one-credit job and an XL job do not
  cost the same, and a fixed floor either starves the small job or overspends
  the large one.
- **Let the ledger be the only refusal.** Rejected: a ledger error would be a
  queue drop, which the schedule's own contract forbids.

---
id: ADR-0002
title: The determinism boundary, and the model never mutates state
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0002: The determinism boundary, and the model never mutates state

## Context

Multi-agent harnesses fail in four recurring ways: the plan is abandoned
half-applied, the bookkeeping state diverges from reality, the model is asked
to compute something a loop could have computed, and a run cannot be reproduced
because the same log yields different behaviour twice. All four have the same
root cause: a language model was put in charge of a decision that is a function.

## Decision

One rule governs the whole harness: **a decision that a function can compute is
never given to a model.** The rule is applied through five rungs, and every
decision names its rung:

| Rung | Mechanism                         | Examples                                                                                       |
| ---- | --------------------------------- | ---------------------------------------------------------------------------------------------- |
| 1    | rule or lookup                    | permission decisions, gate results, schema validation                                          |
| 2    | algorithm                         | DAG validation, topological order, scope and impact conflicts, budget reservation, merge order |
| 3    | deterministic heuristic           | retry classification, label alias match, coverage status                                       |
| 4    | LLM proposal, typed and validated | task decomposition, semantic conflict, note prose, label choice                                |
| 5    | human decision                    | public publication, risk acceptance, budget increase, first activation of a learned skill      |

Corollaries, all binding:

1. **The model never mutates state.** It emits a `Proposal`. A validator checks
   preconditions, policy, permissions, budget, schema and invariants. Only then
   does the runtime apply it, as an event.
2. **A decision whose rung is 1, 2 or 3 may not be delegated to rung 4** even
   when the model would get it right more often. "Would" is not reproducible.
3. **Replay mode forbids LLM calls and network access.** Recorded proposals and
   recorded external observations are replayed in place of live calls.
4. **Reproducibility is a property, not a claim:** the same event log yields
   the same state, twice, on a machine with no network.

## Consequences

- Validators and policy tables are written before the feature that uses them.
  This is front-loaded cost, and it is the price of the property.
- A model that could have "just done it" instead must express an intent, which
  makes some flows one hop longer.
- Bookkeeping, retries and branching spend zero tokens, and a failed run can be
  re-examined without paying for it again.
- Replay coverage becomes a gate rather than a hope: `F0.5` owns it, and a
  missing recorded observation is a replay failure, not a silent live call.

## Alternatives considered

- **LLM-driven orchestration** (the current state of the art). Rejected: it is
  precisely the failure mode this harness exists to remove.
- **Fully deterministic, no model.** Rejected: task decomposition, semantic
  conflict and prose are not computable, and pretending otherwise moves the
  model into the gaps where nothing is recorded.
- **Let the model write state directly, with an audit log after the fact.**
  Rejected: an audit log records what happened, it does not prevent it. The
  validator must sit before the write.
- **Replay with live network allowed.** Rejected: then replay proves nothing
  about the run that was recorded.

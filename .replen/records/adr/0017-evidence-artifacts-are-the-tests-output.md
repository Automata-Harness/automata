---
id: ADR-0017
title: Evidence artifacts are the test's output, and the command outlives the lane
status: accepted
date: 2026-11-25
supersedes: []
superseded_by: []
---

# ADR-0017: Evidence artifacts are the test's output, and the command outlives the lane

## Context

SPEC section 11 asks for a command, an exit code and an artifact, and the item
template carried `artifact: target/evidence/<ID>/gates.log`. `target/` is
ignored repo-wide and `merge` deletes the lane, so the artifact was gone before
a reviewer could open it; two reviews in one run (H8.56, P1.40) gave up and
reproduced the measurement from the command instead. The convention asked for a
file the process destroys.

The deeper mismatch: evidence is run on the merged tree (section 11), and a log
written in a lane is a record of the lane's tree. Committing it would not turn
it into the merged-tree proof; it would commit an output that starts diverging
the moment the tree moves. The command, by contrast, is written in the item,
the item is in git, and the merged tree can rerun it.

## Decision

1. **An evidence line is a command and the exit code it produced.** That pair is
   the evidence. A command whose output is the property is still the command;
   the output is what the command prints when it is run. A line whose `cmd`
   begins `mutation -` is a mutation note, the one exception: it is the
   instruction to reproduce the evidence, not the evidence, it is printed and
   never executed, and a list whose only lines are a note and an absent capture
   is vacuous. The command that observes the mutation remains the item's real
   evidence.
2. **A lane-local artifact is an optional capture, not the evidence.**
   `target/evidence/<ID>/` is where an implementer may write what a command
   printed, for itself and for the reviewer of that lane. The path is
   gitignored, the file is derived, it is deleted with the worktree, and no
   review depends on it: writing it is optional and its absence is not a
   failure. `scripts/coord/evidence.py` classifies an absent `target/` capture
   as CAPTURE: the run stays green, and the command is the proof.
3. **The durable proof is the command, rerun.** The reviewer reruns it on the
   frozen lane and again on the merged tree. A proof that can be rerun cannot go
   stale; a committed log can.
4. **A committed artifact must be a document the item delivers** - an ADR, a
   checked-in fixture, a document the item changes. It is reviewed like any
   other document. A committed log is not an artifact.
5. **The brief says which one a line is.** `brief.py` labels an artifact under
   `target/` as lane-local in both voices and tells the reviewer that opening it
   is optional and that the proof is the rerun. The reviewer's report names the
   command and its output in `proven_by`, never a file path for a lane-local
   capture. The item template no longer shows an artifact line.
6. **Existing items are grandfathered.** The items that name
   `target/evidence/...` already mean a lane-local capture; the new brief says
   so and no evidence line is rewritten here. H8.64a rewrites them as one
   mechanical pass, and H8.69 covers the two agent definitions that still print
   the old report shape.

## Consequences

- **The reviewer has something to check after the worktree is gone**: the
  command and the merged tree. That was the failure this ADR answers.
- **The repository grows by no logs.** Evidence output stays derived, like the
  code graph and dependency documentation (ADR-0010), and no size or binary
  ceiling has to be enforced on a file nobody should trust.
- **The tests are the observation point.** Three `dispatch_test.py` cases
  render an item carrying a `target/` artifact with the existing brief fixture
  and assert both voices and the report shape; deleting the lane-local branch
  reds 3 of 3. The gate's brief step renders `F0.12` with its output discarded,
  and that item has no lane-local artifact, so the step cannot watch this rule.
- **An irreproducible run does not get a committed log.** A live model run or a
  production host is recorded as a report the item delivers, which is a
  document and is reviewed as one.
- **The audit reviewer brief is pinned byte for byte by `dispatch_test.py`.**
  The lane-local note is emitted only when an item carries a lane-local
  artifact, so an audit item's brief - which has none - is unchanged.

## Alternatives considered

- **Commit every artifact under `.ai/evidence/<ID>/out.txt`.** Rejected: the
  file is derived output, and a log from the lane is not the merged tree the
  contract names, so the reviewer would still rerun. The growth is small (350
  items times a few KiB), but the staleness is not, and a size and binary
  ceiling in the commit hook would be machinery protecting a file nobody is
  supposed to trust.
- **Commit only irreproducible artifacts.** Rejected: "irreproducible" is not
  mechanical, so it needs a new item field and a classifier with no ground
  truth. The honest record of an expensive run is a short report that names what
  ran and what it printed, not a raw log.
- **Keep the artifact committed and have the reviewer read it.** Rejected: it
  contradicts section 11's own rule that the reviewer reruns the evidence and
  does not read the implementer's log. A log the reviewer must not trust is a
  file whose only effect is repository growth.
- **Lane-local artifact, the command as the durable proof.** Chosen: the file is
  for the lane's reader, and the proof is the thing that can be rerun.

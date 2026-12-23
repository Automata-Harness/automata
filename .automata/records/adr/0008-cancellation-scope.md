---
id: ADR-0008
title: A cancellation stops the cell, not the work it delegated
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0008: A cancellation stops the cell, not the work it delegated

## Context

A cell can start a background command with `bash()` and hold a handle to it. The
kernel can interrupt a cell - a user pressing stop, a deadline expiring. Three
things are in flight at once: the interpreter executing a statement, the
namespace holding what that statement bound, and a process the statement
started.

The tempting simplification is "an interrupt stops everything the cell touched".
It is wrong for one reason that decides the case: **a background command exists
precisely to outlive the cell that started it.** A build that takes five minutes
is started in one cell and polled in the next. If an interrupt killed it, the
feature would work only for commands fast enough to finish inside one cell, which
is the case that does not need a background handle at all.

The opposite simplification is equally wrong: "a process, once started, is the
kernel's problem". That makes every abandoned command a leak that survives until
teardown, with nothing naming it.

## Decision

1. **An interrupt stops the cell.** The `execute` ends `interrupted`, with a typed
   error. The kernel survives and the next cell runs in the same interpreter.

2. **The namespace keeps what the cell bound.** Undoing it would mean a second
   interpreter. A binding is a value, and the value of a handle is still a handle.

3. **A command the cell started keeps running.** The cell's cancellation is not
   the command's. This is a deliberate refusal to cascade.

4. **The handle is what ends it, and the handle survives.** The consequence of
   (2) and (3) together: a later cell can read the handle out of the namespace,
   poll it, and kill it. If the handle did not survive, the process would have no
   owner and this decision would be wrong - so that property is a test, not an
   assumption.

5. **Teardown ends whatever is left.** `drop(kernel)` signals the kernel's own
   process group, and the runtime's `out/groups.txt` names the groups a command
   started so none outlives the kernel. A command's own group is not a group that
   survives teardown.

6. **The bytes stay, whoever stopped it.** `out/<n>/stdout.txt` and `stderr.txt`
   hold what the cell wrote before it stopped, named with their lengths in the
   `done` frame. A partial line is a file the model can read.

## Alternatives considered

- **Cascade the cancel: kill every process the cell started.** Rejected. It is
  the simpler rule and it breaks the feature it governs: a background command
  exists to be polled across cells, and a cancel that killed it would leave
  `bash()` useful only for commands that finish inside one cell.
- **Treat a started process as the kernel's responsibility immediately**, so an
  interrupt never orphans anything. Rejected: it makes the handle advisory. A
  command nobody holds would keep running with nothing naming it, which is the
  leak this design is trying to avoid, only with better paperwork.
- **Undo the cell's bindings on interrupt.** Rejected: restoring a namespace is a
  second interpreter, and a value the model already saw should not vanish because
  a later statement was stopped.
- **Kill at the end of the cell unconditionally**, so a background command lives
  exactly one cell. Rejected for the same reason as the first alternative, in a
  weaker form.

## Consequences

- **A cancelled cell leaves a process running, on purpose.** An operator reading
  `ps` after an interrupt will see it. That is the design, and `PROTOCOL.md` says
  so in as many words, because a documented surprise is not a surprise.
- **The model is responsible for what it starts.** A handle it never kills lives
  until teardown. That is the same contract as a shell, and it is why the handle
  is pollable and killable rather than fire-and-forget.
- **If a future item wants cancellation to cascade**, it is a small change at the
  seam - kill the cell's live groups when it settles `interrupted` - and it would
  reverse this decision rather than extend it. It would need its own record,
  because it breaks the one property that makes `bash()` useful across cells.

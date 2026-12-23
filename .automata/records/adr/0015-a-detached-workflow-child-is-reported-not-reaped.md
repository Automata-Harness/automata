---
id: ADR-0015
title: A workflow command's detached child is reported, not reaped
status: accepted
date: 2026-11-25
supersedes: []
superseded_by: []
---

# ADR-0015: A workflow command's detached child is reported, not reaped

## Context

H8.46 bounds a workflow command's **effect**. At the deadline the host stops
the stream readers, closes their read sides, signals the command's process group
until it no longer resolves or a bounded grace expires, and returns
`timed_out`. A child that leaves the group with `setsid`, a double fork or a
service manager is not reached by `killpg`; the effect does not wait on it, but
nothing kills it. R2.8's landlock ruleset confines a cell's filesystem and is
not applied to the workflow host's own commands. A workflow command is a
trusted document action: the trust record pins the document before a run, and
the executor runs it in the coordinator worktree.

R2.28 measured the two containment boundaries this host could use. The kernel
was `7.3.5-arch1-1`; cgroup v2 was mounted `rw,...` at `/sys/fs/cgroup`.

- **cgroup v2 `cgroup.kill`.** The daemon's own cgroup was the delegated
  `/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/kitty-...scope`
  (owner `fluffy`, mode `755`). A child cgroup was created there, `cgroup.kill`
  was present, a `setsid sleep 30` was moved into it by pid, and the process was
  gone 8 ms after `1` was written to `cgroup.kill` (the observed runs ranged
  5-15 ms; the artifact records 8 ms). The root
  `/sys/fs/cgroup` is `root:root 555` and `mkdir` there fails `EACCES` (errno
  13), so creation depends on systemd's delegation of the daemon's slice.
- **PID namespace with a reaper.** `unshare --pid --fork true` fails `EPERM`
  (errno 1) without a user namespace. `unshare --user --map-users=1000:1000:1
--map-groups=1000:1000:1 --pid --fork true` succeeds; a `setsid sleep 30`
  inside it was gone 2 ms after the namespace init was killed through the
  command's process group. It needs unprivileged user namespaces, which are
  host policy (`unprivileged_userns_clone=1` here), and it runs every command
  as a namespace init with a fresh capability set in its own user namespace.

Neither boundary is free. A per-command cgroup must be created before the
command can fork, attached without a race, and cleaned up when the command
returns with a member still in it. Attaching after `Command::spawn` leaves a
window in which a descendant is forked outside the cgroup; closing it needs a
shell or helper prelude, which turns a missing program from the typed
`workflow-command-spawn` refusal into an exit 127 the executor cannot
distinguish from a command that chose 127. A same-uid process can also migrate
itself to another writable cgroup, so the cgroup is an accidental-detach
boundary, not a security fence. A PID namespace changes more: a command that
starts a background process and returns loses it when the namespace init exits,
even on success. It also makes every command's identity a user-namespace
question that the host would have to preflight and report.

## Decision

**Accept the limit, and make it visible.**

1. The workflow command host keeps one process group, the existing deadline,
   and the existing spawn semantics. It does not create a cgroup or a PID
   namespace per command.
2. When the deadline fires, before the group is signalled, the host snapshots
   the command's live descendants whose process group is not the command's
   group. After the group kill it checks those processes again, matching pid
   and `/proc/<pid>/stat` start time so a reused pid is not mistaken for a
   survivor.
3. If one is still alive, the terminal `workflow.finished` event carries
   `detached: true`. Otherwise `detached` is false. The fact is per run: any
   deadline that leaves an outsider alive sets it.
4. The fact is a measurement, not a containment claim. A process that was
   already reparented before the deadline is no longer a descendant and is not
   observable; a command can start another after the snapshot. False means
   "none observed", never "none exists". The operator who needs the child gone
   kills it, and the run's item, report and event name the run it belonged to.
   What survives keeps the command's uid, environment, working directory and
   whatever filesystem and network access the command had. The workflow host
   does not put its commands behind landlock - R2.8's ruleset confines a cell,
   not this host - so the trust record that pins the document is what makes
   the command trusted. The deadline bounds the effect and reports the
   survivor; it is not a sandbox boundary for the process tree.
5. Landlock grants are not widened for this. This decision is about the process
   tree; the filesystem boundary and the cell sandbox are separate.

## Consequences

- A detached child may outlive the run until it exits or an operator kills it.
  The run says so, on the same event a client already waits for, without a new
  protocol kind or a second event store.
- The command host keeps one spawn shape: a spawn failure is still a typed
  refusal, a shell is not inserted in front of every command, and a command
  that intentionally daemonizes and returns keeps that behaviour.
- The deadline's cost grows by one `/proc` scan only when it fires, not on
  every command. The scan is best-effort; a hidden `/proc` and a reparented
  process both read as "none observed".
- The accepted limit is recorded where a reviewer can find it, and the two
  rejected boundaries have named costs rather than an assumption that they are
  unavailable.

## Alternatives considered

- **cgroup v2 `cgroup.kill` per command.** Measured as available on this host
  (child cgroup created in the delegated scope, `setsid sleep 30` gone in
  8 ms, 5-15 ms across runs). Rejected: it needs a delegated subtree that this
  host has and another
  may not (`EACCES` 13 at the root), a per-command cgroup lifecycle, a race-free
  attach that changes spawn-failure semantics, and cleanup for a command that
  returns with a member still in the cgroup. It is not a security fence against
  a same-uid process either.
- **A PID namespace with a reaper.** Measured as reachable only through a user
  namespace here: `CLONE_NEWPID` alone is `EPERM` 1, while
  `--user --map-users=1000:1000:1 --pid` works and reaps the escaped child in
  2 ms. Rejected: it requires an external `unshare` and unprivileged user
  namespaces, changes every command's identity and capability set, and kills a
  legitimately detaching child on a successful return, not only at a deadline.
- **Signal the escaped child's own group.** The host does not know the group:
  `setsid` makes the child its own group leader, and a double fork reparents it
  before the deadline. A scan for unrelated groups would guess.
- **Do nothing and keep the limit implicit.** Rejected: H8.46's exception is
  correct but an operator cannot see the survivor from the event stream. The
  `detached` fact is the smallest change that makes the accepted limit
  observable.

---
id: ADR-0012
title: A secret belongs to the person, a selection to the workspace, and a client writes the workspace layer only
status: accepted
date: 2026-11-21
supersedes: []
superseded_by: []
---

# ADR-0012: A secret belongs to the person, a selection to the workspace, and a client writes the workspace layer only

## Context

The requirement is that everything is configurable from the TUI, and the second
half of it - add any provider, with its key, easily - is the part that decides
this record, because a settings pane that can write a key is a settings pane
that can write a key into a file it syncs.

Two facts are already true in the tree, and they decide most of the answer.

**The credentials store is one file for the user.** `aih-secrets` resolves a
credential from the OS secret store, then
`~/.config/aih/credentials.toml`, then the environment variable the provider
entry declares, first match wins (`crates/aih-secrets/src/resolve.rs`). The file
is created at mode `0600` from the start, through a temporary file and a rename,
and a file whose mode grants anything beyond `0600` - or whose owner is not the
user - is refused rather than warned about
(`crates/aih-secrets/src/file.rs`). A source that is _wrong_ ends the search; it
does not fall through to a weaker one.

**The configuration is layered.** Five layers, lowest first: built-in defaults,
`~/.config/aih`, `<workspace>/.ai`, `<workspace>/.ai/projects/<name>`, and the
session flags on the command line. The merge is deep, arrays replace, and every
leaf records the layer that set it (`crates/aih-config/src/resolve.rs`). So
"where does this value live" is already a question with a precise answer, and
`aih config explain` already prints it.

What is missing is a decision about which of those places a _client_ may write,
and where a secret sits relative to all of them. `aih config` has `explain` and
`check` and no write verb; the wire declares `config.explain` and
`permissions.explain` and the daemon answers neither. So the settings surface is
unbuilt, and the risk is that it is built with the layer choice made by whoever
writes the writer.

## Decision

1. **A credential is scoped to the person.** One store per user: the OS secret
   store first, then `~/.config/aih/credentials.toml` at `0600`, then the
   entry's declared environment variable. Never per workspace, never per
   project.

   The reason is that a key is issued to a human by a provider, billed to one
   account, and rotated as one. A copy per workspace is three rotations of one
   key, and the copy that does not rotate is the copy that leaks. It is also the
   copy that lands in git: `<workspace>/.ai` is tracked, so a credential written
   there appears in a diff, in a backup, and in the transcript of whoever
   reviews the change.

   The property, stated so a test can hold it: **`aih auth set` writes exactly
   one path, and that path is under `$XDG_CONFIG_HOME/aih` or `~/.config/aih`;
   no function in `aih-secrets` takes a workspace root as an argument.**

2. **A workspace selects a provider; it never holds the credential.** The
   workspace layer names the provider in `[providers.catalog]` and
   `[routing.approved]`, and the model in `[routing.roles]` and
   `[routing.models]`. The credential is resolved for that provider name, at
   call time, from the user's store. So `[routing.roles]` already expresses
   "this workspace uses this model" with no secret in it, and a workspace file
   stays safe to commit, review and share.

   A workspace that names a provider the user has no credential for fails with
   `secret.missing`, which names the provider and every source it tried and no
   value (`docs/errors.md`). That is a fact about the user's store. It is not a
   prompt to put a key in a repository, and no code path turns it into one.

   The only thing a workspace may hold is the _name_: the catalogue key, its
   kind, its `base_url`, its `default_model`, and - if accounts ever arrive -
   the account label.

3. **Two accounts for one provider are not supported today.** The credentials
   file maps a provider name to one value, so a second account needs a key
   namespace. This is deferred, not rejected: no item needs it, and it changes
   the identity of every entry in `auth list`, `auth remove` and the resolver's
   miss message for a feature nobody has asked for.

   What would force it, named:
   - one person with a work account and a personal account for the same
     provider, where two workspaces must route to different accounts;
   - a second key used to spread load or spend against a second quota.

   The shape that satisfies it without breaking today's file: an entry key
   becomes `<provider>/<account>`, the bare `<provider>` stays the default
   account, and the catalogue entry gains `account`. A file with no slash keeps
   meaning exactly what it means today, so the change is additive. It is
   deferred because nobody needs it, not because it is hard.

4. **A client writes the workspace layer and only the workspace layer.** This
   is the load-bearing sentence of the record, and it is written to be testable:

   **A client write lands in exactly one file, and that file is one of the
   workspace layer's own `*.toml` files - `<workspace>/.ai/*.toml`, never
   `<workspace>/.ai/projects/<name>/*.toml`. No client method writes the global
   layer, a project layer, or the credentials file, and a key path that resolves
   to a credential is refused by name.**

   The test that follows from it: for every key the settings pane offers, one
   `config.set` changes exactly one file; that file is a `*.toml` directly under
   `<workspace>/.ai/` and **not** under `<workspace>/.ai/projects/`, which is
   where the project layer lives (`crates/aih-config/src/resolve.rs`,
   `Layers::discover`); and the credentials file's bytes, mode and modification
   time are unchanged. The project-layer clause is the one a loose test misses:
   a project layer is _also_ under `<workspace>/.ai/`, so "under `.ai/`" alone
   passes on the write this sentence forbids.

   Why this layer, and not another:
   - **The workspace layer is the only layer a client can write that a person
     can review.** It is in the workspace's own git, so the change appears in a
     diff, in the same commit as the work it configures.
   - **The global layer is shared by every workspace on the machine.** A write
     there changes a workspace the writer is not looking at, and the operator
     sees it as a behaviour change with no diff.
   - **The credentials file is not a setting.** It is the one file whose whole
     purpose is to hold a value that must not be printed, diffed or synced, and
     it is the file a client is most likely to write somewhere it should not.
     The TUI is the surface most likely to be handed to someone else - a screen
     share, a pairing session, a demo - and a client that can write a credential
     is a client that can write one into a file it syncs.

   The CLI may take `--global`, because a person at a shell is not the surface
   handed to someone else. The wire method may not: `config.set`'s params carry
   the layer, and the only value it accepts is `workspace`. "Configure
   everything from the TUI" therefore means every _setting_; a secret is not a
   setting, and adding one stays `aih auth set`.

5. **A permission rule lives in `permissions.toml`; a permission decision is
   never stored.** The pane may write `[permissions]` `mode`, `allow` and `deny`
   in the workspace layer, because those are inputs to the resolution
   `docs/permissions.md` already defines: three decisions (`allow`, `ask`,
   `deny`), five scopes met rather than ordered, deny winning a tie.

   What the pane cannot write is a _decision_. The broker is a pure function of
   the five scope rule sets, the set of consumed grant ids, the clock it is
   asked at, and the principal it was built for (`crates/aih-permissions`):
   `Broker::check` takes `at_ms` because a grant expires against it, and a
   human-only action is denied to a non-human principal before any rule is read.
   Neither of the last two is a setting - the clock is the caller's, and the
   principal is who is asking. A grant is a human answer recorded in the
   event log, with a deadline and an id derived from its own fields. A settings
   file that could carry a decision would be a file where an editor mints a
   grant, where a grant has no deadline, and where a replay sees a policy that
   never ran.

   The testable sentence: **flipping the mode in the pane changes what
   `permissions.explain` answers for the same action on the next call, and no
   file under `.ai/` contains a stored decision.**

   And the rule that keeps the pane honest: a setting the pane can change and
   the broker does not read is a setting that lies. The pane's permission
   section is therefore exactly the three keys the broker consults, and a row it
   does not consult is not offered.

## Consequences

- **P1.20 implements decision 1**, and decision 2's other half: `auth set` and
  `auth remove` write the user's store and nothing else, and the workspace is
  never a write target. **P1.22 implements decisions 2, 4 and 5**: the writer,
  `Method::ConfigSet`, the settings overlay, and the permission section that
  reads the same config the broker reads. Both items are named here so a later
  reader can tell an unbuilt decision from a built one.
- **The credentials file keeps exactly one reader.** `aih-secrets` owns it.
  `aih-config` must never learn its path, and `config.set` refuses a key path
  that names it, by name rather than by resolving it and failing.
- **`config.set`'s params have no field that can name a destination**, which is a
  structural guarantee rather than a check: a type with nowhere to put a
  destination cannot be made to write one by a caller. The key path is the one
  thing a caller names, and a credential-shaped path is refused by name before a
  layer is read. The _value_ is not inspected - `git.lane_prefix` may hold any
  string, including one shaped like a key - so the guarantee is about naming, not
  about the bytes a setting carries.
- **A workspace stays shareable.** Clone it, run `aih run`, and the answer is
  `secret.missing` naming what it tried - never a request to paste a key into a
  tracked file.
- **The pane's list being incomplete is not a lock-out.** A key the overlay does
  not know is still reachable through the CLI verb, so the pane can ship with a
  subset of the workspace layer's keys without making the rest unreachable.
- **Two accounts remain owed**, with the forcing conditions and the additive
  shape in decision 3. Until then `auth set <provider>` has exactly one meaning,
  and a person with two accounts uses one and rotates it.

## Alternatives considered

- **A credential file per workspace, `.ai/credentials.toml`, gitignored.**
  Rejected: a gitignored secret is one `git add -f`, one backup and one sync
  away from being committed; it multiplies the copies of a key that rotates as
  one; and it moves the `0600` check into a directory a client can write.
- **A credential per project.** Rejected: the same failures with more copies,
  and a workspace with five projects would hold five copies of one key.
- **The OS secret store as the only store.** Rejected as the only store: a
  headless machine, a container and a CI runner have no secret service, and a
  harness that cannot hold a key there cannot run. It stays first in the order,
  which is where it already is.
- **The environment variable as the only store.** Rejected: a process
  environment is inherited by every child, which is exactly why the allowlist
  exists. A value that must be exported before every command is also a value in
  a shell history and in a unit file.
- **Support two accounts now, keying the file `provider/account`.** Deferred
  rather than rejected, with the forcing conditions and the additive shape
  stated in decision 3.
- **Let the TUI write the global layer, so a setting applies everywhere.**
  Rejected: the global layer is shared by every workspace on the machine, so the
  pane would change a workspace the operator is not looking at, with no diff to
  review and no record of when it changed.
- **Let the TUI write the credentials file, so "configure everything" is
  literally true.** Rejected: the TUI is the surface most likely to be handed to
  someone else, and a client that can write a credential is a client that can
  write one into a file it syncs. "Everything" means every setting; a secret is
  not a setting.
- **Store a permission decision, or a grant, in the settings file.** Rejected:
  an editor could mint a grant, the grant would have no deadline, and a replay
  would see a policy that never ran. A grant is a human answer, and the event
  log is where a human answer is recorded.
- **Let the pane write `permissions.toml` freely and have the broker read only
  `mode`.** Rejected: a setting the pane can change and the broker does not read
  is a setting that lies, so the pane offers exactly the keys the broker
  consults.

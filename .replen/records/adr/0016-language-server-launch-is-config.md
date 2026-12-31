---
id: ADR-0016
title: A language-server launcher is a config entry, not a wrapper in this tree
status: accepted
date: 2026-11-25
supersedes: []
superseded_by: []
---

# ADR-0016: A language-server launcher is a config entry, not a wrapper in this tree

## Context

`luau-lsp` is the language server for Luau. On some checkouts it runs as the
direct command `luau-lsp lsp`; on others it is reached through a launcher that
sets an environment or selects a release. X7.7's registry is data: one entry
names a command, its arguments, the language ids, the root markers and an
optional initialization payload, and a workspace or the operator can add an
entry without a code change.

The question is where the launcher lives. A wrapper shipped in this tree would
be a second executable surface beside the registry, and a hardcoded path to
another repository's launcher would make the built-in depend on a checkout that
is not always present. The item's Work said "luau-lsp through its launcher";
the code and this record say what that means when the registry is data.

## Decision

1. **The built-in `luau-lsp` entry is the direct command.** It runs
   `luau-lsp lsp`, with the languages and root markers in
   `crates/aih-lsp/src/registry.rs`. A host that has the direct command needs no
   configuration.

2. **A site that needs a launcher writes a workspace `[[server]]` entry.** The
   entry's `command` and `args` name the launcher; its languages and root
   markers stay the same. That entry is an `lsp:` trust artifact, so the
   launcher runs only after a person accepts the file's bytes, exactly like any
   other workspace-configured command.

3. **This tree ships no launcher wrapper.** A script under `scripts/` would be
   a second place a language server is configured, outside the registry the
   selection reports and the trust record pins.

4. **`docs/lsp.md` carries the decision and points at this record for the
   alternatives** so a reader who asks why the built-in is not the launcher
   does not have to reconstruct it from the absence of a file.

## Consequences

- The built-in is portable: it works wherever the direct command is installed,
  and its loss when the command is absent is the probe's normal `no-server`
  reason.
- A launcher is visible. It appears in `server_status` with its workspace layer,
  its command and its trust state, and it is pinned by the same record as every
  other workspace entry.
- A site that requires the launcher and has not configured it gets the direct
  command's failure, reported as a fall-through or a `no-server` candidate; the
  fix is a config entry, not a code change.
- There is one launch path in the crate. A wrapper would have been a second
  path that the registry and the trust gate did not see.

## Alternatives considered

- **Ship `scripts/luau-lsp-launcher` and point the built-in at it.** Rejected:
  an executable in the harness tree is a second configured command, and the
  trust record would accept the registry entry while the wrapper's own bytes
  changed outside it.
- **Hardcode the sibling repository's launcher path.** Rejected: the path is
  another checkout's, not this tree's, and a built-in that depends on it fails
  on every host that does not have that checkout. A path in code is not a
  registry.
- **Require a launcher for every Luau workspace.** Rejected: the direct command
  works where it is installed, and forcing a launcher makes the simple case
  need a config entry and a trust decision for no gain.
- **Leave the claim in prose without a record.** Rejected: the direct-versus-
  wrapper choice is exactly the kind a later reader questions, and the item's
  checklist asks for the decision to be stated.

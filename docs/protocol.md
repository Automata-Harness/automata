# Client protocol

Status: **implemented.** `F0.6` designed it, wrote it and owns it. The protocol
lives in `crates/automata-proto`; the daemon serves it from
`crates/automata-daemon/src/serve.rs` behind `automatad serve`. This document describes
what the code does. If the two disagree, the code is the bug and this file is
the contract - the tests in both crates are named after the rules below.

What this is: the one protocol between the daemon and its clients, so a client
author can see the surface and so a change to it is a change to a document.

What it is not: an implementation guide, a stability promise beyond the version
number, or a second protocol. There is exactly one; a second one is forbidden by
the repo profile. `automata_proto::client::Client` is the reference client.

## Which binary owns the socket

**`automatad` does.** It is the only program that binds, modes and accepts on the
workspace socket, and the rules below are its. `automata serve` is a front door, not a
second daemon: the verb resolves the daemon program the way the terminal client
does (`automata_client::launch::daemon_program`, which honours `AUTOMATA_DAEMON`) and
**execs** `automatad serve` with its own `--root` and `--socket`, so there is one
process, one socket and one exit code. A daemon started by `automata serve` keeps the
terminal's session: `Ctrl-C` is how the person who started it stops it. Only a
daemon started by a client (`automata-tui`, through `automata_client::launch::spawn`)
carries `AUTOMATA_DAEMON_DETACH` and calls `setsid`.

`automata serve --protocol jsonrpc --socket <path>` is the entry point `SPEC.md`
section 9 documents for another harness, so the verb accepts `--protocol`. It
checks the value against the one protocol this build speaks and forwards
nothing about it: `automatad serve` has no `--protocol` option, and the daemon it
execs speaks `jsonrpc` and only `jsonrpc`. Any other value is a usage error
(exit 2) that names the value and `jsonrpc`, never a silent fallback.

`automata-tui` is a client of the same socket, and it starts the daemon when nothing
is listening. Nothing else may bind it.

## Transport and framing

- A Unix domain socket per workspace, path from config, default
  `<workspace.state_dir>/run/automata.sock`. `state_dir` is the key `SPEC.md` section
  3 puts derived state under, so the socket is a configured path rather than a
  constant; `automatad serve --socket <path>` overrides it. The built-in default for
  `state_dir` is installation-wide, so a machine hosting several workspaces sets
  it per workspace or passes `--socket`. Loopback Unix socket only by default; no
  TCP listener is opened unless remote access is explicitly configured.
  The daemon refuses to bind over an existing file rather than unlinking it,
  because unlinking a live socket steals its clients.
- **Peer credentials on the Unix socket.** The daemon reads `SO_PEERCRED` before
  attaching a local connection and refuses any peer whose UID differs from the
  daemon's effective UID. Local connections are trusted after that check and do
  not carry a bearer token.
- **Opt-in authenticated TLS remote transport.** `automata remote configure`
  writes `<workspace.state_dir>/remote.toml` with `enabled = true`, a bind
  address, a certificate chain and private key. A non-loopback bind also needs
  `allow_remote = true`; without it start refuses before binding. TLS is required
  for every remote listener. `automata remote disable` stops the listener on the
  next daemon start. The same protocol, framing and event stream run over the
  TLS listener.
- **The socket is `0600` inside a `0700` run directory.** `bind` gives a socket
  the process umask, which is `0755` under the usual `0022`; the daemon sets the
  mode itself, so the answer does not depend on the operator's umask. The
  directory is tightened first and the socket second, so the socket is never
  reachable by another user even for the instant between the two calls. A
  directory that already exists is tightened; a world-writable one (`/tmp`) is
  refused by name rather than re-moded, and a symbolic link where the directory
  belongs is refused too, because `chmod` follows links.
- JSON-RPC 2.0, one JSON object per line, `\n` terminated, UTF-8. No
  `Content-Length`: a shell client and a terminal client both read a line
  without a parser dependency.
- **A frame never contains a literal newline.** The writer refuses a frame that
  does, so a JSON string with a newline in it travels escaped (`\n`, two bytes)
  and arrives intact.
- A frame is bounded (default 1 MiB). The read is capped before the allocation
  grows: a peer that never sends a newline costs one frame and then a refusal.
- A malformed line is answered with a refusal and does not close the socket. A
  line over the limit is a refusal **and** closes it, because the rest of the
  oversized line is still unread and every later frame would be a fragment.
- Requests carry an `id` (a number or a string, echoed untouched). Responses
  carry the same `id` and exactly one of `result` or `error`. Notifications
  carry no `id`. Positional `params` are refused: a protocol with named
  parameters can grow a field, a protocol with positional ones cannot.
- The envelope accepts six members - `jsonrpc`, `id`, `method`, `params`,
  `result`, `error` - and refuses any other by name.

## Handshake

The first request on a connection is `hello`. Any other method before it is
refused with `protocol.handshake_required`.

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "hello",
  "params": {
    "protocol": "1.1",
    "client": { "name": "automata-tui", "version": "0.1.0" },
    "features": ["event.cursor", "event.filter", "session.multiplex"]
  }
}
```

A remote connection adds `"auth": "<bearer-or-pairing-token>"` to `hello`. The
daemon answers with the normal `welcome`; when a one-time pairing code was
exchanged, `welcome.auth_token` carries the durable bearer token once. A missing,
invalid, expired, revoked or replayed token is refused with
`permission.denied` and the connection closes. Tokens are hashed at rest in
mode-0600 `remote/tokens.toml`, are printed once on issue/rotate/pair, and may
be read-only (`read`), mutating (`write`) or administrative
(`admin`; implies read and write). `automata remote issue|rotate|revoke|pair|list` manages
them; rotation invalidates the previous secret immediately, revocation and expiry
are re-checked on every request, and a pairing code exchanges at most once.

Methods are classified by required scope in `automata_proto::auth` (unknown methods
fail closed as writes). An authenticated session created by a principal is owned
by that principal: session-bearing requests and explicit subscription filters for
another principal's session are refused, `session.list` returns only the
principal's sessions, and an unfiltered subscription receives only the principal's
own session events. Local Unix-socket clients retain the existing one-owner trust
model. Every authentication, scope, cross-principal, TLS failure and rate-limit
event is audited in `remote/audit.log` with the principal id and stable reason
only; tokens, pairing codes and credential values never appear in audit output.

The answer is `welcome`:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "protocol": "1.1",
    "server": { "name": "automatad", "version": "0.1.0" },
    "features": ["event.cursor", "event.filter", "session.multiplex"]
  }
}
```

- **A version other than this build's is refused, naming both versions, in
  both directions**, and the connection is closed: a client that decodes these
  bytes under rules the daemon does not share will fail later, somewhere that
  says nothing about the version. The handshake is lockstep: the rule is
  `automata_core::Version::check_peer`, which accepts the same major and the same
  minor and refuses a minor on either side. `automata_core::Version::check` (which
  accepts an older minor) is the rule for reading data, not for a peer that
  writes back. The check runs before `params` is decoded, so a hello from
  another minor is `protocol.version_mismatch` even when it also carries a
  member this build does not know; a second strict decode would have reported
  `protocol.unknown_field` and named the member instead of the version. The
  client applies the same rule to the `welcome` it reads, before decoding the
  rest of the result.
- **Features are negotiated, not assumed.** The effective set is the
  intersection of what the client understands and what the daemon implements. A
  flag a newer peer invented is ignored, because that is the only way a flag can
  ever be added. A daemon never advertises a flag it does not implement.

## Methods

Every method takes a named `params` object and returns a result object. An
unknown member of either is refused with `protocol.unknown_field`, naming the
field and whether it was in the envelope or in `params`.

| Method                    | Params                                                                                | Result                                                                                                                                                                                                                                                                                                              |
| ------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `hello`                   | `protocol`, `client`, `features`                                                      | `protocol`, `server`, `features`                                                                                                                                                                                                                                                                                    |
| `session.create`          | `title?`, `agent?`                                                                    | `session`                                                                                                                                                                                                                                                                                                           |
| `session.ensure`          | none                                                                                  | `session`, `title?`, `last_seq`                                                                                                                                                                                                                                                                                     |
| `session.prompt`          | `session`, `text`                                                                     | `session`, `run`                                                                                                                                                                                                                                                                                                    |
| `session.repl`            | `session`, `code`, `rerun_of?`                                                        | `session`, `run`                                                                                                                                                                                                                                                                                                    |
| `session.queue`           | `session`, `action`, `text?`, `id?`, `reason?`, `finished?`, `mode?`                  | `session`, `items[]`, `paused?`, `taken?`                                                                                                                                                                                                                                                                           |
| `session.rewind`          | `session`, `action`, `kept_id?`, `hidden?`, `expected_revision?`                      | `session`, `kept_id?`, `hidden`, `rewound_at_ms?`, `revision`                                                                                                                                                                                                                                                       |
| `session.attachment`      | `session`, `action`, `name?`, `data?`, `id?`, `upload_id?`, `offset?`, `expected_id?` | `session`, `items[]`, `attachment?`, `data?`                                                                                                                                                                                                                                                                        |
| `kernel.status`           | `session`                                                                             | `session`, `state`, `pid?`, `error?`, `restarts`, `crashed`, `generation`                                                                                                                                                                                                                                           |
| `session.cancel`          | `session`, `run?`, `job?`                                                             | `cancelled`                                                                                                                                                                                                                                                                                                         |
| `effort`                  | `session`, `level?`                                                                   | `session`, `level?`, `model`, `offered[]`, `note?`                                                                                                                                                                                                                                                                  |
| `session.model`           | `session`, `model?`                                                                   | `session`, `model`, `provider?`, `offered[]`: `id`, `provider`, `context?`, `efforts[]`, `vision`                                                                                                                                                                                                                   |
| `session.agent`           | `session`, `agent?`                                                                   | `session`, `agent`, `label`, `offered[]`: `id`, `label`, `description`                                                                                                                                                                                                                                              |
| `session.goal`            | `session`, `action?`, `objective?`, `tokens?`, `turns?`, `evidence?`                  | `session`, `goal?`: `objective`, `status`, `tokens_used`, `token_budget`, `turns_used`, `turn_budget`, `evidence?`                                                                                                                                                                                                  |
| `session.pause`           | `session`, `paused?`                                                                  | `session`, `paused`                                                                                                                                                                                                                                                                                                 |
| `session.list`            | none                                                                                  | `sessions[]`: `session`, `title?`, `last_seq`                                                                                                                                                                                                                                                                       |
| `session.resume`          | `session`                                                                             | `session`, `title?`, `last_seq`                                                                                                                                                                                                                                                                                     |
| `plan.get`                | `session`                                                                             | `session`, `plan?` (owned by `automata-plan`)                                                                                                                                                                                                                                                                       |
| `board.status`            | none                                                                                  | `running`, `ready`, `held_by_cap`, `weight`, `cap`, `available`, `reason?`, `cores`, `load`, `memory_gib`, `free_memory_gib`, `age_seconds`                                                                                                                                                                         |
| `run.list`                | `session`                                                                             | `runs[]`: `run`, `session`, `state`                                                                                                                                                                                                                                                                                 |
| `run.get`                 | `run`                                                                                 | `run`, `session`, `state`                                                                                                                                                                                                                                                                                           |
| `budget.get`              | `session`                                                                             | `session`, `pool`, `totals`, `models[]`, `agents[]`, `turns[]`, `turns_total`, `turns_dropped`, `routes[]`, `context?`, `providers[]`, `money?`, `notes[]`                                                                                                                                                          |
| `agent.card`              | `session`, `role?`                                                                    | `role`, `mode`, `description`, `prompt_file`, `prompt_version`, `prompt_hash`, `instructions`, `model?`, `tools[]`, `permissions[]`, `task?`, `brief?`                                                                                                                                                              |
| `workflow.graph`          | `session`                                                                             | `workflow`, `hash`, `sealed`, `layer`, `entry`, `run?`, `nodes[]`, `edges[]`, `total_nodes`, `total_edges`, `cut`                                                                                                                                                                                                   |
| `graph.overview`          | `filters?`, `limit?`                                                                  | the map's `Overview` document                                                                                                                                                                                                                                                                                       |
| `graph.view`              | `cluster`, `filters?`, `limit?`                                                       | the map's `ClusterView` document                                                                                                                                                                                                                                                                                    |
| `graph.node`              | `node`, `filters?`, `path_to?`, `impact?`                                             | the map's `NodeDetail` document, with `dossier`, `path?` and `impact?`                                                                                                                                                                                                                                              |
| `graph.rebuild`           | none                                                                                  | `discovered`, `parsed`, `skipped`, `failed[]`: `file`, `reason`; `symbols`, `edges`, `labels`, `unresolved`, `commit?`                                                                                                                                                                                              |
| `tests`                   | `paths[]`                                                                             | `changed[]`, `direct[]`, `transitive[]`, `unattributed[]`, `unknown[]`, `graph_commit?`, `depth`, `clamped`, `suite`, `cut?`, `warn?`, `claim`                                                                                                                                                                      |
| `symbols`                 | `test`, `depth?`                                                                      | `test`, `reached[]`, `unattributed`, `unknown[]`, `graph_commit?`, `depth`, `claim`                                                                                                                                                                                                                                 |
| `replay`                  | `session`                                                                             | `session`, `events`, `head`, `first`, `second`, `identical`, `divergence?`: `line`, `first`, `second`                                                                                                                                                                                                               |
| `improve`                 | none                                                                                  | `path`, `entries`, `ledger`                                                                                                                                                                                                                                                                                         |
| `finish`                  | `session`, `promote?`                                                                 | `session`, `report_path`, `prompt_path`, `requests`, `commands[]`: `name`, `calls`; `failures[]`: `command`, `code`, `seq`; `verdicts[]`/`disagreements[]`: `label`, `claim`, `check`, `evidence`; `preference?`: `left`, `right`, `chosen`; `proposal?`: `kind`, `name`, `target`, `version?`, `directory`, `body` |
| `vault.report`            | none                                                                                  | `out`, `cards`, `files`, `manifest`, `commit?`                                                                                                                                                                                                                                                                      |
| `plan.edit`               | `item`, `content`                                                                     | `item`, `written`                                                                                                                                                                                                                                                                                                   |
| `config.explain`          | `key`                                                                                 | `key`, `value`, `layer`, `overrides_workspace`, `overrode[]`, `hash?`                                                                                                                                                                                                                                               |
| `config.set`              | `key`, `value`, `layer`, `hash?`                                                      | `key`, `path`, `hash`, `value`, `layer`, `overrides_workspace`, `overrode[]`                                                                                                                                                                                                                                        |
| `config.check`            | none                                                                                  | `origins[]`, `keys`, `valid`, `detail`                                                                                                                                                                                                                                                                              |
| `diagnostics.doctor`      | none                                                                                  | `checks[]`: `check`, `status`, `detail`; `summary`, `failed`                                                                                                                                                                                                                                                        |
| `diagnostics.records`     | none                                                                                  | `rows[]`: `id`, `name`, `status`, `verdict`, `detail`; `summary`, `malformed`, `total`                                                                                                                                                                                                                              |
| `models.explain`          | `role?`, `size?`, `entry?`                                                            | `mode`, `size?`, `chosen`, `report`, `rejected[]`: `name`, `reason`                                                                                                                                                                                                                                                 |
| `credential.list`         | none                                                                                  | `credentials[]`: `provider`, `last_four`, `source`; `file`                                                                                                                                                                                                                                                          |
| `credential.set`          | `provider`, `value`                                                                   | `provider`, `last_four`                                                                                                                                                                                                                                                                                             |
| `credential.remove`       | `provider`                                                                            | `provider`, `removed`, `file`                                                                                                                                                                                                                                                                                       |
| `skills.validate`         | none                                                                                  | `clean`, `text`, `refusals[]`                                                                                                                                                                                                                                                                                       |
| `skills.install`          | `path`                                                                                | `name`, `destination`                                                                                                                                                                                                                                                                                               |
| `skills.remove`           | `name`                                                                                | `name`, `package`, `history_kept`                                                                                                                                                                                                                                                                                   |
| `addons.list`             | none                                                                                  | `addons[]`: `id`, `version`, `kind`, `state`, `order?`, `digest`, `capabilities[]`, `requires[]`                                                                                                                                                                                                                    |
| `addons.install`          | `path`                                                                                | `id`, `version`, `state`, `digest`                                                                                                                                                                                                                                                                                  |
| `addons.remove`           | `id`                                                                                  | `id`, `remaining`                                                                                                                                                                                                                                                                                                   |
| `addons.doctor`           | none                                                                                  | `findings[]`: `id`, `status`, `detail`, `version`, `state`, `digest`; `failed`                                                                                                                                                                                                                                      |
| `permissions.explain`     | `action`, `resource`                                                                  | `decision`, `rule?`, `scope?`, `action`, `resource`, `refusal?`, `authority?`                                                                                                                                                                                                                                       |
| `permissions.answer`      | `ask`, `answer`                                                                       | `accepted`                                                                                                                                                                                                                                                                                                          |
| `workspace.trust.request` | `answers[]?`                                                                          | `workspace`, `delta[]`, `refused[]?`, `restricted` (`workflows`, `skills`, `prompts`, `servers`), `pending`, `expired`, `timeout_ms`, `expires_in_ms?`                                                                                                                                                              |
| `session.workflow`        | `session`, `item`, `workflow?`                                                        | `session`, `run`, `workflow`, `hash`, `sealed`                                                                                                                                                                                                                                                                      |
| `session.question`        | `session`, `question?`, `answer?`                                                     | `question?`, `accepted`                                                                                                                                                                                                                                                                                             |
| `ask.answer`              | `session`, `question`, `answer`                                                       | `accepted`, `state`, `answer?`                                                                                                                                                                                                                                                                                      |
| `app.list`                | none                                                                                  | `targets[]`: `target`, `kind`, `step_mode`, `capabilities[]`                                                                                                                                                                                                                                                        |
| `app.describe`            | `target`                                                                              | `target`, `hello`, `actions[]`, `observations[]`, `permissions[]`                                                                                                                                                                                                                                                   |
| `app.inspect`             | `target`, `path?`, `filter?`, `depth?`                                                | `target`, `level`, `nodes[]`, `truncated`, `absent?`                                                                                                                                                                                                                                                                |
| `app.act`                 | `target`, `action`, `args?`                                                           | `target`, `action`, `ok`, `via`, `post`                                                                                                                                                                                                                                                                             |
| `app.observe`             | `target`, `what`                                                                      | `target`, `what`, `level`, `artifact?`, `value?`                                                                                                                                                                                                                                                                    |
| `app.step`                | `target`, `ticks`                                                                     | `target`, `tick`, `digest`                                                                                                                                                                                                                                                                                          |
| `app.snapshot`            | `target`                                                                              | `target`, `artifact`                                                                                                                                                                                                                                                                                                |
| `app.wait_for`            | `target`, `predicate`, `deadline_ms`                                                  | `target`, `satisfied`, `waited_ms`, `level`                                                                                                                                                                                                                                                                         |
| `subscribe`               | `from?`, `sessions?`                                                                  | `cursor`, `more`                                                                                                                                                                                                                                                                                                    |

### Conversation state methods

- **`session.queue`** owns a durable per-session queue with stable item IDs,
  FIFO order, explicit `mode` (`queue` for the next run, `next_round` for the
  next safe model boundary), and immutable attachment refs extracted from
  `@attachment:<64-hex>` mentions. Actions are `list`, `enqueue`, `take`,
  `cancel`, `update`, `clear`, `pause`, `resume` and `dispatch`. `cancel`
  removes a pending item by id (or the head when no id is given); `update`
  rewrites the text and optional mode of an unclaimed item and refuses a
  claimed one. A dispatch claim is written before
  a run starts; a failed or cancelled run pauses remaining items, and restart
  recovery pauses ambiguous claims instead of redispatching them. `next_round`
  prompts are delivered as user turns after the current tool batch and are
  preserved paused if the run ends before delivery. A claimed item carries the
  dispatch-time model, effort, agent and permission-policy evaluation fact so
  clients display the settings actually used at dispatch rather than enqueue.
- **`session.pause`** reads or sets the per-session harness pause flag
  (`paused?: bool`). While paused, the run loop waits at its next model or tool
  boundary without discarding the run, and new prompts enqueue instead of
  dispatching. `paused: false` wakes the waiting thread and resumes queue
  dispatch. Cancelling a paused run breaks the wait.
- **`session.rewind`** owns the durable conversation marker. `to` requires
  `kept_id`, `hidden` and `expected_revision`; the expected revision is the
  deterministic hash returned by `get`/`to`, and a mismatch refuses a stale
  confirmation. The append-only event log records a `session.rewound` fact
  with the kept target and expected revision. `undo` restores the pre-rewind
  snapshot only while the conversation revision still matches; `fork` creates
  a new session from the retained prefix; `clear` removes the marker. Hidden
  events remain in the audit log and Debug Raw archive.
- **Chunked uploads**: attachment actions `upload_begin` (returns the
  upload id), `upload_chunk` (`upload_id`, sequential `offset`, base64
  `data`), `upload_commit` (`upload_id` and optional `expected_id`;
  verifies the Blake3 digest and stores the blob) and `upload_abort` let a
  client resume or cancel an upload without putting base64 in prompt text.
  Upload parts are bounded by the per-attachment byte limit and quota checks
  apply at commit.
- **Garbage collection**: `session.attachment` action `gc` removes blobs not referenced by the conversation, queued prompts or an optional `keep` list, and cleans stale upload staging files.
- **`session.attachment`** stores content-addressed Blake3 blobs per session
  with sniffed MIME, sanitized display names and size limits; events and
  snapshots carry refs, not base64 payloads. `put` accepts base64 transport,
  `get` returns bytes for the provider edge, and `list` returns metadata.
  Blobs are materialised read-only (0444) under
  `.automata/sessions/<session>/attachments/<digest>.blob`, and non-image
  prompt mentions name that read-only path with an explicit not-watched label.
- **Streaming and reasoning events**: `turn.delta` carries coalesced answer
  batches, `reasoning.delta` carries displayable provider reasoning fragments
  (never answer text or raw hidden chain-of-thought), and `display` carries
  typed show/context blocks.

`budget.get`'s `money` is present only when every contributing turn was priced.
It carries `currency` (always `USD`), `micros` (millionths of a dollar) and the
`priced_turns`/`unpriced_turns` counts; `totals` carries the same two counts for
a reader that has no money line. An unpriced turn makes the field absent, never
a partial sum, and `notes` says how many turns carry no price. A price is a
`[routing.models.<model>.price]` record, four rates per million tokens, so the
amount is the ledger's own and a price change is config, not code.

`providers[]` answers **whether** each catalogue provider has a key, and where
it came from, never the value: `key` is `present` with a `source` (`keyring`,
`credentials_file` or `environment` with the variable's name), `absent` when the
daemon proved every source lacks it, `unknown` with a `reason` when a source
could not be asked (a loose file mode, a foreign owner, an unreadable or
malformed file), or `not_reported` from a daemon that has no presence query. A
value does not travel on this method, but that is a rule the daemon keeps, not a
shape the type forbids: `unknown`'s `reason` is a `String`, and a daemon that put
a value in it would compile. The daemon fills it from `SecretError`'s `Display`,
which renders the provider, the path, the mode, the owner and the line number and
never the value. The line is held by
tests, not by the type: `a_locked_store_is_unknown_with_a_reason_not_absent` in
`crates/automata-daemon/src/key_presence.rs` plants a canary in a refused credentials
file and asserts it reaches neither the answer's JSON nor its `Debug`, and
`redaction_covers_all_paths` in `crates/automata-secrets/tests/canary.rs` proves the
`Display` half. The daemon resolves presence through the tree's one credential
resolver and never exposes the value. A refusal is not absence: `unknown` is the
honest answer when presence was not proved, and the client must not tell an
operator to add a key that may already exist.

`Broker::new` now installs the platform keyring backend (Secret Service on
Linux, macOS Keychain, Windows Credential Manager) and the daemon resolves
presence with the catalogue's declared `env`/`credential` reference, so the
keyring, the file and the declared environment are all live sources. One edge
remains documented: a keyring that cannot be asked (for example a locked store)
is folded into the resolver's `tried` list with its reason, so a miss still
answers `secret.missing` and therefore `absent`; operators can see the reason
through `secret.missing`, and explicit keyring writes refuse with
`secret.unreadable` naming the reason instead of writing plaintext.

`state` is `queued`, `running`, `done`, `cancelled` or `failed`. `decision` is
`allow`, `ask` or `deny`. `answer` is `allow_once`, `allow_session` or `deny`.

When the first `session.prompt` reaches a session whose title still carries the
`New session` placeholder, the daemon asks the active provider/model for a
short topic and publishes `session.renamed` with `session`, `title`, `topic`
and `source` (`model` or `fallback`); `session.list` and `session.resume`
report the updated title. A failed or empty model reply falls back to a
deterministic topic from the prompt.

`session.ensure` is the unnamed attach's one call: it answers with the
workspace's **first** session and creates it when the workspace has none. The
daemon performs the list, the create and the read of the session's cursor in one
critical section, so two clients that attach at the same moment receive the same
session id instead of each creating a "first" one; the workspace's log holds one
`session.created` for them. It takes no parameters because it names no session: a
client that named one uses `session.resume`, which is strict and never creates,
so an unknown name stays `protocol.unknown_session`. Creating a session
explicitly is still `session.create`, and two of those are two sessions, because
that is what the caller asked for.

The protocol carries **no model, no provider, no temperature and no token
limit**. Routing is the daemon's, configured in `workspace.toml`: a client that
could name a provider could route around the budget and the cache policy. A
provider detail belongs in an event payload, which the protocol treats as
opaque. A test walks the whole method table so a field cannot be added later
without failing. The one exception is `credential.set`'s `provider`, which is
the key a credential is filed under in the store, not a route a request takes:
it cannot change which provider a model call uses.

`credential.list`, `credential.set` and `credential.remove` are the one path to
the credential store. The daemon answers all three through
`automata_secrets::auth`, the same functions `automata auth list`, `automata auth set` and
`automata auth remove` call, so the TUI and the CLI cannot drift into two stores.
`credential.list` takes no parameters: a client cannot name a path or a store,
because the store's path is the global layer's and a checkout must not be able
to redirect it. Each row carries `provider`, `last_four` (the `****last4` tail
`automata auth list` prints) and `source` (`keyring`, `credentials_file` or
`environment` with the variable's name), and the result names the `file` the
list read so a client can show the store a removal would edit without resolving
a second path. `credential.set` takes a `provider` and the `value`; the value is
the only secret on the wire and it travels one way. The result carries the
`provider` and `last_four` and has no member that could echo the value, and the
daemon publishes no event for the call. `credential.remove` takes only a
`provider` - the store's key, never a value - and answers whether there was an
entry (`removed`) and the `file` it edited. The setter and remover refuse from
the broker's own typed error - an invalid provider name, a store whose mode
grants more than `0600`, a foreign owner, an unreadable or malformed file - and
the message is `SecretError`'s `Display`, never a sentence the client invented.
A store with no absolute path is refused rather than written in the working
directory.

`skills.validate`, `skills.install` and `skills.remove` are the three catalog
verbs the config sheet's SKILLS section cannot answer with a read. The daemon
answers all three through `automata_cli::skills`, the functions `automata skills
validate`, `automata skills install` and `automata skills remove` run, so the TUI and the
CLI cannot drift into two copy rules or two lifecycle journals. `skills.validate`
takes no parameters: it reads the workspace's layers and returns the CLI's
report plus one `refusals` row per sentence, each naming its file and key.
`skills.install` takes a source `path` and returns the manifest's `name` and the
`destination` the package landed in; the client names no destination, so an
install always lands under the workspace's `.automata/skills/<name>`, and a copy whose
promotion refuses is removed before the refusal is returned. `skills.remove`
takes a `name` and returns the `package` that left the layer and
`history_kept: true`; the lifecycle journal keeps every earlier line. A
destructive verb asks in the client before it sends the request, and the client
never copies or deletes a file itself.

`addons.list`, `addons.install`, `addons.remove` and `addons.doctor` are the
four registry verbs, answered through `automata_cli::addons`, the functions `automata
addons list`, `automata addons install`, `automata addons remove` and `automata addons
doctor` run, so the TUI and the CLI cannot drift into two copy rules or two
pin journals. `addons.list` takes no parameters and returns one `addons` row
per installed addon in id order: its `state`, its `digest` and the `order`
it loads in, plus the `version`, `kind`, `capabilities` and `requires` the
surface shows in detail. `addons.install` takes a source `path` and returns
the `id`, `version`, `state` and `digest` the pin recorded; the client names
no destination, so an install always lands under the workspace's
`.automata/addons/<id>`. `addons.remove` takes an `id` and returns the `id` and the
number of addons that `remaining`; when another active addon requires it, the
refusal names the requiring addon. `addons.doctor` takes no parameters and
returns one `findings` row per addon with the CLI's `status`, `detail`,
`version`, `state` and `digest`, plus `failed`. A destructive verb asks in the
client before it sends the request, and the client never copies or deletes a
file itself.

`config.set` writes one key in one layer, and the layer has one value:
`workspace`. ADR-0012 decision 4 says a client writes the workspace layer and
only the workspace layer; a type with no other variant cannot be made to write
the global layer, a project layer or `~/.automata/credentials.toml` by a
caller. `value` is a TOML-shaped scalar or a list of strings (`{"kind":"bool",
"value":true}`, `{"kind":"text","value":"rebase"}`, `{"kind":"list",
"value":["a"]}`); a constant and a table are not shapes the settings surface
writes. `hash` is the content hash `config.explain` reported for the file the
write targets: a file that has changed since is refused with its path and both
hashes, so two clients cannot clobber each other and the second learns why. A
key path that names the credentials store is refused by name - a secret is not a
setting, and adding one stays `automata auth set`. The **value** is not inspected: a
`Text` or `List` may hold any string, including one shaped like a key, because
the daemon cannot tell a secret from a policy string. The guarantee is about
naming, not content: no member can name a destination, and a credential-shaped

## Headless CLI contract: output, sessions, policy and guards

The headless CLI shares the daemon protocol and session state rather than a
second run path. `automata run` accepts an explicit provider/root/config/cwd,
emits `automata.run.result.v1` and `automata.run.event.v1` with
`--output json`, supports session modes and resume rules, and enforces the same
permission, trust, sandbox and budget guards as interactive clients. Exit codes
are 0 (clean answer and successful calls), 1 (limit, cancel, budget stop, failed
tool call, stopped workflow or no answer) and 2 (usage/config/trust refusal,
provider admission, lock/kernel, workflow start or pre-spend permission refusal).
See [install.md](install.md) for commands, CI examples and the session/timeout
flags, and [permissions.md](permissions.md), [security.md](security.md) for policy
and trust guards.

## Python terminal protocol projection

The terminal-first clients consume daemon-owned versioned records rather than
legacy REPL cells: `automata.terminal.v1` summaries, `automata.terminal-run.v1`
runs, `automata.terminal-snapshot.v1` envelopes, `automata.terminal-delta.v1`
events, `automata.terminal-event.v1` run/notification/semantic records and
`automata.terminal-journal.v1` journal records. Snapshots carry chat/caller
scope, generated time, ordered terminals with state/cursor/unread/purpose/owner
read-only projection, tombstones, caller subscriptions, pending notifications and
a bounded budget; deltas carry monotonic sequence, terminal id, cursor and event.
Reconnect rebuilds the identical transcript from snapshot plus deltas strictly
after the supplied cursor, with no lost or duplicated events.

Terminal events include `run_started`, bounded `output_delta`, `semantic_cell`
(diff/table/markdown metadata attached to the run that emitted it),
`run_finished`, `terminal_state` and notification events. Unknown event kinds
render safe fallback text instead of being dropped or executed. Notification
payloads carry `event_id`, `terminal_id`, `run_id`, `state`/`status`, `exit_code`,
`cursor`, `origin` and an `untrusted` flag for observer delivery; they never carry
full output. Web notification deep links use `/?session=<chat_session_id>`.

JSON terminal tools (`terminal_create`, `terminal_start`, `terminal_run`,
`terminal_read`, `terminal_wait`, `terminal_notify`, `terminal_status`,
`terminal_list`, `terminal_interrupt`, `terminal_terminate`, `terminal_update`)
and Python `automata.terminal.<method>` calls share identity, ordering, journal
spans and authorization; client UI actions use the same canonical action names
and are refused for observers with typed read-only errors. Host tool call ids are
the only idempotency key. Observer snapshots mark the caller and every terminal/
event read-only; observer reads/waits/list/status are allowed, mutations refused
with `terminal.read_only`/`permission.denied` journaled as typed refusals.

UI rendering sanitizes ANSI/control sequences, HTML/scripts, markdown images and
links, caps text and bounds visible transcript/replay events; rendered UI events
are display-only and never injected into model context. Replay modes are
`exact_recorded` review (stored results, no tool execution or mutation),
`fork_recorded` replay in new chat/terminal ids with fixed stored responses, and
`live_reexecution` with structured divergence reports; original journals remain
immutable and missing/changed generations are explicit.

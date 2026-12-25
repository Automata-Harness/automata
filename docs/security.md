# Security claims

A claim in this page that the code cannot support is a bug in this page; the
code and its tests are the contract.

## Plugin and UI threat model

Plugin UI documents are declarative data and untrusted input. The shared
validator rejects protected authority regions and actions, spoofed authority
labels (including common Cyrillic/Greek homoglyphs), bidi/zero-width format
characters, absurd numeric props, unknown fields and node/depth/size limit
violations atomically with typed diagnostics; surfaces render an explicit
error/fallback while host-drawn permission, trust, auth, approval and audit
controls remain in the host DOM/egui/TUI layer. Host controls are drawn after
the plugin document region, and forged document actions cannot encode
protected authorities.

Protected authority deny list (validator and renderers, not documentation
only):

- permission prompts and answers (`permission`, `permissions`,
  `permission_answer`, `approval`, `approve`, `approved`);
- approval/deny controls (`deny`, `denied`, `allow`, `approval_decision`);
- trust decisions (`trust`, `trust_decision`, `trust.evaluate`);
- auth and secret entry (`auth`, `auth_answer`, `credential`,
  `credentials`, `secret`, `secrets`, `secret_input`);
- policy denial/override (`policy`, `policy.answer`, `policy_override`);
- plugin consent/disable/reload controls (`consent`, `plugin_consent`,
  `plugin_disable`, `plugins`, `disable`);
- audit warnings and acknowledgement (`audit`, `audit_acknowledge`,
  `warning`, `warnings`).

Runtime capability taxonomy is closed: runtime capabilities
`tool:register`, `command:register`, `hook:observe`,
`automation:register`, `storage:use`, `interceptor:register`; UI
capabilities `ui:pane`, `ui:block`, `ui:theme`, `ui:control`,
`ui:keys` per declared surface. Snapshots report declared/runtime/UI
capabilities, version, manifest digest, discovery scope and consent state
(`bundled`, `project`, `user`, `trusted_pin` or `refused`) in plugin
status. Consent is tied to the plugin manifest digest and version; changing
the manifest changes the digest, and disabling a plugin removes its cached
contributions atomically on reload. A failed or malicious document falls back
without affecting protected host UI.

Threat checklist covered by adversarial fixtures and tests:

- protected-region replace/hide/overlay attempts: refused with
  `document.protected_region`;
- action spoofing and forged document authority actions: rejected before
  rendering or dispatch;
- CSS/DOM injection and attribute breakouts: text and attributes escaped in
  Web output, literal text in TUI/GUI;
- Unicode/homoglyph and bidi/zero-width labels: refused by normalization and
  format-character checks;
- absurd geometry/DoS: bounded document bytes/nodes/depth/text/map limits and
  `+/-1000000` integer props;
- stale document replay: replayed documents pass the same validator, so a
  stale protected/spoofed document fails closed rather than bypassing checks;
- hostile-document E2E: Web, TUI and GUI keep host permission controls
  rendered and operable while reporting the document diagnostic.

Go plugin containment is active: manifests may carry an Ed25519 publisher
signature binding manifest semantics and executable digest, verified against
the operator global `plugin-trust.toml` with unknown publishers, digest
mismatches and revoked keys refused before activation; signed project/ancestor
manifests still require an accepted trust pin, so capability or signature
changes re-ask for explicit consent and revocation takes effect on reload.
At launch the environment is cleared and rebuilt from a safe base plus
non-secret manifest allowlist entries (provider keys are never forwarded),
stderr is captured and redacted, Linux applies `prlimit` ceilings, and
supported backends run the plugin through the automata-sandbox launcher with a
minimal profile (plugin directory read, executable read-execute, per-plugin
runtime cwd read-write, network off). Missing backend/launcher is surfaced as
an explicit `unsandboxed` label and warning in projections and all UI
surfaces unless `require_sandbox = true`/`AUTOMATA_PLUGIN_REQUIRE_SANDBOX=1` refuses
launch. Trust/signature/isolation labels are displayed in CLI/TUI/Web/GUI.
Never treat plugin UI claims or plugin status text as permission.

Custom pane escape hatches are bounded host-rendered data: canvas/scene
payloads are validated for dimensions, primitives and rate ceilings, while the
only raw HTML path is a Web target static fragment sanitized against scripts,
event handlers, forms, frames, CSS URL/import and external references, rendered
inside a scriptless opaque-origin iframe with `sandbox=""` and a host-owned
CSP. Pane action messages pass source/origin/nonce/action/rate checks with
token-free audit and no authority actions. Oversized, malformed or hostile pane
payloads degrade to fallback text and never enter host DOM or renderer scripts.

Sandbox confinement is backend-negotiated and fail-closed: Linux uses
Landlock, macOS uses Seatbelt SBPL through `/usr/bin/sandbox-exec`, WSL2 uses
Linux Landlock only after a WSL host check passes, and native Windows/unknown
platforms refuse with `sandbox.backend_unavailable` before spawning any
process. `automata doctor --sandbox` reports the selected backend, platform and
Landlock ABI and skips/reports missing backends instead of claiming confinement.
The launcher never falls back to running unconfined; profile validation, grant
resolution and network mode checks all run before `exec`.

Release artifacts are fail-closed as well: `packaging/verify_release.py`
requires a pinned Ed25519 public key, checks `SHA256SUMS` and its detached
signature, verifies CycloneDX SBOM and SLSA provenance subjects, and rejects
missing, modified or unsigned extra files. The installed
`automata-update` helper stages downloads in a fresh mode-0700 directory,
refuses plain HTTP remote channels, verifies before extraction, replaces only
manifest-owned files atomically with a backup, and removes staging on exit.

## Extension trust

Session kernels inherit only the allowlisted user-shell environment names in
`USER_SHELL_ENV` (see `docs/tui.md`); no credential variables are copied. User
tool/config paths are granted read or read-execute only when they lie outside
the workspace and outside sensitive home subtrees, and nothing grants write
under `$HOME`.

File permissions are layered global, workspace, project and child-directory
policies over the broker's meet semantics: a child `<dir>/.automata/permissions.toml`
can only narrow the parent policy and only names filesystem actions, so it cannot
widen access. Details are in `docs/permissions.md`.

Extensions follow the layered discovery chain described in `docs/extensions.md`.
Skills are instructions only and never grant access. Python REPL-Tools declare
filesystem/network/subprocess needs that the runtime audit scope and session
profile intersect, and their declarations are validated before import. Go
plugins are out-of-process executables gated by manifest capabilities,
optional digest pin, publisher signatures/revocation, trust consent, launch
sandboxing/env sanitization/limits/log redaction and the plugin host
timeout/restart boundary. REPL-MCP
servers are processes or HTTP endpoints gated by the MCP permission gate and
broker; credentials stay broker keys, never tokens. Project, parent and global
extensions are untrusted until reviewed through the trust flow; Landlock, the
permission broker and the sandbox remain the containment boundary.

Policy interceptors are limited to the closed non-security points in
`docs/extensions.md` (`session_naming`, `prompt_augmentation`,
`presentation_policy`, `plugin_command_routing`) and remain separate from
observe-only event hooks. The protected authority deny list - permissions
decisions and answers, trust evaluation, authentication, audit enforcement,
sandbox execution, policy answers and secret access - cannot be intercepted;
registration and invocation are refused before a plugin process is contacted.
Mutating gates (`prompt_augmentation` and `plugin_command_routing`) are
fail-closed on timeout, crash or malformed responses, and explicit denial always
blocks. Interceptor decisions are audited without payload secrets, and the
permission broker, trust flow, approval prompts and sandbox still decide every
security-sensitive operation without plugin input.

## Remote access threat model and controls

The default deployment is one local user: a loopback Unix socket (`0600` inside a
`0700` directory) plus a `SO_PEERCRED` UID check against the daemon's
effective UID. SSH tunneling to that socket remains the safest remote pattern:
the SSH server authenticates the user and transports bytes without exposing any
TCP listener. Remote TLS access is an explicit opt-in for deployments that
cannot tunnel.

When `<workspace.state_dir>/remote.toml` has `enabled = true`, the daemon
requires TLS and binds the configured address. A non-loopback bind is refused
unless `allow_remote = true` is also set; a malformed certificate or key
refuses start before any listener is created. The listener rate-limits TCP
connections per source IP per minute, caps the TLS handshake deadline, and
audits denied connections and TLS failures without token material. The embedded
web server retains loopback-only binding, rejects cross-origin and null origins
against the request Host, requires the `X-Automata-UI` marker and same-origin /
same-site fetch metadata on mutating routes, caps action bodies at 1 MiB, and
rate-limits mutating actions per window. Static responses carry no-store,
nosniff, no-referrer, frame-deny and a self-only Content-Security-Policy.

Every remote protocol connection must present a token in `hello.auth` before
any method runs. Tokens are random 256-bit secrets stored only as BLAKE3
hashes in a mode-0600 store. Scopes are closed: `read` covers inspection and
streaming, `write` covers session mutations, and `admin` covers
configuration, credentials, trust and install/remove operations; any method not
explicitly classified fails closed as a write. Tokens may expire, be revoked, or
be rotated (replacing the stored hash so the old secret stops working
immediately). Every request revalidates the token, so revocation and expiry take
effect on live connections.

A one-time pairing code (`automata remote pair`) expires after a short TTL and
can be exchanged in `hello.auth` exactly once; the welcome returns a durable
token once, and replay is refused. Sessions created by an authenticated principal
are owned by that principal: requests naming another principal's session (or an
unowned local session) are refused, session lists omit other owners, explicit
subscriptions for another owner are refused, and unfiltered event streams are
filtered to the principal's own sessions. `admin` tokens may inspect all sessions as
an explicit administrative grant.

Audit records (`remote/audit.log`, mode 0600) contain the operation, principal
id, outcome and stable reason for handshake, reauthentication, scope/session
authorization, TLS failure and rate-limit events. They never contain bearer
tokens, pairing codes, credentials or request payloads. Threat cases covered by
tests include missing/invalid/expired/revoked tokens, cross-principal session and
subscription access, pairing replay, plaintext traffic to the TLS listener,
malformed certificates, non-loopback binds without explicit allow, mismatched
or absent Host/Origin, null origins, cross-site writes and action rate limits.

## Session archives and read-only share threat model

A session archive (`automata session export|import|inspect`) is a versioned,
self-contained JSON document carrying the session identity, redacted canonical
events, attachment metadata and optional attachment bytes. Redaction is enabled
by default and removes both sensitive object members (tokens, passwords, API
keys, authorization/cookie credentials) and token-shaped strings (`sk-`, `sk_`
and `atm_`/`pair_`/GitHub cloud prefixes); attachment bytes are omitted unless
`--attachments` is passed. A BLAKE3 digest seals the archive body and an optional
Ed25519 signature pins the exporter key. Encryption uses a random salt,
PBKDF2-HMAC-SHA256 key derivation and AES-256-GCM with associated data; the
plaintext archive is never written when encryption is requested. A schema
version other than the supported one, a tampered body, a wrong passphrase, a
wrong public key or a corrupt attachment digest/length is refused before any
import state is committed, and import creates a fresh session directory only
(an existing target is refused) with private file modes.

A read-only share is a dedicated GET-only web route bound to a random 256-bit
token whose BLAKE3 hash is the map key; the token is returned once at creation
and is never written to snapshots, logs or the audit file. Share views default
to secret redaction, omit any mutation or approval controls, render pending
permission state as text only, and serve HTML with `default-src 'none'` CSP,
no-store, nosniff, no-referrer, frame-deny and noindex headers. There is no
share endpoint that accepts actions, executes tools or answers permissions.
Expired and revoked shares return 410 (unknown tokens 404). Create, view,
refusal and revoke events are audited in `.automata/state/share-audit.log`
with the share id, outcome and reason only.

Presence is advisory: the web snapshot lists connected clients per surface and
a disconnected client is removed and broadcast, but ownership and conflict
decisions stay on the daemon's serialized session state. A repeated
`/api/action` `action_id` with the same canonical payload returns the cached
response; the same id with a changed payload is refused with 409
`action_id_conflict`, and an in-flight duplicate with 409 `action_id_in_progress`.
This prevents split-brain duplicate prompts, cancels or permission answers from
replayed or concurrent browser requests without making presence authoritative.

## Notification outbound threat model

Notifications are opt-in and default to disabled with no channels or rules.
Settings live at `<workspace>/.automata/state/notifications.toml` (mode 0600)
and are validated with a closed schema. Outbound requests use `automata-net`:
HTTPS-only channel URLs, a per-channel host allowlist, strict IP-class refusal
of private/loopback/link-local/metadata addresses, redirect re-validation,
bounded response/request bodies, a deadline and a closed set of HTTP methods.
A denied channel, DNS failure, rate limit, quiet-hours window or validation
error can never open a socket. Retries are bounded per rule (1..=5) and every
attempt carries a stable `Idempotency-Key`; responses are never trusted for
routing or secret material.

Credential values are resolved through `automata-secrets` from a channel's
`credential` reference (with an optional declared environment variable) and
are placed only in the configured header. The rendered message uses only
closed placeholders and is passed through the pattern redactor; `strict`
redaction (the default) omits the summary and never includes prompts, tool
output or credentials. Audit lines in `notifications-audit.log` (mode 0600)
carry event/rule/channel ids, outcome, attempt count, status and stable reason
only - never message text, bodies, endpoints, headers or resolved secrets.
Tests cover templates and payloads for webhook/Slack/Teams/Discord/ntfy,
credential headers, redaction of canary strings, retries and idempotency,
rolling per-minute rate limits, UTC quiet hours, SSRF refusal of loopback
resolution and audit redaction. Operators should prefer HTTPS gateway
endpoints with broker-held headers; incoming-webhook URLs that embed a channel
token are stored only in the mode-0600 settings file and are never logged.

## Background worker threat model

Background tasks run as local processes in isolated git worktrees under
`.automata/worktrees/<id>` with mode-0600 metadata under
`.automata/state/background/`. The launcher clears the environment and sets
only an allowlist (`PATH`, `LANG`, task-local `HOME`/`TMPDIR`/cache/state,
task paths and the explicit network policy); explicit environment declarations
with credential-like names (`KEY`, `TOKEN`, `SECRET`, `PASSWORD`, `CREDENTIAL`,
`AUTH`, `COOKIE`) are refused, so parent provider secrets never reach a worker.
Network policy defaults to `off` and is handed to the worker/sandbox launcher
as `AUTOMATA_NETWORK`; the sandbox boundary remains the launcher's
responsibility. Each task has its own artifact directory and log files; cleanup
removes the worktree, branch and artifacts only for inactive tasks, refusing a
dirty worktree unless force is explicit. Recovery kills live orphan process
groups from a previous manager process, marks them orphaned and removes clean
worktrees while keeping dirty ones for review. Limits cap concurrent lanes,
queue depth, starts per rolling minute, total and per-task token reservations,
and delegation depth; full queues and over-depth forks are refused before a
worktree is created. The web background actions inherit the loopback backend's
same-origin, UI-marker and action-rate protections and are explicit local
operator commands.

## Subagent, messaging and workflow threat model

Child runs use closed roles and permission sets that can only narrow from the
role defaults and the parent run's grants; requesting a permission outside
either is refused before a process starts. Each run has an isolated scratch
and context directory, a sanitized environment allowlist (credential-like
environment names are refused), a sealed task brief, bounded token/time caps,
bounded redacted summary, deterministic trace and process-group cancellation
that propagates to active descendants. A child cannot read the parent context
or secret environment; a failed or cancelled parent cannot spawn more
children.

Cross-session messaging is disabled by default. Opt-in policy bounds message
frequency and body size, optionally allowlists session identities, balances
sessions, strips control characters and redacts secret-shaped strings before
storage. Audit lines record sender/recipient/outcome/reason and never the body;
a refused send is audited too, preventing spam or prompt-injection payloads
from reaching an inbox or log unrecorded.

Workflow templates are closed schema v1 documents with at least one review and
verification phase. Phases execute in an isolated scratch work directory with
a sanitized environment and bounded output; declared artifacts must exist and
be non-empty, artifacts are recorded with BLAKE3 digests, and a run is marked
verified only when no phase failed and review/verification gates passed.
Malformed templates, missing gates and failed verification fail closed.

## Managed enterprise policy

An organization-managed layer in the OS-fixed directory above user, workspace,
project and session configuration enforces provider/model/tool/MCP/plugin and
interceptor allowlists, disables auto-answer bypass and source-plugin auto-build,
can force the sandbox launcher and kernel audit logging, and adds meet-only
permission rules. The directory and files must be real, non-writable by
non-admins and root-owned in the production location; malformed or tampered
policy fails resolution closed. Lower layers cannot write the `[managed]` table
and cannot widen a managed permission deny. See
`docs/runbooks/managed-enterprise-policy.md`.

## Terminal security model

Terminal security is layered and fail-closed: the Python runtime image and
seccomp policy deny process creation, shell executables, external network and
workspace mounts; Landlock/cgroup limits and a private scratch directory confine
filesystem/runtime resources; CPython audit hooks and pre-execution AST policy
produce actionable refusals; unregistered RPC methods and cross-chat mutations are
refused with typed codes. Program terminals use direct argv only under group
supervision with no interactive stdin. See [security/terminal-sandbox.md](security/terminal-sandbox.md), [security/program-terminal.md](security/program-terminal.md) and [security/terminal-acl.md](security/terminal-acl.md).

The daemon owns registry, append-only journal and replay authority. Intent is
written before execution and outcome after; reload recovery marks in-flight
actions interrupted/unknown and never auto-runs them. Exact review reconstructs
stored results without executing tools or mutating workspace/journal; fork replay
uses new ids and fixed recorded responses; live re-execution restores an isolated
snapshot and reports divergence, never claiming bit-exact heap replay. Missing or
changed generation/trust hashes are explicit refusals/findings. Secrets are
redacted everywhere model-visible, including errors, snapshots, journal,
notifications and artifacts. See [security/journal-replay.md](security/journal-replay.md) and [security/replay-divergence.md](security/replay-divergence.md).

Notifications are delivered only at safe model boundaries with bounded one-shot
or coalesced pending sets, survive compaction/reload, and carry status/cursor
rather than full output; observers receive untrusted read-only events. UI
rendering strips ANSI/control text, HTML/scripts, images and hostile links and
caps payloads; rendered terminal/UI events never enter model context. Observer
projections are read-only by construction and mutation refusals are journaled.
See [security/terminal-notifications.md](security/terminal-notifications.md) and [security/terminal-ui.md](security/terminal-ui.md). Hot reload stages and
validates generations before atomic commit, keeps last-known-good diagnostics,
drains old transports/plugin calls, re-evaluates permissions/trust/sandbox against
the current generation and never stores credentials in events or journals.
See [hot-reload.md](hot-reload.md).

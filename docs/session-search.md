# Session search and persistent memory model

Status: local serializable session search index and explicit opt-in memory store
are implemented in <code>automata-session</code> (base commit <code>cfce3de</code>)
with tests in <code>crates/automata-session/tests/search_memory.rs</code>.
CLI/TUI/Web/GUI search surfaces, event-log backfill wiring, archive export/import
integration and larger recall/latency evaluation remain follow-up work.

## Session search index

<code>SessionSearchIndex</code> uses schema <code>automata.session-search.v1</code>
and maps documents by workspace, session, sequence and kind. A document carries
workspace, session id, seq, timestamp, kind, indexed text, optional tool/status,
and archived/deleted/redacted flags.

- Filters: required workspace scope, optional session id, date range, tool,
  status, include-archived, include-deleted and include-redacted; default limit 20. Queries are restricted to the filter workspace and cannot cross projects.
- Ranking: deterministic term-frequency scoring with an exact-phrase bonus,
  sorted by score, timestamp desc, session id and seq. Hits carry a bounded
  snippet and a stable <code>session://workspace/session/kind#seq</code> source
  link.
- Incremental updates: <code>upsert_session</code> replaces one session's
  documents while preserving other sessions; <code>archive_session</code>,
  <code>delete_session</code>, <code>redact_session</code> and
  <code>remove_session</code> update/remove metadata atomically.
- Privacy: secret-shaped tokens (<code>sk-</code>, <code>ghp*</code>,
  <code>pair*</code>, <code>atm\_</code>, Bearer) are redacted at upsert time and
  marked redacted; redacted sessions are excluded by default and only metadata
  is searchable when explicitly included, with a <code>[REDACTED]</code> snippet.
- Large-fixture test indexes 2,000 documents and asserts a bounded query
  latency budget plus JSON round-trip fidelity.

## Persistent memory model

<code>MemoryPolicy</code> is disabled by default. When explicitly enabled it
allows session, workspace and/or global scopes, a max entry count, provenance
requirements and optional retention days. <code>MemoryStore</code> uses schema
<code>automata.memory.v1</code> and stores <code>MemoryEntry</code> values with:

- scope, optional workspace/session bindings, tags, text, and provenance
  (originating session id, seq, created timestamp, confidence 0..100);
- secret redaction before persistence;
- scope-isolated retrieval: session entries only in the matching workspace and
  session, workspace entries only in the same workspace, global entries only
  when the policy allows the global scope;
- explicit disable (policy enabled=false returns no retrieval), capacity
  enforcement, retention expiry filtering, per-entry delete and scope/workspace/
  session clear.

Tests cover opt-in refusal, redaction, provenance, confidence validation,
workspace/session isolation, capacity, retention, disable/clear/delete and a
memory recall ablation showing a query improves with memory and returns nothing
when disabled or cleared.

## CLI, Web and UI controls

- Event-log backfill: <code>automata-session</code> builds documents from
  SessionCreated, PromptSubmitted, ToolCallFinished, PermissionAsked/Answered,
  ErrorRecorded, ContextCompacted and ModelCallFinished events; the CLI/Web
  service scans verified session logs under <code>.automata/sessions/</code>
  and persists the index under <code>.automata/state/search/index.json</code>.
- CLI: <code>automata search &lt;query&gt; [--rebuild] [--session] [--tool]
  [--status] [--from-ms] [--to-ms] [--limit] [--include-*] [--json]</code>;
  <code>automata memory state|enable|disable|remember|retrieve|clear|delete</code>
  with explicit opt-in and JSON output.
- Web: snapshot fields <code>session_search</code> and <code>memory</code>;
  actions <code>session_search</code>, <code>session_search_rebuild</code>,
  <code>memory_state</code>, <code>memory_configure</code>,
  <code>memory_remember</code>, <code>memory_retrieve</code>,
  <code>memory_clear</code> and <code>memory_delete</code>. Memory is disabled by
  default and remembers/retrieves only within configured scopes; secrets are
  redacted before persistence.
- TUI: command-palette actions for memory enable/disable, workspace memory clear
  and session search index rebuild from snapshot state.
- GUI: Memory inspector tab with enable/disable, clear workspace memory, rebuild
  session search index and stored-entry/index document counts.

## Archive export and import

Session archives (SW-05) carry optional scoped memory entries in addition to
redacted events and attachments. Export includes only session-scoped memory for
the exported session and workspace-scoped memory for the current workspace;
global-scope and other-workspace entries are excluded. Entry text passes through
secret redaction before sealing and remains covered by the archive integrity
digest/signature/encryption envelope.

On import, workspace and session entries are rebound to the target workspace
(label = target workspace root) and the imported session id; global/cross-session
entries are skipped or refused. Import respects the target opt-in policy: if
memory is disabled, entries are skipped and reported as skipped; if enabled,
allowed scopes are imported through the target memory store (redacted and
validated) and disallowed scopes are skipped. Archive tests verify scope
filtering, target opt-in, fidelity, redaction and normal archive
integrity/encryption behavior.

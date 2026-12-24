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

Trust model: Go plugins are out-of-process native executables lacking an OS
sandbox unless the PF-08 containment work is enabled; trust pins, capability
negotiation, the plugin host timeout/restart boundary, validator defaults and
host-rendered authority UI are the current boundaries. Never treat plugin UI
claims or plugin status text as permission.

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
plugins are out-of-process executables gated by manifest capabilities, optional
digest verification and the plugin host timeout/restart boundary. REPL-MCP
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

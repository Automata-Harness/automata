# Troubleshooting

Run automata doctor --root <workspace> --json first; each JSON line names a
check, status and actionable detail. Exit code 1 means a check failed, while
warnings and skips do not fail.

## Kernel runtime is missing

Symptom: kernel check reports No module named automata_runtime.

Use an installed prefix, or when running directly from a checkout set
AUTOMATA_PYTHON_PATH to the checkout python directory outside the workspace:

```sh
export AUTOMATA_PYTHON_PATH="$PWD/components/base/python"
```

Then rerun automata doctor and automata run.

## Git repository check fails

doctor expects the workspace to be inside a git repository. Run git init in the
workspace, or point --root at the repository root.

## Daemon socket missing

Start the workspace daemon with automatad serve --root <workspace> (or the
automata serve front door) and check the socket path printed by doctor. The
daemon refuses to clobber a live or stale socket; stop the old process or remove
a dead socket only after confirming no daemon owns it.

## Provider authentication fails

Check automata auth list (provider and last four only), then configure a
credential with automata auth set <provider> --from-env VAR. Never pass a key on
the command line. See [providers.md](providers.md).

## Sandbox refusal

The host needs an enforceable backend (Linux Landlock, macOS Seatbelt, or WSL2
Landlock). Native Windows and unconfined hosts are refused rather than run
without confinement. See the support matrix in [permissions.md](permissions.md).

## Configuration refuses a key or schema

Use automata config check --root <dir> and automata config explain <key>
--root <dir>. Older split files are migrated with backups under
.automata/state/backups/; a newer schema is refused rather than downgraded.

## Sharing diagnostics safely

Create a fresh bundle with automata support --root <dir> --out <new-dir>
--json and inspect it locally. Do not paste raw session logs, credentials or
personal data into reports. For security defects use the private process in
SECURITY.md.

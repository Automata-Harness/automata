# Packaging

What this is: the install layout `install.sh` writes, the manifest format that
`--verify` and `--uninstall` read, and what a release artifact would have to
contain. It is not a package-manager integration: no distribution recipe, no
prebuilt binary and no registry entry exists in this tree.

What it is not: a signed release. The manifest records SHA-256 values so a
later verify can tell whether the installed files moved, not who built them.
Nothing here is signed, and a manifest is only as trustworthy as the prefix it
sits in.

## The layout

`install.sh` writes one prefix, defaulting to `$AUTOMATA_PREFIX` or `~/.local`:

```
<prefix>/bin/automata
<prefix>/bin/automatad
<prefix>/bin/automata-tui
<prefix>/bin/automata-gui
<prefix>/bin/automata-coord
<prefix>/bin/automata-sandbox-exec
<prefix>/lib/automata/python/automata_runtime/**   the kernel runtime, copied from python/
<prefix>/lib/automata/python/dill/**          when uv installed the pinned dependency
<prefix>/lib/automata/repl-tools/**           bundled Python REPL-Tools (todo, workspace, git)
<prefix>/lib/automata/plugins/**              bundled Go plugins and manifests when Go is available
<prefix>/lib/automata/install.sha256          the manifest
```

`automata` finds `automatad` as its sibling, and the daemon, CLI and client find
`automata-sandbox-exec` by the same lookup (`AUTOMATA_SANDBOX_EXEC`, the running binary's
directory, then `PATH`). The kernel is started by the name `python3`, so the
`python3` on the operator's effective `PATH` must be 3.14 or newer; the install
prints a `PATH` entry that puts one in front when the host's `python3` is older.
`AUTOMATA_PYTHON_PATH` names the prefix runtime, because the kernel refuses a
runtime under the workspace.

No install writes into a project. There is no `.automata/` file to generate, no
project registry entry, and no trust record: `automata init` creates a workspace,
and `automata doctor` says what is missing. The shell entry is printed, never
appended to a profile.

Bundled REPL-Tools are copied as manifests plus Python source (no caches) into
`<prefix>/lib/automata/repl-tools/`. When `go` is on PATH the installer builds
`plugins/ui-panels`, `plugins/todo` and `plugins/goal` into
`<prefix>/lib/automata/plugins/<name>/` beside their `plugin.toml`; without Go
it prints a warning and skips plugins. Installed discovery finds both roots
relative to `<prefix>/bin/automata`; `AUTOMATA_BUNDLED_TOOLS` and
`AUTOMATA_BUNDLED_PLUGINS` override the roots explicitly.

User configuration is never written by the installer. Global user config and
extension declarations belong under `$XDG_CONFIG_HOME/automata/` (falling back
to `~/.config/automata/`); workspace and parent extension layers use
`.automata/`. See `docs/install.md` for authoring and installing user
REPL-Tools, Go plugins and MCP servers.

The build writes to the checkout's `target/` unless `CARGO_TARGET_DIR` is set,
in which case the installer builds and copies from there, so a release build can
live off the checkout's filesystem.

## The manifest

`install.sha256` has one line per installed file:

```
# automata install manifest, format 1
# <sha256>  <path relative to the prefix>
6f2c...c1  bin/automata
0b91...aa  lib/automata/python/automata_runtime/__init__.py
```

The path is relative so a prefix can be moved and still verified. The manifest
itself is not listed: a file cannot contain its own hash. `--verify` reports a
missing file, a changed hash, and a file under `lib/automata/` (runtime,
REPL-Tools, plugins) or a binary name that the manifest does not list. `--uninstall` verifies first and refuses a changed
install unless `--force` is given; it removes only listed files and only the
empty directories it created.

## What a release artifact would add

A prebuilt tarball is not produced here. For one to be verifiable it would need
to carry the same layout plus a checksum file outside the tarball, and the
installer would have to verify that file before copying anything. That is a
release-line responsibility; the source install this tree ships verifies the
copy it just made against the bytes it built, which is a different claim.

The release checklist is the gate in `AGENTS.md`: the offline gate, then the
integration gate, then the live gate. A release that skips one of them is not
a release, and a missing tool is exit 2 rather than green.

## Proving the installer runs

`--dry-run` prints a plan; it does not prove the plan executes. `install.sh`
once passed five package names to a single `cargo -p`, which cargo rejects, so a
green dry run sat over a build that could never run.
`packaging/install_smoke_test.sh` executes the real install into a prefix under
`/tmp/opencode`, then runs `--verify` and `--uninstall` against the result and
asserts each exit code. The prefix is removed on the way out. Run it as:

```sh
bash packaging/install_smoke_test.sh
```

It is not a gate step: it builds five release binaries and takes minutes. It is
the evidence a change to `install.sh` is judged by.

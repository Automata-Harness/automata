#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
git submodule update --init --recursive
for repo in . components/base components/daemon components/tui components/gui plugins/sdk plugins/goal plugins/todo plugins/ui-panels repl-tools/git repl-tools/knowledge repl-tools/todo repl-tools/workspace; do
    if [ -x "$repo/scripts/install-hooks.sh" ]; then
        (cd "$repo" && bash scripts/install-hooks.sh >/dev/null) || echo "bootstrap: hooks skipped in $repo (no install-hooks.sh in split baseline)" >&2
    fi
done
echo "bootstrap-dev: submodules checked out; install project hooks per repository"

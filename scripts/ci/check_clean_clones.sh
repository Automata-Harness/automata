#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Verify locked standalone Cargo builds and the local patch override in temp clones.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BRANCH="${AUTOMATA_CLEAN_CLONE_BRANCH:-$(git -C "$ROOT" rev-parse --abbrev-ref HEAD)}"
MODE="${1:-clean}"
WORK="$(mktemp -d /tmp/opencode/automata-clones-XXXXXX)"
trap 'rm -rf "$WORK"' EXIT

clone_repo() {
    local repo="$1"
    local dest="$2"
    git clone --depth 1 --branch "$BRANCH" "git@github.com:Automata-Harness/${repo}.git" "$WORK/$dest"
}

run_clean() {
    clone_repo automata-base base
    (cd "$WORK/base" && CARGO_TARGET_DIR="$WORK/target-base" cargo check --locked -p automata-ui)
    clone_repo automata-daemon daemon
    (cd "$WORK/daemon" && CARGO_TARGET_DIR="$WORK/target-daemon" cargo check --locked --workspace --all-targets)
    clone_repo automata-tui tui
    (cd "$WORK/tui" && CARGO_TARGET_DIR="$WORK/target-tui" cargo check --locked --workspace --all-targets)
    clone_repo automata-gui gui
    (cd "$WORK/gui" && CARGO_TARGET_DIR="$WORK/target-gui" cargo check --locked --workspace --all-targets)
    clone_repo automata umbrella
    (cd "$WORK/umbrella" && CARGO_TARGET_DIR="$WORK/target-umbrella" cargo check --locked --workspace --all-targets)
}

run_override() {
    local override_work="$WORK/override"
    mkdir -p "$override_work"
    git clone --depth 1 --branch "$BRANCH" git@github.com:Automata-Harness/automata-base.git "$override_work/automata-base"
    git clone --depth 1 --branch "$BRANCH" git@github.com:Automata-Harness/automata-daemon.git "$override_work/automata-daemon"
    git clone --depth 1 --branch "$BRANCH" git@github.com:Automata-Harness/automata-tui.git "$override_work/automata-tui"
    (
        cd "$override_work/automata-tui"
        scripts/cargo-local-override.sh enable "$override_work/automata-base" "$override_work/automata-daemon"
        CARGO_TARGET_DIR="$override_work/target" cargo check --locked -p automata-tui
        scripts/cargo-local-override.sh disable
        git diff --exit-code Cargo.lock
        test ! -d .cargo
    )
}

case "$MODE" in
clean)
    run_clean
    ;;
override)
    run_override
    ;;
all)
    run_clean
    run_override
    ;;
*)
    echo "usage: $0 <clean|override|all>" >&2
    exit 2
    ;;
esac

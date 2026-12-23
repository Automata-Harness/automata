#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Verify the typed Python REPL-Tool module and Rust extension boundary.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
BASE="$ROOT/components/base"
[ -f "$BASE/Cargo.toml" ] || {
    echo "python boundary: Base submodule missing" >&2
    exit 2
}
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET"
cargo build -q --manifest-path "$BASE/Cargo.toml" --locked -p automata-pybindings
TMP="$(mktemp -d /tmp/opencode/automata-python-boundary-XXXXXX)"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT
cp "$TARGET/debug/libautomata_pybindings.so" "$TMP/automata_native.so"
PYTHONPATH="$TMP:$ROOT" python3 tests/python/check_bindings.py

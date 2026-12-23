#!/usr/bin/env bash
# Repeatable, scoped mutation campaign for the TUI.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
EXAMINE="${1:-crates/automata-tui/src/custom.rs}"
cargo mutants --package automata-tui --file "$EXAMINE" --timeout 30 -- --lib

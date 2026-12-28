#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Protocol snapshot, event-store schema and extension manifest compatibility.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
for tool in cargo go python3; do
    command -v "$tool" >/dev/null || {
        echo "compat: $tool missing" >&2
        exit 2
    }
done
BASE="$ROOT/components/base"
[ -f "$BASE/crates/automata-proto/tests/compat.rs" ] || {
    echo "compat: Base submodule is not synchronized" >&2
    exit 2
}
cargo test --manifest-path "$BASE/Cargo.toml" --locked --offline -p automata-proto --test compat
cargo test --manifest-path "$BASE/Cargo.toml" --locked --offline -p automata-store schema
for name in sdk goal todo ui-panels; do
    (cd "$ROOT/plugins/$name" && GOWORK="$ROOT/go.work" go test ./...)
done
for name in git knowledge todo workspace; do
    (cd "$ROOT/repl-tools/$name" && python3 -m unittest discover -s tests -p 'test_*.py')
done
echo "compat: protocol v1 snapshot, store schema and extension manifests compatible"

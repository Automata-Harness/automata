#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Build the private umbrella release bundle from the pinned submodules.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
TAG="${1:?usage: release.sh <tag>}"
for tool in cargo go uv tar sha256sum; do
    command -v "$tool" >/dev/null || {
        echo "release: $tool missing" >&2
        exit 2
    }
done
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET"
rm -rf dist
mkdir -p dist
STAGE="$(mktemp -d /tmp/opencode/automata-release-XXXXXX)"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT
bash "$ROOT/install.sh" --install --prefix "$STAGE"
for bin in "$STAGE/bin"/*; do
    [ -f "$bin" ] || continue
    cp "$bin" "dist/$(basename "$bin")"
done
tar --sort=name --mtime='UTC 2020-01-01' --owner=0 --group=0 --numeric-owner \
    -czf "dist/automata-bundle-$TAG.tar.gz" -C "$STAGE" .
git archive --format=tar.gz --prefix="${PWD##*/}-$TAG/" -o "dist/source-$TAG.tar.gz" HEAD
for sub in components/base components/daemon components/tui components/gui plugins/sdk plugins/goal plugins/todo plugins/ui-panels repl-tools/git repl-tools/knowledge repl-tools/todo repl-tools/workspace; do
    name="${sub##*/}"
    git -C "$sub" archive --format=tar.gz --prefix="$name-$TAG/" -o "$ROOT/dist/source-$name-$TAG.tar.gz" HEAD
done
(cd dist && sha256sum ./* >SHA256SUMS)
echo "release: built $(find dist -maxdepth 1 -type f | wc -l) artifacts for $TAG"

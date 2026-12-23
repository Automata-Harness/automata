#!/usr/bin/env bash
# Exercises scripts/automata against a throwaway checkout.
set -euo pipefail

HERE="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WRAPPER="$HERE/automata"
TMPDIR="${TMPDIR:-/tmp}"
TMP="$(mktemp -d "$TMPDIR/automata-test.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

fail() {
    printf 'FAIL: %s\n' "$*" >&2
    exit 1
}

expect() {
    expected="$1"
    shift
    actual="$("$@")"
    [[ "$actual" == "$expected" ]] ||
        fail "expected [$expected], got [$actual] from $*"
}

mkdir -p "$TMP/scripts/coord" "$TMP/scripts/gates" "$TMP/.automata/todo"
cp "$WRAPPER" "$TMP/scripts/automata"
chmod +x "$TMP/scripts/automata"

cat >"$TMP/scripts/coord/dispatch.py" <<'PY'
import os
import sys
print("COORD=" + os.getcwd())
print("ARGS=" + " ".join(sys.argv[1:]))
PY
cat >"$TMP/scripts/coord/wave.sh" <<'SH'
#!/bin/sh
printf 'WAVE=%s\n' "$PWD"
SH
cat >"$TMP/scripts/gates/offline.sh" <<'SH'
#!/bin/sh
printf 'GATE=%s\n' "$PWD"
SH

expect "$TMP" env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" path
expect "COORD=$TMP
ARGS=status" env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" coord status
expect "WAVE=$TMP" env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" wave
expect "GATE=$TMP" env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" gate
expect "GATE=$TMP" env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" test

mkdir -p "$TMP/.automata/worktrees/coord/scripts/coord" "$TMP/.automata/worktrees/coord/scripts/gates"
cp "$TMP/scripts/coord/dispatch.py" "$TMP/.automata/worktrees/coord/scripts/coord/dispatch.py"
cp "$TMP/scripts/coord/wave.sh" "$TMP/.automata/worktrees/coord/scripts/coord/wave.sh"
cp "$TMP/scripts/gates/offline.sh" "$TMP/.automata/worktrees/coord/scripts/gates/offline.sh"
expect "$TMP/.automata/worktrees/coord" env -u AUTOMATA_ROOT "$TMP/scripts/automata" path

if env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" nope >/dev/null 2>&1; then
    fail "an unknown command was accepted"
fi
if env AUTOMATA_ROOT="$TMP" "$TMP/scripts/automata" gate nope >/dev/null 2>&1; then
    fail "an unknown gate was accepted"
fi

printf 'automata_test.sh: ok\n'

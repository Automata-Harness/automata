# Performance, scale and soak budgets

Automata tracks two complementary performance surfaces:

- **Deterministic benchmark corpus** (`docs/benchmarks.md`): six fixture tasks
  reporting pass/fail, cost, wall time and tokens against a committed baseline.
- **Scale and soak gate** (`scripts/perf/scale_bench.py`): repeated (5+ reps)
  measurements of large-session web snapshots, synthetic 10k-event replay,
  server RSS/disk/fd growth and a bounded soak loop. Thresholds live in
  `scripts/perf/thresholds.json`; `--gate` fails on any regression and
  `--soak` runs the bounded recovery/leak loop.

## Workloads and method

1. **Large session snapshot** (`web_state`): start `automata-web`, reset the
   deterministic `long` scenario (96 cells), warm once then time repeated
   `GET /api/state` and `GET /api/tui/state` fetches. Report median/p95 latency,
   payload bytes, server RSS (from `/proc/<pid>/status` VmRSS) and workspace
   state disk bytes.
2. **Large event replay** (`event_replay`): generate 10,000 versioned event
   records, encode/write/read/decode and fold a deterministic projection in
   three reps; report median/p95 latency, event bytes and pass rate. This is a
   synthetic event-volume workload (the durable store's own Python/Rust tests
   cover SQLite specifics; the size gives a repeatable upper-bound check).
3. **Soak** (`--soak`): repeat reset + snapshot fetches and event replay for
   the configured iterations, sampling RSS/fd/disk before and after; fail if
   memory/fd growth exceeds thresholds and verify replay checksum stays stable.

Thresholds are stored in `scripts/perf/thresholds.json` and include p95
latency, payload size, RSS, replay latency/size, soak growth and iteration
count. Runs print JSON and optionally write `--out`; a threshold miss exits 1,
a missing tool exits 2 (never green).

## Baseline and after

The local evidence table in `/tmp/opencode/evidence/QA-03/` records baseline
and post-change runs for the same commit, with medians/p95, RSS, disk and fd
counts. The committed thresholds are the regression contract; the CI
`perf-smoke` job builds the web backend and runs `--mode quick --gate` so a
regression fails before merge/release. Mutation proof:
`--gate --thresholds <tightened-file>` exits 1 on the synthetic regression and
is recorded in the QA-03 evidence.

## Capacity and tuning

Measured capacities are workload-specific and documented with each run. For
large sessions keep the TUI on `/api/tui/state`/`/api/tui/context` (lean
payload), prefer graph warm-up after indexing, and keep `.automata/index` and
session logs on a local disk with enough headroom for WAL growth. Image/log
retention and generated web assets remain ignored runtime data; disk growth in
soak is bounded by the per-run event-log fixture and cleanup. Full browser
memory profiling and long-duration multi-hour soak on stable hardware remain
owner-run production checks; this gate is deterministic and CI-sized.

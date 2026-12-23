# Harness-level Linux 6.12 benchmark

This directory runs the real headless harness (`automata run`) with three
retrieval arms over a curated Linux 6.12 core-kernel workspace:

- `knowledge`: `tools.knowledge.search` (pointer targets + line ranges)
- `naive_db`: `tools.naive_db.search` (SQLite FTS5 40-line windows)
- `naive_grep`: `bash("rg ...")` and sed

The task suite combines KBench retrieval tasks, call-chain tasks, LinuxFLBench
fault-localization reports, and KBench/KGym crash-localization tasks. Pins and
task provenance are stored in `tasks_harness.json`; regenerate it with:

```sh
python3 bench/harness/make_harness_tasks.py
```

The runner uses the live OpenCode Go provider through the active OpenCode
credential in `~/.local/share/opencode/opencode.db`; a loopback proxy in
`opencode_proxy.py` injects the required `x-opencode-session` header.

Run the suite (the `--turns`, `--timeout`, `--effort` and `--cell-timeout`
controls bound a live run; iteration 6 uses `--turns 10 --timeout 90` to match
the prompt's bounded-cell and report-search contract):

```sh
python3 bench/harness/run_harness_benchmark.py --label harness-iteration6 --reps 1 --workers 3 --turns 10 --timeout 90
```

Each arm gets an isolated workspace copy under
`/tmp/opencode/knowledge-harness-bundles/workspaces/` with reflinked kernel
source and its own `.automata/knowledge` index or `.automata/bench/naive.sqlite`
database. Runs are stored under `/tmp/opencode/knowledge-harness-runs/<label>/`;
reports go to `bench/reports/harness-<label>.{json,md}`.

Metrics follow the direct benchmark: task success, mean tokens (harness
weighted spend = 4*fresh_input + 1*cache_read + 2*cache_write + 12*output),
tokens/success, mean calls, calls/success, mean turns, plus retrieval
recall/precision/F1. Each valid row also records the weighted input/output and
reasoning decomposition; timeout rows recover provider usage from the session
SSE bodies (with `token_usage_source=http` and `token_usage_complete=true`) so
timeouts are not counted as free. Tool failures are counted in two separate
layers:

- repl cell failures from `tool_call.finished ok=false`
- inner REPL-Tool failures from `tools.lifecycle.jsonl` `call_failed`

Provider HTTP 402/refusals and harness timeouts are recorded as
infrastructure failures and excluded from valid-arm statistics. Recompute
corrected summaries for existing reports with:

```sh
python3 bench/harness/analyze_iterations.py harness-iteration1 harness-iteration2 harness-iteration3
```

Direct search-quality evaluation (no model required) uses
`eval_search_quality.py`. One-call batch symbol resolution on the call-chain
tasks is measured by `eval_batch_resolve.py`.

Calibrated closeness and the agent-facing pointer contract are checked by
`eval_calibration.py`, which buckets the top result by confidence
(`high`/`medium`/`low`/`none`) and reports top-1/top-5 expected-target
accuracy, score gap, match kind, suggested action and response size:

```sh
AUTOMATA_WORKSPACE_ROOT=/tmp/opencode/linux-kernel-bench \
  python3 bench/harness/eval_calibration.py --limit 10 --budget-tokens 2000 \
  --out bench/reports/knowledge-calibration.json
```

The knowledge tool contract changed in `INDEX_VERSION = 17` and tool `0.3.0`:

- **compact default contract**: `search` returns ~300-600 tokens for limit 5
  (budget 700, default limit 5) with target id/kind/path/range/signature/name,
  compact `match.kind`, `closeness` 0-1, `confidence`, `suggested_action`,
  `answers` and `guidance`; `detail=True` returns the full target/match/scores/
  metadata. `resolve_many` and `node` have compact default results; `node`
  links are flat `{kind,id,name,path,range}` with a 600-token default budget;
- **answer-ready guidance**: `answers` lists answer pointers and caller
  guidance names every high-confidence caller, so one caller search is
  sufficient without a follow-up `node`;
- **report mode**: `search(report=<bug/crash report text>)` strips CPU/PCI/
  software-environment noise, keeps the report's title/symptom/stack lines and
  prefers candidates whose `.c` source path is mentioned in the report;
- `match.kind` distinguishes `exact_symbol`, `exact_path`, `caller`,
  `identifier_mentioned`, `graph` and `lexical`; `identifier_mentioned` is
  capped at `medium/inspect_top`; exact matches and the compact contract keep
  the `tool.toml` and docstring WHEN TO USE / WHEN NOT TO USE / parameters /
  failure-behaviour contract;
- search and `node` use a deterministic code graph with typed edges (`calls`,
  `called_by`, `type_ref`, `macro_ref`, `ops_table`, `includes`) and 2-hop
  spreading activation from lexical/identifier seeds;
- `_fingerprint` now uses a cheap scandir/stat pass with a short TTL cache, so
  ordinary search/node calls do not read every file body during freshness
  checks.

## Research and OpenCode skills used for this pass

- OpenCode V2 docs: [Skills](https://opencode.ai/docs/skills/),
  [Compaction](https://opencode.ai/docs/compaction/),
  [Instructions](https://opencode.ai/docs/instructions/),
  [Agents](https://opencode.ai/docs/agents/),
  [Tools](https://opencode.ai/docs/tools/) (accessed 2026-12-22).
  Skills advertise only id/name/description and load `SKILL.md` bodies and
  references on demand; automata has the equivalent standard Agent Skills
  surface in `.automata/skills` and cross-client `.opencode/skills`.
- Local skills activated while designing this pass: `opencode`,
  `prompt-engineering`, `automata-module-authoring`, `development-contracts`,
  `python-testing-patterns`. Principles applied: smallest instruction, decision
  table, failure modes, context discipline, script-first prompt-second.
- Anthropic, _Writing effective tools for AI agents_ (tool response concision,
  pagination/truncation, actionable errors) and arXiv:2607.06906v2, _The Harness
  Effect_ (prefix caching, compaction, offloaded tool outputs) — accessed
  2026-12-22.

Token accounting notes: the harness weighted spend is
`4*fresh_input + 1*cache_read + 2*cache_write + 12*output`; reasoning is a
subset of output. Timeout rows recover provider usage from the session SSE
bodies (`parse_http_usage`) and report token decomposition fields; an
incomplete row is marked `token_usage_complete=false` rather than silently
reported as free.

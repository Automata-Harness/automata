//! The coordinator's own deterministic helpers.
//!
//! This crate is the bridge between the board script and the components that
//! already own a question. It does not decide what runs: `scripts/coord/dispatch.py`
//! owns the state machine, `automata-plan` owns the plan, and `automata-scheduler` owns
//! readiness and conflict rules. What the board cannot read is the code graph,
//! so [`impact`] opens that one graph and asks the one scheduler's
//! [`ImpactIndex`](automata_scheduler::ImpactIndex) which scopes reach a shared
//! node. It is a bridge, not a second board and not a second scheduler.
//!
//! The binary `automata-coord` is the same helper over stdin and stdout, for a
//! Python board that is stdlib-only and cannot link Rust. See [`impact`] for
//! the wire protocol and the four graph states it reports: `absent` (no
//! the marker's `index/graph.db`), `empty` (a graph with no node), `complete`
//! (every
//! closure held every node the query needed) and `cut` (a closure or the
//! workspace page hit the budget). A scope cut names the scope and its budget:
//! ``the closure for A's scope `src/a/**` was cut at the 1000-node budget
//! (1200 matched)``. A cut of the whole-workspace fallback says `the
//! workspace graph page was cut`. The first two states are not indexed and
//! leave the wave alone; `cut` serializes the overlapping pairs.
//!
//! [`selection`] is the other half of the same seam: `automata_graph::tests` answers
//! which tests can see a change over the graph, and does not run git. This
//! crate resolves a revision to the paths it touched - `tests_for_diff` is the
//! documented entry point - and renders the graph's answer for the command
//! line. The selection is for iteration only; the merge gate runs the full
//! suite, and every rendered answer says so.

#![deny(missing_docs)]

pub mod impact;
pub mod selection;

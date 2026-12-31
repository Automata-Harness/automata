//! Benchmark tasks, their acceptance checks and the four-number report.
//!
//! Every harness this project is compared against is ranked by a published
//! number, and a harness with none is unfalsifiable. This crate is the machine
//! that produces the numbers, and it produces **four** per task, because one
//! cannot say anything useful on its own:
//!
//! | Number | Where it comes from |
//! |---|---|
//! | pass | the task's acceptance check, in [`check`], run over the workspace |
//! | cost | the ledger's settled spend, folded by [`automata_telemetry::cost::CostReport`] |
//! | wall clock | measured around the attempt, in [`executor`] |
//! | tokens | the run's own `model_call` rows: input and output apart |
//!
//! The report ([`report`]) refuses a row that is missing any of them, and a
//! report document whose aggregate disagrees with its rows, so a published
//! figure is one a reader can recompute. `tests/report.rs` is the
//! `a_report_has_four_numbers` evidence.
//!
//! # The parts
//!
//! - [`corpus`]: the task list, `fixtures/bench/corpus.toml`, read as a closed
//!   schema and sorted by id. Each task names a statement, an acceptance check
//!   and the directory that seeds its workspace.
//! - [`check`]: the acceptance checks, as code. Nothing here asks a model, and
//!   nothing spawns a toolchain, so a pass number measures the task and not the
//!   host.
//! - [`executor`]: the seam. `CommandExecutor` runs the shipped harness and
//!   reads the log it wrote; `ReferenceExecutor` plays a recorded attempt so the
//!   machine can be exercised with no model and no network.
//! - [`runner`]: one workspace per task, the check after it, and the rows.
//! - [`report`]: the canonical document, its parser and its aggregate.
//! - [`plan`]: what `--dry-run` prints.
//!
//! # The corpus is a choice, recorded rather than made silently
//!
//! `fixtures/bench/README.md` records what the corpus is and what it is not:
//! six small, data-shaped tasks whose acceptance is a file's content, and not a
//! Terminal-Bench 4.0 mirror. The reasons are stated there: a check that runs no
//! toolchain cannot measure the machine image, and a corpus small enough to run
//! in a wave is the one that will actually be run. Widening it is a later
//! decision, and that document is where it will be argued.
//!
//! # Determinism
//!
//! The reference path reads no clock and no network: the attempt's millis come
//! from the record, the tokens and the settled spend come from the same record,
//! and the checks read files. `tests/runner.rs` runs the corpus twice and
//! compares the report bytes, and `tests/checks.rs` proves every check refuses
//! the unsolved task and accepts the committed solution - so the committed
//! baseline is a regression a `diff` can show rather than an opinion.
//!
//! The live path is the one place a real clock is read. Its argv is tested; its
//! spawn is not, because a test that ran a model would measure the model's mood
//! as much as this crate.
//!
//! # What this crate is not
//!
//! It is not `automata-evals`: an eval asserts what the agent *did* against
//! expectations, and a benchmark task asserts what the workspace *is* against a
//! check, then prices it. It is not `automata-perf`: that crate bounds the harness's
//! own runtime, and this one measures what a task costs a user.

#![deny(missing_docs)]

mod files;

pub mod check;
pub mod corpus;
pub mod error;
pub mod executor;
pub mod plan;
pub mod report;
pub mod runner;

pub use check::{Check, Verdict};
pub use corpus::{Corpus, Task};
pub use error::BenchError;
pub use executor::{Attempt, CommandExecutor, Executor, Reference, ReferenceExecutor, Usage};
pub use plan::{Mode, Plan};
pub use report::{Acceptance, Aggregate, Measurement, Report, Source, TaskReport};
pub use runner::{Outcome, Rejection};

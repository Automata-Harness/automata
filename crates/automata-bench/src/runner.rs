//! Run the selected tasks, one workspace each, and build the report.
//!
//! The loop is deliberately small: seed a workspace from the task's `initial`
//! directory, hand it to the executor, run the task's acceptance check against
//! it, and turn the attempt and the verdict into a [`TaskReport`]. Everything
//! that could differ between two runs is a parameter - the executor, the
//! workspace root and the tasks - so the same corpus and the same recorded
//! attempt produce the same report bytes ([`Report::render`]), which is what the
//! committed baseline is checked against.
//!
//! # A refusal is not a failed task
//!
//! A task that was attempted and not accepted is a measurement: its row carries
//! `accepted=no` and its four numbers, and the run continues. A task whose
//! executor could not produce an attempt (the harness would not start, the run
//! wrote no log) has no numbers, and the run is refused naming the task.
//! Publishing a row of zeroes for it would be the lie this machine exists to
//! avoid.
//!
//! # One credit, defined once
//!
//! `cost_micros` is the ledger's settled weighted tokens converted at
//! [`automata_budget::PoolConfig::default`]'s `tokens_per_credit`. That constant is
//! the pool's, not this crate's: a second conversion here would make the
//! published cost and the budget's own report disagree about what a credit is.

use std::path::Path;

use automata_budget::PoolConfig;

use crate::corpus::Task;
use crate::error::BenchError;
use crate::executor::{Attempt, Executor};
use crate::files::copy_tree;
use crate::report::{Acceptance, Measurement, Report, Source, TaskReport};

/// One task the run attempted and did not accept, with the check's sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejection {
    task: String,
    detail: String,
}

impl Rejection {
    /// The task's id.
    #[must_use]
    pub fn task(&self) -> &str {
        &self.task
    }

    /// What the acceptance check found missing.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

/// A finished run: the report, and the sentence for every task it refused.
#[derive(Clone, Debug)]
pub struct Outcome {
    report: Report,
    rejections: Vec<Rejection>,
}

impl Outcome {
    /// The report, ready to render or write.
    #[must_use]
    pub const fn report(&self) -> &Report {
        &self.report
    }

    /// The tasks the checks did not accept, in id order.
    #[must_use]
    pub fn rejections(&self) -> &[Rejection] {
        &self.rejections
    }
}

/// Seed a fresh workspace from the task's `initial` directory.
///
/// This is the one place a task's files enter a workspace, and both executors
/// see the same tree because of it. A caller can use it directly - a check's
/// own test builds an unsolved workspace with it - and a symlink in a fixture is
/// refused rather than followed (`files::copy_tree`, which is not public).
///
/// # Errors
///
/// [`BenchError::Io`] when a fixture entry cannot be read or copied, and
/// [`BenchError::Corpus`] when an entry is a symlink or neither a file nor a
/// directory.
pub fn seed(task: &Task, workspace: &Path) -> Result<(), BenchError> {
    copy_tree(task.initial(), workspace)
}

/// Run `tasks` and build the report.
///
/// # Errors
///
/// [`BenchError::Io`] or [`BenchError::Corpus`] when a workspace cannot be
/// seeded, and whatever the executor returns when it cannot produce an attempt.
/// A task the check refuses is not an error; it is a [`Rejection`].
pub fn run(
    source: Source,
    provider: &str,
    model: &str,
    tasks: &[&Task],
    executor: &mut impl Executor,
    work: &Path,
) -> Result<Outcome, BenchError> {
    let tokens_per_credit = PoolConfig::default().tokens_per_credit();
    let mut rows = Vec::with_capacity(tasks.len());
    let mut rejections = Vec::new();
    for task in tasks {
        let workspace = work.join(task.id());
        if workspace.exists() {
            return Err(BenchError::CannotRun {
                reason: format!(
                    "the workspace {} already exists; a task gets a fresh tree",
                    workspace.display()
                ),
            });
        }
        seed(task, &workspace)?;
        let attempt = executor.execute(task, &workspace)?;
        let verdict = task.check().run(task, &workspace)?;
        if !verdict.accepted() {
            rejections.push(Rejection {
                task: task.id().to_owned(),
                detail: verdict.detail().to_owned(),
            });
        }
        let acceptance = if verdict.accepted() {
            Acceptance::Accepted
        } else {
            Acceptance::Rejected
        };
        rows.push(TaskReport::new(
            task.id(),
            acceptance,
            measurement(attempt, tokens_per_credit)?,
        ));
    }
    let report = Report::new(source, provider, model, rows)?;
    Ok(Outcome { report, rejections })
}

/// The four numbers, from one attempt and the pool's credit definition.
///
/// # Errors
///
/// [`BenchError::CannotRun`] when the settled spend cannot be priced in
/// micro-credits (see [`crate::executor::Usage::cost_micros`]).
pub fn measurement(attempt: Attempt, tokens_per_credit: u64) -> Result<Measurement, BenchError> {
    Ok(Measurement::new(
        attempt.usage.cost_micros(tokens_per_credit)?,
        attempt.elapsed_ms,
        attempt.usage.input,
        attempt.usage.output,
    ))
}

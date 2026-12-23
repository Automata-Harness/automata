//! How a task is attempted: the seam, the recorded reference and the live child.
//!
//! A benchmark's four numbers are only comparable if every task was tried the
//! same way, so the attempt is a seam ([`Executor`]) with two implementations
//! and no third:
//!
//! - [`CommandExecutor`] is the live half. It runs the shipped harness
//!   (`automata run`) in the task's workspace against a named provider, measures the
//!   wall clock around the child, and then *reads* the session log the run wrote
//!   for what the ledger settled and what the model reported. It invents no
//!   accounting: tokens and cost come from [`automata_telemetry::cost::CostReport`],
//!   the same fold `automata cost` prints, over the same events.
//! - [`ReferenceExecutor`] is the recorded half. It lays the committed solution
//!   for each task over its workspace and returns the attempt recorded in
//!   `fixtures/bench/reference.toml`. It exists so the machine - corpus,
//!   checks, aggregation, report and baseline - can be exercised with no model
//!   and no network, which is what `--dry-run`'s sibling mode and the committed
//!   baseline need. A report it produces says `source reference`, on its face,
//!   so nobody mistakes a recorded attempt for a measurement of a model.
//!
//! # Why the live half reads the log instead of trusting the child
//!
//! `automata run` prints a digest, not a cost. The numbers a benchmark publishes are
//! the ones the ledger settled, so the executor opens the run's own
//! `events.sqlite` read-only through [`automata_store::Store`] and folds it. A run
//! that wrote no log cannot be reported: the executor returns an error naming
//! the task rather than a row of zeroes, because a number nobody measured is not
//! a zero. Nor can a log that records `model_call.finished` rows and no
//! `budget.settled` row: the model answered and the ledger never charged, so the
//! only honest cost is "unknown", and a report that printed zero beside real
//! token spend would look like a free run.
//!
//! # The clock
//!
//! Only [`CommandExecutor`] reads a real clock, and only around the child it
//! spawned; no test executes it (its argv is tested, its spawn is not), and every
//! other attempt carries the millis it was handed. That is what keeps a test
//! from measuring the host.

use automata_core::WORKSPACE_MARKER;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use automata_core::SessionId;
use automata_store::Store;
use automata_telemetry::cost::CostReport;
use serde::Deserialize;

use crate::corpus::Task;
use crate::error::BenchError;
use crate::files::copy_tree;
use crate::report::CREDITS_MICROS_PER_CREDIT;

/// The reference record's schema.
pub const REFERENCE_SCHEMA: &str = "automata.bench.reference/1";

/// How many model calls one task may make.
///
/// The run's own bound; a task that needs more than this is a task the harness
/// is not expected to solve inside one attempt, and the bound is reported with
/// the numbers rather than left to the provider.
pub const SESSION_TURNS: u32 = 24;

/// What a run spent, as the ledger and the provider reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// Prompt tokens over every finished call.
    pub input: u64,
    /// Completion tokens over every finished call.
    pub output: u64,
    /// What the ledger settled, in weighted tokens.
    pub settled: u64,
}

impl Usage {
    /// The settled spend in millionths of a credit.
    ///
    /// One credit is `tokens_per_credit` weighted tokens - the ledger's own
    /// definition, read from [`automata_budget::PoolConfig`] by the caller - and the
    /// micro unit keeps a task that spends a fraction of a credit from rounding
    /// to zero.
    ///
    /// # Errors
    ///
    /// [`BenchError::CannotRun`] when the pool is denominated in zero weighted
    /// tokens (a division by zero is a pool nobody can price), and when the
    /// micro-credits a run settled do not fit a `u64`.
    pub fn cost_micros(self, tokens_per_credit: u64) -> Result<u64, BenchError> {
        if tokens_per_credit == 0 {
            return Err(BenchError::CannotRun {
                reason: String::from(
                    "the pool is denominated in zero weighted tokens, so no credit can be priced",
                ),
            });
        }
        let micros = u128::from(self.settled) * u128::from(CREDITS_MICROS_PER_CREDIT)
            / u128::from(tokens_per_credit);
        u64::try_from(micros).map_err(|_| BenchError::CannotRun {
            reason: format!("{micros} micro-credits do not fit the report's u64"),
        })
    }
}

/// One attempt's two measurements: the wall clock and what it spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// From the task's start to the executor's return, in milliseconds.
    pub elapsed_ms: u64,
    /// What the attempt spent.
    pub usage: Usage,
}

impl Attempt {
    /// An attempt measured at `elapsed_ms` and `usage`.
    #[must_use]
    pub const fn new(elapsed_ms: u64, usage: Usage) -> Self {
        Self { elapsed_ms, usage }
    }
}

/// One way to try a task in its workspace.
///
/// The runner seeds the workspace from the task's `initial` directory before it
/// calls [`Executor::execute`], so both implementations see the same starting
/// tree and a check's "the input did not change" comparison means the same thing
/// in each.
pub trait Executor {
    /// Try `task` in `workspace`, or refuse with the reason it could not.
    ///
    /// # Errors
    ///
    /// A refusal that names the task: the harness could not start, the run wrote
    /// no log, or the reference record for it is missing.
    fn execute(&mut self, task: &Task, workspace: &Path) -> Result<Attempt, BenchError>;
}

// ----------------------------------------------------------- recorded attempt

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceFile {
    schema: String,
    provider: String,
    model: String,
    note: String,
    task: Vec<ReferenceTask>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceTask {
    id: String,
    wall_ms: u64,
    tokens_in: u64,
    tokens_out: u64,
    settled: u64,
}

/// The recorded reference attempts, by task id.
#[derive(Clone, Debug)]
pub struct Reference {
    provider: String,
    model: String,
    note: String,
    attempts: BTreeMap<String, Attempt>,
}

impl Reference {
    /// Read and validate a reference record.
    ///
    /// # Errors
    ///
    /// [`BenchError::Io`] when the file cannot be read and
    /// [`BenchError::Corpus`] when it is not the schema, carries no note,
    /// repeats an id or names a malformed one.
    pub fn load(path: &Path) -> Result<Self, BenchError> {
        let text = std::fs::read_to_string(path).map_err(|error| BenchError::Io {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
        let file: ReferenceFile = toml::from_str(&text).map_err(|error| BenchError::Corpus {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
        if file.schema != REFERENCE_SCHEMA {
            return Err(BenchError::Corpus {
                path: path.to_path_buf(),
                reason: format!(
                    "schema is {:?} and this build reads {REFERENCE_SCHEMA:?}",
                    file.schema
                ),
            });
        }
        if file.note.trim().is_empty() {
            return Err(BenchError::Corpus {
                path: path.to_path_buf(),
                reason: String::from(
                    "the record carries no note; a recorded number without its provenance \
                     reads as a measurement",
                ),
            });
        }
        let mut attempts = BTreeMap::new();
        for row in file.task {
            if !crate::corpus::valid_id(&row.id) {
                return Err(BenchError::Corpus {
                    path: path.to_path_buf(),
                    reason: format!("task id {:?} is not a task id this machine writes", row.id),
                });
            }
            let attempt = Attempt::new(
                row.wall_ms,
                Usage {
                    input: row.tokens_in,
                    output: row.tokens_out,
                    settled: row.settled,
                },
            );
            if attempts.insert(row.id.clone(), attempt).is_some() {
                return Err(BenchError::Corpus {
                    path: path.to_path_buf(),
                    reason: format!("task {:?} appears twice", row.id),
                });
            }
        }
        Ok(Self {
            provider: file.provider,
            model: file.model,
            note: file.note,
            attempts,
        })
    }

    /// The provider a reference report names.
    #[must_use]
    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// The model a reference report names.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// What the numbers are, in the record's own words.
    #[must_use]
    pub fn note(&self) -> &str {
        &self.note
    }

    /// Refuse a task this record cannot attempt, before a workspace is made.
    ///
    /// # Errors
    ///
    /// [`BenchError::CannotRun`] naming the first task with no record or no
    /// committed solution.
    pub fn covers(&self, tasks: &[&Task]) -> Result<(), BenchError> {
        for task in tasks {
            if !self.attempts.contains_key(task.id()) {
                return Err(BenchError::CannotRun {
                    reason: format!(
                        "the reference record has no attempt for task {:?}",
                        task.id()
                    ),
                });
            }
            let solution = solution_dir(task);
            if !solution.is_dir() {
                return Err(BenchError::CannotRun {
                    reason: format!(
                        "task {:?} has no reference solution at {}",
                        task.id(),
                        solution.display()
                    ),
                });
            }
        }
        Ok(())
    }
}

/// The recorded attempt: lay the committed solution over the workspace.
#[derive(Clone, Debug)]
pub struct ReferenceExecutor {
    reference: Reference,
}

impl ReferenceExecutor {
    /// An executor over `reference`.
    #[must_use]
    pub const fn new(reference: Reference) -> Self {
        Self { reference }
    }

    /// The record this executor plays.
    #[must_use]
    pub const fn reference(&self) -> &Reference {
        &self.reference
    }
}

impl Executor for ReferenceExecutor {
    fn execute(&mut self, task: &Task, workspace: &Path) -> Result<Attempt, BenchError> {
        let attempt = self
            .reference
            .attempts
            .get(task.id())
            .copied()
            .ok_or_else(|| BenchError::CannotRun {
                reason: format!(
                    "the reference record has no attempt for task {:?}",
                    task.id()
                ),
            })?;
        let solution = solution_dir(task);
        if !solution.is_dir() {
            return Err(BenchError::CannotRun {
                reason: format!(
                    "task {:?} has no reference solution at {}",
                    task.id(),
                    solution.display()
                ),
            });
        }
        copy_tree(&solution, workspace)?;
        Ok(attempt)
    }
}

/// The directory a task's committed solution lives in, beside its `initial`.
fn solution_dir(task: &Task) -> PathBuf {
    task.initial().parent().map_or_else(
        || task.initial().join("solution"),
        |parent| parent.join("solution"),
    )
}

// -------------------------------------------------------------- live attempt

/// The live half: `automata run` in the task's workspace, then the log it wrote.
#[derive(Clone, Debug)]
pub struct CommandExecutor {
    program: PathBuf,
    provider: String,
    model: Option<String>,
    scratch: PathBuf,
}

impl CommandExecutor {
    /// A live executor that runs `program` (the harness's `automata` binary).
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        provider: impl Into<String>,
        model: Option<String>,
        scratch: impl Into<PathBuf>,
    ) -> Self {
        Self {
            program: program.into(),
            provider: provider.into(),
            model,
            scratch: scratch.into(),
        }
    }

    /// The argv the live attempt runs, `program` included.
    ///
    /// Exposed so the contract with `automata run` is a test and not a comment: the
    /// statement is one argument, the workspace is `--root`, the session is a
    /// full identifier so its directory spelling is known, and the model is
    /// named only when the operator named one.
    #[must_use]
    pub fn argv(&self, task: &Task, workspace: &Path, session: &SessionId) -> Vec<String> {
        let mut argv = vec![
            self.program.display().to_string(),
            String::from("run"),
            task.statement().to_owned(),
            String::from("--provider"),
            self.provider.clone(),
            String::from("--root"),
            workspace.display().to_string(),
            String::from("--session"),
            session.to_string(),
            String::from("--turns"),
            SESSION_TURNS.to_string(),
        ];
        if let Some(model) = &self.model {
            argv.push(String::from("--model"));
            argv.push(model.clone());
        }
        argv
    }

    /// The session log a live attempt writes.
    #[must_use]
    pub fn log_path(workspace: &Path, session: &SessionId) -> PathBuf {
        workspace
            .join(WORKSPACE_MARKER)
            .join("sessions")
            .join(session.to_string())
            .join("events.sqlite")
    }
}

impl Executor for CommandExecutor {
    fn execute(&mut self, task: &Task, workspace: &Path) -> Result<Attempt, BenchError> {
        let session = SessionId::generate();
        let argv = self.argv(task, workspace, &session);
        let started = Instant::now();
        let output = Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .map_err(|error| BenchError::Executor {
                task: task.id().to_owned(),
                reason: format!("{} could not start: {error}", self.program.display()),
            })?;
        let elapsed_ms =
            u64::try_from(started.elapsed().as_millis()).map_err(|_| BenchError::Executor {
                task: task.id().to_owned(),
                reason: String::from("the wall clock passed the u64 ceiling"),
            })?;
        match output.status.code() {
            None => {
                return Err(BenchError::Executor {
                    task: task.id().to_owned(),
                    reason: String::from("the run ended on a signal, so it produced no result"),
                });
            }
            Some(2) => {
                return Err(BenchError::Executor {
                    task: task.id().to_owned(),
                    reason: format!(
                        "the harness refused to run: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ),
                });
            }
            Some(_) => {}
        }
        let log = Self::log_path(workspace, &session);
        let usage = read_usage(&log, &self.scratch).map_err(|error| BenchError::Executor {
            task: task.id().to_owned(),
            reason: error.to_string(),
        })?;
        Ok(Attempt::new(elapsed_ms, usage))
    }
}

/// Fold a run's session log into the numbers the ledger recorded.
///
/// The log is opened read-only through the store's verified open, so a copy of
/// the log is what SQLite reads and the run's own files are untouched. Public
/// because this is the half a test can exercise without a model: write a log,
/// read the four numbers back.
///
/// # Errors
///
/// [`BenchError::Log`] when the log is missing, is not this build's schema, or
/// cannot be read, and when it records finished model calls but no budget
/// settlement - the cost is unknown then, and an unknown cost is refused rather
/// than printed as zero. A log with no model call at all is a real zero: nothing
/// was spent.
pub fn read_usage(log: &Path, scratch: &Path) -> Result<Usage, BenchError> {
    let store = Store::open_verified_read_only(log, scratch).map_err(|error| BenchError::Log {
        path: log.to_path_buf(),
        reason: error.to_string(),
    })?;
    let events = store.read_all().map_err(|error| BenchError::Log {
        path: log.to_path_buf(),
        reason: error.to_string(),
    })?;
    let report = CostReport::project(&events);
    // A model answered and nothing settled: the cost is unknown, not zero. This
    // is the unit test's property and the live run's guarantee - `automata run`
    // writes one settlement per model call, so a log without one was cut short
    // or written by a different producer, and pricing it at zero would publish
    // a free-looking run beside real token spend.
    let answered: u64 = report.models().iter().map(|model| model.finished).sum();
    let settlements: u64 = report.runs().iter().map(|run| run.settlements).sum();
    if answered > 0 && settlements == 0 {
        return Err(BenchError::Log {
            path: log.to_path_buf(),
            reason: format!(
                "the log records {answered} finished model call(s) and no budget \
                 settlement; a cost the ledger never recorded is unknown, not zero"
            ),
        });
    }
    Ok(Usage {
        input: report.input(),
        output: report.output(),
        settled: report.settled(),
    })
}

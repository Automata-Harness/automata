//! The typed refusals, each naming the artifact it could not read.
//!
//! A benchmark that guessed would publish a number nobody can check, so every
//! refusal here names the file, the task or the field. [`BenchError::MissingNumber`]
//! is the one the four-number contract turns on: a report that lost a number is
//! refused with that number's name, never read as zero.
//!
//! The codes are stable because a shell script and a reviewer both match on
//! them, and the gate convention is unchanged: a refusal is an exit code, and
//! the message is what makes it actionable.

use std::path::PathBuf;

use thiserror::Error;

/// Every way the benchmark machine can refuse to produce a number.
#[derive(Debug, Error)]
pub enum BenchError {
    /// The corpus is not the schema it claims, or one of its tasks is malformed.
    #[error("corpus {path}: {reason}")]
    Corpus {
        /// The directory or file that failed.
        path: PathBuf,
        /// What about it is wrong.
        reason: String,
    },

    /// A subset of zero was asked for.
    #[error("a subset of zero tasks measures nothing; ask for at least one")]
    SubsetZero,

    /// More tasks were asked for than the corpus holds.
    #[error("the subset asks for {asked} tasks and the corpus holds {held}")]
    SubsetTooLarge {
        /// How many tasks were asked for.
        asked: usize,
        /// How many the corpus holds.
        held: usize,
    },

    /// A task names an acceptance check this build does not implement.
    #[error(
        "task {task}: the corpus names the check {check:?}, and no check is registered under that name"
    )]
    UnknownCheck {
        /// The task whose corpus row names it.
        task: String,
        /// The name the row carries.
        check: String,
    },

    /// A report row is missing one of the numbers the machine must produce.
    #[error(
        "task {task}: {number} is absent from the report; a number the machine \
         did not measure is not a zero"
    )]
    MissingNumber {
        /// The task whose row lost it.
        task: String,
        /// The name of the absent field.
        number: &'static str,
    },

    /// A line of the report document could not be read.
    #[error("report line {line}: {field}: {reason}")]
    Document {
        /// The 1-based line number.
        line: usize,
        /// The record or field the line belongs to.
        field: &'static str,
        /// What is wrong with it.
        reason: String,
    },

    /// A report's derived line disagrees with the task rows it summarises.
    #[error("the report says {field} = {stated} and the task rows derive {derived}")]
    AggregateMismatch {
        /// Which aggregate field disagrees.
        field: &'static str,
        /// What the document states.
        stated: String,
        /// What the rows produce.
        derived: String,
    },

    /// Writing the report would replace an existing baseline.
    #[error(
        "{path} already exists; writing it would replace the baseline. Pass \
         --force to replace it deliberately"
    )]
    BaselineExists {
        /// The path that already exists.
        path: PathBuf,
    },

    /// The machine could not run at all.
    #[error("cannot run: {reason}")]
    CannotRun {
        /// What is missing, and what the operator can do about it.
        reason: String,
    },

    /// A file the machine had to read is missing or unreadable.
    #[error("cannot read {path}: {reason}")]
    Io {
        /// The path it tried.
        path: PathBuf,
        /// The operating system's reason.
        reason: String,
    },

    /// The executor could not produce an attempt.
    #[error("the executor could not run task {task}: {reason}")]
    Executor {
        /// The task it failed on.
        task: String,
        /// What the child reported.
        reason: String,
    },

    /// The recorded session log could not be read, so no number can be derived.
    #[error("the session log {path}: {reason}")]
    Log {
        /// The log path.
        path: PathBuf,
        /// What the store reported.
        reason: String,
    },
}

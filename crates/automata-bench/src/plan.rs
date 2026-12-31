//! The dry-run plan: what a run would do, and nothing else.
//!
//! `--dry-run` exists so the runner can be exercised in a gate with no model
//! call and no network. It validates the corpus and the selection exactly as a
//! real run does - so a mistyped task, an unknown check or `--subset 0` is
//! refused here too - and then prints the plan instead of attempting anything.
//! No workspace is created and no executor is constructed: this module's only
//! input is the corpus and the selection, never an [`crate::executor::Executor`],
//! so the dry-run path cannot reach one. `tests/cli.rs` drives `--dry-run` in a
//! process and asserts the scratch root is still empty afterwards, which is the
//! observable half of that claim.
//!
//! The plan is a document, not a log line: one record per line, canonical order,
//! so a reader can compare two plans with a diff. It is not the report and does
//! not pretend to be: it carries no numbers, because a dry run measured nothing.

use std::fmt;

use crate::corpus::Task;

/// Which executor a real run would use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// `automata run` against the named provider.
    Live,
    /// The recorded reference attempt.
    Reference,
}

impl Mode {
    /// The word the plan carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Reference => "reference",
        }
    }
}

/// What `--dry-run` prints.
#[derive(Clone, Debug)]
pub struct Plan<'a> {
    mode: Mode,
    provider: String,
    model: String,
    total: usize,
    selected: Vec<&'a Task>,
}

impl<'a> Plan<'a> {
    /// A plan for `selected` out of `total` tasks.
    #[must_use]
    pub fn new(
        mode: Mode,
        provider: impl Into<String>,
        model: impl Into<String>,
        total: usize,
        selected: Vec<&'a Task>,
    ) -> Self {
        Self {
            mode,
            provider: provider.into(),
            model: model.into(),
            total,
            selected,
        }
    }

    /// How many tasks the plan would run.
    #[must_use]
    pub const fn selected(&self) -> usize {
        self.selected.len()
    }

    /// The plan's canonical text.
    #[must_use]
    pub fn render(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Plan<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "schema automata.bench.plan/1")?;
        writeln!(formatter, "mode {}", self.mode.as_str())?;
        writeln!(formatter, "provider {}", self.provider)?;
        writeln!(formatter, "model {}", self.model)?;
        writeln!(formatter, "corpus {} tasks", self.total)?;
        writeln!(formatter, "selected {} tasks", self.selected.len())?;
        for task in &self.selected {
            writeln!(
                formatter,
                "task id={} check={} initial={}",
                task.id(),
                task.check().as_str(),
                task.initial().display()
            )?;
        }
        writeln!(
            formatter,
            "dry-run: nothing attempted; no executor started, no model call, no network"
        )
    }
}

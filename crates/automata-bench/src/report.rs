//! The report: four numbers per task, then the aggregate a diff can read.
//!
//! A benchmark is published by its numbers, so the document is the artifact and
//! not a log: [`Report::render`] prints a canonical text and [`parse`] reads it
//! back. The parser enforces the schema, the four numbers on every row, the
//! task order and the aggregate; a hand edit that keeps all of those consistent
//! is accepted and re-rendered in canonical order, and one that breaks any of
//! them is refused. The committed baseline at `fixtures/bench/baseline.txt` is
//! therefore a regression a `diff` can show.
//!
//! # The four numbers
//!
//! 1. **Pass** - `accepted`, decided by a task's acceptance check
//!    ([`crate::check`]), never by a model. A task that failed is a number, not
//!    a missing one.
//! 2. **Cost** - `cost_micros`: what the budget ledger settled, in millionths of
//!    a credit. The ledger's unit is weighted tokens and one credit is
//!    [`CREDITS_MICROS_PER_CREDIT`] micros, so a task that spends a fraction of
//!    a credit is not rounded to zero. No price is invented: the log records no
//!    currency, so the report says so in [`CURRENCY_NOT_RECORDED`] and prints
//!    `not-recorded` where a currency would go.
//! 3. **Wall clock** - `wall_ms`, from the task's start to its accepted result.
//! 4. **Tokens** - `tokens_in` and `tokens_out` apart, because they price
//!    differently and because context discipline shows up in the input column.
//!
//! [`NUMBERS`] is the closed list, and [`parse`] refuses a task row that
//! is missing any of them with [`BenchError::MissingNumber`] naming the field.
//! A missing number is never defaulted to zero: zero is a measurement ("the
//! model spent no tokens") and absence is not.
//!
//! # The aggregate is derived, and the document is held to it
//!
//! [`Aggregate`] is computed from the task rows on every read; the report does
//! not store it. The document carries it so a reader does not have to add
//! columns up, and [`parse`] recomputes it and refuses a document whose
//! aggregate disagrees with the rows. A stored aggregate that nobody checked is
//! how a report starts lying after one row is edited.
//!
//! # Why no float
//!
//! Every number here is an integer, and the mean and median are floor division.
//! A float would render differently on another platform and make the baseline a
//! host-dependent artifact. Means and sums are `u128`; the machine creates one
//! directory per task, so a corpus large enough to overflow `u128` cannot be run
//! on any host this crate targets, and the arithmetic is stated rather than
//! saturated.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::error::BenchError;

/// The report schema this build writes and reads.
pub const SCHEMA: &str = "automata.bench/1";

/// The unit `cost_micros` is in.
pub const COST_UNIT: &str = "credits-micros";

/// Millionths in one credit: the ledger's credit, not a second accounting.
pub const CREDITS_MICROS_PER_CREDIT: u64 = 1_000_000;

/// The price the report cannot print, in the fold's own words.
///
/// `automata_budget` charges weighted tokens and credits, and no event records a
/// price, so a currency would be a number the machine invented. This is the
/// same absence `automata_telemetry::cost::NOT_RECORDED` states for the session
/// report, and `tests/report.rs` holds the two sentences to each other.
pub const CURRENCY_NOT_RECORDED: &str = "the budget ledger records weighted tokens, not a currency";

/// The word the `currency` header carries when none is recorded.
///
/// The report says the absence on its face instead of leaving a reader to assume
/// the cost is complete, and `parse` accepts no other value: this build cannot
/// measure one, so a report from another build that could is a schema change.
pub const CURRENCY: &str = "not-recorded";

/// The four numbers, with tokens as two columns because they price differently.
///
/// "Pass" is `accepted`; the other three are `cost_micros`, `wall_ms` and the
/// `tokens_in`/`tokens_out` pair. The list is the parser's contract: a task row
/// missing any name here is refused.
pub const NUMBERS: [&str; 5] = [
    "accepted",
    "cost_micros",
    "wall_ms",
    "tokens_in",
    "tokens_out",
];

/// Where the numbers came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A run of the shipped harness against a model.
    Live,
    /// The recorded reference attempt, which exercises the machine only.
    Reference,
}

impl Source {
    /// The word the document carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Reference => "reference",
        }
    }

    fn parse(name: &str, line: usize) -> Result<Self, BenchError> {
        match name {
            "live" => Ok(Self::Live),
            "reference" => Ok(Self::Reference),
            other => Err(document(
                line,
                "source",
                format!("{other:?} is not `live` or `reference`"),
            )),
        }
    }
}

/// The numbers one task produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurement {
    cost_micros: u64,
    wall_ms: u64,
    tokens_in: u64,
    tokens_out: u64,
}

impl Measurement {
    /// The four measured numbers of one task.
    #[must_use]
    pub const fn new(cost_micros: u64, wall_ms: u64, tokens_in: u64, tokens_out: u64) -> Self {
        Self {
            cost_micros,
            wall_ms,
            tokens_in,
            tokens_out,
        }
    }

    /// What the ledger settled, in millionths of a credit.
    #[must_use]
    pub const fn cost_micros(self) -> u64 {
        self.cost_micros
    }

    /// From the task's start to its accepted result.
    #[must_use]
    pub const fn wall_ms(self) -> u64 {
        self.wall_ms
    }

    /// Prompt tokens.
    #[must_use]
    pub const fn tokens_in(self) -> u64 {
        self.tokens_in
    }

    /// Completion tokens.
    #[must_use]
    pub const fn tokens_out(self) -> u64 {
        self.tokens_out
    }
}

/// Whether a task's acceptance check accepted the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acceptance {
    /// The check accepted the task.
    Accepted,
    /// The check refused the task.
    Rejected,
}

impl Acceptance {
    /// Whether this acceptance is accepted.
    #[must_use]
    pub const fn accepted(self) -> bool {
        matches!(self, Self::Accepted)
    }

    /// The wire word for this acceptance.
    const fn word(self) -> &'static str {
        match self {
            Self::Accepted => "yes",
            Self::Rejected => "no",
        }
    }
}

/// One task's verdict and its four numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskReport {
    task: String,
    acceptance: Acceptance,
    measurement: Measurement,
}

impl TaskReport {
    /// A task's verdict and measurement.
    #[must_use]
    pub fn new(task: impl Into<String>, acceptance: Acceptance, measurement: Measurement) -> Self {
        Self {
            task: task.into(),
            acceptance,
            measurement,
        }
    }

    /// The task's id.
    #[must_use]
    pub fn task(&self) -> &str {
        &self.task
    }

    /// Whether the acceptance check accepted the result.
    #[must_use]
    pub const fn accepted(&self) -> bool {
        self.acceptance.accepted()
    }

    /// The four numbers.
    #[must_use]
    pub const fn measurement(&self) -> Measurement {
        self.measurement
    }
}

/// One quantity's mean and median, across the tasks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Means {
    cost_micros: u128,
    wall_ms: u128,
    tokens_in: u128,
    tokens_out: u128,
}

impl Means {
    /// Mean micro-credits per task.
    #[must_use]
    pub const fn cost_micros(self) -> u128 {
        self.cost_micros
    }

    /// Mean wall clock, in milliseconds per task.
    #[must_use]
    pub const fn wall_ms(self) -> u128 {
        self.wall_ms
    }

    /// Mean prompt tokens per task.
    #[must_use]
    pub const fn tokens_in(self) -> u128 {
        self.tokens_in
    }

    /// Mean completion tokens per task.
    #[must_use]
    pub const fn tokens_out(self) -> u128 {
        self.tokens_out
    }
}

/// The aggregate of a report's task rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aggregate {
    tasks: usize,
    accepted: usize,
    mean: Means,
    median: Means,
    cost_per_point_micros: Option<u128>,
}

impl Aggregate {
    /// Derive the aggregate, or `None` when there are no rows.
    ///
    /// `cost_per_point_micros` is `None` when no task was accepted: a cost per
    /// accepted point is undefined then, and undefined is not zero. The ratio is
    /// `total_cost_micros * tasks / (100 * accepted)`, which is the figure the
    /// item compares harnesses by: 55% for $1.04 is 1.04/55, and 66% for $14.19
    /// is 14.19/66, so the ratio is what maps a harness onto the published
    /// spread.
    #[must_use]
    pub fn of(tasks: &[TaskReport]) -> Option<Self> {
        let count = tasks.len();
        if count == 0 {
            return None;
        }
        let accepted = tasks.iter().filter(|task| task.accepted()).count();
        let mut costs = Vec::with_capacity(count);
        let mut walls = Vec::with_capacity(count);
        let mut inputs = Vec::with_capacity(count);
        let mut outputs = Vec::with_capacity(count);
        let mut total_cost = 0_u128;
        for task in tasks {
            let measurement = task.measurement;
            costs.push(measurement.cost_micros);
            walls.push(measurement.wall_ms);
            inputs.push(measurement.tokens_in);
            outputs.push(measurement.tokens_out);
            total_cost += u128::from(measurement.cost_micros);
        }
        let cost_per_point_micros = if accepted == 0 {
            None
        } else {
            Some(total_cost * count as u128 / (100 * accepted as u128))
        };
        Some(Self {
            tasks: count,
            accepted,
            mean: Means {
                cost_micros: mean(&costs),
                wall_ms: mean(&walls),
                tokens_in: mean(&inputs),
                tokens_out: mean(&outputs),
            },
            median: Means {
                cost_micros: median(&mut costs),
                wall_ms: median(&mut walls),
                tokens_in: median(&mut inputs),
                tokens_out: median(&mut outputs),
            },
            cost_per_point_micros,
        })
    }

    /// How many tasks the aggregate covers.
    #[must_use]
    pub const fn tasks(self) -> usize {
        self.tasks
    }

    /// How many of them were accepted.
    #[must_use]
    pub const fn accepted(self) -> usize {
        self.accepted
    }

    /// The mean of each number.
    #[must_use]
    pub const fn mean(self) -> Means {
        self.mean
    }

    /// The median of each number.
    #[must_use]
    pub const fn median(self) -> Means {
        self.median
    }

    /// Cost in micro-credits per accepted point, or `None` when nothing passed.
    #[must_use]
    pub const fn cost_per_point_micros(self) -> Option<u128> {
        self.cost_per_point_micros
    }

    /// The aggregate of no rows.
    ///
    /// Only a [`Report`] with no rows can reach it, and that report cannot be
    /// built; the value exists so the accessor needs no panic.
    const fn empty() -> Self {
        Self {
            tasks: 0,
            accepted: 0,
            mean: Means {
                cost_micros: 0,
                wall_ms: 0,
                tokens_in: 0,
                tokens_out: 0,
            },
            median: Means {
                cost_micros: 0,
                wall_ms: 0,
                tokens_in: 0,
                tokens_out: 0,
            },
            cost_per_point_micros: None,
        }
    }
}

/// A benchmark run's numbers, in the canonical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    source: Source,
    provider: String,
    model: String,
    tasks: Vec<TaskReport>,
}

impl Report {
    /// Build a report from its rows.
    ///
    /// # Errors
    ///
    /// [`BenchError::CannotRun`] when the rows are empty, repeat a task id, or
    /// name no provider or model.
    pub fn new(
        source: Source,
        provider: impl Into<String>,
        model: impl Into<String>,
        mut tasks: Vec<TaskReport>,
    ) -> Result<Self, BenchError> {
        let provider = provider.into();
        let model = model.into();
        if tasks.is_empty() {
            return Err(BenchError::CannotRun {
                reason: String::from("a report of zero tasks is not a measurement"),
            });
        }
        tasks.sort_by(|left, right| left.task.cmp(&right.task));
        for pair in tasks.windows(2) {
            if pair[0].task == pair[1].task {
                return Err(BenchError::CannotRun {
                    reason: format!("task {:?} appears twice in the report", pair[0].task),
                });
            }
        }
        if provider.trim().is_empty() {
            return Err(BenchError::CannotRun {
                reason: String::from(
                    "a report names no provider; a number with no model is not comparable",
                ),
            });
        }
        if model.trim().is_empty() {
            return Err(BenchError::CannotRun {
                reason: String::from(
                    "a report names no model; a number with no model is not comparable",
                ),
            });
        }
        Ok(Self {
            source,
            provider,
            model,
            tasks,
        })
    }

    /// Where the numbers came from.
    #[must_use]
    pub const fn source(&self) -> Source {
        self.source
    }

    /// The provider the numbers were measured against.
    #[must_use]
    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// The model the numbers were measured against.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The task rows, in id order.
    #[must_use]
    pub fn tasks(&self) -> &[TaskReport] {
        &self.tasks
    }

    /// The aggregate, derived from the rows on every call.
    #[must_use]
    pub fn aggregate(&self) -> Aggregate {
        // A `Report` refuses empty rows in `new`, so the fallback is
        // unreachable there; it exists so this accessor has no panic.
        Aggregate::of(&self.tasks).unwrap_or_else(Aggregate::empty)
    }

    /// The canonical document.
    #[must_use]
    pub fn render(&self) -> String {
        self.to_string()
    }

    /// Write the canonical document, refusing to replace a baseline by accident.
    ///
    /// # Errors
    ///
    /// [`BenchError::BaselineExists`] when `path` exists, and
    /// [`BenchError::Io`] when the file cannot be written.
    pub fn write(&self, path: &Path) -> Result<(), BenchError> {
        if path.exists() {
            return Err(BenchError::BaselineExists {
                path: path.to_path_buf(),
            });
        }
        self.store(path)
    }

    /// Write the canonical document, replacing an existing baseline deliberately.
    ///
    /// # Errors
    ///
    /// [`BenchError::Io`] when the file cannot be written.
    pub fn overwrite(&self, path: &Path) -> Result<(), BenchError> {
        self.store(path)
    }

    fn store(&self, path: &Path) -> Result<(), BenchError> {
        std::fs::write(path, self.render()).map_err(|error| BenchError::Io {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "schema {SCHEMA}")?;
        writeln!(formatter, "source {}", self.source.as_str())?;
        writeln!(formatter, "provider {}", self.provider)?;
        writeln!(formatter, "model {}", self.model)?;
        writeln!(formatter, "cost_unit {COST_UNIT}")?;
        writeln!(formatter, "currency {CURRENCY}")?;
        writeln!(formatter, "tasks {}", self.tasks.len())?;
        let aggregate = self.aggregate();
        writeln!(formatter, "accepted {}", aggregate.accepted())?;
        for task in &self.tasks {
            let measurement = task.measurement;
            writeln!(
                formatter,
                "task id={} accepted={} cost_micros={} wall_ms={} tokens_in={} tokens_out={}",
                task.task,
                task.acceptance.word(),
                measurement.cost_micros,
                measurement.wall_ms,
                measurement.tokens_in,
                measurement.tokens_out,
            )?;
        }
        writeln!(
            formatter,
            "aggregate pass_rate {}/{}",
            aggregate.accepted(),
            aggregate.tasks()
        )?;
        for (name, means) in [("mean", aggregate.mean()), ("median", aggregate.median())] {
            writeln!(
                formatter,
                "aggregate {name} cost_micros={} wall_ms={} tokens_in={} tokens_out={}",
                means.cost_micros, means.wall_ms, means.tokens_in, means.tokens_out,
            )?;
        }
        match aggregate.cost_per_point_micros() {
            Some(value) => writeln!(formatter, "aggregate cost_per_point_micros {value}")?,
            None => writeln!(formatter, "aggregate cost_per_point_micros not-computed")?,
        }
        Ok(())
    }
}

/// Read a report document back.
///
/// The aggregate lines are recomputed from the task rows and compared, so a
/// document whose summary disagrees with its rows is refused; one that keeps
/// them consistent is accepted and re-rendered canonically.
///
/// # Errors
///
/// [`BenchError::Document`] when a line is not the schema, a record is unknown,
/// duplicated or malformed, or a task row is missing a number;
/// [`BenchError::AggregateMismatch`] when a stated count or aggregate disagrees
/// with the rows; and [`BenchError::MissingNumber`] naming the absent number.
pub fn parse(text: &str) -> Result<Report, BenchError> {
    let mut header: BTreeMap<Field, (usize, String)> = BTreeMap::new();
    let mut aggregates: BTreeMap<&'static str, (usize, String)> = BTreeMap::new();
    let mut tasks: Vec<TaskReport> = Vec::new();
    let mut stage = Stage::Header;
    let mut seen_schema = false;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.trim_end();
        if line.is_empty() {
            continue;
        }
        if !seen_schema {
            if line != format!("schema {SCHEMA}") {
                return Err(document(
                    number,
                    "schema",
                    format!("the first line must be `schema {SCHEMA}`"),
                ));
            }
            seen_schema = true;
            continue;
        }
        let Some((kind, rest)) = line.split_once(' ') else {
            return Err(document(
                number,
                "record",
                String::from("a line is a record name and a space-separated body"),
            ));
        };
        match kind {
            "schema" => {
                return Err(document(
                    number,
                    "schema",
                    String::from("the schema appears once, on the first line"),
                ));
            }
            "task" => parse_task_record(&mut tasks, &mut stage, number, rest)?,
            "aggregate" => parse_aggregate_record(&mut aggregates, &mut stage, number, rest)?,
            other => parse_header_record(&mut header, stage, number, other, rest)?,
        }
    }
    if !seen_schema {
        return Err(document(1, "schema", String::from("the document is empty")));
    }
    let report = build_report(&header, tasks)?;
    check_aggregates(&aggregates, &report)?;
    Ok(report)
}

/// One `task` line: the row, and the order it must keep.
fn parse_task_record(
    tasks: &mut Vec<TaskReport>,
    stage: &mut Stage,
    number: usize,
    rest: &str,
) -> Result<(), BenchError> {
    if *stage == Stage::Aggregate {
        return Err(document(
            number,
            "task",
            String::from("a task line after the aggregate; rows come first"),
        ));
    }
    *stage = Stage::Tasks;
    let task = parse_task(number, rest)?;
    if let Some(previous) = tasks.last()
        && previous.task >= task.task
    {
        return Err(document(
            number,
            "task",
            String::from("task ids must be unique and in ascending order"),
        ));
    }
    tasks.push(task);
    Ok(())
}

/// One `aggregate` line, kept until the rows are in and it can be compared.
fn parse_aggregate_record(
    aggregates: &mut BTreeMap<&'static str, (usize, String)>,
    stage: &mut Stage,
    number: usize,
    rest: &str,
) -> Result<(), BenchError> {
    *stage = Stage::Aggregate;
    let Some((name, body)) = rest.split_once(' ') else {
        return Err(document(
            number,
            "aggregate",
            String::from("an aggregate line names a quantity and its values"),
        ));
    };
    let field = match name {
        "pass_rate" => "pass_rate",
        "mean" => "mean",
        "median" => "median",
        "cost_per_point_micros" => "cost_per_point_micros",
        other => {
            return Err(document(
                number,
                "aggregate",
                format!("{other:?} is not an aggregate this schema knows"),
            ));
        }
    };
    if aggregates
        .insert(field, (number, body.to_owned()))
        .is_some()
    {
        return Err(document(
            number,
            "aggregate",
            format!("the {field} line appears twice"),
        ));
    }
    Ok(())
}

/// One header field, which must come before the task rows.
fn parse_header_record(
    header: &mut BTreeMap<Field, (usize, String)>,
    stage: Stage,
    number: usize,
    kind: &str,
    rest: &str,
) -> Result<(), BenchError> {
    if stage != Stage::Header {
        return Err(document(
            number,
            "header",
            format!("the header field {kind:?} appears after the task rows"),
        ));
    }
    let Some(field) = Field::of(kind) else {
        return Err(document(
            number,
            "record",
            format!("{kind:?} is not a record this schema knows"),
        ));
    };
    if header.insert(field, (number, rest.to_owned())).is_some() {
        return Err(document(
            number,
            field.name(),
            format!("the {} header appears twice", field.name()),
        ));
    }
    Ok(())
}

fn build_report(
    header: &BTreeMap<Field, (usize, String)>,
    tasks: Vec<TaskReport>,
) -> Result<Report, BenchError> {
    let source = Source::parse(&required(header, Field::Source)?, 1)?;
    let provider = required(header, Field::Provider)?;
    let model = required(header, Field::Model)?;
    let cost_unit = required(header, Field::CostUnit)?;
    if cost_unit != COST_UNIT {
        return Err(document(
            1,
            "cost_unit",
            format!("{cost_unit:?} is not {COST_UNIT:?}"),
        ));
    }
    let currency = required(header, Field::Currency)?;
    if currency != CURRENCY {
        return Err(document(
            1,
            "currency",
            format!("{currency:?} is not {CURRENCY:?}; this build's ledger records no currency"),
        ));
    }
    let count = parse_usize(1, "tasks", &required(header, Field::Tasks)?)?;
    let accepted = parse_usize(1, "accepted", &required(header, Field::Accepted)?)?;
    let derived_accepted = tasks.iter().filter(|task| task.accepted()).count();
    if count != tasks.len() {
        return Err(BenchError::AggregateMismatch {
            field: "tasks",
            stated: count.to_string(),
            derived: tasks.len().to_string(),
        });
    }
    if accepted != derived_accepted {
        return Err(BenchError::AggregateMismatch {
            field: "accepted",
            stated: accepted.to_string(),
            derived: derived_accepted.to_string(),
        });
    }
    Report::new(source, provider, model, tasks)
}

fn required(header: &BTreeMap<Field, (usize, String)>, field: Field) -> Result<String, BenchError> {
    match header.get(&field) {
        Some((_, value)) => Ok(value.clone()),
        None => Err(document(
            1,
            field.name(),
            format!("the header carries no {}", field.name()),
        )),
    }
}

fn check_aggregates(
    aggregates: &BTreeMap<&'static str, (usize, String)>,
    report: &Report,
) -> Result<(), BenchError> {
    let derived = report.aggregate();
    let mut stated = BTreeMap::new();
    for (field, (line, body)) in aggregates {
        stated.insert(*field, (*line, body.as_str()));
    }
    let (line, body) = stated.get("pass_rate").ok_or_else(|| {
        document(
            1,
            "aggregate",
            String::from("the document carries no pass_rate"),
        )
    })?;
    let (passes, total) = body.split_once('/').ok_or_else(|| {
        document(
            *line,
            "pass_rate",
            String::from("the rate is `accepted/tasks`"),
        )
    })?;
    let passes = parse_usize(*line, "pass_rate", passes)?;
    let total = parse_usize(*line, "pass_rate", total)?;
    if passes != derived.accepted() || total != derived.tasks() {
        return Err(BenchError::AggregateMismatch {
            field: "pass_rate",
            stated: body.to_string(),
            derived: format!("{}/{}", derived.accepted(), derived.tasks()),
        });
    }
    for (name, means) in [("mean", derived.mean()), ("median", derived.median())] {
        let (line, body) = stated
            .get(name)
            .ok_or_else(|| document(1, "aggregate", format!("the document carries no {name}")))?;
        let fields = parse_pairs(*line, name, body)?;
        for (field, expected) in [
            ("cost_micros", means.cost_micros()),
            ("wall_ms", means.wall_ms()),
            ("tokens_in", means.tokens_in()),
            ("tokens_out", means.tokens_out()),
        ] {
            let text = fields.get(field).copied().ok_or_else(|| {
                document(
                    *line,
                    "aggregate",
                    format!("the {name} line carries no {field}"),
                )
            })?;
            let value = parse_u128(*line, name, text)?;
            if value != expected {
                return Err(BenchError::AggregateMismatch {
                    field: name,
                    stated: format!("{field} = {value}"),
                    derived: format!("{field} = {expected}"),
                });
            }
        }
    }
    let (line, body) = stated.get("cost_per_point_micros").ok_or_else(|| {
        document(
            1,
            "aggregate",
            String::from("the document carries no cost_per_point_micros"),
        )
    })?;
    match derived.cost_per_point_micros() {
        None if *body == "not-computed" => Ok(()),
        None => Err(BenchError::AggregateMismatch {
            field: "cost_per_point_micros",
            stated: (*body).to_owned(),
            derived: String::from("not-computed"),
        }),
        Some(expected) => {
            let value = parse_u128(*line, "cost_per_point_micros", body)?;
            if value == expected {
                Ok(())
            } else {
                Err(BenchError::AggregateMismatch {
                    field: "cost_per_point_micros",
                    stated: value.to_string(),
                    derived: expected.to_string(),
                })
            }
        }
    }
}

fn parse_task(line: usize, body: &str) -> Result<TaskReport, BenchError> {
    let pairs = parse_pairs(line, "task", body)?;
    for name in pairs.keys() {
        if !NUMBERS.contains(name) && *name != "id" {
            return Err(document(
                line,
                "task",
                format!("{name:?} is not a field this schema knows"),
            ));
        }
    }
    let Some(task) = pairs.get("id").copied() else {
        return Err(document(
            line,
            "id",
            String::from("the task row names no id"),
        ));
    };
    if !crate::corpus::valid_id(task) {
        return Err(document(
            line,
            "id",
            format!("{task:?} is not a task id this machine writes"),
        ));
    }
    let task = task.to_owned();
    let acceptance = match pairs.get("accepted").copied() {
        Some("yes") => Acceptance::Accepted,
        Some("no") => Acceptance::Rejected,
        Some(other) => {
            return Err(document(
                line,
                "accepted",
                format!("{other:?} is not `yes` or `no`"),
            ));
        }
        None => return Err(missing(&task, "accepted")),
    };
    let cost_micros = number(&pairs, line, &task, "cost_micros")?;
    let wall_ms = number(&pairs, line, &task, "wall_ms")?;
    let tokens_in = number(&pairs, line, &task, "tokens_in")?;
    let tokens_out = number(&pairs, line, &task, "tokens_out")?;
    Ok(TaskReport::new(
        task,
        acceptance,
        Measurement::new(cost_micros, wall_ms, tokens_in, tokens_out),
    ))
}

/// One of the four numbers, or the refusal naming the one that is absent.
fn number(
    pairs: &BTreeMap<&str, &str>,
    line: usize,
    task: &str,
    field: &'static str,
) -> Result<u64, BenchError> {
    let Some(text) = pairs.get(field).copied() else {
        return Err(missing(task, field));
    };
    text.parse::<u64>().map_err(|error| {
        document(
            line,
            field,
            format!("{text:?} is not a whole number of task {task}: {error}"),
        )
    })
}

/// The words of one `key=value` record, in the order they appear.
fn parse_pairs<'a>(
    line: usize,
    field: &'static str,
    body: &'a str,
) -> Result<BTreeMap<&'a str, &'a str>, BenchError> {
    let mut pairs: BTreeMap<&str, &str> = BTreeMap::new();
    for word in body.split_whitespace() {
        let Some((name, value)) = word.split_once('=') else {
            return Err(document(
                line,
                field,
                format!("{word:?} is not a key=value pair"),
            ));
        };
        if pairs.insert(name, value).is_some() {
            return Err(document(
                line,
                field,
                format!("{name:?} appears twice in one record"),
            ));
        }
    }
    Ok(pairs)
}

fn missing(task: &str, number: &'static str) -> BenchError {
    BenchError::MissingNumber {
        task: task.to_owned(),
        number,
    }
}

fn parse_u128(line: usize, field: &'static str, text: &str) -> Result<u128, BenchError> {
    text.parse::<u128>().map_err(|error| {
        document(
            line,
            field,
            format!("{text:?} is not a whole number: {error}"),
        )
    })
}

fn parse_usize(line: usize, field: &'static str, text: &str) -> Result<usize, BenchError> {
    text.parse::<usize>()
        .map_err(|error| document(line, field, format!("{text:?} is not a count: {error}")))
}

fn mean(values: &[u64]) -> u128 {
    let total: u128 = values.iter().copied().map(u128::from).sum();
    total / values.len() as u128
}

fn median(values: &mut [u64]) -> u128 {
    values.sort_unstable();
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        u128::from(values[middle])
    } else {
        u128::midpoint(u128::from(values[middle - 1]), u128::from(values[middle]))
    }
}

fn document(line: usize, field: &'static str, reason: impl Into<String>) -> BenchError {
    BenchError::Document {
        line,
        field,
        reason: reason.into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Source,
    Provider,
    Model,
    CostUnit,
    Currency,
    Tasks,
    Accepted,
}

impl Field {
    fn of(name: &str) -> Option<Self> {
        match name {
            "source" => Some(Self::Source),
            "provider" => Some(Self::Provider),
            "model" => Some(Self::Model),
            "cost_unit" => Some(Self::CostUnit),
            "currency" => Some(Self::Currency),
            "tasks" => Some(Self::Tasks),
            "accepted" => Some(Self::Accepted),
            _ => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Provider => "provider",
            Self::Model => "model",
            Self::CostUnit => "cost_unit",
            Self::Currency => "currency",
            Self::Tasks => "tasks",
            Self::Accepted => "accepted",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Header,
    Tasks,
    Aggregate,
}

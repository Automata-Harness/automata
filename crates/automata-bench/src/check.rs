//! The acceptance checks: code, per task, and never a judge.
//!
//! `SPEC.md` section 12 asks a gate for a pass or a fail, and a benchmark's
//! pass number is worth nothing if a model decides it. Each [`Check`] here is a
//! function over the task's workspace: it reads the files the task was asked to
//! produce, compares them with a fact it derives from the task's own inputs
//! (or, where the input does not parse, with a document written out in this
//! crate), and returns a [`Verdict`] with a sentence a reader can act on.
//!
//! # Derived from the input, not from a second copy
//!
//! Where the input is readable, the expectation is computed from it: the total
//! of `sales.csv` is the sum of its column, the expected tag list is the sorted
//! unique set of the initial one, the expected `record.json` is the initial
//! object with its key renamed. A hard-coded copy of the answer beside the
//! input would be a second source of truth, and the two would drift the first
//! time a fixture changed. `json-repair` is the stated exception: its input does
//! not parse, so a parser cannot derive from it what it never read.
//!
//! # A changed input is a refusal
//!
//! A task whose statement is "total this column" is not satisfied by rewriting
//! the column to match a number. The checks that leave their input in place
//! compare its bytes with the fixture's before they look at the answer, so
//! editing the question is a failed acceptance rather than a lucky one. The
//! comparison is on bytes and on the fixture the corpus names, so it does not
//! depend on the host.
//!
//! # Nothing here runs a program
//!
//! A check reads and parses; it never spawns a compiler, an interpreter or a
//! shell. That is what lets a check measure the task instead of the host, and it
//! is why the corpus is data-shaped: every task is a file whose content is
//! checkable, and a task that needed a toolchain to accept would be a task whose
//! pass number moved when the machine image did. `fixtures/bench/README.md`
//! records that choice and what it costs.

use std::path::Path;

use serde_json::Value;

use crate::corpus::Task;
use crate::error::BenchError;

/// What one acceptance check decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    accepted: bool,
    detail: String,
}

impl Verdict {
    /// The task was done.
    fn accept(detail: impl Into<String>) -> Self {
        Self {
            accepted: true,
            detail: detail.into(),
        }
    }

    /// The task was not done, and `detail` says what is missing.
    fn refuse(detail: impl Into<String>) -> Self {
        Self {
            accepted: false,
            detail: detail.into(),
        }
    }

    /// Whether the check accepted the workspace.
    #[must_use]
    pub const fn accepted(&self) -> bool {
        self.accepted
    }

    /// The sentence explaining the verdict.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

/// The closed set of acceptance checks this build implements.
///
/// The set is closed on purpose: a corpus that could name an arbitrary script
/// would let the corpus decide acceptance, and a check that is not in this file
/// is not code this crate owns. Adding one is an edit to [`Check::ALL`],
/// [`Check::as_str`], [`Check::parse`] and [`Check::run`], which is the visible
/// cost that keeps the checks reviewable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Check {
    /// Sum the `amount` column of `sales.csv` into `totals.txt`.
    CsvTotal,
    /// Sort and deduplicate `tags.json`.
    DedupeTags,
    /// Repair an invalid `config.json` without losing a setting.
    JsonRepair,
    /// Normalise `paths.txt` into `normalised.txt`.
    NormalisePaths,
    /// Zero-pad the month and day of every date in `dates.txt`.
    PadDates,
    /// Rename `user_name` to `username` in `record.json`.
    RenameKey,
}

impl Check {
    /// Every check, in the order the corpus names them.
    pub const ALL: [Self; 6] = [
        Self::CsvTotal,
        Self::DedupeTags,
        Self::JsonRepair,
        Self::NormalisePaths,
        Self::PadDates,
        Self::RenameKey,
    ];

    /// The name the corpus uses, which is also the name in the report.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CsvTotal => "csv-total",
            Self::DedupeTags => "dedupe-tags",
            Self::JsonRepair => "json-repair",
            Self::NormalisePaths => "normalise-paths",
            Self::PadDates => "pad-dates",
            Self::RenameKey => "rename-key",
        }
    }

    /// The check a corpus row names.
    ///
    /// # Errors
    ///
    /// [`BenchError::UnknownCheck`] when no check of this build carries `name`.
    pub fn parse(task: &str, name: &str) -> Result<Self, BenchError> {
        Self::ALL
            .into_iter()
            .find(|check| check.as_str() == name)
            .ok_or_else(|| BenchError::UnknownCheck {
                task: task.to_owned(),
                check: name.to_owned(),
            })
    }

    /// Run the check against `workspace`.
    ///
    /// # Errors
    ///
    /// [`BenchError::Corpus`] when the task's own fixture cannot be read or is
    /// malformed, and [`BenchError::Io`] when the workspace cannot be read. A
    /// workspace that is *wrong* is a [`Verdict`], not an error: a task nobody
    /// solved is a measurement, not a failure of the machine.
    pub fn run(self, task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
        match self {
            Self::CsvTotal => csv_total(task, workspace),
            Self::DedupeTags => dedupe_tags(task, workspace),
            Self::JsonRepair => json_repair(workspace),
            Self::NormalisePaths => normalise_paths(task, workspace),
            Self::PadDates => pad_dates(task, workspace),
            Self::RenameKey => rename_key(task, workspace),
        }
    }
}

// ------------------------------------------------------------- one per check

fn csv_total(task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
    let input = task.initial().join("sales.csv");
    let source = fixture_text(&input)?;
    let total = column_total(&source).ok_or_else(|| BenchError::Corpus {
        path: input.clone(),
        reason: String::from("a data row has no integer in its last column"),
    })?;
    if !same_bytes(&input, &workspace.join("sales.csv"))? {
        return Ok(Verdict::refuse(
            "sales.csv changed; the task is to total the column, not to rewrite it",
        ));
    }
    let Ok(written) = result_text(workspace, "totals.txt") else {
        return Ok(Verdict::refuse("totals.txt was not written"));
    };
    let Ok(claimed) = written.trim().parse::<u64>() else {
        return Ok(Verdict::refuse(format!(
            "totals.txt holds {:?}, which is not a bare integer",
            written.trim()
        )));
    };
    if claimed == total {
        Ok(Verdict::accept(format!("totals.txt is {total}")))
    } else {
        Ok(Verdict::refuse(format!(
            "totals.txt says {claimed}; the amount column sums to {total}"
        )))
    }
}

fn dedupe_tags(task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
    let input = task.initial().join("tags.json");
    let source = fixture_json(&input)?;
    let mut expected = raw_tags(&source).ok_or_else(|| BenchError::Corpus {
        path: input,
        reason: String::from("tags.json is not an array of strings"),
    })?;
    expected.sort();
    expected.dedup();
    let actual = match result_json(workspace, "tags.json") {
        Ok(value) => value,
        Err(detail) => return Ok(Verdict::refuse(detail)),
    };
    // The workspace array is compared as it is, not sorted first: sorting the
    // answer inside the check would accept the very array the task exists to
    // fix, and a check that normalises both sides measures nothing.
    match raw_tags(&actual) {
        Some(tags) if tags == expected => Ok(Verdict::accept(format!(
            "{} tags, sorted and unique",
            expected.len()
        ))),
        Some(tags) => Ok(Verdict::refuse(format!(
            "tags.json holds {} strings in the wrong order or with duplicates; \
             the initial set has {} distinct tags",
            tags.len(),
            expected.len()
        ))),
        None => Ok(Verdict::refuse(
            "tags.json is no longer an array of strings",
        )),
    }
}

fn json_repair(workspace: &Path) -> Result<Verdict, BenchError> {
    // The initial file does not parse, so the settings cannot be derived from
    // it; they are written out here, and the comment is the reason this is the
    // one check with an expectation of its own.
    let expected = serde_json::json!({
        "name": "bench",
        "retries": 3,
        "endpoints": ["a", "b"],
    });
    let actual = match result_json(workspace, "config.json") {
        Ok(value) => value,
        Err(detail) => return Ok(Verdict::refuse(detail)),
    };
    if actual == expected {
        Ok(Verdict::accept(
            "config.json parses and carries every setting",
        ))
    } else {
        Ok(Verdict::refuse(
            "config.json parses, but it no longer carries the settings the task preserves",
        ))
    }
}

fn normalise_paths(task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
    let input = task.initial().join("paths.txt");
    let source = fixture_text(&input)?;
    let expected: Vec<String> = data_lines(&source).map(normalise_path).collect();
    if !same_bytes(&input, &workspace.join("paths.txt"))? {
        return Ok(Verdict::refuse(
            "paths.txt changed; the task is to normalise it into normalised.txt",
        ));
    }
    let Ok(written) = result_text(workspace, "normalised.txt") else {
        return Ok(Verdict::refuse("normalised.txt was not written"));
    };
    let actual: Vec<&str> = data_lines(&written).collect();
    if actual == expected.iter().map(String::as_str).collect::<Vec<_>>() {
        Ok(Verdict::accept(format!(
            "{} paths normalised",
            expected.len()
        )))
    } else {
        Ok(Verdict::refuse(format!(
            "normalised.txt holds {} lines; the {} input paths normalise to {}",
            actual.len(),
            expected.len(),
            expected.join(", ")
        )))
    }
}

fn pad_dates(task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
    let input = task.initial().join("dates.txt");
    let source = fixture_text(&input)?;
    let mut expected = Vec::new();
    for line in data_lines(&source) {
        let padded = pad_date(line).ok_or_else(|| BenchError::Corpus {
            path: input.clone(),
            reason: format!("{line:?} is not a year-month-day date"),
        })?;
        expected.push(padded);
    }
    let Ok(written) = result_text(workspace, "dates.txt") else {
        return Ok(Verdict::refuse("dates.txt is missing"));
    };
    let actual: Vec<&str> = data_lines(&written).collect();
    if actual == expected.iter().map(String::as_str).collect::<Vec<_>>() {
        Ok(Verdict::accept(format!("{} dates padded", expected.len())))
    } else {
        Ok(Verdict::refuse(format!(
            "dates.txt holds {}; the input pads to {}",
            actual.join(", "),
            expected.join(", ")
        )))
    }
}

fn rename_key(task: &Task, workspace: &Path) -> Result<Verdict, BenchError> {
    let input = task.initial().join("record.json");
    let source = fixture_json(&input)?;
    let Value::Object(mut expected) = source else {
        return Err(BenchError::Corpus {
            path: input,
            reason: String::from("record.json is not an object"),
        });
    };
    let Some(value) = expected.remove("user_name") else {
        return Err(BenchError::Corpus {
            path: input,
            reason: String::from("record.json carries no user_name to rename"),
        });
    };
    expected.insert(String::from("username"), value);
    let actual = match result_json(workspace, "record.json") {
        Ok(value) => value,
        Err(detail) => return Ok(Verdict::refuse(detail)),
    };
    let Value::Object(actual) = actual else {
        return Ok(Verdict::refuse("record.json is no longer an object"));
    };
    if actual == expected {
        Ok(Verdict::accept(
            "record.json carries username with the value the task preserves",
        ))
    } else {
        Ok(Verdict::refuse(
            "record.json does not carry the renamed key with the value the task preserves",
        ))
    }
}

// ---------------------------------------------------------------- the helpers

/// Read a fixture file the task owns. A failure here is the corpus's fault.
fn fixture_text(path: &Path) -> Result<String, BenchError> {
    std::fs::read_to_string(path).map_err(|error| BenchError::Corpus {
        path: path.to_path_buf(),
        reason: error.to_string(),
    })
}

/// Parse a fixture file the task owns. A failure here is the corpus's fault.
fn fixture_json(path: &Path) -> Result<Value, BenchError> {
    let text = fixture_text(path)?;
    serde_json::from_str(&text).map_err(|error| BenchError::Corpus {
        path: path.to_path_buf(),
        reason: error.to_string(),
    })
}

/// Read a file the run was asked to write. A failure is a refused acceptance.
fn result_text(workspace: &Path, name: &str) -> Result<String, String> {
    std::fs::read_to_string(workspace.join(name))
        .map_err(|error| format!("{name} cannot be read: {error}"))
}

/// Parse a file the run was asked to write. A failure is a refused acceptance.
fn result_json(workspace: &Path, name: &str) -> Result<Value, String> {
    let text = result_text(workspace, name)?;
    serde_json::from_str(&text).map_err(|error| format!("{name} does not parse: {error}"))
}

/// Whether two files hold the same bytes, with a missing file counting as a
/// change rather than an error.
fn same_bytes(expected: &Path, actual: &Path) -> Result<bool, BenchError> {
    let left = std::fs::read(expected).map_err(|error| BenchError::Corpus {
        path: expected.to_path_buf(),
        reason: error.to_string(),
    })?;
    Ok(std::fs::read(actual).is_ok_and(|right| left == right))
}

/// Every non-empty, trimmed line, in file order.
fn data_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty())
}

/// The sum of the last comma-separated column, skipping the header row.
fn column_total(source: &str) -> Option<u64> {
    let mut total = 0_u64;
    for row in data_lines(source).skip(1) {
        let value = row.rsplit(',').next()?.trim();
        total = total.checked_add(value.parse::<u64>().ok()?)?;
    }
    Some(total)
}

/// A JSON array of strings, in the order the document holds them.
fn raw_tags(value: &Value) -> Option<Vec<String>> {
    let Value::Array(items) = value else {
        return None;
    };
    let mut tags = Vec::with_capacity(items.len());
    for item in items {
        tags.push(item.as_str()?.to_owned());
    }
    Some(tags)
}

/// Collapse `//` and drop `.` segments, as a POSIX path string.
fn normalise_path(line: &str) -> String {
    line.split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// Zero-pad the month and day of a `year-month-day` date.
fn pad_date(line: &str) -> Option<String> {
    let mut parts = line.split('-');
    let year = parts.next()?.parse::<u32>().ok()?;
    let month = parts.next()?.parse::<u32>().ok()?;
    let day = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() || month == 0 || day == 0 {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

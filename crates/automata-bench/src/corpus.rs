//! The task corpus: what one benchmark task is, and how a corpus is refused.
//!
//! `fixtures/bench/corpus.toml` is the list. One `[[task]]` row names an id, the
//! statement the agent is given, the acceptance check that decides it, and the
//! directory whose files seed the task's workspace. The rows are read as a
//! closed schema (`deny_unknown_fields`), so a mistyped key is refused with the
//! file's name rather than silently ignored - a corpus that dropped a task's
//! check because a key was spelled `checks` would publish a benchmark of
//! nothing.
//!
//! # Order is the id's, not the file's
//!
//! [`Corpus::load`] sorts the tasks by id. The subset is therefore "the first
//! *n* by id", the committed baseline is a stable diff, and reordering the file
//! cannot silently change which three tasks `--subset 3` selects. Duplicate ids
//! are refused: two rows with one id would make the report's task lines
//! ambiguous.
//!
//! # The initial directory is data, not a path the corpus gets to choose
//!
//! An `initial` row is a directory relative to the corpus file, and a row that
//! escapes it (`..`, an absolute path) is refused. The runner copies that
//! directory into a fresh workspace, so this is the one place the corpus decides
//! what goes into a file tree; a path that reached outside the corpus would copy
//! whatever it named.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::check::Check;
use crate::error::BenchError;

/// The corpus schema this build reads.
pub const SCHEMA: &str = "automata.bench.corpus/1";

/// The longest task id the machine accepts.
const MAX_ID: usize = 64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CorpusFile {
    schema: String,
    task: Vec<TaskFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    id: String,
    title: String,
    statement: String,
    check: String,
    initial: String,
}

/// One benchmark task, with its paths resolved against the corpus file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    id: String,
    title: String,
    statement: String,
    check: Check,
    initial: PathBuf,
}

impl Task {
    /// The task's id, which is also the workspace's directory name.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The task's human title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The statement the agent is given, verbatim.
    #[must_use]
    pub fn statement(&self) -> &str {
        &self.statement
    }

    /// The acceptance check that decides the task.
    #[must_use]
    pub const fn check(&self) -> Check {
        self.check
    }

    /// The directory whose files seed the task's workspace.
    #[must_use]
    pub fn initial(&self) -> &Path {
        &self.initial
    }
}

/// A loaded corpus, in id order.
#[derive(Clone, Debug)]
pub struct Corpus {
    tasks: Vec<Task>,
}

impl Corpus {
    /// Read and validate a corpus file.
    ///
    /// # Errors
    ///
    /// [`BenchError::Io`] when the file cannot be read, [`BenchError::Corpus`]
    /// when it is not the schema, holds no tasks, repeats an id, carries a
    /// malformed id or path, or names a check this build does not implement.
    pub fn load(path: &Path) -> Result<Self, BenchError> {
        let text = std::fs::read_to_string(path).map_err(|error| BenchError::Io {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
        let file: CorpusFile = toml::from_str(&text).map_err(|error| BenchError::Corpus {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
        if file.schema != SCHEMA {
            return Err(BenchError::Corpus {
                path: path.to_path_buf(),
                reason: format!(
                    "schema is {:?} and this build reads {SCHEMA:?}",
                    file.schema
                ),
            });
        }
        if file.task.is_empty() {
            return Err(BenchError::Corpus {
                path: path.to_path_buf(),
                reason: String::from("holds no tasks; a corpus of nothing measures nothing"),
            });
        }
        let root = path.parent().unwrap_or_else(|| Path::new("."));
        let mut tasks = Vec::with_capacity(file.task.len());
        let mut seen = BTreeSet::new();
        for row in file.task {
            let task = load_task(root, row)?;
            if !seen.insert(task.id.clone()) {
                return Err(BenchError::Corpus {
                    path: path.to_path_buf(),
                    reason: format!("task {:?} appears twice", task.id),
                });
            }
            tasks.push(task);
        }
        tasks.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(Self { tasks })
    }

    /// Every task, in id order.
    #[must_use]
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// How many tasks the corpus holds.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Whether the corpus holds no tasks, which [`Self::load`] refuses.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// The first `count` tasks by id, or all of them when `count` is `None`.
    ///
    /// # Errors
    ///
    /// [`BenchError::SubsetZero`] for `Some(0)`, and
    /// [`BenchError::SubsetTooLarge`] when the corpus holds fewer.
    pub fn subset(&self, count: Option<usize>) -> Result<Vec<&Task>, BenchError> {
        let Some(count) = count else {
            return Ok(self.tasks.iter().collect());
        };
        if count == 0 {
            return Err(BenchError::SubsetZero);
        }
        if count > self.tasks.len() {
            return Err(BenchError::SubsetTooLarge {
                asked: count,
                held: self.tasks.len(),
            });
        }
        Ok(self.tasks.iter().take(count).collect())
    }
}

fn load_task(root: &Path, row: TaskFile) -> Result<Task, BenchError> {
    if !valid_id(&row.id) {
        return Err(BenchError::Corpus {
            path: root.to_path_buf(),
            reason: format!(
                "task id {:?} is not lowercase letters, digits and internal dashes, \
                 at most {MAX_ID} bytes",
                row.id
            ),
        });
    }
    let id = row.id.clone();
    if row.title.trim().is_empty() {
        return Err(BenchError::Corpus {
            path: root.to_path_buf(),
            reason: format!("task {id:?} has no title"),
        });
    }
    if row.statement.trim().is_empty() {
        return Err(BenchError::Corpus {
            path: root.to_path_buf(),
            reason: format!(
                "task {id:?} has no statement; a task that asks nothing cannot be solved"
            ),
        });
    }
    let check = Check::parse(&id, &row.check)?;
    let relative = Path::new(&row.initial);
    if relative.as_os_str().is_empty() || escapes(relative) {
        return Err(BenchError::Corpus {
            path: root.to_path_buf(),
            reason: format!(
                "task {id:?} names the initial directory {:?}; it must be a relative \
                 path inside the corpus",
                row.initial
            ),
        });
    }
    let initial = root.join(relative);
    if !initial.is_dir() {
        return Err(BenchError::Corpus {
            path: initial,
            reason: format!("task {id:?} names a directory that does not exist"),
        });
    }
    Ok(Task {
        id,
        title: row.title,
        statement: row.statement,
        check,
        initial,
    })
}

/// Whether an id is safe as a directory name and stable in the report.
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// Whether a path leaves the directory it was written in.
fn escapes(path: &Path) -> bool {
    path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    })
}

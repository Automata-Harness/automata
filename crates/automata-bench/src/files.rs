//! Copying a task's files into its workspace, and nothing else.
//!
//! Two callers need it: the runner seeds a workspace from the task's `initial`
//! directory, and the reference executor lays the recorded solution over the
//! same tree. One implementation because a second copy of a walk is a second set
//! of rules about what a directory entry may be.
//!
//! A symlink in a fixture is refused rather than followed. The corpus decides
//! what enters a workspace, and a link would enter whatever it names - including
//! a file outside the corpus and, on the `initial` walk, outside the repository.
//! The refusal names the link so a fixture author can replace it with a file.

use std::path::Path;

use crate::error::BenchError;

/// Copy `from` into `to`, creating `to`, in sorted entry order.
///
/// The sort is not for correctness of the copy; it is for the error message. A
/// tree with two broken entries reports the first one by name, and the name is
/// the same on a second run.
///
/// # Errors
///
/// [`BenchError::Corpus`] when a fixture entry is a symlink or neither a file
/// nor a directory, and [`BenchError::Io`] when an entry cannot be read or
/// copied.
pub fn copy_tree(from: &Path, to: &Path) -> Result<(), BenchError> {
    std::fs::create_dir_all(to).map_err(|error| io(to, &error))?;
    let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(from)
        .map_err(|error| io(from, &error))?
        .collect::<Result<_, _>>()
        .map_err(|error| io(from, &error))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let source = entry.path();
        let kind = entry.file_type().map_err(|error| io(&source, &error))?;
        let destination = to.join(entry.file_name());
        if kind.is_symlink() {
            return Err(BenchError::Corpus {
                path: source,
                reason: String::from(
                    "a task fixture may not be a symlink: copying it would follow the link \
                     out of the corpus",
                ),
            });
        }
        if kind.is_dir() {
            copy_tree(&source, &destination)?;
        } else if kind.is_file() {
            std::fs::copy(&source, &destination).map_err(|error| io(&source, &error))?;
        } else {
            return Err(BenchError::Corpus {
                path: source,
                reason: String::from("a task fixture entry is neither a file nor a directory"),
            });
        }
    }
    Ok(())
}

fn io(path: &Path, error: &std::io::Error) -> BenchError {
    BenchError::Io {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}

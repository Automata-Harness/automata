//! Every acceptance check discriminates, and every corpus refusal fires.
//!
//! The property a benchmark check must have is not "it says yes to a good
//! answer" but "it says no to a bad one": a check that accepted everything would
//! publish a 100% pass rate for a harness that did nothing. So each task is run
//! twice from the same seeded workspace - unsolved, then with the committed
//! solution laid over it - and the check must refuse the first and accept the
//! second. Deleting a check's comparison reddens this test.

use std::error::Error;
use std::path::{Path, PathBuf};

use automata_bench::executor::Executor;
use automata_bench::runner;
use automata_bench::{BenchError, Corpus, Reference, ReferenceExecutor};
use automata_testkit::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bench")
}

fn corpus() -> Result<Corpus, BenchError> {
    Corpus::load(&fixtures().join("corpus.toml"))
}

/// Write `body` as a corpus in `dir`, which also holds its fixtures.
fn write_corpus(dir: &Path, body: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = dir.join("corpus.toml");
    std::fs::write(&path, body)?;
    Ok(path)
}

const TASK_HEAD: &str = "schema = \"automata.bench.corpus/1\"\n";

#[test]
fn every_check_refuses_the_unsolved_task_and_accepts_the_solution() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let reference = Reference::load(&fixtures().join("reference.toml"))?;
    let mut executor = ReferenceExecutor::new(reference);
    for task in corpus.tasks() {
        let dir = TempDir::new("bench-check")?;
        let workspace = dir.join("workspace");
        runner::seed(task, &workspace)?;
        let unsolved = task.check().run(task, &workspace)?;
        assert!(
            !unsolved.accepted(),
            "task {} accepted its unsolved workspace: {}",
            task.id(),
            unsolved.detail()
        );
        executor.execute(task, &workspace)?;
        let solved = task.check().run(task, &workspace)?;
        assert!(
            solved.accepted(),
            "task {} refused its committed solution: {}",
            task.id(),
            solved.detail()
        );
    }
    Ok(())
}

#[test]
fn a_corpus_names_one_check_per_task_and_the_set_is_closed() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-corpus")?;
    std::fs::create_dir(dir.join("initial"))?;
    std::fs::write(dir.join("initial/x.txt"), b"x")?;
    let path = write_corpus(
        &dir,
        &format!(
            "{TASK_HEAD}\n[[task]]\nid = \"t\"\ntitle = \"t\"\nstatement = \"s\"\n\
             check = \"no-such-check\"\ninitial = \"initial\"\n"
        ),
    )?;
    match Corpus::load(&path) {
        Err(BenchError::UnknownCheck { task, check }) => {
            assert_eq!(task, "t");
            assert_eq!(check, "no-such-check");
        }
        other => panic!("an unknown check was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_duplicate_task_id_is_refused() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-corpus")?;
    std::fs::create_dir(dir.join("initial"))?;
    std::fs::write(dir.join("initial/x.txt"), b"x")?;
    let row = "\n[[task]]\nid = \"t\"\ntitle = \"t\"\nstatement = \"s\"\n\
               check = \"json-repair\"\ninitial = \"initial\"\n";
    let path = write_corpus(&dir, &format!("{TASK_HEAD}{row}{row}"))?;
    match Corpus::load(&path) {
        Err(BenchError::Corpus { reason, .. }) => {
            assert!(
                reason.contains("appears twice"),
                "the refusal does not name the duplicate: {reason}"
            );
        }
        other => panic!("a duplicate id was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn an_initial_directory_that_escapes_the_corpus_is_refused() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-corpus")?;
    let path = write_corpus(
        &dir,
        &format!(
            "{TASK_HEAD}\n[[task]]\nid = \"t\"\ntitle = \"t\"\nstatement = \"s\"\n\
             check = \"json-repair\"\ninitial = \"../elsewhere\"\n"
        ),
    )?;
    match Corpus::load(&path) {
        Err(BenchError::Corpus { reason, .. }) => {
            assert!(
                reason.contains("relative path inside the corpus"),
                "the refusal does not name the escape: {reason}"
            );
        }
        other => panic!("a path outside the corpus was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_subset_of_zero_and_a_subset_beyond_the_corpus_are_refused() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    match corpus.subset(Some(0)) {
        Err(BenchError::SubsetZero) => {}
        other => panic!("a subset of zero was not refused: {other:?}"),
    }
    match corpus.subset(Some(corpus.len() + 1)) {
        Err(BenchError::SubsetTooLarge { asked, held }) => {
            assert_eq!(asked, corpus.len() + 1);
            assert_eq!(held, corpus.len());
        }
        other => panic!("a subset beyond the corpus was not refused: {other:?}"),
    }
    assert_eq!(
        corpus.subset(None)?.len(),
        corpus.len(),
        "no subset runs the whole corpus"
    );
    Ok(())
}

#[test]
fn a_symlinked_fixture_is_refused_rather_than_followed() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-corpus")?;
    std::fs::create_dir(dir.join("initial"))?;
    std::fs::write(dir.join("initial/real.txt"), b"x")?;
    std::os::unix::fs::symlink("/etc/hostname", dir.join("initial/link.txt"))?;
    let path = write_corpus(
        &dir,
        &format!(
            "{TASK_HEAD}\n[[task]]\nid = \"t\"\ntitle = \"t\"\nstatement = \"s\"\n\
             check = \"json-repair\"\ninitial = \"initial\"\n"
        ),
    )?;
    let corpus = Corpus::load(&path)?;
    let task = &corpus.tasks()[0];
    let scratch = TempDir::new("bench-seed")?;
    match runner::seed(task, &scratch.join("workspace")) {
        Err(BenchError::Corpus { reason, .. }) => {
            assert!(
                reason.contains("symlink"),
                "the refusal does not name the link: {reason}"
            );
        }
        other => panic!("a symlinked fixture was not refused: {other:?}"),
    }
    Ok(())
}

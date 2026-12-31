//! The runner's contract: the baseline reproduces, the numbers are the log's,
//! and a baseline is not replaced by accident.

use automata_core::WORKSPACE_MARKER;
use std::error::Error;
use std::path::{Path, PathBuf};

use automata_bench::executor::{Attempt, Executor, Usage, read_usage};
use automata_bench::runner;
use automata_bench::{Acceptance, Report, Source, TaskReport};
use automata_bench::{
    BenchError, CommandExecutor, Corpus, Measurement, Reference, ReferenceExecutor, Task,
};
use automata_budget::PoolConfig;
use automata_core::{RunId, SessionId};
use automata_events::{Actor, EventDraft, Payload, Timestamp};
use automata_store::Store;
use automata_testkit::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bench")
}

fn corpus() -> Result<Corpus, BenchError> {
    Corpus::load(&fixtures().join("corpus.toml"))
}

fn reference() -> Result<Reference, BenchError> {
    Reference::load(&fixtures().join("reference.toml"))
}

#[test]
fn the_reference_run_reproduces_the_committed_baseline() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let tasks = corpus.subset(None)?;
    let record = reference()?;
    record.covers(&tasks)?;
    let provider = record.provider().to_owned();
    let model = record.model().to_owned();
    let mut executor = ReferenceExecutor::new(record);
    let scratch = TempDir::new("bench-run")?;
    let outcome = runner::run(
        Source::Reference,
        &provider,
        &model,
        &tasks,
        &mut executor,
        scratch.path(),
    )?;
    let committed = std::fs::read_to_string(fixtures().join("baseline.txt"))?;
    assert_eq!(
        outcome.report().render(),
        committed,
        "the committed baseline is the reference run's own bytes; regenerate it \
         deliberately with `bash scripts/bench/run.sh --baseline --force`"
    );
    assert!(
        outcome.rejections().is_empty(),
        "the committed solutions are accepted: {:?}",
        outcome.rejections()
    );
    Ok(())
}

#[test]
fn the_same_corpus_renders_the_same_report_twice() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let tasks = corpus.subset(None)?;
    let record = reference()?;
    record.covers(&tasks)?;
    let provider = record.provider().to_owned();
    let model = record.model().to_owned();
    let mut first = ReferenceExecutor::new(record.clone());
    let mut second = ReferenceExecutor::new(record);
    let left_scratch = TempDir::new("bench-run")?;
    let right_scratch = TempDir::new("bench-run")?;
    let left = runner::run(
        Source::Reference,
        &provider,
        &model,
        &tasks,
        &mut first,
        left_scratch.path(),
    )?;
    let right = runner::run(
        Source::Reference,
        &provider,
        &model,
        &tasks,
        &mut second,
        right_scratch.path(),
    )?;
    assert_eq!(left.report().render(), right.report().render());
    Ok(())
}

#[test]
fn every_attempt_is_priced_from_the_ledger_and_not_from_a_second_table()
-> Result<(), Box<dyn Error>> {
    let record = reference()?;
    let corpus = corpus()?;
    let per_credit = PoolConfig::default().tokens_per_credit();
    assert_eq!(per_credit, 250_000, "the ledger's default is the credit");
    let mut executor = ReferenceExecutor::new(record.clone());
    let tasks = corpus.subset(Some(1))?;
    let scratch = TempDir::new("bench-run")?;
    let outcome = runner::run(
        Source::Reference,
        record.provider(),
        record.model(),
        &tasks,
        &mut executor,
        scratch.path(),
    )?;
    let row = &outcome.report().tasks()[0];
    // The first task by id, with the recorded settled spend of 382_000 weighted
    // tokens: 382_000 * 1_000_000 / 250_000 = 1_528_000 micro-credits.
    assert_eq!(row.task(), "csv-total");
    assert_eq!(row.measurement().cost_micros(), 1_528_000);
    assert_eq!(row.measurement().tokens_in(), 12_400);
    assert_eq!(row.measurement().tokens_out(), 640);
    assert_eq!(row.measurement().wall_ms(), 41_200);
    assert!(row.accepted());
    Ok(())
}

#[test]
fn usage_comes_from_the_log_the_run_wrote() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-log")?;
    let log = dir.join("events.sqlite");
    let session = SessionId::parse("sess_0000000000000000000000000a")?;
    let run = RunId::parse("run_0000000000000000000000000a")?;
    {
        let mut store = Store::open(&log)?;
        let root = store.append(&EventDraft::new(
            Timestamp::from_millis(1),
            Actor::Daemon,
            Payload::SessionCreated {
                session,
                title: String::from("bench"),
            },
        ))?;
        store.append(
            &EventDraft::new(
                Timestamp::from_millis(2),
                Actor::Model {
                    model: String::from("m"),
                },
                Payload::ModelCallFinished {
                    run,
                    provider: String::from("p"),
                    model: String::from("m"),
                    input_tokens: 1_200,
                    output_tokens: 300,
                    stop_reason: String::from("end_turn"),
                },
            )
            .caused_by(root.seq),
        )?;
        store.append(
            &EventDraft::new(
                Timestamp::from_millis(3),
                Actor::System,
                Payload::BudgetSettled {
                    session,
                    run,
                    reserved: 60_000,
                    actual: 50_000,
                },
            )
            .caused_by(root.seq),
        )?;
    }
    let scratch = TempDir::new("bench-log")?;
    let usage = read_usage(&log, scratch.path())?;
    assert_eq!(usage.input, 1_200);
    assert_eq!(usage.output, 300);
    assert_eq!(usage.settled, 50_000);
    assert_eq!(
        usage.cost_micros(PoolConfig::default().tokens_per_credit())?,
        200_000
    );
    Ok(())
}

#[test]
fn a_missing_log_is_refused_rather_than_read_as_zero() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-log")?;
    let scratch = TempDir::new("bench-log")?;
    match read_usage(&dir.join("no-such-log.sqlite"), scratch.path()) {
        Err(BenchError::Log { .. }) => Ok(()),
        other => panic!("a missing log was not refused: {other:?}"),
    }
}

#[test]
fn a_credit_is_the_ledger_s_tokens_per_credit() -> Result<(), Box<dyn Error>> {
    let usage = Usage {
        input: 0,
        output: 0,
        settled: 250_000,
    };
    assert_eq!(usage.cost_micros(250_000)?, 1_000_000);
    let fraction = Usage {
        input: 0,
        output: 0,
        settled: 1_000,
    };
    assert_eq!(
        fraction.cost_micros(250_000)?,
        4_000,
        "a thousandth of a credit is not rounded to zero"
    );
    let free = Usage {
        input: 0,
        output: 0,
        settled: 0,
    };
    assert_eq!(free.cost_micros(250_000)?, 0, "a real zero stays zero");
    match free.cost_micros(0) {
        Err(BenchError::CannotRun { reason }) => {
            assert!(reason.contains("zero weighted tokens"), "why: {reason}");
        }
        other => panic!("a zero-token credit was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn the_live_argv_names_the_run_its_statement_and_its_workspace() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let task = &corpus.tasks()[0];
    let session = SessionId::parse("sess_0000000000000000000000000a")?;
    let executor = CommandExecutor::new(
        "/usr/bin/automata",
        "openai",
        Some(String::from("gpt-test")),
        "/tmp/opencode/scratch",
    );
    let argv = executor.argv(task, Path::new("/tmp/opencode/workspace"), &session);
    assert_eq!(argv[0], "/usr/bin/automata");
    assert_eq!(argv[1], "run");
    assert_eq!(
        argv[2],
        task.statement(),
        "the statement is one argument, not several"
    );
    assert_eq!(argv[3], "--provider");
    assert_eq!(argv[4], "openai");
    assert_eq!(argv[5], "--root");
    assert_eq!(argv[6], "/tmp/opencode/workspace");
    assert_eq!(argv[7], "--session");
    assert_eq!(argv[8], session.to_string());
    assert_eq!(
        CommandExecutor::log_path(Path::new("/tmp/opencode/workspace"), &session),
        Path::new("/tmp/opencode/workspace")
            .join(WORKSPACE_MARKER)
            .join("sessions")
            .join(session.to_string())
            .join("events.sqlite")
    );
    assert!(argv.windows(2).any(|pair| pair == ["--model", "gpt-test"]));
    Ok(())
}

#[test]
fn the_live_argv_omits_the_model_when_the_operator_named_none() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let task = &corpus.tasks()[0];
    let session = SessionId::parse("sess_0000000000000000000000000a")?;
    let executor = CommandExecutor::new("automata", "mock", None, "/tmp/opencode/scratch");
    let argv = executor.argv(task, Path::new("/tmp/opencode/workspace"), &session);
    assert!(
        !argv.iter().any(|word| word == "--model"),
        "no model is passed when none was named"
    );
    Ok(())
}

#[test]
fn a_baseline_is_not_overwritten_without_force() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-write")?;
    let path = dir.join("baseline.txt");
    let report = Report::new(
        Source::Reference,
        "p",
        "m",
        vec![TaskReport::new(
            "a",
            Acceptance::Accepted,
            Measurement::new(1, 2, 3, 4),
        )],
    )?;
    report.write(&path)?;
    match report.write(&path) {
        Err(BenchError::BaselineExists { path: named }) => assert_eq!(named, path),
        other => panic!("a second write without --force was not refused: {other:?}"),
    }
    report.overwrite(&path)?;
    assert_eq!(std::fs::read_to_string(&path)?, report.render());
    Ok(())
}

/// An executor that solves exactly one task and measures every task the same.
///
/// The measurement is deliberately identical for both tasks, so the only thing
/// that can differ between the two report rows is the acceptance check's
/// verdict. That is what makes the test below catch a hardcoded pass column: a
/// runner that printed `accepted=yes` for both would have one row lying, and a
/// runner that aborted on the rejected task would have no second row at all.
struct SolutionExecutor {
    answer: PathBuf,
}

impl Executor for SolutionExecutor {
    fn execute(&mut self, task: &Task, workspace: &Path) -> Result<Attempt, BenchError> {
        if task.id() == "solved-task" {
            std::fs::copy(&self.answer, workspace.join("config.json")).map_err(|error| {
                BenchError::Io {
                    path: self.answer.clone(),
                    reason: error.to_string(),
                }
            })?;
        }
        Ok(Attempt::new(
            10,
            Usage {
                input: 5,
                output: 1,
                settled: 250_000,
            },
        ))
    }
}

/// The config `json-repair` accepts, and the one it refuses.
const REPAIRED: &str =
    "{\n  \"name\": \"bench\",\n  \"retries\": 3,\n  \"endpoints\": [\"a\", \"b\"]\n}\n";
const BROKEN: &str =
    "{\n  \"name\": \"bench\",\n  \"retries\": 3,\n  \"endpoints\": [\"a\", \"b\"],\n}\n";

/// A two-task corpus whose seeds are both unsolved, beside the repaired answer.
fn two_task_corpus(dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    for name in ["solved", "unsolved"] {
        std::fs::create_dir(dir.join(name))?;
        std::fs::write(dir.join(name).join("config.json"), BROKEN)?;
    }
    let answer = dir.join("answer.json");
    std::fs::write(&answer, REPAIRED)?;
    let path = dir.join("corpus.toml");
    std::fs::write(
        &path,
        "schema = \"automata.bench.corpus/1\"\n\n[[task]]\nid = \"solved-task\"\n\
         title = \"solved\"\nstatement = \"Repair config.json.\"\n\
         check = \"json-repair\"\ninitial = \"solved\"\n\n[[task]]\n\
         id = \"unsolved-task\"\ntitle = \"unsolved\"\n\
         statement = \"Repair config.json.\"\ncheck = \"json-repair\"\n\
         initial = \"unsolved\"\n",
    )?;
    Ok(path)
}

#[test]
fn a_rejected_task_is_published_with_accepted_no_and_all_four_numbers() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new("bench-reject")?;
    let path = two_task_corpus(&dir)?;
    let corpus = Corpus::load(&path)?;
    let tasks = corpus.subset(None)?;
    let mut executor = SolutionExecutor {
        answer: dir.join("answer.json"),
    };
    let scratch = TempDir::new("bench-reject")?;
    let outcome = runner::run(
        Source::Reference,
        "p",
        "m",
        &tasks,
        &mut executor,
        scratch.path(),
    )?;
    let rows = outcome.report().tasks();
    assert_eq!(
        rows.len(),
        2,
        "a rejected task is a row, not an aborted run: {rows:?}"
    );
    let solved = rows
        .iter()
        .find(|row| row.task() == "solved-task")
        .ok_or("the solved task has no row")?;
    let unsolved = rows
        .iter()
        .find(|row| row.task() == "unsolved-task")
        .ok_or("the rejected task has no row")?;
    assert!(
        solved.accepted(),
        "the executor applied the repaired config, and the check accepts it"
    );
    assert!(
        !unsolved.accepted(),
        "the pass column is the check's verdict, and the check refused this task"
    );
    let measurement = unsolved.measurement();
    assert_eq!(measurement.cost_micros(), 1_000_000);
    assert_eq!(measurement.wall_ms(), 10);
    assert_eq!(measurement.tokens_in(), 5);
    assert_eq!(measurement.tokens_out(), 1);
    assert_eq!(
        outcome.rejections().len(),
        1,
        "rejections names the one refused task: {:?}",
        outcome.rejections()
    );
    assert_eq!(outcome.rejections()[0].task(), "unsolved-task");
    assert!(
        !outcome.rejections()[0].detail().is_empty(),
        "the rejection carries the check's sentence"
    );
    let text = outcome.report().render();
    assert!(
        text.contains(
            "task id=unsolved-task accepted=no cost_micros=1000000 wall_ms=10 \
             tokens_in=5 tokens_out=1"
        ),
        "the rejected row carries all four numbers:\n{text}"
    );
    Ok(())
}

#[test]
fn a_call_without_a_settlement_is_refused_rather_than_priced_at_zero() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new("bench-log")?;
    let log = dir.join("events.sqlite");
    let session = SessionId::parse("sess_0000000000000000000000000a")?;
    let run = RunId::parse("run_0000000000000000000000000a")?;
    {
        let mut store = Store::open(&log)?;
        let root = store.append(&EventDraft::new(
            Timestamp::from_millis(1),
            Actor::Daemon,
            Payload::SessionCreated {
                session,
                title: String::from("bench"),
            },
        ))?;
        let model = || Actor::Model {
            model: String::from("m"),
        };
        store.append(
            &EventDraft::new(
                Timestamp::from_millis(2),
                model(),
                Payload::ModelCallStarted {
                    run,
                    provider: String::from("p"),
                    model: String::from("m"),
                },
            )
            .caused_by(root.seq),
        )?;
        store.append(
            &EventDraft::new(
                Timestamp::from_millis(3),
                model(),
                Payload::ModelCallFinished {
                    run,
                    provider: String::from("p"),
                    model: String::from("m"),
                    input_tokens: 1_200,
                    output_tokens: 300,
                    stop_reason: String::from("end_turn"),
                },
            )
            .caused_by(root.seq),
        )?;
    }
    let scratch = TempDir::new("bench-log")?;
    match read_usage(&log, scratch.path()) {
        Err(BenchError::Log { reason, .. }) => assert!(
            reason.contains("no budget settlement"),
            "the refusal names the absence: {reason}"
        ),
        other => panic!("a log with a call and no settlement was priced: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_log_with_no_model_call_is_a_real_zero() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-log")?;
    let log = dir.join("events.sqlite");
    let session = SessionId::parse("sess_0000000000000000000000000a")?;
    {
        let mut store = Store::open(&log)?;
        store.append(&EventDraft::new(
            Timestamp::from_millis(1),
            Actor::Daemon,
            Payload::SessionCreated {
                session,
                title: String::from("bench"),
            },
        ))?;
    }
    let scratch = TempDir::new("bench-log")?;
    let usage = read_usage(&log, scratch.path())?;
    assert_eq!(usage.input, 0);
    assert_eq!(usage.output, 0);
    assert_eq!(usage.settled, 0, "nothing was spent, so zero is measured");
    Ok(())
}

/// A corpus with one task, for the refusals below.
fn one_task_corpus(dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    std::fs::create_dir(dir.join("initial"))?;
    std::fs::write(dir.join("initial/tags.json"), b"[\"a\"]")?;
    let path = dir.join("corpus.toml");
    std::fs::write(
        &path,
        "schema = \"automata.bench.corpus/1\"\n\n[[task]]\nid = \"t\"\ntitle = \"t\"\n\
         statement = \"s\"\ncheck = \"dedupe-tags\"\ninitial = \"initial\"\n",
    )?;
    Ok(path)
}

#[test]
fn the_reference_record_must_cover_the_selected_tasks() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("bench-corpus")?;
    let path = one_task_corpus(&dir)?;
    let corpus = Corpus::load(&path)?;
    let tasks = corpus.subset(None)?;
    let record = reference()?;
    match record.covers(&tasks) {
        Err(BenchError::CannotRun { reason }) => {
            assert!(
                reason.contains("no attempt for task \"t\""),
                "the refusal names the task: {reason}"
            );
        }
        other => panic!("a task outside the record was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_task_with_a_stale_workspace_is_refused() -> Result<(), Box<dyn Error>> {
    let corpus = corpus()?;
    let tasks = corpus.subset(Some(1))?;
    let record = reference()?;
    let mut executor = ReferenceExecutor::new(record.clone());
    let scratch = TempDir::new("bench-run")?;
    let stale = scratch.join(tasks[0].id());
    std::fs::create_dir(&stale)?;
    match runner::run(
        Source::Reference,
        record.provider(),
        record.model(),
        &tasks,
        &mut executor,
        scratch.path(),
    ) {
        Err(BenchError::CannotRun { reason }) => {
            assert!(reason.contains("already exists"), "why: {reason}");
        }
        other => panic!("a stale workspace was not refused: {other:?}"),
    }
    Ok(())
}

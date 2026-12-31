//! `automata-bench`: run the benchmark corpus and print the four-number report.
//!
//! ```text
//! automata-bench --subset 3 --dry-run --reference
//! automata-bench --reference --out fixtures/bench/baseline.txt --force
//! automata-bench --live --provider <name> --model <id> --out report.txt
//! ```
//!
//! Exit codes follow the gate convention: 0 when the report was printed or
//! written, and 2 when the machine could not run at all (a bad corpus, a
//! selection of zero, a live run with no provider or model, a baseline that
//! would be replaced without `--force`, an executor that produced no log).
//!
//! **A task that fails is not an exit code.** The benchmark's job is to publish
//! `accepted=no` and its numbers; a non-zero exit would make a model's bad day
//! look like a broken gate. The one thing that is refused rather than reported
//! is an attempt with no measurable numbers, because a zero nobody measured is
//! not a measurement.
//!
//! A live run requires both `--provider` and `--model`: a published number that
//! does not name the model it was measured against is not comparable, and a
//! provider's default model can change under a report.

use std::path::PathBuf;
use std::process::ExitCode;

use automata_bench::runner;
use automata_bench::{
    BenchError, CommandExecutor, Corpus, Mode, Plan, Reference, ReferenceExecutor, Source,
};

/// The corpus this repository commits.
const DEFAULT_CORPUS: &str = "fixtures/bench/corpus.toml";

/// The recorded reference attempt this repository commits.
const DEFAULT_RECORD: &str = "fixtures/bench/reference.toml";

/// The harness binary a live run drives.
const DEFAULT_PROGRAM: &str = "automata";

const USAGE: &str = "\
automata-bench: benchmark tasks, their acceptance checks and the four-number report.

Usage
  automata-bench [--corpus PATH] [--subset N] [--dry-run] [--reference] [--record PATH]
            [--out PATH] [--force] [--live --provider NAME --model ID]
            [--program PATH]

  --corpus PATH    the task corpus (default: fixtures/bench/corpus.toml)
  --subset N       the first N tasks by id; zero is refused
  --dry-run        print the plan; no executor, no model call, no network
  --reference      play the recorded attempt (default record: reference.toml)
  --record PATH    the recorded reference attempt to play
  --live           run the shipped harness; requires --provider and --model
  --provider NAME  the provider a live run measures
  --model ID       the model a live run measures
  --program PATH   the harness binary a live run drives (default: automata)
  --out PATH       write the report there; refuses to replace a file without --force
  --force          replace an existing --out deliberately
  -h, --help       this text
";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("automata-bench: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, BenchError> {
    let Some(options) = Options::parse(std::env::args().skip(1))? else {
        print!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    };
    let corpus = Corpus::load(&options.corpus)?;
    let tasks = corpus.subset(options.subset)?;
    if options.dry_run {
        let plan = options.plan(&corpus, tasks)?;
        print!("{}", plan.render());
        return Ok(ExitCode::SUCCESS);
    }
    let scratch =
        automata_testkit::TempDir::new("bench").map_err(|error| BenchError::CannotRun {
            reason: format!("the scratch root cannot be made: {error}"),
        })?;
    let outcome = if options.reference {
        let reference = Reference::load(&options.record)?;
        reference.covers(&tasks)?;
        let provider = reference.provider().to_owned();
        let model = reference.model().to_owned();
        let mut executor = ReferenceExecutor::new(reference);
        runner::run(
            Source::Reference,
            &provider,
            &model,
            &tasks,
            &mut executor,
            scratch.path(),
        )?
    } else {
        let provider = options
            .provider
            .clone()
            .ok_or_else(|| BenchError::CannotRun {
                reason: String::from(
                    "a live run names the provider it measures; pass --provider (and --model)",
                ),
            })?;
        let model = options.model.clone().ok_or_else(|| BenchError::CannotRun {
            reason: String::from(
                "a live run names the model it measures; a number with no model is not comparable",
            ),
        })?;
        let mut executor = CommandExecutor::new(
            options.program.clone(),
            provider.clone(),
            Some(model.clone()),
            scratch.path(),
        );
        runner::run(
            Source::Live,
            &provider,
            &model,
            &tasks,
            &mut executor,
            scratch.path(),
        )?
    };
    for rejection in outcome.rejections() {
        eprintln!(
            "automata-bench: task {} was not accepted: {}",
            rejection.task(),
            rejection.detail()
        );
    }
    let report = outcome.report();
    match &options.out {
        Some(path) => {
            if options.force {
                report.overwrite(path)?;
            } else {
                report.write(path)?;
            }
            eprintln!(
                "automata-bench: {} tasks, {} accepted -> {}",
                report.tasks().len(),
                report.aggregate().accepted(),
                path.display()
            );
        }
        None => print!("{}", report.render()),
    }
    Ok(ExitCode::SUCCESS)
}

/// What the command line asked for.
#[derive(Clone, Debug)]
struct Options {
    corpus: PathBuf,
    subset: Option<usize>,
    dry_run: bool,
    reference: bool,
    record: PathBuf,
    out: Option<PathBuf>,
    force: bool,
    provider: Option<String>,
    model: Option<String>,
    program: PathBuf,
}

impl Options {
    fn parse<I, S>(args: I) -> Result<Option<Self>, BenchError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut options = Self {
            corpus: PathBuf::from(DEFAULT_CORPUS),
            subset: None,
            dry_run: false,
            reference: false,
            record: PathBuf::from(DEFAULT_RECORD),
            out: None,
            force: false,
            provider: None,
            model: None,
            program: PathBuf::from(DEFAULT_PROGRAM),
        };
        let mut args = args.into_iter();
        while let Some(argument) = args.next() {
            let argument = argument.as_ref();
            match argument {
                "-h" | "--help" => return Ok(None),
                "--corpus" => options.corpus = PathBuf::from(value(&mut args, argument)?),
                "--subset" => {
                    let text = value(&mut args, argument)?;
                    options.subset = Some(text.parse::<usize>().map_err(|_| {
                        refusal(format!("`--subset {text}` is not a count of tasks"))
                    })?);
                }
                "--dry-run" => options.dry_run = true,
                "--reference" => options.reference = true,
                "--live" => options.reference = false,
                "--record" => options.record = PathBuf::from(value(&mut args, argument)?),
                "--out" => options.out = Some(PathBuf::from(value(&mut args, argument)?)),
                "--force" => options.force = true,
                "--provider" => options.provider = Some(value(&mut args, argument)?),
                "--model" => options.model = Some(value(&mut args, argument)?),
                "--program" => options.program = PathBuf::from(value(&mut args, argument)?),
                other if other.starts_with('-') => {
                    return Err(refusal(format!("unknown option `{other}`")));
                }
                other => {
                    return Err(refusal(format!(
                        "`{other}` is not an option; the corpus is named with --corpus"
                    )));
                }
            }
        }
        if options.force && options.out.is_none() {
            return Err(refusal(String::from(
                "--force is for --out; nothing else is replaced",
            )));
        }
        Ok(Some(options))
    }

    /// The plan a dry run prints, with the provider and model a real run would use.
    fn plan<'a>(
        &self,
        corpus: &Corpus,
        tasks: Vec<&'a automata_bench::Task>,
    ) -> Result<Plan<'a>, BenchError> {
        if self.reference {
            let reference = Reference::load(&self.record)?;
            reference.covers(&tasks)?;
            return Ok(Plan::new(
                Mode::Reference,
                reference.provider(),
                reference.model(),
                corpus.len(),
                tasks,
            ));
        }
        let provider = self.provider.clone().ok_or_else(|| BenchError::CannotRun {
            reason: String::from(
                "a live run names the provider it measures; pass --provider (and --model)",
            ),
        })?;
        let model = self.model.clone().ok_or_else(|| BenchError::CannotRun {
            reason: String::from(
                "a live run names the model it measures; a number with no model is not comparable",
            ),
        })?;
        Ok(Plan::new(Mode::Live, provider, model, corpus.len(), tasks))
    }
}

/// The next argument, or a refusal that names the one with no value.
fn value<I, S>(args: &mut I, option: &str) -> Result<String, BenchError>
where
    I: Iterator<Item = S>,
    S: AsRef<str>,
{
    args.next()
        .map(|value| value.as_ref().to_owned())
        .ok_or_else(|| refusal(format!("{option} needs a value")))
}

const fn refusal(reason: String) -> BenchError {
    BenchError::CannotRun { reason }
}

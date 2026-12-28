//! The binary's observable contract: dry-run, refusals and the out file.
//!
//! `--dry-run` is a claim that the runner can be exercised in a gate with no
//! model call and no network. A unit test can show that the planner takes no
//! executor, but only running the process shows it: the child is given an empty
//! scratch root, and after it exits the root must still be empty because a dry
//! run creates no workspace. The refusals are process exit codes for the same
//! reason - `scripts/bench/run.sh` propagates them.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use automata_testkit::TempDir;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str], scratch: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_automata-bench"))
        .args(args)
        .current_dir(root())
        .env("AUTOMATA_TEST_TMPDIR", scratch)
        .output()?)
}

#[test]
fn a_dry_run_makes_no_model_call_and_writes_nothing() -> Result<(), Box<dyn Error>> {
    let scratch = TempDir::new("bench-cli")?;
    let output = run(&["--subset", "3", "--dry-run", "--reference"], &scratch)?;
    assert!(
        output.status.success(),
        "the dry run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan = String::from_utf8_lossy(&output.stdout);
    assert!(
        plan.contains("mode reference"),
        "the plan names the mode:\n{plan}"
    );
    assert!(
        plan.contains("selected 3 tasks"),
        "the subset is three tasks:\n{plan}"
    );
    assert_eq!(
        plan.matches("task id=").count(),
        3,
        "one line per selected task:\n{plan}"
    );
    assert!(
        plan.contains("no model call"),
        "the plan states that nothing was attempted:\n{plan}"
    );
    assert_eq!(
        std::fs::read_dir(scratch.path())?.count(),
        0,
        "a dry run creates no workspace under the scratch root"
    );
    Ok(())
}

#[test]
fn a_subset_of_zero_is_refused_by_the_binary() -> Result<(), Box<dyn Error>> {
    let scratch = TempDir::new("bench-cli")?;
    let output = run(&["--subset", "0", "--dry-run", "--reference"], &scratch)?;
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("a subset of zero tasks measures nothing"),
        "the refusal says why: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn a_live_run_without_a_provider_is_refused() -> Result<(), Box<dyn Error>> {
    let scratch = TempDir::new("bench-cli")?;
    let output = run(&["--subset", "1", "--dry-run", "--live"], &scratch)?;
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--provider"),
        "the refusal names the missing option: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn the_cli_writes_the_committed_baseline_and_refuses_to_replace_it() -> Result<(), Box<dyn Error>> {
    let scratch = TempDir::new("bench-cli")?;
    let out = scratch.join("baseline.txt");
    let out_text = out.display().to_string();
    let first = run(&["--reference", "--out", &out_text], &scratch)?;
    assert!(
        first.status.success(),
        "the reference run failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let committed = std::fs::read_to_string(root().join("fixtures/bench/baseline.txt"))?;
    assert_eq!(std::fs::read_to_string(&out)?, committed);

    let second = run(&["--reference", "--out", &out_text], &scratch)?;
    assert_eq!(
        second.status.code(),
        Some(2),
        "a second write without --force is refused"
    );
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("already exists"),
        "the refusal says why: {}",
        String::from_utf8_lossy(&second.stderr)
    );

    let forced = run(&["--reference", "--out", &out_text, "--force"], &scratch)?;
    assert!(
        forced.status.success(),
        "--force replaces it: {}",
        String::from_utf8_lossy(&forced.stderr)
    );
    Ok(())
}

#[test]
fn help_prints_the_usage_and_exits_zero() -> Result<(), Box<dyn Error>> {
    let scratch = TempDir::new("bench-cli")?;
    let output = run(&["--help"], &scratch)?;
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("--dry-run"));
    Ok(())
}

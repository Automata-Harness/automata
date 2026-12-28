//! The binary the Python board calls.
//!
//! The library tests cover the answer; these two cover the seam: stdin in,
//! stdout out, and an exit code a shell can branch on. The board is stdlib-only
//! and cannot link Rust, so a protocol mistake here is a plan that silently
//! stops seeing graph conflicts. No graph is created: both runs use a root with
//! no index directory under the marker, which is the absent state the board
//! must keep its wave on.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

#[test]
fn an_absent_graph_is_not_indexed() -> Result<(), Box<dyn std::error::Error>> {
    let root = automata_testkit::TempDir::new("coord-binary-absent")?;
    let output = run(root.path(), "A\tsrc/a/**\nC\tsrc/c/**\n")?;
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout)?, "graph\tabsent\n");
    Ok(())
}

#[test]
fn a_bad_glob_exits_one_with_a_code() -> Result<(), Box<dyn std::error::Error>> {
    let root = automata_testkit::TempDir::new("coord-binary-bad-glob")?;
    let output = run(root.path(), "A\t/etc/**\n")?;
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("COORD_BAD_GLOB"), "{stderr}");
    assert!(stderr.contains("item A"), "{stderr}");
    Ok(())
}

/// Run the helper with `input` on its standard input.
fn run(root: &Path, input: &str) -> Result<Output, Box<dyn std::error::Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_automata-coord"))
        .arg("--root")
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let Some(stdin) = child.stdin.as_mut() else {
        panic!("the child should have a piped stdin");
    };
    stdin.write_all(input.as_bytes())?;
    Ok(child.wait_with_output()?)
}

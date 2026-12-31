//! The change-scoped test selection, resolved from a revision or paths.
//!
//! [`automata_graph::tests`] answers which tests can see a symbol over the code
//! graph, and it deliberately does not run git: a graph query that shelled out
//! would be a query with a process capability. This module is the seam. It
//! turns [`Diff::Rev`] into the paths `git diff --name-only` prints plus the
//! untracked files the index does not know, calls
//! [`automata_graph::tests::tests_for_paths`], and keeps the path list beside the
//! answer so a caller can see what was asked.
//!
//! [`tests_for_diff`] is the documented entry point for a change. It is a thin
//! composition, not a second selection: the four classes, the seven always-open
//! blind spots, the named cut and the gate sentence are the graph's, unchanged.
//! A caller that wants one symbol's tests uses `automata_graph::tests::tests_of`
//! directly; a caller that wants a test's symbols uses `symbols_of`.
//!
//! # The head commit
//!
//! The index records the commit it was built from. [`tests_for_diff`],
//! [`tests_of_symbol`] and [`symbols_reached`] read the checkout's `HEAD` and
//! hand it to the graph, so an answer computed from a graph older than the tree
//! is refused rather than answered from another tree's rows - both directions,
//! because a reach read from a stale graph describes a tree the caller is not
//! on. A workspace that is not a git checkout supplies no head, which is
//! unknown freshness rather than a refusal.
//!
//! # The wire form
//!
//! [`render`] writes one tab-separated line per fact, in a fixed order, so two
//! runs over the same graph and the same diff are byte-identical apart from
//! `age_ms`, which is measured from the clock at the call:
//!
//! ```text
//! graph<TAB>commit=<sha|unrecorded><TAB>indexed_at_ms=<n|unknown><TAB>age_ms=<n|unknown><TAB>depth=<n><TAB>clamped=<bool><TAB>suite=<n>
//! changed<TAB><path>
//! test<TAB>direct|transitive<TAB><file><TAB><name><TAB>via=<kind><TAB>hops=<n><TAB>confidence=<c><TAB>runner=<r>
//! test<TAB>unattributed<TAB><file><TAB><name><TAB>runner=<r>
//! unknown<TAB><kind><TAB>subject=<text|selection><TAB><detail>
//! cut<TAB><reason><TAB>kept=<n><TAB>dropped=<n>
//! warn<TAB><selected>/<suite><TAB><message>
//! claim<TAB><sentence>
//! ```
//!
//! [`render_reach`] writes the same graph line, with `unattributed=<bool>` in
//! place of `clamped` and `suite` because the inverse question has no cap and
//! no suite count.
//!
//! The claim line is last and always present. A reader that stops before it has
//! not read the answer.

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use automata_graph::tests::{
    BlindSpot, Cut, CutReason, TestReach, TestRef, TestRow, TestSelection, WholeSuite, symbols_of,
    tests_for_paths, tests_of,
};
use automata_graph::{ProjectKey, SymbolRef, path_in};

use crate::impact::CoordError;

/// What a change-scoped selection is asked for: a revision, or the paths.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Diff {
    /// A revision; the paths are what `git diff --name-only <rev>` prints, plus
    /// the untracked files `git ls-files --others` lists, because a file the
    /// index has never seen is still part of the change.
    Rev(String),
    /// The changed paths, workspace-relative or project-relative.
    Paths(Vec<String>),
}

/// What the bridge answered: the paths it resolved, and the graph's selection.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Answer {
    /// The changed paths the selection was computed from, in the order asked.
    pub changed: Vec<String>,
    /// The graph's selection, unchanged.
    pub selection: TestSelection,
}

/// Resolve a change and answer which tests can see it.
///
/// A revision is resolved through `git -C <workspace> diff --name-only` and
/// `git -C <workspace> ls-files --others`, so a dirty working tree, an unstaged
/// edit and a file the index has never seen are all included: the inner loop
/// asks about the tree it is in, not only the commits. The checkout's `HEAD` is
/// passed to the graph, so a graph built from another commit refuses.
///
/// # Errors
///
/// [`CoordError::NoIndex`] when the workspace has no graph,
/// [`CoordError::Git`] when `git diff` refuses the revision,
/// [`CoordError::Graph`] for the graph's own refusals (a stale index, a symbol
/// that is not a test, a schema this build cannot read).
pub fn tests_for_diff(workspace: &Path, diff: &Diff) -> Result<Answer, CoordError> {
    let changed = match diff {
        Diff::Paths(paths) => paths.clone(),
        Diff::Rev(rev) => changed_paths(workspace, rev)?,
    };
    let graph = path_in(workspace);
    if !graph.is_file() {
        return Err(CoordError::NoIndex { path: graph });
    }
    let head = head_commit(workspace);
    let selection =
        tests_for_paths(workspace, &changed, head.as_deref()).map_err(CoordError::Graph)?;
    Ok(Answer { changed, selection })
}

/// The row cap a one-symbol test query applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowLimit {
    /// Keep the graph's default row cap.
    Default,
    /// Raise the row cap; the answer warns when the selection is most of the suite.
    Unlimited,
}

/// Which tests can see one symbol, from the command line.
///
/// `head` is the commit the caller's tree is at; when it names none, the
/// checkout's own `HEAD` is used, so a one-symbol question refuses a stale
/// graph exactly as the diff call does. A workspace that is not a git checkout
/// supplies no head, which is unknown freshness rather than a refusal.
///
/// # Errors
///
/// [`CoordError::NoIndex`] when the workspace has no graph, and
/// [`CoordError::Graph`] for the graph's own refusals.
pub fn tests_of_symbol(
    workspace: &Path,
    symbol: &SymbolRef,
    depth: Option<u32>,
    limit: RowLimit,
    head: Option<&str>,
) -> Result<TestSelection, CoordError> {
    let graph = path_in(workspace);
    if !graph.is_file() {
        return Err(CoordError::NoIndex { path: graph });
    }
    let mut query = automata_graph::tests::TestQuery::new(vec![symbol.clone()]);
    if let Some(depth) = depth {
        query = query.at_depth(depth);
    }
    if limit == RowLimit::Unlimited {
        query = query.unlimited();
    }
    // The flag overrides; the checkout's HEAD is the default, never a reason to
    // skip the freshness check.
    if let Some(head) = head.map(str::to_owned).or_else(|| head_commit(workspace)) {
        query = query.at_head(head);
    }
    let mut selection = tests_of(workspace, &query).map_err(CoordError::Graph)?;
    name_suite_share(&mut selection);
    Ok(selection)
}

/// Name the half-suite case as the cut the graph defines for it.
///
/// [`automata_graph::tests::CutReason::SuiteShare`] is defined for exactly the
/// condition the graph's `warn` reports - `no_limit` with at least half the
/// suite - and the graph sets no cut for it. The reason is emitted here rather
/// than left dead.
///
/// The line this writes is a share, not a drop, and `Cut`'s own doc comment
/// ("what the cap dropped") does not fit it: `dropped` is zero because nothing
/// was dropped, and `kept` is the whole attributed set. Read it as "this many
/// rows, which is at least half the suite", beside the `warn` line that says
/// what fraction it is. A caller that wants a cap should look at `RowCap` or
/// `DiffCap`; those are the arms that remove rows.
///
/// This is also the only place that sets the variant. The knowledge surface
/// calls [`automata_graph::tests::tests_of`] directly and the diff call passes
/// `warn_at_half` as false, so neither of them emits `SuiteShare`; the variant
/// is live on this command line and still unset on those two. Making it live
/// everywhere is a change in `automata-graph`, outside this item's scope.
const fn name_suite_share(selection: &mut TestSelection) {
    if selection.no_limit && selection.cut.is_none() && selection.warn.is_some() {
        selection.cut = Some(Cut {
            reason: CutReason::SuiteShare,
            kept: selection.attributed(),
            dropped: 0,
        });
    }
}

/// Which symbols one test reaches, from the command line.
///
/// The inverse walk compares the graph's recorded commit with the checkout's
/// `HEAD`, exactly as the forward walk does: a graph behind the tree is
/// [`CoordError::Graph`] holding a [`automata_graph::GraphError::StaleGraph`], not an
/// answer from another tree. A workspace that is not a git checkout supplies no
/// head, which is unknown freshness rather than a refusal.
///
/// # Errors
///
/// [`CoordError::NoIndex`] when the workspace has no graph, and
/// [`CoordError::Graph`] for the graph's own refusals.
pub fn symbols_reached(
    workspace: &Path,
    test: &SymbolRef,
    depth: Option<u32>,
) -> Result<TestReach, CoordError> {
    let graph = path_in(workspace);
    if !graph.is_file() {
        return Err(CoordError::NoIndex { path: graph });
    }
    let depth = depth.unwrap_or(automata_graph::tests::DEFAULT_DEPTH);
    let head = head_commit(workspace);
    symbols_of(workspace, test, depth, head.as_deref()).map_err(CoordError::Graph)
}

/// The paths a revision touched, relative to the workspace root.
///
/// `-C` runs git in the workspace and `--show-prefix` names the workspace's
/// place inside the checkout, so a workspace nested in a larger repository
/// still yields workspace-relative paths. No shell is involved: the revision is
/// one argument and cannot become a second command.
///
/// `git diff --name-only` never lists a file the index does not know, so the
/// revision form would silently omit a newly created one - the very file a
/// change is most likely to be in. `git ls-files --others --exclude-standard`
/// is read too, and a path both calls report is kept once.
fn changed_paths(workspace: &Path, rev: &str) -> Result<Vec<String>, CoordError> {
    let prefix = git_stdout(workspace, &["rev-parse", "--show-prefix"])
        .map_or_default(|text| text.trim().to_owned());
    let mut paths = git_paths(
        workspace,
        &["diff", "--name-only", "--no-renames", rev, "--"],
        rev,
    )?;
    for path in git_paths(
        workspace,
        &["ls-files", "--others", "--exclude-standard", "--full-name"],
        rev,
    )? {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    if prefix.is_empty() {
        return Ok(paths);
    }
    Ok(paths
        .into_iter()
        .map(|path| {
            path.strip_prefix(prefix.as_str())
                .unwrap_or(&path)
                .to_owned()
        })
        .collect())
}

/// One git command's path list, workspace-relative.
///
/// A refusal is [`CoordError::Git`] naming the revision the caller asked for,
/// so a `ls-files` failure is not reported as a `diff` one without saying so.
fn git_paths(workspace: &Path, args: &[&str], rev: &str) -> Result<Vec<String>, CoordError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .output()
        .map_err(|error| CoordError::Git {
            rev: rev.to_owned(),
            status: -1,
            stderr: format!("git could not be started: {error}"),
        })?;
    if !output.status.success() {
        return Err(CoordError::Git {
            rev: rev.to_owned(),
            status: output.status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut paths = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.is_empty() {
            paths.push(line.to_owned());
        }
    }
    Ok(paths)
}

/// The checkout's `HEAD`, when the workspace is a git checkout.
fn head_commit(workspace: &Path) -> Option<String> {
    let text = git_stdout(workspace, &["rev-parse", "HEAD"]).ok()?;
    let head = text.trim().to_owned();
    (!head.is_empty()).then_some(head)
}

/// One git command's standard output, when it succeeded.
fn git_stdout(workspace: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Render one selection in the module's wire form.
///
/// The line order is fixed and the claim is last: a reader that stops early has
/// not read the gate rule.
#[must_use]
pub fn render(answer: &Answer) -> String {
    let mut out = String::new();
    let selection = &answer.selection;
    graph_line(
        &mut out,
        selection.graph_commit.as_deref(),
        selection.indexed_at_ms,
        selection.age_ms,
    );
    field(&mut out, "depth", &selection.depth.to_string());
    field(
        &mut out,
        "clamped",
        if selection.clamped { "true" } else { "false" },
    );
    field(&mut out, "suite", &selection.suite.to_string());
    out.push('\n');
    for path in &answer.changed {
        out.push_str("changed\t");
        out.push_str(path);
        out.push('\n');
    }
    rows(&mut out, &answer.selection);
    cut(&mut out, answer.selection.cut.as_ref());
    warn(&mut out, answer.selection.warn.as_ref());
    claim(&mut out, answer.selection.claim);
    out
}

/// Render one test's reach in the module's wire form.
#[must_use]
pub fn render_reach(reach: &TestReach) -> String {
    let mut out = String::new();
    graph_line(
        &mut out,
        reach.graph_commit.as_deref(),
        reach.indexed_at_ms,
        reach.age_ms,
    );
    field(&mut out, "depth", &reach.depth.to_string());
    field(
        &mut out,
        "unattributed",
        if reach.unattributed { "true" } else { "false" },
    );
    out.push('\n');
    out.push_str("test\t");
    out.push_str(&reach.test.file);
    out.push('\t');
    out.push_str(&reach.test.name);
    out.push_str("\trunner=");
    out.push_str(reach.test.runner.tag());
    out.push('\n');
    for row in &reach.reached {
        out.push_str("symbol\t");
        out.push_str(&row.file);
        out.push('\t');
        out.push_str(&row.name);
        out.push_str("\tkind=");
        out.push_str(row.kind.tag());
        out.push_str("\tvia=");
        out.push_str(row.via.tag());
        out.push_str("\thops=");
        out.push_str(&row.hops.to_string());
        out.push_str("\tconfidence=");
        out.push_str(row.confidence.tag());
        out.push('\n');
    }
    for spot in &reach.unknown {
        spot_line(&mut out, spot);
    }
    claim(&mut out, reach.claim);
    out
}

/// The leading graph fields: the commit, the build time and the age.
fn graph_line(out: &mut String, commit: Option<&str>, indexed_at: Option<u64>, age: Option<u64>) {
    out.push_str("graph\tcommit=");
    out.push_str(commit.unwrap_or("unrecorded"));
    out.push('\t');
    stamp(out, "indexed_at_ms", indexed_at);
    out.push('\t');
    stamp(out, "age_ms", age);
}

/// One more `name=value` field on the line being built.
fn field(out: &mut String, name: &str, value: &str) {
    out.push('\t');
    out.push_str(name);
    out.push('=');
    out.push_str(value);
}

fn stamp(out: &mut String, name: &str, value: Option<u64>) {
    out.push_str(name);
    out.push('=');
    match value {
        Some(value) => out.push_str(&value.to_string()),
        None => out.push_str("unknown"),
    }
}

/// The test rows, in the graph's order: direct, transitive, unattributed, then
/// the blind spots.
fn rows(out: &mut String, selection: &TestSelection) {
    for row in &selection.direct {
        row_line(out, "direct", row);
    }
    for row in &selection.transitive {
        row_line(out, "transitive", row);
    }
    for test in &selection.unattributed {
        ref_line(out, test);
    }
    for spot in &selection.unknown {
        spot_line(out, spot);
    }
}

fn row_line(out: &mut String, class: &str, row: &TestRow) {
    out.push_str("test\t");
    out.push_str(class);
    out.push('\t');
    out.push_str(&row.test.file);
    out.push('\t');
    out.push_str(&row.test.name);
    out.push_str("\tvia=");
    out.push_str(row.via.tag());
    out.push_str("\thops=");
    out.push_str(&row.hops.to_string());
    out.push_str("\tconfidence=");
    out.push_str(row.confidence.tag());
    out.push_str("\trunner=");
    out.push_str(row.test.runner.tag());
    out.push('\n');
}

fn ref_line(out: &mut String, test: &TestRef) {
    out.push_str("test\tunattributed\t");
    out.push_str(&test.file);
    out.push('\t');
    out.push_str(&test.name);
    out.push_str("\trunner=");
    out.push_str(test.runner.tag());
    out.push('\n');
}

fn spot_line(out: &mut String, spot: &BlindSpot) {
    out.push_str("unknown\t");
    out.push_str(spot.kind.tag());
    out.push_str("\tsubject=");
    out.push_str(spot.subject.as_deref().unwrap_or("selection"));
    out.push('\t');
    out.push_str(&spot.detail);
    out.push('\n');
}

fn cut(out: &mut String, cut: Option<&Cut>) {
    if let Some(cut) = cut {
        out.push_str("cut\t");
        out.push_str(cut.reason.tag());
        out.push_str("\tkept=");
        out.push_str(&cut.kept.to_string());
        out.push_str("\tdropped=");
        out.push_str(&cut.dropped.to_string());
        out.push('\n');
    }
}

fn warn(out: &mut String, warn: Option<&WholeSuite>) {
    if let Some(warn) = warn {
        out.push_str("warn\t");
        let _ = write!(out, "{}/{}", warn.selected, warn.suite);
        out.push('\t');
        out.push_str(&warn.message);
        out.push('\n');
    }
}

fn claim(out: &mut String, claim: &str) {
    out.push_str("claim\t");
    out.push_str(claim);
    out.push('\n');
}

/// Read `<project>:<key>` as a symbol identity.
///
/// The key may contain colons - a Rust qualified name is `Store::open` - so
/// only the first colon separates the project from the key, exactly as
/// `NodeId`'s parser does.
///
/// # Errors
///
/// A message naming what the identity needs.
pub fn parse_symbol(text: &str) -> Result<SymbolRef, String> {
    let Some((project, key)) = text.split_once(':') else {
        return Err(format!(
            "`{text}` is not `<project>:<key>`; a symbol is its project slug, a colon, and \
             its project-local key"
        ));
    };
    if project.is_empty() || key.is_empty() {
        return Err(format!(
            "`{text}` has an empty half; both the project and the key are required"
        ));
    }
    let project = ProjectKey::parse(project).map_err(|error| format!("`{project}`: {error}"))?;
    SymbolRef::new(&project, key).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;
    use std::path::Path;

    use automata_core::WORKSPACE_MARKER;

    use automata_graph::{
        Edge, EdgeKind, EdgeSource, FileSpec, Graph, ProjectKey, ProjectSpec, Provenance, Range,
        Snapshot, SymbolDraft, SymbolKind, local_key,
    };
    use automata_testkit::TempDir;

    use super::*;

    const INDEXED_AT: &str = "1111111111111111111111111111111111111111";

    /// A checkout with two files and a graph over them, one test per file.
    struct Fixture {
        dir: TempDir,
        a: SymbolRef,
        b: SymbolRef,
        test_a: SymbolRef,
        test_b: SymbolRef,
    }

    fn fixture() -> Result<Fixture, Box<dyn Error>> {
        let dir = TempDir::new("coord-selection")?;
        let project = ProjectKey::parse("demo")?;
        let mut batch = Snapshot::new();
        batch.project(ProjectSpec::new(project.clone(), "Demo", "crates/demo")?);
        for path in ["crates/demo/src/a.rs", "crates/demo/src/b.rs"] {
            let full = dir.path().join(path);
            fs::create_dir_all(full.parent().ok_or("a parent")?)?;
            fs::write(&full, format!("// {path}\n"))?;
            batch.file(FileSpec::new(
                &project,
                path,
                "rust",
                format!("hash-{path}"),
            )?);
        }
        let a = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/a.rs", "a"),
            "a",
            SymbolKind::Function,
            "crates/demo/src/a.rs",
            Range::new(1, 0, 2, 1)?,
        )?)?;
        let b = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/b.rs", "b"),
            "b",
            SymbolKind::Function,
            "crates/demo/src/b.rs",
            Range::new(1, 0, 2, 1)?,
        )?)?;
        let test_a = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/a.rs", "a_test"),
            "a_test",
            SymbolKind::Test,
            "crates/demo/src/a.rs",
            Range::new(4, 0, 5, 1)?,
        )?)?;
        let test_b = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/b.rs", "b_test"),
            "b_test",
            SymbolKind::Test,
            "crates/demo/src/b.rs",
            Range::new(4, 0, 5, 1)?,
        )?)?;
        for (test, symbol) in [(&test_a, &a), (&test_b, &b)] {
            batch.edge(Edge::new(
                test.clone(),
                symbol.clone(),
                EdgeKind::Calls,
                EdgeSource::resolved(Provenance::Resolver),
            ));
        }
        let mut graph = Graph::open_in(dir.path())?;
        graph.write(&batch)?;
        graph.record_commit(INDEXED_AT, 1_700_000_000_000)?;
        drop(graph);
        Ok(Fixture {
            dir,
            a,
            b,
            test_a,
            test_b,
        })
    }

    fn git(workspace: &Path, args: &[&str]) -> Result<(), Box<dyn Error>> {
        let status = Command::new("git")
            .arg("-C")
            .arg(workspace)
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(args)
            .status()?;
        if !status.success() {
            return Err(format!("git {args:?} failed").into());
        }
        Ok(())
    }

    fn git_repo(fixture: &Fixture) -> Result<(), Box<dyn Error>> {
        // The graph is derived state under the marker's `index`, so the checkout
        // ignores it: a stamp written after the commit must not appear in the
        // diff the test asserts.
        fs::write(
            fixture.dir.path().join(".gitignore"),
            format!("{WORKSPACE_MARKER}/\n"),
        )?;
        git(fixture.dir.path(), &["init", "-q"])?;
        git(fixture.dir.path(), &["add", "-A"])?;
        git(fixture.dir.path(), &["commit", "-q", "-m", "init"])?;
        Ok(())
    }

    /// A render with its `age_ms` field blanked, so two readings compare.
    fn without_age(rendered: &str) -> String {
        rendered
            .split('\t')
            .map(|field| {
                if field.starts_with("age_ms=") {
                    "age_ms=<moved>"
                } else {
                    field
                }
            })
            .collect::<Vec<_>>()
            .join("\t")
    }

    #[test]
    fn the_diff_call_maps_two_paths_and_keeps_both_tests() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let answer = tests_for_diff(
            fixture.dir.path(),
            &Diff::Paths(vec![
                String::from("crates/demo/src/a.rs"),
                String::from("crates/demo/src/b.rs"),
            ]),
        )?;
        println!("{}", render(&answer));
        assert_eq!(answer.changed.len(), 2);
        let names: Vec<&str> = answer
            .selection
            .direct
            .iter()
            .map(|row| row.test.name.as_str())
            .collect();
        assert!(names.contains(&"a_test"), "{names:?}");
        assert!(names.contains(&"b_test"), "{names:?}");
        assert_eq!(
            answer.selection.graph_commit.as_deref(),
            Some(INDEXED_AT),
            "the answer names the commit the index recorded"
        );
        assert_eq!(answer.selection.claim, automata_graph::tests::CLAIM);
        Ok(())
    }

    #[test]
    fn a_revision_resolves_to_the_paths_git_reports() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        fs::write(
            fixture.dir.path().join("crates/demo/src/b.rs"),
            "// changed\n",
        )?;
        // The graph is stamped with the commit the checkout is at, so the
        // revision case answers instead of refusing a stale index.
        let head = head_commit(fixture.dir.path()).ok_or("a checkout has a head")?;
        let mut graph = Graph::open_in(fixture.dir.path())?;
        graph.record_commit(&head, 1_700_000_000_001)?;
        drop(graph);
        let answer = tests_for_diff(fixture.dir.path(), &Diff::Rev(String::from("HEAD")))?;
        assert_eq!(answer.changed, vec![String::from("crates/demo/src/b.rs")]);
        let names: Vec<&str> = answer
            .selection
            .direct
            .iter()
            .map(|row| row.test.name.as_str())
            .collect();
        assert_eq!(names, vec!["b_test"]);
        assert_eq!(
            answer.selection.graph_commit.as_deref(),
            Some(head.as_str())
        );
        Ok(())
    }

    #[test]
    fn a_stale_graph_is_refused_and_a_missing_one_is_named() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        // The graph recorded INDEXED_AT; the checkout's HEAD is the fixture
        // commit, so the two disagree and the answer is refused.
        let refused = tests_for_diff(
            fixture.dir.path(),
            &Diff::Paths(vec![String::from("crates/demo/src/a.rs")]),
        );
        let Err(error) = refused else {
            return Err(format!("a stale graph must refuse, got {refused:?}").into());
        };
        assert!(
            matches!(
                error,
                CoordError::Graph(automata_graph::GraphError::StaleGraph { .. })
            ),
            "{error:?}"
        );
        assert!(
            error.hint().contains("rebuild"),
            "the hint names the fix: {}",
            error.hint()
        );

        let empty = TempDir::new("coord-selection-absent")?;
        let absent = tests_for_diff(empty.path(), &Diff::Paths(Vec::new()));
        assert!(matches!(absent, Err(CoordError::NoIndex { .. })));
        Ok(())
    }

    #[test]
    fn a_bad_revision_is_a_git_refusal_with_its_stderr() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        let refused = tests_for_diff(
            fixture.dir.path(),
            &Diff::Rev(String::from("does-not-exist")),
        );
        let Err(CoordError::Git { status, stderr, .. }) = refused else {
            return Err(format!("expected a git refusal, got {refused:?}").into());
        };
        assert_ne!(status, 0);
        assert!(!stderr.is_empty(), "the message carries git's own sentence");
        Ok(())
    }

    #[test]
    fn the_one_symbol_and_inverse_helpers_read_the_same_graph() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let selection = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            None,
            RowLimit::Default,
            None,
        )?;
        assert_eq!(selection.direct.len(), 1);
        assert_eq!(selection.direct[0].test.symbol, fixture.test_a);
        let reach = symbols_reached(fixture.dir.path(), &fixture.test_b, None)?;
        println!("{}", render_reach(&reach));
        assert!(
            reach
                .reached
                .iter()
                .any(|row| row.symbol == fixture.b && row.hops == 1),
            "{:?}",
            reach.reached
        );
        Ok(())
    }

    #[test]
    fn the_render_is_stable_and_ends_with_the_gate_rule() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let answer = tests_for_diff(
            fixture.dir.path(),
            &Diff::Paths(vec![String::from("crates/demo/src/a.rs")]),
        )?;
        let first = render(&answer);
        let second = render(&answer);
        assert_eq!(first, second);
        // The determinism claim is "byte-identical apart from `age_ms`", and
        // `age_ms` is a stored field measured from the clock. Two readings of
        // the same answer a second apart differ in that field and in nothing
        // else; asserting a second render of one struct would pass even if the
        // claim were "byte-identical".
        let mut later = answer;
        let age = later.selection.age_ms.ok_or("a stamped graph has an age")?;
        later.selection.age_ms = Some(age + 1_000);
        let aged = render(&later);
        assert_ne!(first, aged, "the age moves");
        assert_eq!(
            without_age(&first),
            without_age(&aged),
            "every other field is identical: {first}---\n{aged}"
        );
        // The evidence artifact records the wire form the helper prints.
        println!("{first}");
        assert!(first.starts_with("graph\tcommit="), "{first}");
        assert!(first.contains("changed\tcrates/demo/src/a.rs\n"), "{first}");
        assert!(
            first.contains("test\tdirect\tcrates/demo/src/a.rs\ta_test"),
            "{first}"
        );
        assert!(
            first.contains("unknown\ttest_order\tsubject=selection\t"),
            "{first}"
        );
        let last = first.lines().last().ok_or("the claim line is last")?;
        assert_eq!(
            last,
            format!("claim\t{}", automata_graph::tests::CLAIM),
            "the gate rule is the last line"
        );
        Ok(())
    }

    #[test]
    fn a_symbol_identity_keeps_the_colons_in_its_key() -> Result<(), Box<dyn Error>> {
        let symbol = parse_symbol("core:src/store.rs#Store::open")?;
        assert_eq!(symbol.project().as_str(), "core");
        assert_eq!(symbol.key(), "src/store.rs#Store::open");
        assert!(parse_symbol("no-colon").is_err());
        assert!(parse_symbol(":key").is_err());
        assert!(parse_symbol("project:").is_err());
        Ok(())
    }

    #[test]
    fn a_one_symbol_query_defaults_to_the_head_and_refuses_a_stale_graph()
    -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        // The graph was stamped INDEXED_AT; the checkout is at the fixture
        // commit. Naming no head must not skip the check.
        let refused = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            None,
            RowLimit::Default,
            None,
        );
        let Err(error) = refused else {
            return Err(format!("a stale graph must refuse, got {refused:?}").into());
        };
        assert!(
            matches!(
                error,
                CoordError::Graph(automata_graph::GraphError::StaleGraph { .. })
            ),
            "{error:?}"
        );
        assert!(
            error.hint().contains("rebuild"),
            "the hint names the fix: {}",
            error.hint()
        );
        // The flag still overrides: naming the commit the graph recorded answers.
        let selection = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            None,
            RowLimit::Default,
            Some(INDEXED_AT),
        )?;
        assert_eq!(selection.direct.len(), 1);
        assert_eq!(selection.direct[0].test.symbol, fixture.test_a);
        Ok(())
    }

    #[test]
    fn the_inverse_refuses_a_stale_graph() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        // The graph recorded INDEXED_AT; the checkout is at the fixture commit.
        // The inverse walk compares the two exactly as the forward walk does,
        // so this is a refusal, not an answer read from a tree behind the one
        // it was asked about.
        let head = head_commit(fixture.dir.path()).ok_or("a checkout has a head")?;
        assert_ne!(head, INDEXED_AT, "the graph is behind the checkout");
        let refused = symbols_reached(fixture.dir.path(), &fixture.test_a, None);
        let Err(error) = refused else {
            return Err(format!("a stale graph must refuse, got {refused:?}").into());
        };
        assert!(
            matches!(
                error,
                CoordError::Graph(automata_graph::GraphError::StaleGraph { .. })
            ),
            "{error:?}"
        );
        assert!(
            error.hint().contains("rebuild"),
            "the hint names the rebuild: {}",
            error.hint()
        );
        Ok(())
    }

    #[test]
    fn an_untracked_file_is_not_omitted_by_the_revision_form() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        git_repo(&fixture)?;
        // A file git has never seen: `git diff --name-only` does not list it,
        // and the answer must still name it rather than pretend it is absent.
        let fresh = "crates/demo/src/new.rs";
        fs::write(fixture.dir.path().join(fresh), "// new\n")?;
        let head = head_commit(fixture.dir.path()).ok_or("a checkout has a head")?;
        let mut graph = Graph::open_in(fixture.dir.path())?;
        graph.record_commit(&head, 1_700_000_000_002)?;
        drop(graph);
        let answer = tests_for_diff(fixture.dir.path(), &Diff::Rev(String::from("HEAD")))?;
        assert_eq!(answer.changed, vec![String::from(fresh)]);
        assert!(
            answer.selection.unknown.iter().any(|spot| {
                spot.kind == automata_graph::tests::BlindSpotKind::Unindexed
                    && spot.subject.as_deref() == Some(fresh)
            }),
            "the untracked path is named, not skipped: {:?}",
            answer.selection.unknown
        );
        Ok(())
    }

    #[test]
    fn the_human_render_carries_the_facts_the_wire_form_does() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let answer = tests_for_diff(
            fixture.dir.path(),
            &Diff::Paths(vec![String::from("crates/demo/src/a.rs")]),
        )?;
        let rendered = render(&answer);
        assert!(
            rendered.contains("\tdepth=2\tclamped=false\tsuite=2\n"),
            "the graph line carries depth, clamped and suite: {rendered}"
        );
        let reach = symbols_reached(fixture.dir.path(), &fixture.test_b, None)?;
        let rendered = render_reach(&reach);
        assert!(
            rendered.contains("\tdepth=2\tunattributed=false\n"),
            "the reach graph line carries depth and unattributed: {rendered}"
        );
        Ok(())
    }

    #[test]
    fn a_deeper_walk_reaches_a_test_one_hop_further() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        // `deep_test` reaches `a` only through `helper`, so it sits two hops
        // out: a one-hop walk must not see it and `--depth 2` must.
        let project = ProjectKey::parse("demo")?;
        let mut batch = Snapshot::new();
        let helper = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/a.rs", "helper"),
            "helper",
            SymbolKind::Function,
            "crates/demo/src/a.rs",
            Range::new(6, 0, 7, 1)?,
        )?)?;
        let deep_test = batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/demo/src/a.rs", "deep_test"),
            "deep_test",
            SymbolKind::Test,
            "crates/demo/src/a.rs",
            Range::new(8, 0, 9, 1)?,
        )?)?;
        for (test, target) in [(&deep_test, &helper), (&helper, &fixture.a)] {
            batch.edge(Edge::new(
                test.clone(),
                target.clone(),
                EdgeKind::Calls,
                EdgeSource::resolved(Provenance::Resolver),
            ));
        }
        let mut graph = Graph::open_in(fixture.dir.path())?;
        graph.write(&batch)?;
        drop(graph);

        let shallow = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            Some(1),
            RowLimit::Default,
            None,
        )?;
        assert_eq!(shallow.depth, 1);
        assert_eq!(shallow.direct.len(), 1);
        assert!(
            shallow.transitive.is_empty(),
            "one hop does not reach it: {:?}",
            shallow.transitive
        );

        let deeper = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            Some(2),
            RowLimit::Default,
            None,
        )?;
        assert_eq!(deeper.depth, 2);
        let names: Vec<&str> = deeper
            .transitive
            .iter()
            .map(|row| row.test.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["deep_test"],
            "the deeper walk adds the far test"
        );
        assert_eq!(deeper.transitive[0].hops, 2);
        Ok(())
    }

    #[test]
    fn no_limit_at_half_the_suite_names_its_cut() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let selection = tests_of_symbol(
            fixture.dir.path(),
            &fixture.a,
            None,
            RowLimit::Unlimited,
            None,
        )?;
        let cut = selection
            .cut
            .ok_or("a half-suite selection is a named cut")?;
        assert_eq!(cut.reason, CutReason::SuiteShare);
        assert_eq!(cut.kept, 1);
        assert_eq!(cut.dropped, 0);
        let rendered = render(&Answer {
            changed: Vec::new(),
            selection,
        });
        assert!(
            rendered.contains("cut\tsuite_share\tkept=1\tdropped=0\n"),
            "{rendered}"
        );
        assert!(rendered.contains("warn\t1/2\t"), "{rendered}");
        Ok(())
    }

    #[test]
    fn a_non_test_symbol_is_refused_with_the_other_direction_named() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let refused = symbols_reached(fixture.dir.path(), &fixture.a, None);
        let Err(error) = refused else {
            return Err(format!("a non-test symbol must refuse, got {refused:?}").into());
        };
        assert!(
            matches!(
                error,
                CoordError::Graph(automata_graph::GraphError::NotATest { .. })
            ),
            "{error:?}"
        );
        let hint = error.hint();
        assert!(hint.contains("kind `test`"), "{hint}");
        assert!(hint.contains("tests for"), "{hint}");
        Ok(())
    }

    #[test]
    fn the_answer_says_which_graph_it_read() -> Result<(), Box<dyn Error>> {
        let fixture = fixture()?;
        let answer = tests_for_diff(
            fixture.dir.path(),
            &Diff::Paths(vec![String::from("crates/demo/src/a.rs")]),
        )?;
        assert_eq!(answer.selection.indexed_at_ms, Some(1_700_000_000_000));
        assert!(answer.selection.age_ms.is_some());
        assert!(answer.selection.suite >= 2);
        Ok(())
    }
}

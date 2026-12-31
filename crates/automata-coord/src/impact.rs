//! The graph-impact bridge between the board and the one scheduler.
//!
//! The board's `plan` serializes two items whose declared scopes overlap and
//! whose exclusive keys collide, and it cannot answer the third question: do
//! two disjoint-looking scopes reach one shared node? That answer lives in the
//! code graph, and the rule lives in [`automata_scheduler::impact`]. This module is
//! the bridge between the two - it opens the one graph at
//! the marker's `index/graph.db` read-only, asks [`automata_graph::api::scope_subgraph`] for
//! each item's declared scopes, builds one [`ImpactSet`] per item, and answers
//! the overlapping pairs. The whole-workspace page remains the fallback for a
//! caller that cannot name its scopes; it is no longer the normal path. This
//! module is not a second board and not a second scheduler; it owns no state
//! and decides nothing beyond the pair it reports.
//!
//! # The four graph states
//!
//! A pair is either at one shared node ([`ImpactOverlap::At`]) or
//! [`ImpactOverlap::Unknown`]. The graph behind the answer is one of four
//! [`GraphState`] values, and the board treats them in two groups:
//!
//! - **Absent** (no graph file) and **Empty** (the file exists, no
//!   node): the workspace was not indexed. The question was not asked, so there
//!   are no pairs and `plan` keeps the wave it can compute from scope,
//!   exclusive, lane and budget conflicts. "No file means nothing depends on
//!   anything" is the one conclusion a missing graph cannot support, and
//!   serializing every lane on it is the other wrong answer.
//! - **Complete**: every item's reverse closure fit its budget; the pairs are
//!   real collisions.
//! - **Cut**: at least one closure hit the budget, so a missing node is not
//!   evidence that nothing reaches that scope. A pair involving a cut closure
//!   serializes through [`ImpactSet::conflict`].
//!
//! Serializing more work than a complete graph would is the safe direction
//! when there is a graph to be careful about; inventing a conflict out of a
//! missing index is not caution, it is a stopped board.
//!
//! # The wire protocol
//!
//! [`parse_scopes`] reads one line per scope claim:
//!
//! ```text
//! <item-id><TAB><glob>
//! ```
//!
//! A line repeated for one item adds another glob to that item. A malformed
//! line or a glob outside the workspace is a typed [`CoordError`], never a
//! skipped line.
//!
//! [`render`] writes the graph state first, then one sorted line per pair:
//!
//! ```text
//! graph<TAB>absent|empty|complete|cut
//! cut<TAB><id><TAB><budget><TAB><matched><TAB><glob>...
//! <left-id><TAB><right-id><TAB>unknown
//! <left-id><TAB><right-id><TAB>at:<node-id>
//! ```
//!
//! A scope cut writes one `cut` line per cut closure before the pair lines, in
//! scope order; each trailing field is a glob that item declared. The
//! whole-workspace fallback writes no `cut` line, because a page has no scope
//! to name. Both ids of a pair are lexicographic, and the pairs are sorted, so
//! two runs over the same graph and the same board are byte-identical. An
//! absent or empty graph writes no pair lines at all.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use automata_core::WORKSPACE_MARKER;
use automata_graph::api::{
    GraphQuery, Subgraph, WORKSPACE_LIMIT, is_empty, scope_subgraph, subgraph,
};
use automata_graph::queries;
use automata_graph::{GraphError, path_in};
use automata_plan::Glob;
use automata_scheduler::{Completeness, ImpactIndex, ImpactOverlap, ImpactSet};

/// One item's claim on the tree: its board id and every scope glob it declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    /// The board's item id, written back on every pair line.
    pub id: String,
    /// The globs the item's `scope:` field declares, in file order.
    pub globs: Vec<Glob>,
}

/// One pair of items whose impact sets meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The lexicographically smaller item id.
    pub left: String,
    /// The lexicographically larger item id.
    pub right: String,
    /// Where the two sets meet, or [`ImpactOverlap::Unknown`] when the graph
    /// cannot prove them disjoint.
    pub overlap: ImpactOverlap,
}

/// One item's scope-seeded reverse closure that hit the query budget.
///
/// The facts are the query's own: the declared globs identify the scope, and
/// the query's `limit` and `matched` say which budget cut it and how much the
/// query had counted. The `reason` method is the sentence both this crate and
/// the Python board print from them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutScope {
    /// The board id of the item that declared the scope.
    pub id: String,
    /// The scope globs the item declared, in board order.
    pub globs: Vec<String>,
    /// The row budget the closure was walked with.
    pub budget: usize,
    /// How many nodes the query matched before the cap.
    pub matched: usize,
}

impl CutScope {
    /// The one sentence that names this cut closure.
    fn reason(&self) -> String {
        let globs = self
            .globs
            .iter()
            .map(|glob| format!("`{glob}`"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "the closure for {}'s scope {} was cut at the {}-node budget ({} matched)",
            self.id, globs, self.budget, self.matched
        )
    }
}

/// What a [`GraphState::Cut`] cut.
///
/// The workspace page and a scope closure are different causes: the page is
/// the fallback for a caller that cannot name its scopes, and it keeps its own
/// wording. A scope closure carries the facts that let the reason name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    /// The whole-workspace page hit the graph crate's bound.
    Page,
    /// These item scopes hit the query budget; the vector is never empty.
    Scopes(Vec<CutScope>),
}

impl Cut {
    /// The one sentence that names what was cut.
    fn reason(&self) -> String {
        match self {
            Self::Page => String::from("the workspace graph page was cut"),
            Self::Scopes(scopes) => scopes
                .iter()
                .map(CutScope::reason)
                .collect::<Vec<_>>()
                .join("; "),
        }
    }
}

/// What the graph could say, and why it could not say more.
///
/// The four states are the whole distinction the board needs, and collapsing
/// two of them is a bug: an **absent** or **empty** graph means the workspace
/// was never indexed, so the question was not asked and the wave must proceed
/// from the conflicts it can see. A **cut** graph means the question was asked
/// over a closure too small for the answer, which is not the same thing at all.
/// There the pairs serialize, because a missing node is not evidence that
/// nothing reaches the scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphState {
    /// The marker's `index/graph.db` does not exist: the workspace has not been
    /// indexed.
    Absent,
    /// The graph exists and holds no node: the indexer wrote nothing.
    Empty,
    /// Every item's reverse closure fit the query budget.
    Complete,
    /// A page or closure was cut at the graph crate's bound.
    Cut(Cut),
}

impl GraphState {
    /// Whether the graph answered the question at all.
    ///
    /// False for [`GraphState::Absent`] and [`GraphState::Empty`]: there was no
    /// index to ask. A false here is what tells `plan` to keep the wave and
    /// report the reason instead of serializing every pair.
    #[must_use]
    pub const fn indexed(&self) -> bool {
        matches!(self, Self::Complete | Self::Cut(_))
    }

    /// Whether every item's closure covered the whole graph it needed.
    #[must_use]
    pub const fn complete(&self) -> bool {
        matches!(self, Self::Complete)
    }

    /// The wire word.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Empty => "empty",
            Self::Complete => "complete",
            Self::Cut(_) => "cut",
        }
    }

    /// Why this state is not [`GraphState::Complete`], for a caller's report.
    ///
    /// A cut names what was cut: the scope globs, the budget and the matched
    /// count of each closure the budget stopped, or the workspace page when
    /// that fallback was the query.
    #[must_use]
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Absent => Some(format!(
                "the code graph is absent at {WORKSPACE_MARKER}/index/graph.db"
            )),
            Self::Empty => Some(String::from("the code graph has no nodes")),
            Self::Complete => None,
            Self::Cut(cut) => Some(cut.reason()),
        }
    }
}

/// What the bridge answered, and whether the graph answered at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The graph's state.
    pub graph: GraphState,
    /// The overlapping pairs, sorted by `(left, right)`. Empty when the graph
    /// was not indexed: there were no sets to compare.
    pub conflicts: Vec<Conflict>,
}

impl Report {
    /// The pair key a caller looks a conflict up by.
    ///
    /// The key is the sorted pair, so a caller does not have to know which item
    /// was reported first.
    #[must_use]
    pub fn pair_key(left: &str, right: &str) -> (String, String) {
        if left <= right {
            (left.to_owned(), right.to_owned())
        } else {
            (right.to_owned(), left.to_owned())
        }
    }
}

/// Open the workspace graph once and answer every overlapping pair.
///
/// The database is read, never created and never migrated: an absent
/// The graph file under the marker is [`GraphState::Absent`] with no pair at
/// all, so a
/// `plan` cannot mistake "no index yet" for "nothing depends on anything" or
/// for "everything conflicts". A database that exists but cannot be read is a
/// [`CoordError::Graph`], because a corrupt graph is a defect to repair, not an
/// absence to serialize past.
///
/// Each item is turned into its scope-seeded reverse closure. Only when a scope
/// cannot be named - an item with no glob - does the whole-workspace page stand
/// in, and that page is exactly the one that is cut on a real repository, so it
/// is the fallback and not the path.
///
/// # Errors
///
/// [`CoordError::Graph`] when the file exists but the read-only reader or the
/// scope query refuses it.
pub fn impact_conflicts(workspace: &Path, scopes: &[Scope]) -> Result<Report, CoordError> {
    let path = path_in(workspace);
    if !path.is_file() {
        return Ok(Report {
            graph: GraphState::Absent,
            conflicts: Vec::new(),
        });
    }
    let conn = queries::reader(workspace).map_err(CoordError::Graph)?;
    if is_empty(&conn).map_err(CoordError::Graph)? {
        return Ok(Report {
            graph: GraphState::Empty,
            conflicts: Vec::new(),
        });
    }
    if scopes.is_empty() || scopes.iter().any(|scope| scope.globs.is_empty()) {
        let page =
            subgraph(&conn, &GraphQuery::workspace(WORKSPACE_LIMIT)).map_err(CoordError::Graph)?;
        return Ok(conflicts_in(&page, scopes));
    }

    let mut cuts: Vec<CutScope> = Vec::new();
    let mut impacts: Vec<ImpactSet> = Vec::with_capacity(scopes.len());
    for scope in scopes {
        let globs: Vec<String> = scope
            .globs
            .iter()
            .map(|glob| glob.as_str().to_owned())
            .collect();
        let answer = scope_subgraph(&conn, &globs, WORKSPACE_LIMIT).map_err(CoordError::Graph)?;
        let completeness = if answer.closure.is_complete() {
            Completeness::Complete
        } else {
            Completeness::Incomplete
        };
        if answer.closure.is_truncated() {
            cuts.push(CutScope {
                id: scope.id.clone(),
                globs,
                budget: answer.subgraph.summary.limit,
                matched: answer.subgraph.summary.matched,
            });
        }
        impacts.push(ImpactSet::new(
            answer.subgraph.nodes.iter().map(|node| node.id.clone()),
            completeness,
        ));
    }
    let mut conflicts = Vec::new();
    for position in 0..scopes.len() {
        for other in position + 1..scopes.len() {
            let Some(overlap) = impacts[position].conflict(&impacts[other]) else {
                continue;
            };
            conflicts.push(Conflict::new(
                &scopes[position].id,
                &scopes[other].id,
                overlap,
            ));
        }
    }
    sort_conflicts(&mut conflicts);
    let graph = if cuts.is_empty() {
        GraphState::Complete
    } else {
        GraphState::Cut(Cut::Scopes(cuts))
    };
    Ok(Report { graph, conflicts })
}

/// Answer the overlapping pairs from one bounded subgraph.
///
/// Kept public so a caller that already read a subgraph - and a test that cannot
/// build a thousand-node database - can reuse the scheduler wiring without a
/// second graph query. An empty subgraph is [`GraphState::Empty`] with no pair:
/// an empty read is not a statement about the workspace, and it is not a
/// conflict either. A truncated subgraph is [`Cut::Page`], because a bare
/// subgraph carries no scope identity to name; only [`impact_conflicts`] knows
/// which item's closure it asked for.
#[must_use]
pub fn conflicts_in(subgraph: &Subgraph, scopes: &[Scope]) -> Report {
    if subgraph.nodes.is_empty() {
        return Report {
            graph: GraphState::Empty,
            conflicts: Vec::new(),
        };
    }
    let index = ImpactIndex::from_subgraph(subgraph);
    let impacts: Vec<ImpactSet> = scopes
        .iter()
        .map(|scope| index.impact(&scope.globs))
        .collect();
    let mut conflicts = Vec::new();
    for position in 0..scopes.len() {
        for other in position + 1..scopes.len() {
            let Some(overlap) = impacts[position].conflict(&impacts[other]) else {
                continue;
            };
            conflicts.push(Conflict::new(
                &scopes[position].id,
                &scopes[other].id,
                overlap,
            ));
        }
    }
    sort_conflicts(&mut conflicts);
    Report {
        graph: if index.is_complete() {
            GraphState::Complete
        } else {
            GraphState::Cut(Cut::Page)
        },
        conflicts,
    }
}

/// Parse the scope lines the board writes to the helper's standard input.
///
/// Blank lines are skipped. Every other line is `<id><TAB><glob>`; a repeated
/// id adds another glob to that item. A missing tab, an empty id, an empty glob
/// or a glob the plan refuses is a [`CoordError`]: a helper that skipped a
/// malformed line would answer about a board the caller did not describe.
///
/// # Errors
///
/// [`CoordError::Input`] for a malformed line, [`CoordError::Glob`] for a glob
/// outside the workspace.
pub fn parse_scopes(text: &str) -> Result<Vec<Scope>, CoordError> {
    let mut scopes: Vec<Scope> = Vec::new();
    let mut by_id: BTreeMap<String, usize> = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if line.trim().is_empty() {
            continue;
        }
        let Some((id, glob)) = line.split_once('\t') else {
            return Err(CoordError::Input {
                line: number,
                message: format!(
                    "expected `id<TAB>glob`, found {line:?}; one tab separates the two"
                ),
            });
        };
        let id = id.trim();
        let glob = glob.trim();
        if id.is_empty() {
            return Err(CoordError::Input {
                line: number,
                message: String::from("the item id is empty"),
            });
        }
        if glob.is_empty() {
            return Err(CoordError::Input {
                line: number,
                message: format!("item {id}: the glob is empty"),
            });
        }
        let parsed = Glob::parse(glob).map_err(|source| CoordError::Glob {
            line: number,
            id: id.to_owned(),
            source,
        })?;
        if let Some(position) = by_id.get(id) {
            scopes[*position].globs.push(parsed);
        } else {
            by_id.insert(id.to_owned(), scopes.len());
            scopes.push(Scope {
                id: id.to_owned(),
                globs: vec![parsed],
            });
        }
    }
    Ok(scopes)
}

/// Render a report in the wire protocol.
///
/// The graph line is first and always present. A scope cut follows with one
/// `cut` line per cut closure, in scope order, so the board can name the scope
/// rather than the page; the pair lines follow in the order
/// [`Report::conflicts`] carries, which [`conflicts_in`] has already sorted. An
/// absent or empty graph has no pair lines.
#[must_use]
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("graph\t");
    out.push_str(report.graph.as_str());
    out.push('\n');
    if let GraphState::Cut(Cut::Scopes(scopes)) = &report.graph {
        for scope in scopes {
            out.push_str("cut\t");
            out.push_str(&scope.id);
            out.push('\t');
            out.push_str(&scope.budget.to_string());
            out.push('\t');
            out.push_str(&scope.matched.to_string());
            for glob in &scope.globs {
                out.push('\t');
                out.push_str(glob);
            }
            out.push('\n');
        }
    }
    for conflict in &report.conflicts {
        out.push_str(&conflict.left);
        out.push('\t');
        out.push_str(&conflict.right);
        out.push('\t');
        match &conflict.overlap {
            ImpactOverlap::At(node) => {
                out.push_str("at:");
                out.push_str(node.as_str());
            }
            ImpactOverlap::Unknown => out.push_str("unknown"),
        }
        out.push('\n');
    }
    out
}

impl Conflict {
    fn new(left: &str, right: &str, overlap: ImpactOverlap) -> Self {
        let (left, right) = Report::pair_key(left, right);
        Self {
            left,
            right,
            overlap,
        }
    }
}

fn sort_conflicts(conflicts: &mut [Conflict]) {
    conflicts.sort_by(|one, other| {
        (one.left.as_str(), one.right.as_str()).cmp(&(other.left.as_str(), other.right.as_str()))
    });
}

/// Why the helper could not answer.
#[derive(Debug)]
pub enum CoordError {
    /// A scope line is not `id<TAB>glob`.
    Input {
        /// The one-based line number.
        line: usize,
        /// What was wrong with it.
        message: String,
    },
    /// A glob the plan's scope validator refuses.
    Glob {
        /// The one-based line number.
        line: usize,
        /// The item that declared it.
        id: String,
        /// The validator's refusal.
        source: automata_plan::ShapeError,
    },
    /// The graph exists but could not be read.
    Graph(GraphError),
    /// The workspace has no code graph to answer from.
    NoIndex {
        /// The path the graph would be at.
        path: std::path::PathBuf,
    },
    /// The command line is not the shape this helper accepts.
    Usage {
        /// What was wrong with it.
        message: String,
    },
    /// `git` refused the diff the caller asked for.
    Git {
        /// The revision the diff named.
        rev: String,
        /// The status `git` exited with.
        status: i32,
        /// What it wrote to standard error, trimmed.
        stderr: String,
    },
}

impl CoordError {
    /// The stable code a caller matches on.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Input { .. } => "COORD_BAD_LINE",
            Self::Glob { .. } => "COORD_BAD_GLOB",
            Self::Graph(_) => "COORD_GRAPH_UNAVAILABLE",
            Self::NoIndex { .. } => "COORD_GRAPH_ABSENT",
            Self::Git { .. } => "COORD_GIT_FAILED",
            Self::Usage { .. } => "COORD_BAD_USAGE",
        }
    }

    /// The process exit code: 1 for input the caller can fix, 2 when the graph
    /// could not be read at all.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Input { .. } | Self::Glob { .. } | Self::Usage { .. } => 1,
            Self::Graph(_) | Self::NoIndex { .. } | Self::Git { .. } => 2,
        }
    }

    /// The one line a caller needs to fix it.
    #[must_use]
    pub const fn hint(&self) -> &'static str {
        match self {
            Self::Input { .. } => {
                "each line is `id<TAB>glob`; repeat the id for an item with several globs"
            }
            Self::Glob { .. } => {
                "a scope is a relative, `/`-separated glob; `..` and an absolute path are refused"
            }
            Self::Graph(GraphError::StaleGraph { .. }) => {
                "the index is older than the tree; rebuild it before asking which tests a change reaches"
            }
            Self::Graph(GraphError::NotATest { .. }) => {
                "`symbols of` takes a symbol of kind `test`, as the index records it; \
                 `tests for` answers the other direction, from code to its tests"
            }
            Self::Graph(_) => {
                "an absent graph file is unknown for every pair; a corrupt one must be repaired or removed"
            }
            Self::NoIndex { .. } => {
                "there is no graph file; run the indexer before asking which tests a change reaches"
            }
            Self::Git { .. } => {
                "name a revision this checkout has, or pass the paths instead of a revision"
            }
            Self::Usage { .. } => {
                "`automata-coord --help` prints the three commands and their options"
            }
        }
    }
}

impl fmt::Display for CoordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input { line, message } => write!(f, "line {line}: {message}"),
            Self::Glob { line, id, source } => write!(f, "line {line}, item {id}: {source}"),
            Self::Graph(error) => write!(f, "the code graph could not be read: {error}"),
            Self::NoIndex { path } => {
                write!(f, "the workspace has no code graph at `{}`", path.display())
            }
            Self::Git {
                rev,
                status,
                stderr,
            } => write!(
                f,
                "`git diff` for revision `{rev}` exited {status}: {stderr}"
            ),
            Self::Usage { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for CoordError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Glob { source, .. } => Some(source),
            Self::Graph(error) => Some(error),
            Self::Input { .. } | Self::NoIndex { .. } | Self::Git { .. } | Self::Usage { .. } => {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use automata_graph::api::{EdgeRow, NodeKind, NodeRow, Summary};
    use automata_graph::{CoverageStatus, NodeId, ProjectKey};

    use super::*;

    #[test]
    fn repeated_ids_group_into_one_scope() -> Result<(), Box<dyn std::error::Error>> {
        let scopes = parse_scopes("B\tsrc/b/**\nA\tsrc/a/**\nA\tsrc/shared/*.rs\n")?;
        assert_eq!(scopes.len(), 2, "{scopes:?}");
        assert_eq!(scopes[0].id, "B");
        assert_eq!(scopes[1].id, "A");
        assert_eq!(scopes[1].globs.len(), 2, "{scopes:?}");
        Ok(())
    }

    #[test]
    fn a_malformed_line_is_a_typed_refusal() {
        let error = parse_scopes("A src/a/**\n").err();
        assert_eq!(error.as_ref().map(CoordError::code), Some("COORD_BAD_LINE"));
        assert_eq!(error.as_ref().map(CoordError::exit_code), Some(1));
        assert_eq!(
            error.as_ref().map(ToString::to_string),
            Some(String::from(
                "line 1: expected `id<TAB>glob`, found \"A src/a/**\"; one tab separates the two"
            ))
        );
    }

    #[test]
    fn a_glob_outside_the_workspace_is_a_typed_refusal() {
        for text in ["A\t/etc/**\n", "A\tcrates/../etc/**\n"] {
            let error = parse_scopes(text).err();
            assert_eq!(error.as_ref().map(CoordError::code), Some("COORD_BAD_GLOB"));
            assert_eq!(error.as_ref().map(CoordError::exit_code), Some(1));
            let message = error.as_ref().map_or_default(ToString::to_string);
            assert!(message.contains("item A"), "{message}");
        }
    }

    #[test]
    fn an_absent_graph_is_not_indexed_and_has_no_pair() -> Result<(), Box<dyn std::error::Error>> {
        let scopes = scopes(&[("A", "crates/a/**"), ("C", "crates/c/**")]);
        let root = automata_testkit::TempDir::new("coord-absent-graph")?;
        let report = impact_conflicts(root.path(), &scopes)?;
        assert_eq!(report.graph, GraphState::Absent);
        assert!(!report.graph.indexed());
        assert!(!report.graph.complete());
        assert_eq!(
            report.graph.reason().as_deref(),
            Some(&*format!(
                "the code graph is absent at {WORKSPACE_MARKER}/index/graph.db"
            ))
        );
        assert!(report.conflicts.is_empty(), "{report:?}");
        assert_eq!(render(&report), "graph\tabsent\n");
        assert!(!path_in(root.path()).exists(), "the helper created a graph");
        Ok(())
    }

    #[test]
    fn an_empty_graph_is_not_indexed_and_has_no_pair() -> Result<(), Box<dyn std::error::Error>> {
        let graph = automata_graph::Graph::open_in_memory()?;
        let subgraph = automata_graph::api::workspace_subgraph(&graph, WORKSPACE_LIMIT)?;
        let report = conflicts_in(
            &subgraph,
            &scopes(&[("A", "crates/a/**"), ("C", "crates/c/**")]),
        );
        assert_eq!(report.graph, GraphState::Empty);
        assert!(!report.graph.indexed());
        assert_eq!(
            report.graph.reason().as_deref(),
            Some("the code graph has no nodes")
        );
        assert!(report.conflicts.is_empty(), "{report:?}");
        Ok(())
    }

    #[test]
    fn a_real_graph_answers_at_the_shared_caller() -> Result<(), Box<dyn std::error::Error>> {
        // The whole path: one file graph, one workspace query, one scheduler
        // answer. The synthetic subgraph tests pin the rule; this pins that the
        // bridge actually opens the database and reads the real rows into it.
        let root = automata_testkit::TempDir::new("coord-real-graph")?;
        let mut graph = automata_graph::Graph::open_in(root.path())?;
        let project = ProjectKey::parse("coord")?;
        let registry = automata_graph::SymbolRef::new(
            &project,
            automata_graph::local_key("crates/core/src/registry.rs", "route"),
        )?;
        let a_work = automata_graph::SymbolRef::new(
            &project,
            automata_graph::local_key("crates/a/src/lib.rs", "work"),
        )?;
        let c_work = automata_graph::SymbolRef::new(
            &project,
            automata_graph::local_key("crates/c/src/lib.rs", "work"),
        )?;
        let mut batch = automata_graph::Snapshot::new();
        batch.project(automata_graph::ProjectSpec::new(
            project.clone(),
            "Coord",
            "crates/coord",
        )?);
        for (path, hash) in [
            ("crates/a/src/lib.rs", "hash-a"),
            ("crates/c/src/lib.rs", "hash-c"),
            ("crates/core/src/registry.rs", "hash-core"),
        ] {
            batch.file(automata_graph::FileSpec::new(&project, path, "rust", hash)?);
        }
        for (path, name) in [
            ("crates/a/src/lib.rs", "work"),
            ("crates/c/src/lib.rs", "work"),
            ("crates/core/src/registry.rs", "route"),
        ] {
            batch.symbol(automata_graph::SymbolDraft::new(
                &project,
                automata_graph::local_key(path, name),
                name,
                automata_graph::SymbolKind::Function,
                path,
                automata_graph::Range::new(1, 0, 3, 1)?,
            )?)?;
        }
        for target in [&a_work, &c_work] {
            batch.edge(automata_graph::Edge::new(
                registry.clone(),
                target.clone(),
                automata_graph::EdgeKind::Calls,
                automata_graph::EdgeSource::heuristic(automata_graph::Provenance::TreeSitter),
            ));
        }
        graph.write(&batch)?;
        drop(graph);

        let report = impact_conflicts(
            root.path(),
            &scopes(&[("A", "crates/a/**"), ("C", "crates/c/**")]),
        )?;
        assert_eq!(report.graph, GraphState::Complete);
        assert_eq!(
            report.conflicts,
            vec![Conflict {
                left: String::from("A"),
                right: String::from("C"),
                overlap: ImpactOverlap::At(automata_graph::NodeId::symbol(&registry)),
            }]
        );
        Ok(())
    }

    #[test]
    fn intersecting_scopes_name_the_shared_node() {
        let report = conflicts_in(
            &fixture(),
            &scopes(&[("C", "crates/c/**"), ("A", "crates/a/**")]),
        );
        assert_eq!(report.graph, GraphState::Complete);
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert_eq!(
            report.conflicts[0],
            Conflict {
                left: String::from("A"),
                right: String::from("C"),
                overlap: ImpactOverlap::At(node("crates/core/src/registry.rs")),
            }
        );
    }

    #[test]
    fn disjoint_scopes_have_no_pair() {
        let report = conflicts_in(
            &fixture(),
            &scopes(&[("A", "crates/a/**"), ("Z", "crates/z/**")]),
        );
        assert_eq!(report.graph, GraphState::Complete);
        assert!(report.conflicts.is_empty(), "{report:?}");
    }

    #[test]
    fn a_truncated_graph_cannot_prove_two_sets_disjoint() {
        let report = conflicts_in(
            &truncated_fixture(),
            &scopes(&[("A", "crates/a/**"), ("Z", "crates/z/**")]),
        );
        assert_eq!(report.graph, GraphState::Cut(Cut::Page));
        assert!(report.graph.indexed());
        assert!(!report.graph.complete());
        assert_eq!(
            report.graph.reason().as_deref(),
            Some("the workspace graph page was cut")
        );
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert_eq!(report.conflicts[0].overlap, ImpactOverlap::Unknown);
    }

    #[test]
    fn a_scope_cut_names_the_scope_and_its_budget() {
        // The sentence the Python board renders from the helper's `cut` line.
        // Both sides spell it the same way, because both are read by an
        // operator looking at the same cause.
        let one = CutScope {
            id: String::from("A"),
            globs: vec![String::from("src/a/**")],
            budget: 1000,
            matched: 1200,
        };
        assert_eq!(
            one.reason(),
            "the closure for A's scope `src/a/**` was cut at the 1000-node \
             budget (1200 matched)"
        );
        let report = Report {
            graph: GraphState::Cut(Cut::Scopes(vec![CutScope {
                id: String::from("A"),
                globs: vec![String::from("src/a/**"), String::from("src/b/**")],
                budget: 1000,
                matched: 1200,
            }])),
            conflicts: Vec::new(),
        };
        assert_eq!(
            report.graph.reason().as_deref(),
            Some(
                "the closure for A's scope `src/a/**`, `src/b/**` was cut at the \
                 1000-node budget (1200 matched)"
            )
        );
        assert_eq!(
            render(&report),
            "graph\tcut\ncut\tA\t1000\t1200\tsrc/a/**\tsrc/b/**\n"
        );
    }

    #[test]
    fn the_wire_format_is_sorted_and_names_the_graph() {
        let report = conflicts_in(
            &truncated_fixture(),
            &scopes(&[("Z", "crates/z/**"), ("A", "crates/a/**")]),
        );
        assert_eq!(render(&report), "graph\tcut\nA\tZ\tunknown\n");
    }

    fn scopes(entries: &[(&str, &str)]) -> Vec<Scope> {
        let mut text = String::new();
        for (id, glob) in entries {
            let _ = writeln!(text, "{id}\t{glob}");
        }
        match parse_scopes(&text) {
            Ok(scopes) => scopes,
            Err(error) => panic!("the fixture scopes should parse: {error}"),
        }
    }

    fn fixture() -> Subgraph {
        let a = node("crates/a/src/lib.rs");
        let c = node("crates/c/src/lib.rs");
        let registry = node("crates/core/src/registry.rs");
        let nodes = vec![
            row(a.clone(), "crates/a/src/lib.rs"),
            row(c.clone(), "crates/c/src/lib.rs"),
            row(registry.clone(), "crates/core/src/registry.rs"),
        ];
        let edges = vec![edge(registry.clone(), a), edge(registry, c)];
        Subgraph {
            nodes,
            edges,
            summary: Summary {
                matched: 3,
                returned: 3,
                edges: 2,
                edges_total: 2,
                cuts: automata_graph::api::SummaryCuts::default(),
                ..Summary::default()
            },
        }
    }

    fn truncated_fixture() -> Subgraph {
        let mut subgraph = fixture();
        subgraph.summary.cuts.truncated = true;
        subgraph
    }

    fn node(path: &str) -> NodeId {
        let project = match ProjectKey::parse("coord") {
            Ok(project) => project,
            Err(error) => panic!("the fixture project should parse: {error}"),
        };
        NodeId::file(&project, path)
    }

    fn row(id: NodeId, path: &str) -> NodeRow {
        NodeRow {
            id,
            kind: NodeKind::File,
            label: path.to_owned(),
            path: Some(path.to_owned()),
            line: None,
            span: None,
            symbols: Some(0),
            visibility: None,
            symbol_kind: None,
            labels: Vec::new(),
            coverage: CoverageStatus::Unknown,
            category: String::from("file"),
        }
    }

    fn edge(from: NodeId, to: NodeId) -> EdgeRow {
        EdgeRow {
            from,
            to,
            kind: String::from("imports"),
            confidence: String::from("resolved"),
            provenance: String::from("tree-sitter"),
        }
    }
}

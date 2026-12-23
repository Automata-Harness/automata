//! The bridge over a real graph larger than the old workspace page.
//!
//! `impact_conflicts` used to read one workspace page capped at
//! `WORKSPACE_LIMIT`; this fixture is larger than that before any edge is
//! drawn, so the old path could never clear a pair. The tests below are the
//! proof the item asks for on a file-backed graph: two small disjoint scopes
//! clear, a shared consumer conflicts, and a closure over the budget stays
//! unknown. The fixture is the shape of the real tree - crates with files, a
//! shared registry - not a synthetic `Subgraph` value.

use std::error::Error;
use std::fmt::Write as _;

use automata_coord::impact::{Cut, GraphState, Scope, impact_conflicts, parse_scopes};
use automata_graph::api::NodeId;
use automata_graph::{
    Edge, EdgeKind, EdgeSource, FileSpec, Graph, NoteLink, NoteLinkKind, NoteSpec, ProjectKey,
    ProjectSpec, Provenance, Range, Snapshot, SymbolDraft, SymbolKind, SymbolRef, local_key,
};
use automata_scheduler::ImpactOverlap;

const FILLER: usize = 1_200;
const CALLERS: usize = 1_001;

struct Large {
    dir: automata_testkit::TempDir,
    route: SymbolRef,
}

fn large() -> Result<Large, Box<dyn Error>> {
    let dir = automata_testkit::TempDir::new("coord-scope-bridge")?;
    let project = ProjectKey::parse("synth")?;
    let a = SymbolRef::new(&project, local_key("crates/a/src/lib.rs", "work_a"))?;
    let b = SymbolRef::new(&project, local_key("crates/b/src/lib.rs", "work_b"))?;
    let route = SymbolRef::new(&project, local_key("crates/core/src/registry.rs", "route"))?;
    let hot = SymbolRef::new(&project, local_key("crates/hub/src/lib.rs", "hot"))?;

    let mut batch = Snapshot::new();
    batch.project(ProjectSpec::new(
        project.clone(),
        "Synthetic",
        "crates/synth",
    )?);
    for path in [
        "crates/a/src/lib.rs",
        "crates/b/src/lib.rs",
        "crates/z/src/lib.rs",
        "crates/core/src/registry.rs",
        "crates/hub/src/lib.rs",
        "crates/filler/src/lib.rs",
        "crates/callers/src/lib.rs",
    ] {
        batch.file(FileSpec::new(
            &project,
            path,
            "rust",
            format!("hash-{path}"),
        )?);
    }

    for (line, (path, name)) in [
        ("crates/a/src/lib.rs", "work_a"),
        ("crates/b/src/lib.rs", "work_b"),
        ("crates/z/src/lib.rs", "work_z"),
        ("crates/core/src/registry.rs", "route"),
        ("crates/hub/src/lib.rs", "hot"),
    ]
    .into_iter()
    .enumerate()
    {
        batch.symbol(SymbolDraft::new(
            &project,
            local_key(path, name),
            name,
            SymbolKind::Function,
            path,
            Range::new(u32::try_from(line + 1)?, 0, u32::try_from(line + 2)?, 1)?,
        )?)?;
    }

    for index in 0..FILLER {
        batch.symbol(SymbolDraft::new(
            &project,
            local_key("crates/filler/src/lib.rs", &format!("f{index}")),
            format!("f{index}"),
            SymbolKind::Function,
            "crates/filler/src/lib.rs",
            Range::new(u32::try_from(index + 1)?, 0, u32::try_from(index + 2)?, 1)?,
        )?)?;
    }

    for target in [&a, &b] {
        batch.edge(Edge::new(
            route.clone(),
            target.clone(),
            EdgeKind::Calls,
            EdgeSource::heuristic(Provenance::TreeSitter),
        ));
    }
    for index in 0..CALLERS {
        let caller = SymbolRef::new(
            &project,
            local_key("crates/callers/src/lib.rs", &format!("caller{index}")),
        )?;
        batch.symbol(SymbolDraft::new(
            &project,
            caller.key().to_owned(),
            format!("caller{index}"),
            SymbolKind::Function,
            "crates/callers/src/lib.rs",
            Range::new(u32::try_from(index + 1)?, 0, u32::try_from(index + 2)?, 1)?,
        )?)?;
        batch.edge(Edge::new(
            caller,
            hot.clone(),
            EdgeKind::Calls,
            EdgeSource::heuristic(Provenance::TreeSitter),
        ));
    }
    for (note, target, link) in [("notes/a.md", "work_a", &a), ("notes/b.md", "work_b", &b)] {
        batch.note(NoteSpec::new(note, note, format!("# {note}"), note)?);
        batch.note_link(NoteLink::new(
            note,
            NoteLinkKind::Symbol,
            target,
            Some((*link).clone()),
        )?);
    }

    let mut graph = Graph::open_in(dir.path())?;
    graph.write(&batch)?;
    drop(graph);
    Ok(Large { dir, route })
}

#[test]
fn a_large_real_graph_lets_two_disjoint_scopes_clear() -> Result<(), Box<dyn Error>> {
    // Before this item the workspace page was cut here before the pair was
    // asked, so both items were held. A complete and empty conflict list is
    // the non-empty wave the board could not compute.
    let fixture = large()?;
    let report = impact_conflicts(
        fixture.dir.path(),
        &scopes(&[("A", "crates/a/**"), ("Z", "crates/z/**")]),
    )?;
    assert_eq!(report.graph, GraphState::Complete);
    assert!(report.graph.complete());
    assert!(report.conflicts.is_empty(), "{report:?}");
    Ok(())
}

#[test]
fn two_scopes_that_share_a_consumer_conflict_at_it() -> Result<(), Box<dyn Error>> {
    let fixture = large()?;
    let report = impact_conflicts(
        fixture.dir.path(),
        &scopes(&[("A", "crates/a/**"), ("B", "crates/b/**")]),
    )?;
    assert_eq!(report.graph, GraphState::Complete);
    assert_eq!(report.conflicts.len(), 1, "{report:?}");
    assert_eq!(report.conflicts[0].left, "A");
    assert_eq!(report.conflicts[0].right, "B");
    assert_eq!(
        report.conflicts[0].overlap,
        ImpactOverlap::At(NodeId::symbol(&fixture.route))
    );
    Ok(())
}

#[test]
fn a_closure_over_the_budget_stays_unknown() -> Result<(), Box<dyn Error>> {
    let fixture = large()?;
    let report = impact_conflicts(
        fixture.dir.path(),
        &scopes(&[("H", "crates/hub/**"), ("Z", "crates/z/**")]),
    )?;
    assert!(matches!(&report.graph, GraphState::Cut(_)));
    assert!(!report.graph.complete());
    let reason = report.graph.reason().unwrap_or_default();
    assert!(reason.contains("H's scope"), "{reason}");
    assert!(reason.contains("`crates/hub/**`"), "{reason}");
    assert!(reason.contains("1000-node budget"), "{reason}");
    assert!(reason.contains("matched"), "{reason}");
    assert!(!reason.contains("page"), "{reason}");
    assert_eq!(report.conflicts.len(), 1, "{report:?}");
    assert_eq!(report.conflicts[0].overlap, ImpactOverlap::Unknown);
    Ok(())
}

#[test]
fn the_whole_workspace_page_is_only_the_fallback() -> Result<(), Box<dyn Error>> {
    // A scope with no globs cannot be named, so the bridge asks the old page
    // rather than inventing a seed. On this graph that page is cut, which is
    // exactly why it is no longer the normal path.
    let fixture = large()?;
    let scopes = vec![
        Scope {
            id: String::from("A"),
            globs: Vec::new(),
        },
        Scope {
            id: String::from("Z"),
            globs: Vec::new(),
        },
    ];
    let report = impact_conflicts(fixture.dir.path(), &scopes)?;
    assert_eq!(report.graph, GraphState::Cut(Cut::Page));
    assert_eq!(
        report.graph.reason().as_deref(),
        Some("the workspace graph page was cut")
    );
    assert_eq!(report.conflicts.len(), 1, "{report:?}");
    assert_eq!(report.conflicts[0].overlap, ImpactOverlap::Unknown);
    Ok(())
}

#[test]
fn an_empty_graph_file_is_empty_not_absent() -> Result<(), Box<dyn Error>> {
    let dir = automata_testkit::TempDir::new("coord-scope-empty")?;
    let graph = Graph::open_in(dir.path())?;
    drop(graph);
    let report = impact_conflicts(
        dir.path(),
        &scopes(&[("A", "crates/a/**"), ("Z", "crates/z/**")]),
    )?;
    assert_eq!(report.graph, GraphState::Empty);
    assert!(!report.graph.indexed());
    assert!(report.conflicts.is_empty(), "{report:?}");
    Ok(())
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

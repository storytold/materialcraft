use crate::{AnnotationSelection, Session, execute, sample_session};
use materialcraft_core::{Comment, NodeId};
use serde_json::{Value, json};

fn run(session: &mut Session, id: &str, parameters: Value) -> Value {
    execute(session, id, &parameters).unwrap_or_else(|error| panic!("{id}: {error}"))
}

/// A second package, made active, whose new graph holds a labelled node and a comment
fn second_package(session: &mut Session) -> (u64, usize, NodeId) {
    run(session, "file.newPackage", json!({"name": "Other"}));
    run(session, "file.new", json!({"template": "empty", "name": "Hidden"}));
    let node = NodeId(run(session, "graph.node.add", json!({"def": "levels"}))["id"].as_u64().unwrap_or_default());
    run(session, "graph.node.rename", json!({"id": node.0, "label": "Rusty bolts"}));
    let graph = session.graph().unwrap_or_else(|error| panic!("{error}"));
    let comment_id = graph.next_id;
    session.graph_mut().unwrap_or_else(|error| panic!("{error}")).comments.push(Comment {
        id: comment_id,
        text: "Tweak\nthe rust mask later".into(),
        pos: [0.0; 2],
        size: [10.0; 2],
    });
    (session.document_id, session.graph, node)
}

fn kinds(found: &Value) -> Vec<(&str, u64)> {
    found.as_array().into_iter().flatten().map(|item| (item["kind"].as_str().unwrap_or_default(), item["document"].as_u64().unwrap_or_default())).collect()
}

#[test]
fn find_searches_graphs_of_packages_that_are_not_active() {
    let mut session = sample_session();
    let first = session.document_id;
    let (other, _, _) = second_package(&mut session);
    run(&mut session, "package.activate", json!({"document": first}));

    let found = run(&mut session, "graph.find", json!({"query": "rust"}));
    let kinds = kinds(&found);
    assert!(kinds.contains(&("node", other)), "the renamed node in the inactive package is missing: {found}");
    assert!(kinds.contains(&("comment", other)), "the comment matched on its second line is missing: {found}");

    let narrowed = run(&mut session, "graph.find", json!({"query": "RUST bolts"}));
    assert_eq!(self::kinds(&narrowed), vec![("node", other)], "every word must match, ignoring case");
}

#[test]
fn reveal_opens_the_package_and_graph_and_selects_the_item() {
    let mut session = sample_session();
    let first = session.document_id;
    let (other, graph, node) = second_package(&mut session);
    run(&mut session, "package.activate", json!({"document": first}));
    run(&mut session, "graph.open", json!({"graph": 0}));

    run(&mut session, "graph.reveal", json!({"document": other, "graph": graph, "kind": "node", "id": node.0}));
    assert_eq!((session.document_id, session.graph), (other, graph));
    assert_eq!(session.selection, vec![node]);

    let comment = run(&mut session, "graph.find", json!({"query": "mask"}));
    let comment_id = comment[0]["id"].as_u64().unwrap_or_default();
    run(&mut session, "graph.reveal", json!({"graph": graph, "kind": "comment", "id": comment_id}));
    assert!(session.selection.is_empty(), "selecting a comment leaves no node selected");
    assert_eq!(session.annotation_selection, Some(AnnotationSelection::Comment(comment_id)));
}

#[test]
fn reveal_of_a_missing_item_changes_nothing() {
    let mut session = sample_session();
    let first = session.document_id;
    let (other, graph, _) = second_package(&mut session);
    run(&mut session, "package.activate", json!({"document": first}));
    let before = session.graph;

    assert!(execute(&mut session, "graph.reveal", &json!({"document": other, "graph": graph, "kind": "pin", "id": u64::MAX})).is_err());
    assert_eq!((session.document_id, session.graph), (first, before));
}

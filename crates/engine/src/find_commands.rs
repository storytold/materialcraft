//! Find nodes, frames, comments and pins by text across every graph of every open package, and
//! reveal one: activate its package, open its graph and select it

use materialcraft_core::{Graph, Node, Package};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, strp, u64p};
use crate::{Result, Session, cmd};

/// Matches returned when the caller gives no `limit`
const DEFAULT_LIMIT: usize = 200;

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "graph.find",
            "Find in graphs",
            [],
            None,
            "{query, limit?} searches node labels and types, frame titles and descriptions, comment text and pin names in every graph of every open package (case-insensitive, every word must match); returns [{document, package, graph, graphName, kind: node|frame|comment|pin, id, label, detail}]",
            always,
            find
        ),
        cmd!(
            "graph.reveal",
            "Reveal in graph",
            [],
            None,
            "{document?, graph, kind: node|frame|comment|pin, id} activates the package, opens the graph and selects the item",
            always,
            reveal
        ),
    ]
}

/// One searchable item: what the user reads and what else the query may match
struct Item {
    kind: &'static str,
    id: u64,
    label: String,
    detail: String,
}

/// A node's display label: its own label, its instance's, its identifier, else its type's label
fn node_display_label(node: &Node) -> String {
    if !node.label.is_empty() {
        return node.label.clone();
    }

    if let Some(instance) = &node.instance {
        return if instance.label.is_empty() { instance.graph.clone() } else { instance.label.clone() };
    }

    match node.def.as_str() {
        "graph_instance" => match node.params.get("graph") {
            Some(materialcraft_core::Value::Text(graph)) => graph.clone(),
            _ => "Graph instance".into(),
        },
        "output" | "input_color" | "input_grayscale" | "input_value" => materialcraft_eval::identifier(node),
        def => materialcraft_nodes::find(def).map_or_else(|| def.to_string(), |definition| definition.label.to_string()),
    }
}

/// The node's type, as the search also matches it
fn node_type(node: &Node) -> String {
    match materialcraft_nodes::find(&node.def) {
        Some(definition) => format!("{} {}", definition.label, node.def),
        None => node.def.clone(),
    }
}

fn items(graph: &Graph) -> Vec<Item> {
    let nodes = graph.nodes.iter().map(|node| Item { kind: "node", id: node.id.0, label: node_display_label(node), detail: node_type(node) });
    let frames = graph.frames.iter().map(|frame| Item { kind: "frame", id: frame.id, label: frame.title.clone(), detail: frame.description.clone() });
    let comments =
        graph.comments.iter().map(|comment| Item { kind: "comment", id: comment.id, label: first_line(&comment.text), detail: comment.text.clone() });
    let pins = graph.pins.iter().map(|pin| Item { kind: "pin", id: pin.id, label: pin.name.clone(), detail: String::new() });
    nodes.chain(frames).chain(comments).chain(pins).collect()
}

fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_string()
}

fn find(session: &mut Session, parameters: &Value) -> Result<Value> {
    let query = strp(parameters, "query").ok_or_else(|| bad("graph.find", "`query` is required"))?;
    let limit = u64p(parameters, "limit").map_or(DEFAULT_LIMIT, |limit| usize::try_from(limit).unwrap_or(usize::MAX));
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Ok(json!([]));
    }

    // (label starts with the first word, document, graph, item order) keeps the order stable
    let mut found: Vec<(bool, Value)> = Vec::new();
    for (document, package, _, _) in session.open_packages() {
        found.extend(matches_in(document, package, &words));
    }
    found.sort_by_key(|(prefix, _)| !prefix);
    Ok(Value::Array(found.into_iter().take(limit).map(|(_, found)| found).collect()))
}

fn matches_in(document: u64, package: &Package, words: &[String]) -> Vec<(bool, Value)> {
    let mut found = Vec::new();
    for (index, graph) in package.graphs.iter().enumerate() {
        for item in items(graph) {
            let label = item.label.to_lowercase();
            let haystack = format!("{label} {}", item.detail.to_lowercase());
            if !words.iter().all(|word| haystack.contains(word.as_str())) {
                continue;
            }

            let prefix = words.first().is_some_and(|word| label.starts_with(word.as_str()));
            found.push((
                prefix,
                json!({
                    "document": document, "package": package.name, "graph": index, "graphName": graph.display_name(),
                    "kind": item.kind, "id": item.id, "label": item.label, "detail": item.detail,
                }),
            ));
        }
    }
    found
}

fn reveal(session: &mut Session, parameters: &Value) -> Result<Value> {
    let kind = strp(parameters, "kind").ok_or_else(|| bad("graph.reveal", "`kind` is required"))?;
    if !matches!(kind, "node" | "frame" | "comment" | "pin") {
        return Err(bad("graph.reveal", "kind must be node, frame, comment or pin"));
    }
    let id = u64p(parameters, "id").ok_or_else(|| bad("graph.reveal", "`id` is required"))?;
    let graph = u64p(parameters, "graph").and_then(|graph| usize::try_from(graph).ok()).ok_or_else(|| bad("graph.reveal", "`graph` is required"))?;
    let document = u64p(parameters, "document").unwrap_or(session.document_id);

    let package = session.open_packages().into_iter().find(|(open, ..)| *open == document).map(|(_, package, ..)| package);
    let package = package.ok_or_else(|| bad("graph.reveal", format!("no open package {document}")))?;
    let target = package.graphs.get(graph).ok_or_else(|| bad("graph.reveal", format!("no graph {graph}")))?;
    if !items(target).iter().any(|item| item.kind == kind && item.id == id) {
        return Err(bad("graph.reveal", format!("no {kind} {id} in graph {graph}")));
    }

    if document != session.document_id {
        crate::execute(session, "package.activate", &json!({"document": document}))?;
    }
    if graph != session.graph {
        crate::execute(session, "graph.open", &json!({"graph": graph}))?;
    }
    if kind == "node" {
        crate::execute(session, "graph.annotation.select", &json!({}))?;
        crate::execute(session, "graph.select", &json!({"ids": [id]}))?;
    } else {
        crate::execute(session, "graph.annotation.select", &json!({"kind": kind, "id": id}))?;
    }

    Ok(json!({"document": document, "graph": graph, "kind": kind, "id": id}))
}

#[cfg(test)]
#[path = "find_commands.test.rs"]
mod tests;

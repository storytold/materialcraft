//! Preserve the spelling and surrounding expression when a value input changes its identifier.
use crate::{Result, commands::bad};
use materialcraft_core::{Graph, NodeId};
use materialcraft_eval::identifier;
use std::sync::Arc;

pub(super) fn update(graph: &mut Graph, id: NodeId, previous: &str, next: Option<&str>, command: &str) -> Result<()> {
    if graph.node(id)?.def != "input_value"
        || graph.exposed.iter().any(|input| input.id == previous)
        || graph.nodes.iter().any(|other| other.id != id && other.def == "input_value" && identifier(other) == previous)
    {
        return Ok(());
    }

    for input in &mut graph.exposed {
        if let Some(changed) = rewrite(&input.visible_if, previous, next, command)? {
            input.visible_if = changed;
        }
    }
    for port in &mut graph.nodes {
        if (next.is_some() || port.id != id)
            && let Some(metadata) = &mut port.port_metadata
            && let Some(changed) = rewrite(&metadata.visible_if, previous, next, command)?
        {
            Arc::make_mut(metadata).visible_if = changed;
        }
    }
    Ok(())
}

fn identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

// Return the name and its full accessor, consuming quoted names as a unit even if they contain "input.".
fn accessor(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix('.') {
        let name = &rest[..rest.find(|c| !identifier_char(c)).unwrap_or(rest.len())];
        return (!name.is_empty()).then(|| (name, &text[..1 + name.len()]));
    }
    let quoted = text.strip_prefix('[')?.trim_start();
    let quote = quoted.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (name, tail) = quoted[1..].split_once(quote)?;
    let rest = tail.trim_start().strip_prefix(']')?;
    Some((name, &text[..text.len() - rest.len()]))
}

fn rewrite(condition: &str, previous: &str, next: Option<&str>, command: &str) -> Result<Option<String>> {
    let mut output = String::new();
    let mut copied = 0;
    let mut consumed = 0;
    for (index, _) in condition.match_indices("input") {
        if index < consumed || condition[..index].ends_with(identifier_char) {
            continue;
        }
        let text = condition[index + "input".len()..].trim_start();
        let Some((name, access)) = accessor(text) else { continue };
        let start = condition.len() - text.len();
        consumed = start + access.len();
        if name != previous {
            continue;
        }
        let next = next.ok_or_else(|| bad(command, format!("Update the Visible if conditions that use {previous} before removing it.")))?;
        output.push_str(&condition[copied..start]);
        let can_reuse = if access.starts_with('.') {
            next.chars().all(identifier_char)
        } else {
            access.trim_start_matches('[').trim_start().chars().next().is_some_and(|quote| !next.contains(quote))
        };
        if can_reuse {
            output.push_str(&access.replacen(name, next, 1));
        } else {
            let quote = ['"', '\''].into_iter().find(|&c| !next.contains(c)).ok_or_else(|| bad(command, "Choose an identifier that Visible if can quote."))?;
            output.push_str(&format!("[{quote}{next}{quote}]"));
        }
        copied = consumed;
    }
    if copied == 0 {
        return Ok(None);
    }
    output.push_str(&condition[copied..]);
    Ok(Some(output))
}

//! Edit menu: clipboard, duplicate, delete and selection

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value as J, json};

use materialcraft_core::{Connection, NodeId};

use crate::Clip;
use crate::commands::{CommandSpec, always, bad, has_graph, has_selection, ids_param, point};
use crate::{Result, Session, cmd};

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("edit.copy", "Copy selection", [], Some("Ctrl+C"), "{ids?} copies nodes (and the wires between them)", has_selection, copy),
        cmd!("edit.cut", "Cut selection", [], None, "{ids?}", has_selection, cut),
        cmd!("edit.paste", "Paste", [], Some("Ctrl+V"), "{at? [x, y], clip? (JSON from edit.copy)} pastes nodes, selected", has_clip_or_param, paste),
        cmd!(
            "edit.duplicate",
            "Duplicate selection",
            [],
            Some("Ctrl+D"),
            "{ids?} duplicates nodes with their inner wires and their inputs",
            has_selection,
            duplicate
        ),
        cmd!(
            "edit.pasteWithoutLinks",
            "Paste without link",
            [],
            None,
            "{at?, snapToGrid?} pastes without incoming links",
            has_clip_or_param,
            |session, parameters| {
                let mut parameters = parameters.as_object().cloned().unwrap_or_default();
                parameters.insert("withoutLinks".into(), J::Bool(true));
                paste(session, &J::Object(parameters))
            }
        ),
        cmd!(
            "edit.duplicateWithoutLinks",
            "Duplicate selection without link",
            [],
            Some("Ctrl+Shift+D"),
            "{ids?, snapToGrid?} duplicates without incoming links",
            has_selection,
            |session, parameters| {
                let mut parameters = parameters.as_object().cloned().unwrap_or_default();
                parameters.insert("withoutLinks".into(), J::Bool(true));
                duplicate(session, &J::Object(parameters))
            }
        ),
        cmd!(
            "edit.delete",
            "Delete selection",
            [],
            Some("Delete"),
            "{ids?, wires?: [{to, toPort}]} removes selected nodes and links in one undo step",
            has_deletable_selection,
            delete
        ),
        cmd!(
            "edit.deleteRelink",
            "Delete and relink",
            [],
            Some("Backspace"),
            "{ids?} deletes nodes and joins what fed their first input to what they fed",
            has_deletable_selection,
            delete_relink
        ),
        cmd!("edit.selectAll", "Select all", [], Some("Ctrl+A"), "{}", has_graph, |s, _| {
            s.selection = s.graph()?.nodes.iter().map(|n| n.id).collect();
            Ok(json!({"selected": s.selection.len()}))
        }),
        cmd!("edit.selectNone", "Deselect", [], None, "{}", always, |s, _| {
            s.selection.clear();
            s.annotation_selection = None;
            Ok(J::Null)
        }),
    ]
}

fn has_clip_or_param(s: &Session) -> std::result::Result<(), String> {
    // `clip` may come with the params; the check happens in `paste`
    has_graph(s)
}

fn clip_of(s: &Session, ids: &[NodeId]) -> Result<Clip> {
    let g = s.graph()?;
    let ids: std::collections::BTreeSet<_> = ids.iter().copied().collect();
    Ok(Clip {
        nodes: g.nodes.iter().filter(|n| ids.contains(&n.id)).cloned().collect(),
        connections: g.connections.iter().filter(|c| ids.contains(&c.from) && ids.contains(&c.to)).cloned().collect(),
        inputs: g.connections.iter().filter(|c| !ids.contains(&c.from) && ids.contains(&c.to)).cloned().collect(),
        source_graph: Some(g.name.clone()),
    })
}

fn copy(s: &mut Session, p: &J) -> Result<J> {
    let ids = ids_param(s, "edit.copy", p)?;
    let clip = clip_of(s, &ids)?;
    let out = serde_json::to_value(&clip).unwrap_or(J::Null);
    s.clipboard = Some(clip);
    Ok(json!({"copied": ids.len(), "clip": out}))
}

fn cut(s: &mut Session, p: &J) -> Result<J> {
    let r = copy(s, p)?;
    delete(s, p)?;
    Ok(r)
}

/// Insert copied nodes and their wires with fresh ids
fn insert_clip(s: &mut Session, clip: &Clip, at: Option<[f32; 2]>, offset: [f32; 2], outer: &[Connection], snap: Option<u32>) -> Result<Vec<NodeId>> {
    let g = s.graph_mut()?;
    let min = clip.nodes.iter().fold([f32::MAX, f32::MAX], |m, n| [m[0].min(n.pos[0]), m[1].min(n.pos[1])]);
    let shift = match at {
        Some(a) if min[0] < f32::MAX => [a[0] - min[0], a[1] - min[1]],
        _ => offset,
    };

    let mut map: BTreeMap<NodeId, NodeId> = BTreeMap::new();
    for n in &clip.nodes {
        let id = NodeId(g.alloc_id());
        map.insert(n.id, id);
        let mut c = n.clone();
        c.id = id;
        c.pos = crate::graph_grid::translate(n.pos, shift, snap);
        g.nodes.push(c);
    }
    let mut wires: Vec<_> = clip
        .connections
        .iter()
        .filter_map(|c| Some(Connection { from: *map.get(&c.from)?, from_port: c.from_port.clone(), to: *map.get(&c.to)?, to_port: c.to_port.clone() }))
        .collect();
    if !outer.is_empty() {
        let present: std::collections::BTreeSet<_> = g.nodes.iter().map(|n| n.id).collect();
        wires.extend(
            outer
                .iter()
                .filter(|c| present.contains(&c.from))
                .filter_map(|c| Some(Connection { from: c.from, from_port: c.from_port.clone(), to: *map.get(&c.to)?, to_port: c.to_port.clone() })),
        );
    }
    if !wires.is_empty() {
        // Only the newly allocated targets receive wires. Validate a normal paste as one DAG.
        let mut targets = std::collections::BTreeSet::new();
        let distinct = wires.iter().all(|c| targets.insert((c.to, c.to_port.as_str())));
        if distinct {
            let start = g.connections.len();
            g.connections.append(&mut wires);
            if g.topo_order().len() != g.nodes.len() {
                wires = g.connections.split_off(start);
            }
        }
        // Imported clips with conflicting inputs or cycles retain the per-wire editing behavior.
        for c in wires {
            let _ = g.connect(c.from, &c.from_port, c.to, &c.to_port);
        }
    }
    Ok(map.into_values().collect())
}

fn paste(s: &mut Session, p: &J) -> Result<J> {
    let clip = match p.get("clip") {
        Some(c) => serde_json::from_value::<Clip>(c.clone()).map_err(|e| bad("edit.paste", format!("bad clip: {e}")))?,
        None => s.clipboard.clone().ok_or_else(|| bad("edit.paste", "the clipboard is empty"))?,
    };

    let at = point(p, "at");
    let keep_inputs = !crate::commands::boolp(p, "withoutLinks").unwrap_or(false) && clip.source_graph.as_deref() == Some(s.graph()?.name.as_str());
    let snap = s.snap_grid(crate::commands::boolp(p, "snapToGrid").unwrap_or(false));

    s.edit("Paste", |s| {
        let ids = insert_clip(s, &clip, at, crate::graph_grid::duplicate_offset(40.0, snap), if keep_inputs { &clip.inputs } else { &[] }, snap)?;
        s.selection = ids.clone();
        Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
    })
}

fn duplicate(s: &mut Session, p: &J) -> Result<J> {
    let ids = ids_param(s, "edit.duplicate", p)?;
    let clip = clip_of(s, &ids)?;
    let keep = !matches!(p.get("withoutLinks"), Some(J::Bool(true)));
    let snap = s.snap_grid(crate::commands::boolp(p, "snapToGrid").unwrap_or(false));
    s.edit("Duplicate", |s| {
        let new = insert_clip(s, &clip, None, crate::graph_grid::duplicate_offset(40.0, snap), if keep { &clip.inputs } else { &[] }, snap)?;
        s.selection = new.clone();
        Ok(json!({"ids": new.iter().map(|i| i.0).collect::<Vec<_>>()}))
    })
}

fn has_deletable_selection(session: &Session) -> std::result::Result<(), String> {
    if session.annotation_selection.is_some() { has_graph(session) } else { has_selection(session) }
}

fn delete_annotation(session: &mut Session) -> Result<J> {
    let selection = session.annotation_selection;
    let target = session.annotation_target.clone();
    let mut items = target.items(session)?;
    match selection {
        Some(crate::AnnotationSelection::Frame(id)) => items.frames.retain(|frame| frame.id != id),
        Some(crate::AnnotationSelection::Comment(id)) => items.comments.retain(|comment| comment.id != id),
        Some(crate::AnnotationSelection::Pin(id)) => items.pins.retain(|pin| pin.id != id),
        None => {}
    }
    session.edit("Delete annotation", |session| {
        target.replace(session, items)?;
        session.annotation_selection = None;
        Ok(json!({"deleted": 1}))
    })
}

pub(crate) fn delete_with_wires(session: &mut Session, command: &str, params: &J) -> Result<J> {
    session.group("Delete selection", |session| {
        // Validate the explicit links before node removal also removes their incident links.
        let target = crate::SelectionTarget::resolve(session, params)?;
        let has_nodes = if let Some(ids) = params.get("ids") {
            let ids = ids.as_array().filter(|ids| ids.iter().all(J::is_u64)).ok_or_else(|| bad(command, "ids must be a list of node IDs"))?;
            !ids.is_empty()
        } else {
            target.as_ref().is_none_or(crate::SelectionTarget::standalone) && (params.get("id").is_some() || !session.selection.is_empty())
        };
        let links = crate::wire_cmds::delete(session, params)?;
        let mut result = if !has_nodes {
            json!({"ids": [], "selected": 0, "deleted": 0})
        } else if let Some(result) = crate::selection_commands::execute(session, command, params) {
            result?
        } else if command == "edit.deleteRelink" {
            delete_relink(session, params)?
        } else {
            delete(session, params)?
        };
        result["deletedWires"] = links["deleted"].clone();
        Ok(result)
    })
}

fn delete(s: &mut Session, p: &J) -> Result<J> {
    if s.annotation_selection.is_some() && p.get("ids").is_none() {
        return delete_annotation(s);
    }

    let ids: HashSet<_> = ids_param(s, "edit.delete", p)?.into_iter().collect();
    s.edit("Delete", |s| {
        s.graph_mut()?.retain_nodes(|id| !ids.contains(&id));
        s.selection.retain(|i| !ids.contains(i));
        if s.view2d.node.is_some_and(|n| ids.contains(&n)) {
            s.view2d.node = None;
        }
        Ok(json!({"deleted": ids.len()}))
    })
}

fn would_create_cycle(connections: &[Connection], from: NodeId, to: NodeId) -> bool {
    if from == to {
        return true;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![to];
    while let Some(node) = stack.pop() {
        if node == from {
            return true;
        }
        if !seen.insert(node) {
            continue;
        }
        for connection in connections {
            if connection.from == node {
                stack.push(connection.to);
            }
        }
    }
    false
}

fn replacement_type_valid(s: &Session, from: NodeId, from_port: &str, to: NodeId, to_port: &str) -> bool {
    let Ok(graph) = s.graph() else {
        return false;
    };
    let Ok(target) = graph.node(to) else {
        return false;
    };
    let Ok(source_type) = materialcraft_nodes::output_port_value_type(graph, from, from_port) else {
        return false;
    };
    let expected = target.input_values.get(to_port).copied().or_else(|| {
        target
            .instance
            .as_ref()?
            .inputs
            .iter()
            .find(|port| port.identifier == to_port)
            .and_then(|port| materialcraft_core::ValueType::from_code(port.type_code))
    });
    match expected {
        Some(expected) => source_type == Some(expected),
        None => source_type.is_none() || matches!(target.def.as_str(), "output" | "dot"),
    }
}

fn delete_relink(s: &mut Session, p: &J) -> Result<J> {
    if s.annotation_selection.is_some() && p.get("ids").is_none() {
        return delete_annotation(s);
    }

    let ids = ids_param(s, "edit.deleteRelink", p)?;
    s.edit("Delete and relink", |s| {
        let ports_by_id: Vec<Vec<String>> = ids.iter().map(|id| s.input_ports(*id)).collect();
        let id_set: std::collections::BTreeSet<NodeId> = ids.iter().cloned().collect();
        let (sources, outs) = {
            let graph = s.graph()?;
            let mut sources: BTreeMap<NodeId, Option<(NodeId, String)>> = BTreeMap::new();
            for (id, ports) in ids.iter().zip(&ports_by_id) {
                // Port order comes from the node definition, not the order its wires were created.
                let node = graph.node(*id).ok();
                let port = ports.iter().find(|port| !node.is_some_and(|node| node.input_values.contains_key(*port)));
                let entry = port.and_then(|port| graph.input_of(*id, port)).map(|c| (c.from, c.from_port.clone()));
                sources.insert(*id, entry);
            }
            let outs: BTreeMap<NodeId, Vec<(NodeId, String)>> =
                graph.connections.iter().filter(|c| id_set.contains(&c.from)).map(|c| (c.from, (c.to, c.to_port.clone()))).fold(
                    BTreeMap::new(),
                    |mut map, (from, to)| {
                        map.entry(from).or_default().push(to);
                        map
                    },
                );
            (sources, outs)
        };
        // Only deleted nodes feeding a surviving target need a resolved source.
        let needed: std::collections::BTreeSet<NodeId> =
            outs.iter().filter(|(_, tos)| tos.iter().any(|(to, _)| !id_set.contains(to))).map(|(from, _)| *from).collect();
        let mut resolved: BTreeMap<NodeId, Option<(NodeId, String)>> = BTreeMap::new();
        for id in &needed {
            if resolved.contains_key(id) {
                continue;
            }
            let mut path: Vec<NodeId> = Vec::new();
            let mut seen: std::collections::BTreeSet<NodeId> = std::collections::BTreeSet::new();
            let mut current = sources.get(id).cloned().flatten();
            let terminal: Option<(NodeId, String)> = loop {
                match current {
                    None => break None,
                    Some((from, port)) if !id_set.contains(&from) => break Some((from, port)),
                    Some((from, _)) => {
                        if let Some(r) = resolved.get(&from) {
                            break r.clone();
                        }
                        if !seen.insert(from) {
                            break None;
                        }
                        path.push(from);
                        current = sources.get(&from).cloned().flatten();
                    }
                }
            };
            resolved.insert(*id, terminal.clone());
            for node in path {
                resolved.insert(node, terminal.clone());
            }
        }
        let mut surviving_connections: Vec<Connection> =
            s.graph()?.connections.iter().filter(|c| !id_set.contains(&c.from) && !id_set.contains(&c.to)).cloned().collect();
        let mut replacements: Vec<Connection> = Vec::new();

        // Stage each replacement before validating it, so dynamic numbered
        // destination ports (recomputed from connections) survive: the
        // original deleted -> target wire is retargeted to the resolved
        // surviving source first, keeping the slot visible to the validator.
        // Normal endpoint and type checks still run via validate_connection;
        // invalid replacements are reverted and skipped.
        // A replacement into a surviving dot can change that dot's output
        // type, so candidates skipped earlier in NodeId order are retried
        // until a pass makes no progress.
        let mut staged: std::collections::BTreeSet<(NodeId, NodeId, String)> = std::collections::BTreeSet::new();
        loop {
            let mut progress = false;
            for from in outs.keys() {
                for (to, to_port) in &outs[from] {
                    if id_set.contains(to) {
                        continue;
                    }
                    if staged.contains(&(*from, *to, to_port.clone())) {
                        continue;
                    }
                    let Some((source, port)) = resolved.get(from).cloned().flatten() else {
                        continue;
                    };
                    if would_create_cycle(&surviving_connections, source, *to) {
                        continue;
                    }

                    let wire_idx = {
                        let g = s.graph()?;
                        g.connections.iter().position(|c| id_set.contains(&c.from) && c.to == *to && c.to_port == *to_port)
                    };

                    let graph_len = s.graph().map(|g| g.connections.len()).unwrap_or(0);
                    let in_place = wire_idx.filter(|idx| *idx < graph_len);

                    let saved_selection = s.selection.clone();
                    s.selection.clear();
                    let valid = crate::connection_commands::validate_connection(s, source, &port, *to, to_port).is_ok();
                    s.selection = saved_selection;

                    if !valid {
                        continue;
                    }

                    // Apply the replacement only after validation has used the
                    // pre-deletion destination port.
                    if let Some(idx) = in_place {
                        let g = s.graph_mut()?;
                        if let Some(connection) = g.connections.get_mut(idx) {
                            connection.from = source;
                            connection.from_port = port.clone();
                        }
                    } else {
                        let g = s.graph_mut()?;
                        g.connections.push(Connection { from: source, from_port: port.clone(), to: *to, to_port: to_port.clone() });
                    }

                    let replacement = Connection { from: source, from_port: port.clone(), to: *to, to_port: to_port.clone() };
                    replacements.push(replacement.clone());
                    surviving_connections.push(replacement);
                    staged.insert((*from, *to, to_port.clone()));
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }

        let mut skipped: Vec<Connection> = Vec::new();
        for from in outs.keys() {
            for (to, to_port) in &outs[from] {
                if id_set.contains(to) || staged.contains(&(*from, *to, to_port.clone())) {
                    continue;
                }
                let Some((source, port)) = resolved.get(from).cloned().flatten() else {
                    continue;
                };
                skipped.push(Connection { from: source, from_port: port, to: *to, to_port: to_port.clone() });
            }
        }

        // A later replacement can change a surviving source node's output
        // type and invalidate an earlier accepted wire. Remove the deleted
        // nodes first so revalidation uses the graph without their
        // connections, repeating until stable. Replacement wires are
        // already staged between surviving nodes, so they keep dynamic
        // destination ports available to the validator
        s.graph_mut()?.remove_nodes(&ids);

        loop {
            loop {
                let mut invalid: Option<Connection> = None;
                for replacement in &replacements {
                    let saved_selection = s.selection.clone();
                    s.selection.clear();
                    let valid =
                        crate::connection_commands::validate_connection(s, replacement.from, &replacement.from_port, replacement.to, &replacement.to_port)
                            .is_ok()
                            || replacement_type_valid(s, replacement.from, &replacement.from_port, replacement.to, &replacement.to_port);
                    s.selection = saved_selection;
                    if !valid {
                        invalid = Some(replacement.clone());
                        break;
                    }
                }
                let Some(invalid) = invalid else {
                    break;
                };
                replacements.retain(|c| !(c.from == invalid.from && c.from_port == invalid.from_port && c.to == invalid.to && c.to_port == invalid.to_port));
                surviving_connections
                    .retain(|c| !(c.from == invalid.from && c.from_port == invalid.from_port && c.to == invalid.to && c.to_port == invalid.to_port));
                s.graph_mut()?
                    .connections
                    .retain(|c| !(c.from == invalid.from && c.from_port == invalid.from_port && c.to == invalid.to && c.to_port == invalid.to_port));
            }

            if skipped.is_empty() {
                break;
            }

            // A candidate skipped during staging can become valid after
            // the deleted nodes are removed or a dropped replacement
            // changes a surviving dot's output type. Retry the remaining
            // candidates against the final graph; candidates added here
            // are revalidated by the loop above and are not retried again
            // if dropped.
            let mut added = false;
            let mut remaining: Vec<Connection> = Vec::new();
            for candidate in skipped.drain(..) {
                let current_connections = s.graph()?.connections.clone();
                if would_create_cycle(&current_connections, candidate.from, candidate.to) {
                    remaining.push(candidate);
                    continue;
                }
                let saved_selection = s.selection.clone();
                s.selection.clear();
                let valid = crate::connection_commands::validate_connection(s, candidate.from, &candidate.from_port, candidate.to, &candidate.to_port).is_ok()
                    || replacement_type_valid(s, candidate.from, &candidate.from_port, candidate.to, &candidate.to_port);
                s.selection = saved_selection;
                if !valid {
                    remaining.push(candidate);
                    continue;
                }
                s.graph_mut()?.connections.push(candidate.clone());
                replacements.push(candidate.clone());
                surviving_connections.push(candidate);
                added = true;
            }
            skipped = remaining;
            if !added {
                break;
            }
        }

        s.selection.retain(|i| !id_set.contains(i));
        Ok(json!({"deleted": ids.len()}))
    })
}

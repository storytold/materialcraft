use crate::{MaterialCraftApp, properties::PinnedProperties};
use materialcraft_engine::{GraphTarget, core::GraphData};
use std::sync::Weak;

/// An inactive edit does not advance the canvas revision. Watch only the targeted graph's copy-on-write snapshot.
pub(crate) fn before_pinned_edit(app: &MaterialCraftApp, params: &serde_json::Value) -> Option<Weak<GraphData>> {
    let PinnedProperties::Graph { tab, .. } = app.pinned_properties.as_ref()? else { return None };
    if tab.target.document == app.session.document_id || params.get("document")?.as_u64()? != tab.target.document {
        return None;
    }

    if params.get("graph").is_none() || GraphTarget::resolve(&app.session, params).ok()? != tab.target {
        return None;
    }

    Some(tab.target.get(&app.session).ok()?.weak_snapshot())
}

pub(crate) fn after_pinned_edit(app: &mut MaterialCraftApp, before: Option<Weak<GraphData>>) {
    let Some(PinnedProperties::Graph { tab, history_canvas }) = app.pinned_properties.as_mut() else { return };
    let canvas = (GraphTarget::active(&app.session), app.session.revision());
    if let Some(before) = before
        && let Ok(graph) = tab.target.get(&app.session)
        && !before.ptr_eq(&graph.weak_snapshot())
    {
        *history_canvas = Some(canvas);
    } else if *history_canvas != Some(canvas) {
        *history_canvas = None;
    }
}

pub(crate) fn document(app: &MaterialCraftApp) -> u64 {
    // Resource moves only edit the active package. A read-only pin must not redirect a canvas undo
    if matches!(app.pinned_properties, Some(PinnedProperties::Resource(..))) {
        return app.session.document_id;
    }

    if let Some(PinnedProperties::Graph { tab, history_canvas }) = app.pinned_properties.as_ref() {
        let canvas = (GraphTarget::active(&app.session), app.session.revision());
        return if *history_canvas == Some(canvas) && tab.target.get(&app.session).is_ok() { tab.target.document } else { app.session.document_id };
    }

    if let Some((document, _)) = &app.inspected_folder {
        return *document;
    }

    if let Some(document) = app.inspected_package {
        return document;
    }

    app.inspected_graph.filter(|target| target.get(&app.session).is_ok()).map_or(app.session.document_id, |target| target.document)
}

pub(crate) fn enabled(app: &MaterialCraftApp, command: &str) -> Option<bool> {
    match command {
        "edit.undo" => Some(app.session.can_undo_document(document(app))),
        "edit.redo" => Some(app.session.can_redo_document(document(app))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::toggle_pin;
    use serde_json::json;

    #[test]
    fn a_pinned_edit_owns_undo_until_the_canvas_changes_or_the_pin_is_released() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let target = GraphTarget::active(&app.session);
        app.inspected_graph = Some(target);
        assert!(toggle_pin(&mut app));
        app.run("file.new", json!({"name": "Canvas", "template": "empty", "newPackage": true})).unwrap();
        let canvas = app.session.document_id;
        let seed = app.session.graph().unwrap().seed;
        let edit = |value| json!({"document": target.document, "graph": target.graph, "value": value});

        app.run("graph.outputSize", edit([0, 0])).unwrap();
        assert_eq!(document(&app), canvas);
        app.run("graph.outputSize", edit([-1, 0])).unwrap();
        assert_eq!(document(&app), target.document);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(target.get(&app.session).unwrap().output_size_setting().1, [0; 2]);
        app.run("edit.redo", json!({})).unwrap();
        assert_eq!(target.get(&app.session).unwrap().output_size_setting().1, [-1, 0]);

        app.run("graph.seed", json!({"seed": seed + 1})).unwrap();
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.document_id, canvas);
        assert_eq!(app.session.graph().unwrap().seed, seed);
        assert_eq!(target.get(&app.session).unwrap().output_size_setting().1, [-1, 0]);

        app.run("graph.outputSize", edit([-1, -1])).unwrap();
        assert_eq!(document(&app), target.document);
        assert!(!toggle_pin(&mut app));
        assert_eq!(document(&app), canvas);
    }
}

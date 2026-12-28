use crate::{MaterialCraftApp, properties::PinnedProperties};
use materialcraft_engine::GraphTarget;

fn pinned_document(app: &MaterialCraftApp) -> Option<u64> {
    match app.pinned_properties.as_ref()? {
        PinnedProperties::Graph { tab } | PinnedProperties::Owner(tab, _) | PinnedProperties::Pattern(tab, _) | PinnedProperties::Annotation(tab, _, _) => {
            Some(tab.target.document)
        }
        PinnedProperties::Resource(document, _) | PinnedProperties::Folder(document, _) | PinnedProperties::Package(document) => Some(*document),
        PinnedProperties::View3d { .. } => None,
    }
}

/// Edits on a background package do not advance the active canvas revision.
pub(crate) fn before_pinned_edit(app: &MaterialCraftApp, params: &serde_json::Value) -> Option<(u64, u64)> {
    let document = pinned_document(app)?;
    if document == app.session.document_id || params.get("document")?.as_u64()? != document {
        return None;
    }

    match app.pinned_properties.as_ref()? {
        PinnedProperties::Graph { tab } | PinnedProperties::Owner(tab, _) | PinnedProperties::Pattern(tab, _) | PinnedProperties::Annotation(tab, _, _) => {
            if params.get("graph").is_none() || GraphTarget::resolve(&app.session, params).ok()? != tab.target {
                return None;
            }
        }
        PinnedProperties::Resource(_, name) if params.get("resource")?.as_str()? != name => return None,
        PinnedProperties::Folder(_, path) if params.get("folder")?.as_str()? != path => return None,
        _ => {}
    }
    Some((document, app.session.document_edit_count(document)?))
}

pub(crate) fn after_pinned_edit(app: &mut MaterialCraftApp, before: Option<(u64, u64)>) {
    let canvas = (GraphTarget::active(&app.session), app.session.revision());
    if let Some((document, count)) = before
        && app.session.document_edit_count(document).is_some_and(|current| current != count)
    {
        app.pinned_history_canvas = Some(canvas);
    } else if app.pinned_history_canvas != Some(canvas) {
        app.pinned_history_canvas = None;
    }
}

pub(crate) fn document(app: &MaterialCraftApp) -> u64 {
    if let Some(document) = pinned_document(app) {
        let canvas = (GraphTarget::active(&app.session), app.session.revision());
        return if app.pinned_history_canvas == Some(canvas) && app.session.package(document).is_ok() { document } else { app.session.document_id };
    }

    if let Some((document, _)) = &app.inspected_resource {
        return *document;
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

//! The package tree, its graphs, inputs, outputs and resources

use egui::Ui;

mod actions;
mod context_menu;
mod explorer_menu_state;
pub(crate) mod explorer_row;
mod explorer_state;
mod explorer_target;
mod explorer_tree;
mod tree_row;
use egui_phosphor::regular as icon;
pub use explorer_state::ExplorerState;
pub use explorer_target::ExplorerTarget;
use serde_json::json;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// Draw open packages and dispatch selection, resource and context-menu actions.
pub fn show(app: &mut MaterialCraftApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if crate::widgets::icon_button(ui, icon::FILE_PLUS, tr("New graph..."), false, 22.0).clicked() {
            crate::menus::invoke(app, ui.ctx(), "ui.newGraph");
        }
        if crate::widgets::icon_button(ui, icon::FOLDER_OPEN, tr("Open package..."), false, 22.0).clicked() {
            crate::menus::invoke(app, ui.ctx(), "file.open");
        }
        ui.add_enabled_ui(app.session.has_package(), |ui| {
            if crate::widgets::icon_button(ui, icon::FLOPPY_DISK, tr("Save package"), false, 22.0).clicked() {
                crate::menus::invoke(app, ui.ctx(), "file.save");
            }
            if crate::widgets::icon_button(ui, icon::EXPORT, tr("Export outputs..."), false, 22.0).clicked() {
                crate::export::open(app, crate::export::ExportTab::FromGraph);
            }
            if crate::widgets::icon_button(ui, icon::IMAGE, tr("Import bitmap..."), false, 22.0).clicked() {
                crate::windows::import_resource(app, ui.ctx(), false);
            }
        });
    });
    ui.add_space(2.0);
    let context = ui.ctx().clone();
    let mut tree = explorer_tree::ExplorerTree {
        session: &app.session,
        state: &mut app.ui.explorer,
        action: None,
        opened_node: None,
        assignment: None,
        movement: None,
        inspected_graph: None,
        inspected_folder: None,
    };
    let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (document, package, path, modified) in tree.session.open_packages() {
            ui.push_id(document, |ui| tree.package(ui, document, package, path, modified));
        }
    });
    tree.state.hovered = ui.rect_contains_pointer(scroll.inner_rect);
    let action = tree.action;
    let opened_node = tree.opened_node;
    let assignment = tree.assignment;
    let movement = tree.movement;
    let inspected_folder = tree.inspected_folder;
    if let Some(target) = tree.inspected_graph {
        crate::properties::GraphPropertyDraft::commit(app);
        app.inspected_graph = Some(target);
        app.inspected_folder = None;
        app.ui.dock.focus(crate::docking::Panel::Properties);
    }
    if let Some(target) = inspected_folder {
        crate::properties::GraphPropertyDraft::commit(app);
        app.inspected_folder = Some(target);
        app.inspected_graph = None;
        app.ui.dock.focus(crate::docking::Panel::Properties);
    }
    if let Some((document, index, node)) = opened_node {
        if !actions::activate(app, document) {
            return;
        }

        if index != app.session.graph && app.run("graph.open", json!({"graph": index})).is_none() {
            return;
        }

        app.pattern_editor = None;
        crate::properties::GraphPropertyDraft::commit(app);
        app.inspected_graph = None;
        app.inspected_folder = None;
        app.function_editor = None;
        app.run("graph.annotation.select", json!({}));
        app.run("graph.select", json!({"ids": [node.0]}));
        app.graph.inspected_node = Some(node);
        app.ui.dock.focus(crate::docking::Panel::Properties);
        app.run("view.2d", json!({"node": node.0}));
        app.ui.dock.focus(crate::docking::Panel::View2d);
    }
    if let Some(parameters) = assignment {
        app.run("view.3d.assign", parameters);
    }
    if let Some((target, parent)) = movement
        && actions::activate(app, target.document())
    {
        let mut parameters = target.parameters();
        parameters["parent"] = json!(parent);
        app.run("explorer.move", parameters);
    }
    if let Some((target, command)) = action {
        if command == "activate" {
            actions::activate(app, target.document());
        } else {
            actions::invoke(app, &context, target, command);
        }
    }
}

/// Enter opens, F2 renames and Delete removes the selected graph or folder while the pointer is
/// over the Explorer; elsewhere those keys keep their graph shortcuts. Ctrl+C and Ctrl+V copy and
/// paste the selected item through the Explorer clipboard. True when an event was used
pub(crate) fn shortcuts(app: &mut MaterialCraftApp, ctx: &egui::Context) -> bool {
    if !app.ui.dock.is_visible(crate::docking::Panel::Explorer) || !app.ui.explorer.hovered || app.ui.explorer.rename.is_some() {
        return false;
    }

    let Some(target) = app.ui.explorer.selected.clone() else { return false };

    // The desktop turns Ctrl+C and Ctrl+V into clipboard events rather than key presses.
    let (copy, paste) = ctx.input(|input| {
        (input.events.iter().any(|event| matches!(event, egui::Event::Copy)), input.events.iter().any(|event| matches!(event, egui::Event::Paste(_))))
    });
    if copy || paste {
        // A resource or node has no Explorer copy or paste, and label text owns Copy. Leave an
        // event the Explorer cannot handle for the graph and egui instead of swallowing it. The
        // target may belong to another open package, so resolve its folder there, not in the
        // active document.
        let target_package = app.session.open_packages().into_iter().find(|entry| entry.0 == target.document()).map(|entry| entry.1);
        let accepts = matches!(target, ExplorerTarget::Package { .. } | ExplorerTarget::Folder { .. } | ExplorerTarget::Graph { .. })
            && target_package.is_some_and(|package| target.folder(package).is_some())
            && if copy { !crate::menus::label_text_selected(ctx) } else { app.session.explorer_clipboard.is_some() };
        if !accepts {
            return false;
        }
        // Consume only the event the Explorer handles.
        ctx.input_mut(|input| input.events.retain(|event| !(copy && matches!(event, egui::Event::Copy) || paste && matches!(event, egui::Event::Paste(_)))));
        actions::invoke(app, ctx, target, if copy { "explorer.copy" } else { "explorer.paste" });
        return true;
    }

    let command = match &target {
        ExplorerTarget::Graph { .. } => [(egui::Key::Enter, "graph.open"), (egui::Key::F2, "graph.rename"), (egui::Key::Delete, "graph.delete")]
            .into_iter()
            .find(|(key, _)| pressed(ctx, *key)),
        ExplorerTarget::Folder { .. } if !target.is_resources_root() => {
            [(egui::Key::F2, "folder.rename"), (egui::Key::Delete, "folder.remove")].into_iter().find(|(key, _)| pressed(ctx, *key))
        }
        _ => None,
    };
    let Some((key, command)) = command else { return false };
    ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
    actions::invoke(app, ctx, target, command);
    true
}

/// Match an unmodified Explorer shortcut key.
fn pressed(ctx: &egui::Context, key: egui::Key) -> bool {
    ctx.input(|input| input.modifiers.is_none() && input.key_pressed(key))
}

/// Draw the pending Explorer rename dialog.
pub(crate) fn dialogs(app: &mut MaterialCraftApp, ctx: &egui::Context) {
    actions::rename_dialog(app, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    fn harness() -> Harness<'static, crate::MaterialCraftApp> {
        Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, app: &mut crate::MaterialCraftApp| {
                crate::menus::shortcuts(app, ui.ctx());
            },
            crate::MaterialCraftApp::headless(materialcraft_engine::sample_session(), crate::UiState::default()),
        )
    }

    #[test]
    fn copy_and_paste_use_the_explorer_selection() {
        let mut harness = harness();
        harness.run_steps(2);
        let app = harness.state_mut();
        app.ui.explorer.hovered = true;
        app.ui.explorer.selected = Some(ExplorerTarget::Graph { document: 0, index: 0 });

        harness.event(egui::Event::Copy);
        harness.run_steps(2);
        assert!(harness.state().session.explorer_clipboard.is_some(), "Ctrl+C must copy the selected graph");
        assert!(harness.state().system_clipboard.as_deref().is_some_and(|marker| !marker.is_empty()), "the Explorer copy makes Paste available");

        harness.state_mut().ui.explorer.selected = Some(ExplorerTarget::Package { document: 0 });
        let graphs = harness.state().session.pkg.graphs.len();
        harness.event(egui::Event::Paste("Explorer item".into()));
        harness.run_steps(3);
        assert!(harness.state().session.pkg.graphs.len() > graphs, "Ctrl+V must paste into the selected package");
    }

    #[test]
    fn copy_on_a_resource_leaves_the_clipboard_alone() {
        let mut harness = harness();
        harness.run_steps(2);
        let app = harness.state_mut();
        app.ui.explorer.hovered = true;
        app.ui.explorer.selected = Some(ExplorerTarget::Resource { document: 0, name: "missing".into() });

        harness.event(egui::Event::Copy);
        harness.run_steps(2);
        assert!(harness.state().session.explorer_clipboard.is_none(), "a resource has no Explorer copy");
    }

    fn app() -> crate::MaterialCraftApp {
        crate::MaterialCraftApp::headless(materialcraft_engine::sample_session(), crate::UiState::default())
    }

    /// Run one frame through the shortcut dispatcher and report the events egui kept
    fn left_after(app: &mut crate::MaterialCraftApp, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<egui::Event> {
        let mut left = Vec::new();
        ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
            crate::menus::shortcuts(app, ui.ctx());
            left = ui.input(|input| input.events.clone());
            ui.label("selectable text");
        })
        .textures_delta
        .clear();
        left
    }

    /// Select the drawn label's text so egui owns Copy and Cut again
    fn select_label_text(ctx: &egui::Context) {
        let frame = |events: Vec<egui::Event>| {
            let mut rect = egui::Rect::NOTHING;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| rect = ui.label("selectable text").rect).textures_delta.clear();
            rect
        };
        let rect = frame(Vec::new());
        let (from, to) = (rect.left_center() + egui::vec2(1.0, 0.0), rect.right_center() - egui::vec2(1.0, 0.0));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(vec![egui::Event::PointerMoved(from)]);
        frame(vec![button(from, true)]);
        frame(vec![egui::Event::PointerMoved(to)]);
        frame(vec![button(to, false)]);
        frame(Vec::new());
    }

    #[test]
    fn paste_with_an_empty_explorer_clipboard_reaches_the_graph() {
        let mut app = app();
        app.ui.explorer.hovered = true;
        app.ui.explorer.selected = Some(ExplorerTarget::Graph { document: app.session.document_id, index: 0 });
        app.session.explorer_clipboard = None;
        app.run("edit.selectAll", json!({}));
        app.run("edit.copy", json!({}));
        assert!(app.session.clipboard.as_ref().is_some_and(|clip| !clip.nodes.is_empty()), "the graph clipboard holds the selected nodes");
        let (nodes, graphs) = (app.session.pkg.graphs[0].nodes.len(), app.session.pkg.graphs.len());
        let ctx = egui::Context::default();

        let left = left_after(&mut app, &ctx, vec![egui::Event::Paste(String::new())]);

        assert!(left.is_empty(), "the graph's paste takes the event");
        assert!(app.session.pkg.graphs[0].nodes.len() > nodes, "the graph pastes the node clipboard");
        assert_eq!(app.session.pkg.graphs.len(), graphs, "the Explorer does not also paste its item");
        assert!(app.session.explorer_clipboard.is_none());
    }

    #[test]
    fn paste_on_a_resource_stays_with_egui() {
        let mut app = app();
        app.ui.explorer.hovered = true;
        app.run("explorer.copy", json!({"graph": 0}));
        app.ui.explorer.selected = Some(ExplorerTarget::Resource { document: app.session.document_id, name: "missing".into() });
        let graphs = app.session.pkg.graphs.len();
        let ctx = egui::Context::default();

        let left = left_after(&mut app, &ctx, vec![egui::Event::Paste("text from another app".into())]);

        assert_eq!(left, vec![egui::Event::Paste("text from another app".into())], "a resource takes no Explorer paste");
        assert_eq!(app.session.pkg.graphs.len(), graphs, "the Explorer does not paste the copied graph");
        assert!(app.session.explorer_clipboard.is_some(), "the copied graph is still the Explorer clipboard's");
    }

    #[test]
    fn copy_with_a_label_selection_stays_with_egui() {
        let mut app = app();
        app.ui.explorer.hovered = true;
        app.ui.explorer.selected = Some(ExplorerTarget::Graph { document: app.session.document_id, index: 0 });
        app.run("edit.selectAll", json!({}));
        let ctx = egui::Context::default();
        select_label_text(&ctx);

        let left = left_after(&mut app, &ctx, vec![egui::Event::Copy]);

        assert_eq!(left, vec![egui::Event::Copy], "egui copies the label's text from this event");
        assert!(app.session.explorer_clipboard.is_none(), "the event does not also copy the Explorer item");
    }
}

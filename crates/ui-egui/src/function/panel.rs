use super::{FunctionEditor, FunctionTarget, canvas::canvas};
use crate::MaterialCraftApp;
use egui::Ui;

pub(crate) fn show_graph(app: &mut MaterialCraftApp, ui: &mut Ui) {
    let index = app.session.graph;
    let mut editor = app.function_editor.take().filter(|editor| editor.graph == index).unwrap_or_else(|| FunctionEditor::standalone(index));
    if editor.target == FunctionTarget::Graph {
        editor.selection = app.session.selection.iter().filter_map(|id| u32::try_from(id.0).ok()).collect();
    }
    let painted = editor.current(app).is_some();
    canvas(app, &mut editor, ui);
    let count = editor.selection.len();
    let inspected = if painted && count >= 2 && editor.open_reference.is_none() {
        editor.inspected_node.zip(editor.command_target()).map(|(node, target)| crate::properties::OwnerProperties::Function { target, node })
    } else {
        None
    };
    super::actions::finish_editor(app, editor);

    // The Properties context includes the editor that the canvas temporarily took
    crate::graph::canvas::mark_inspected(app, ui, app.graph.view, count, inspected);
}

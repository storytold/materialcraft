use super::section;
use crate::edit_commit::commit_only;
use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::pickers::Select;
use craft_ui::text::TextField;
use materialcraft_engine::GraphTarget;
use materialcraft_engine::core::GRAPH_TYPES;
use serde_json::json;

/// The attribute fields of a graph: identifier, the descriptive texts and whether the Library lists it; a material
/// graph also shows its type.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui, target: GraphTarget) {
    let Ok(graph) = target.get(&app.session) else { return };
    let function = graph.function.is_some();
    let name = ("name", "Identifier", graph.name.clone());
    let label = ("label", "Label", graph.attributes.label.clone());
    let description = ("description", "Description", graph.attributes.description.clone());
    let category = ("category", "Category", graph.attributes.category.clone());
    let author = ("author", "Author", graph.attributes.author.clone());
    let url = ("authorUrl", "Author URL", graph.attributes.author_url.clone());
    let tags = ("tags", "Tags", graph.attributes.tags.clone());
    let group = ("group", "Group", graph.attributes.group.clone());
    let user_data = ("userData", "User Data", graph.attributes.user_data.clone());
    let rows = if function {
        [name, description, category, label, author, url, tags, group, user_data]
    } else {
        [name, label, description, author, url, tags, category, user_data, group]
    };

    let graph_type = (!function).then(|| graph.attributes.graph_type.clone());
    let listed = !graph.attributes.hide_in_library;

    section(ui, "graph-attributes", tr("Attributes"), |ui| {
        for (key, label, current) in &rows {
            let key = *key;
            let _ = crate::properties::caption::field(ui, tr(label)).id_salt(key).show(ui, |ui, _| {
                let mut field = TextField::new(tr(label), Bind::given(current.clone())).sizing(Sizing::FillWidth);
                if key == "description" {
                    field = field.lines(6);
                }
                let events = field.show(ui).events;
                let command = if key == "name" { "graph.rename" } else { "graph.attributes" };
                let _ = commit_only(app, &events, command, |text| json!({"document": target.document, "graph": target.graph, key: text}));
            });
        }
        if let Some(current) = &graph_type {
            super::graph::physical_size(app, ui, target);
            show_type(app, ui, target, current.clone());
        }
        crate::properties::caption::divider(ui);
        let events = crate::properties::caption::checkbox(ui, tr("Include in Library scans"), listed, true);
        let _ = crate::edit_commit::send(
            app,
            &events,
            "graph.attributes",
            |listed| json!({"document": target.document, "graph": target.graph, "hideInLibrary": !listed}),
        );
    });
}

/// The graph type picker. A type this version does not know stays selected under its id.
fn show_type(app: &mut MaterialCraftApp, ui: &mut egui::Ui, target: GraphTarget, current: String) {
    let mut entries: Vec<Entry<String>> = GRAPH_TYPES.iter().map(|(id, label)| Entry::new((*id).to_string(), tr(label).to_owned())).collect();
    if !GRAPH_TYPES.iter().any(|(id, _)| *id == current) {
        entries.push(Entry::new(current.clone(), current.clone()));
    }
    let _ = crate::properties::caption::field(ui, tr("Type")).id_salt("graphType").show(ui, |ui, _| {
        let events = Select::new(tr("Type"), Bind::given(current.clone()), &entries).sizing(Sizing::FillWidth).show(ui).events;
        let _ = crate::edit_commit::send(app, &events, "graph.attributes", |id| json!({"document": target.document, "graph": target.graph, "type": id}));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, Queryable};
    use materialcraft_engine::{
        NodeLibrary, Session,
        core::{Graph, Package},
    };
    use std::{collections::BTreeMap, sync::Arc};

    #[test]
    fn library_checkbox_controls_whether_a_scan_finds_the_graph() {
        let mut package = Package::new("Tools");
        let mut graph = Graph::new("Surface");
        graph.add_node("output", [0.0; 2]);
        package.graphs.push(graph);
        let app = MaterialCraftApp::headless(Session::with_library(package, Arc::default()), crate::UiState::default());
        let mut harness = Harness::builder()
            .with_size(egui::vec2(460.0, 1200.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
            })
            .build_ui_state(
                |ui, app: &mut MaterialCraftApp| {
                    let target = GraphTarget::active(&app.session);
                    show(app, ui, target);
                },
                app,
            );

        harness.run();
        let listed = |session: &Session| {
            let packages = BTreeMap::from([("sbs://tools.sbs".to_string(), Arc::new(session.pkg.clone()))]);
            NodeLibrary::default().entries(&packages).iter().any(|entry| entry.id == "sbs://tools.sbs#Surface")
        };

        assert!(listed(&harness.state().session));
        for expected in [false, true] {
            harness.get(By::new().role(egui::Role::CheckBox).label("Include in Library scans")).click();
            harness.run();

            assert_eq!(listed(&harness.state().session), expected);
        }
    }
}

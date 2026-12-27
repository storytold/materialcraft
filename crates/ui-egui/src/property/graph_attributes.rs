use super::section;
use crate::edit_commit::commit_only;
use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Entry, FieldLayout, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::Field;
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
    let rows: Vec<(&'static str, &'static str, String)> = [
        ("name", "Identifier", &graph.name),
        ("description", "Description", &graph.attributes.description),
        ("category", "Category", &graph.attributes.category),
        ("label", "Label", &graph.attributes.label),
        ("author", "Author", &graph.attributes.author),
        ("authorUrl", "Author URL", &graph.attributes.author_url),
        ("tags", "Tags", &graph.attributes.tags),
        ("group", "Group", &graph.attributes.group),
        ("userData", "User Data", &graph.attributes.user_data),
    ]
    .into_iter()
    .map(|(key, label, current)| (key, label, current.clone()))
    .collect();

    let graph_type = (!function).then(|| graph.attributes.graph_type.clone());
    let listed = !graph.attributes.hide_in_library;

    section(ui, "graph-attributes", tr("Attributes"), |ui| {
        if let Some(current) = &graph_type {
            show_type(app, ui, target, current.clone());
        }
        for (key, label, current) in &rows {
            let key = *key;
            let _ = Field::new(tr(label)).layout(FieldLayout::Above).id_salt(key).show(ui, |ui, _| {
                let mut field = TextField::new(tr(label), Bind::given(current.clone())).sizing(Sizing::FillWidth);
                if key == "description" {
                    field = field.lines(6);
                }
                let events = field.show(ui).events;
                let command = if key == "name" { "graph.rename" } else { "graph.attributes" };
                let _ = commit_only(app, &events, command, |text| json!({"document": target.document, "graph": target.graph, key: text}));
            });
        }
        let events = Checkbox::new(Bind::given(listed)).label(tr("Include in Library scans")).show(ui).events;
        let _ = crate::edit_commit::send(
            app,
            &events,
            "graph.attributes",
            |listed| json!({"document": target.document, "graph": target.graph, "hideInLibrary": !listed}),
        );
        source_package(app, ui, target);
    });
}

/// The Explorer can inspect a graph in a different package without activating it.
fn source_path(session: &materialcraft_engine::Session, target: GraphTarget) -> Option<&str> {
    let (_, _, path, _) = session.open_packages().into_iter().find(|(id, ..)| *id == target.document)?;
    path.filter(|path| crate::explorer::is_package_file(path))
}

fn source_package(app: &mut MaterialCraftApp, ui: &mut egui::Ui, target: GraphTarget) {
    let path = source_path(&app.session, target);
    let label = tr("Source package");
    let _ = Field::new(label).layout(FieldLayout::Above).id_salt("sourcePackage").show(ui, |ui, _| {
        let location = path.unwrap_or_else(|| tr("Not saved yet"));
        let _ = TextField::new(label, Bind::given(location.to_owned())).sizing(Sizing::FillWidth).enabled(false).show(ui);
    });

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = path
        && craft_ui::buttons::Button::new(tr("Show in folder...")).show(ui).clicked()
        && let Err(error) = craft_update::process::reveal(std::path::Path::new(path))
    {
        app.toast(format!("{}: {error}", tr("Could not show the package file")), true);
    }
}

/// The graph type picker. A type this version does not know stays selected under its id.
fn show_type(app: &mut MaterialCraftApp, ui: &mut egui::Ui, target: GraphTarget, current: String) {
    let mut entries: Vec<Entry<String>> = GRAPH_TYPES.iter().map(|(id, label)| Entry::new((*id).to_string(), tr(label).to_owned())).collect();
    if !GRAPH_TYPES.iter().any(|(id, _)| *id == current) {
        entries.push(Entry::new(current.clone(), current.clone()));
    }
    let _ = Field::new(tr("Type")).layout(FieldLayout::Above).id_salt("graphType").show(ui, |ui, _| {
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
    fn source_package_follows_the_inspected_document_even_when_graph_names_match() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let inspected = GraphTarget::active(&app.session);
        app.session.graph_mut().unwrap().name = "Surface".into();
        app.session.path = Some("materials/Tools.sbs".into());
        app.run("file.new", json!({"name": "Other", "template": "empty", "newPackage": true})).unwrap();
        app.session.graph_mut().unwrap().name = "Surface".into();
        let current = GraphTarget::active(&app.session);

        assert_ne!(inspected.document, current.document);
        assert_eq!(source_path(&app.session, current), None);
        app.session.path = Some("Other.sbs".into());
        assert_eq!(source_path(&app.session, inspected), Some("materials/Tools.sbs"));
        assert_eq!(source_path(&app.session, current), Some("Other.sbs"));
        for path in ["sbs://library.sbs", "unsaved:1", ""] {
            app.session.path = Some(path.into());
            assert_eq!(source_path(&app.session, current), None);
        }

        let mut harness = Harness::builder()
            .with_size(egui::vec2(460.0, 220.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
            })
            .build_ui_state(|ui, (app, target): &mut (MaterialCraftApp, GraphTarget)| source_package(app, ui, *target), (app, inspected));
        harness.run();
        let location = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, "Source package");
        assert_eq!(location.value().as_deref(), Some("materials/Tools.sbs"));
        #[cfg(not(target_arch = "wasm32"))]
        assert!(harness.query_by_label("Show in folder...").is_some());
        assert_eq!(GraphTarget::active(&harness.state().0.session), current);

        harness.state_mut().1 = current;
        harness.state_mut().0.session.path = None;
        harness.run();
        let location = harness.get_by_role_and_label(egui::accesskit::Role::TextInput, "Source package");
        assert_eq!(location.value().as_deref(), Some(tr("Not saved yet")));
        assert!(harness.query_by_label("Show in folder...").is_none());
    }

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

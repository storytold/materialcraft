use super::{inspect, package::read_only_field, section};
use crate::{
    MaterialCraftApp, edit_commit,
    explorer::ExplorerTarget,
    i18n::{tr, trf},
};
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::{Shade, Text};
use craft_ui::pickers::Select;
use egui::Ui;
use materialcraft_engine::core::png_raster_info;
use serde_json::json;

/// The package owns the resource. Its graph instances have separate node parameters.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, document: u64, name: &str) {
    let Ok(package) = app.session.package(document) else { return };
    let Some(resource) = package.resource(name).cloned() else { return };
    let kind = if resource.is_mesh() {
        "Mesh"
    } else if resource.file.to_ascii_lowercase().ends_with(".svg") {
        "Vector graphics"
    } else {
        "Bitmap"
    };
    let folders = package.folder_paths();
    let choices: Vec<_> = folders
        .iter()
        .filter(|path| ExplorerTarget::is_resource_folder(path) && !folders.contains(&format!("{path}/{name}")))
        .map(|path| Entry::new(path.clone(), path.clone()))
        .collect();
    let active = document == app.session.document_id;

    inspect(app, ui, ("resource", document, name), |app, ui| {
        section(ui, "resource-attributes", tr("Resource"), |ui| {
            read_only_field(ui, "name", "Name", name);
            read_only_field(ui, "type", "Type", tr(kind));

            // explorer.move operates on the active package, even for duplicate names in other packages
            if active && choices.len() > 1 {
                let _ = crate::properties::caption::field(ui, tr("Folder")).id_salt("folder").show(ui, |ui, _| {
                    let events = Select::new(tr("Folder"), Bind::given(resource.folder.clone()), &choices).sizing(Sizing::FillWidth).show(ui).events;
                    let _ = edit_commit::send(app, &events, "explorer.move", |folder| json!({"resource":name, "parent":folder}));
                });
            } else {
                read_only_field(ui, "folder", "Folder", &resource.folder);
                if !active {
                    let _ = Text::new(tr("Activate this package to move the resource.")).shade(Shade::Muted).show(ui);
                }
            }
            read_only_field(ui, "file", "File", &resource.file);
            if !resource.source.is_empty() {
                read_only_field(ui, "source", "Source", &resource.source);
            }
            if resource.bytes.is_empty() {
                let _ = Text::new(tr("Missing resource")).show(ui);
            } else {
                read_only_field(ui, "size", "File size", &trf("{count} bytes", &[("count", &resource.bytes.len())]));
            }
        });

        // Header metadata stays cheap even when an image is too large to preview
        if let Some(info) = png_raster_info(resource.bytes.as_slice()) {
            section(ui, "resource-image", tr("Image"), |ui| {
                read_only_field(ui, "width", "Width", &info.size[0].to_string());
                read_only_field(ui, "height", "Height", &info.size[1].to_string());
                read_only_field(ui, "format", "Format", tr(info.format.label()));
                read_only_field(ui, "mode", "Color mode", tr(if info.grayscale { "Grayscale" } else { "Color" }));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiState, explorer, properties};
    use egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};
    use materialcraft_engine::core::Resource;

    #[test]
    fn picking_a_resource_moves_its_folder_with_undo_and_releases_a_deleted_pin() {
        let mut session = materialcraft_engine::new_session();
        session.pkg.resources.push(Resource::new("Grain", "grain.png", Default::default()));
        session.pkg.folders.push("Resources/Maps".into());
        let mut harness = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_eframe(|cc| {
            MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).unwrap();
            MaterialCraftApp::headless(session, UiState::default())
        });
        harness.run_steps(6);
        harness.get_by_role_and_label(Role::TreeItem, "Grain").click();
        harness.run_steps(4);

        assert_eq!(harness.get_by_role_and_label(Role::TextInput, "File").value().as_deref(), Some("grain.png"));
        harness.get_by_role_and_label(Role::ComboBox, "Folder").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::ListBoxOption, "Resources/Maps").click();
        harness.run_steps(4);

        let app = harness.state_mut();
        assert_eq!(app.session.pkg.resource("Grain").unwrap().folder, "Resources/Maps");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.pkg.resource("Grain").unwrap().folder, "Resources");
        app.run("edit.redo", json!({})).unwrap();
        assert!(properties::toggle_pin(app));
        app.run("folder.remove", json!({"folder": "Resources/Maps"})).unwrap();

        assert!(!properties::is_pinned(app));
        assert!(app.inspected_resource.is_none());
        assert!(app.ui.explorer.selected.is_none());
    }

    #[test]
    fn a_pinned_resource_never_edits_the_same_name_in_another_package() {
        let mut session = materialcraft_engine::new_session();
        session.pkg.resources.push(Resource::new("Mark", "mark.svg", Default::default()));
        session.pkg.folders.push("Resources/Marks".into());
        let source = session.document_id;
        let mut app = MaterialCraftApp::headless(session, UiState::default());
        app.run("file.newPackage", json!({"name": "Other"})).unwrap();
        app.session.pkg.resources.push(Resource::new("Mark", "other.png", Default::default()));
        let active = app.session.document_id;

        let row = ExplorerTarget::Resource { document: source, name: "Mark".into() };
        explorer::select(&mut app, row.clone());
        assert_eq!(app.session.document_id, active);
        assert!(properties::toggle_pin(&mut app));
        explorer::select(&mut app, ExplorerTarget::Resource { document: active, name: "Mark".into() });
        let mut harness = Harness::builder()
            .with_size(egui::vec2(460.0, 800.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
            })
            .build_ui_state(|ui, app| properties::show(app, ui), app);
        harness.run_steps(4);

        assert_eq!(harness.get_by_role_and_label(Role::TextInput, "File").value().as_deref(), Some("mark.svg"));
        assert!(harness.query_by_role_and_label(Role::ComboBox, "Folder").is_none());
        let app = harness.state_mut();
        app.run("folder.create", json!({"name": "NewFolder"})).unwrap();
        app.run("edit.undo", json!({})).unwrap();
        assert!(!app.session.pkg.folder_paths().contains("NewFolder"));
        assert!(properties::is_pinned(app));

        app.run("package.close", json!({"document":source, "discard":true})).unwrap();
        assert!(!properties::is_pinned(app));
        assert!(!explorer::exists(app, &row));
        assert_eq!(app.session.document_id, active);
    }
}

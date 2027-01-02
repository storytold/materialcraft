#[cfg(any(target_arch = "wasm32", test))]
use crate::appearance::dialog;
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::choice::{Radio, RadioGroup};
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _, Sizing};
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::layout_components::Stack;
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::patterns::form_dialogs::FormDialog;
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::runtime::env::Env;
#[cfg(any(target_arch = "wasm32", test))]
use craft_ui::text::TextField;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// A browser save request follows the same package across tab switches.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageSave {
    document: u64,
    generation: u64,
    name: String,
    archive: bool,
    copy: bool,
    before_action: bool,
}

/// What the Save package dialog edits: the file's name and whether it is a MaterialCraft Project
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Clone, Debug, Default, PartialEq)]
struct SaveForm {
    name: String,
    archive: bool,
}

impl PackageSave {
    pub(crate) fn request(app: &mut MaterialCraftApp, copy: bool) {
        // Replacing this dialog would let an unrelated save release the held close action
        if crate::unsaved::saving(app) {
            return;
        }

        let document = app.session.document_id;
        let Some(generation) = app.session.document_generation(document) else { return };

        app.ui.windows.package_save = Some(Self { document, generation, name: app.session.pkg.name.clone(), archive: true, copy, before_action: false });
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn save(app: &mut MaterialCraftApp) {
        if let Some(path) = crate::windows::writable_package_path(app).map(str::to_owned) {
            Self::download(app, &path, false, false);
        } else {
            Self::request(app, false);
        }
    }

    /// The unsaved-changes prompt's Save for the active package: the held action waits until the download answers
    pub(crate) fn save_then(app: &mut MaterialCraftApp) {
        if let Some(path) = crate::windows::writable_package_path(app).map(str::to_owned) {
            crate::unsaved::wait_for_save(app);
            Self::download(app, &path, false, true);
        } else {
            Self::request(app, false);
            if let Some(request) = &mut app.ui.windows.package_save {
                request.before_action = true;
            }
            crate::unsaved::wait_for_save(app);
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
        let Some(request) = &app.ui.windows.package_save else { return };

        let mut form = SaveForm { name: request.name.clone(), archive: request.archive };
        let graphite = crate::appearance::is_graphite(&Env::of(ui));
        let mut open = true;
        let dialog = FormDialog::new(crate::i18n::dialog_title("Save Package", "Save package"), Bind::bound(&mut form))
            .opened(Bind::bound(&mut open))
            .ok_label(tr("Download"))
            .accent_ok(graphite)
            .opens_on_field(true);
        let shown = crate::appearance::dialog::show_form(
            crate::appearance::dialog::Window::SavePackage,
            ui,
            dialog,
            |dialog| dialog.id_salt("save-package"),
            Some(tr("Download").into()),
            None,
            |ui, form| {
                dialog::form(ui, |ui| {
                    dialog::named_field(ui, tr("Name"), |ui| {
                        TextField::new(tr("Name"), Bind::bound(&mut form.name)).sizing(Sizing::FillWidth).show(ui);
                    });
                    dialog::named_field(ui, tr("Format"), |ui| {
                        RadioGroup::new(tr("Format"), Bind::bound(&mut form.archive)).show(ui, |ui, _| {
                            Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
                                Radio::new(true).label(tr("MaterialCraft Project (*.mcraft)")).show(ui);
                                Radio::new(false)
                                    .label(tr("SBS XML Package (*.sbs)"))
                                    .detail(tr("Downloads the SBS and resources together in a ZIP."))
                                    .show(ui);
                            });
                        });
                    });
                });
                true
            },
        );
        if let Some(request) = &mut app.ui.windows.package_save {
            request.name = form.name;
            request.archive = form.archive;
        }
        match (shown.accepted, shown.closed) {
            (Some(_), _) => Self::finish(app, true),
            (None, Some(_)) => Self::finish(app, false),
            (None, None) => {}
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn finish(app: &mut MaterialCraftApp, accept: bool) {
        let Some(request) = app.ui.windows.package_save.take() else { return };

        if accept
            && crate::native_dialogs::save_target_current(app, request.document, request.generation)
            && app.run("package.activate", serde_json::json!({"document": request.document})).is_some()
        {
            let extension = if request.archive { "mcraft" } else { "sbs" };
            let path = format!("{}.{extension}", materialcraft_engine::formats::safe_file_name(&request.name));
            Self::download(app, &path, request.copy, request.before_action);
        } else if request.before_action {
            crate::unsaved::finish_save_dialog(app, false);
        }
    }

    /// Hand the package to the browser as `path` (an SBS package as a ZIP with its resources); the answer arrives in
    /// `native_dialogs::poll`, which calls [`PackageSave::downloaded`] on success
    fn download(app: &mut MaterialCraftApp, path: &str, copy: bool, before_action: bool) {
        // Text still held in a graph or folder field belongs in the bytes
        crate::edit_commit::flush_pending_text(app);

        let document = app.session.document_id;
        let Some(generation) = app.session.document_generation(document) else {
            if before_action {
                crate::unsaved::finish_save_dialog(app, false);
            }

            return;
        };

        let archive = materialcraft_engine::file_cmds::is_mcraft(path);
        let name = if archive { path.to_string() } else { format!("{}_sbs.zip", path.strip_suffix(".sbs").unwrap_or(path)) };
        let bytes = materialcraft_engine::file_cmds::save_files_at(&app.session, path)
            .map_err(|error| error.to_string())
            .and_then(|files| files.zip().map_err(|error| error.to_string()));

        match bytes {
            Err(error) => {
                app.toast(format!("{} {name}: {error}", tr("Couldn't save")), true);
                if before_action {
                    crate::unsaved::finish_save_dialog(app, false);
                }
            }

            // Release the held action if another dialog prevents the save
            Ok(_) if before_action && crate::native_dialogs::pending(app) => crate::unsaved::finish_save_dialog(app, false),
            Ok(bytes) => {
                // A drag continued while the download waits needs its own undo entry
                if !copy {
                    app.session.finish_edit();
                }

                let then = crate::native_dialogs::Then::DownloadPackage {
                    document,
                    generation,
                    copy,
                    before_action,
                    path: path.to_string(),
                    saved: Box::new(app.session.pkg.clone()),
                };

                crate::native_dialogs::save(app, craft_host::PickRequest::save("document").file_name(name), bytes, then);
            }
        }
    }

    /// The download of `document` as `path` finished: unless it was a copy, the package now has that path, and no
    /// unsaved changes unless it differs from `saved`. The engine compares the document and its linked dependencies.
    pub(crate) fn downloaded(app: &mut MaterialCraftApp, document: u64, copy: bool, path: &str, saved: &materialcraft_engine::core::Package) {
        if let Some(warning) = materialcraft_engine::file_cmds::save_warning(saved, path) {
            app.session.warn(warning);
            app.toast_only(tr(warning).to_owned(), false);
        }

        if copy {
            return;
        }

        crate::edit_commit::flush_pending_text(app);
        if app.run("package.activate", serde_json::json!({"document": document})).is_none() {
            return;
        }

        app.session.record_download(path, saved);
    }
}

#[cfg(test)]
#[path = "package_save.test.rs"]
mod tests;

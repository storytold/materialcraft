use craft_ui::contract::{Bind, Props as _};
use craft_ui::patterns::form_dialogs::FormDialog;

use super::VersionChoice;
use crate::{MaterialCraftApp, i18n::tr};

/// A save whose `.sbs` destination is picked, waiting for its options
#[derive(Clone, Debug, PartialEq)]
pub struct SbsSaveDialog {
    document: u64,
    copy: bool,
    path: String,
    version: VersionChoice,
}

impl SbsSaveDialog {
    pub(crate) fn open(app: &mut MaterialCraftApp, document: u64, copy: bool, path: String) {
        app.ui.windows.sbs_save = Some(Self { document, copy, path, version: VersionChoice::default() });
    }

    pub(crate) fn show(app: &mut MaterialCraftApp, ui: &mut egui::Ui) {
        let Some(mut request) = app.ui.windows.sbs_save.take() else { return };

        let mut open = true;
        let dialog = FormDialog::new(crate::i18n::dialog_title("Save SBS Package", "Save SBS package"), Bind::bound(&mut request.version))
            .opened(Bind::bound(&mut open))
            .ok_label(tr("Save"));
        let shown = crate::appearance::dialog::show_form(
            ui,
            dialog,
            |dialog| dialog.id_salt("save-sbs-package"),
            Some(tr("Save").into()),
            None,
            |ui, version| {
                crate::appearance::dialog::form(ui, |ui| version.show(ui));
                version.is_valid()
            },
        );

        match (shown.accepted, shown.closed) {
            (Some(version), _) => Self { version, ..request }.save(app),
            (None, Some(_)) => {}
            (None, None) => app.ui.windows.sbs_save = Some(request),
        }
    }

    fn save(self, app: &mut MaterialCraftApp) {
        crate::native_dialogs::save_to(app, self.document, self.copy, &self.path, self.version.chosen().as_ref());
    }

    /// Answer the open dialog with its defaults
    #[cfg(test)]
    pub(crate) fn accept(app: &mut MaterialCraftApp) {
        app.ui.windows.sbs_save.take().expect("the SBS options are open").save(app);
    }
}

#[cfg(test)]
#[path = "options_dialog.test.rs"]
mod tests;

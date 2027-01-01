use craft_theme::variant::Tone;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::form::{Field, Help};
use craft_ui::layout_components::Stack;
use craft_ui::text::TextField;
use materialcraft_engine::formats::sbs::SbsVersion;

use crate::i18n::tr;

/// The Save dialogs' option to declare another version in an SBS file. Off until the person asks for it
#[derive(Clone, Debug, PartialEq)]
pub struct VersionChoice {
    pub(crate) custom: bool,
    pub(crate) version: String,
}

impl Default for VersionChoice {
    fn default() -> Self {
        Self { custom: false, version: SbsVersion::SUGGESTED.to_owned() }
    }
}

impl VersionChoice {
    pub(crate) fn is_valid(&self) -> bool {
        !self.custom || SbsVersion::parse(&self.version).is_some()
    }

    /// The version to save with, or `None` for the usual header
    pub(crate) fn chosen(&self) -> Option<SbsVersion> {
        self.custom.then(|| SbsVersion::parse(&self.version)).flatten()
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let help = if self.is_valid() {
            Help::Text(tr("Changes only the version written in the file, for this save. The contents are not converted.").into())
        } else {
            Help::Status(Tone::Bad, tr("Use four numbers separated by dots, such as 1.1.0.202601").into())
        };

        Stack::new().gap(Gap::Inline).show(ui, |ui, _| {
            Checkbox::new(Bind::bound(&mut self.custom)).label(tr("Set a custom SBS version")).show(ui);
            Field::new(tr("SBS version")).help(help.clone()).show(ui, |ui, _| {
                TextField::new(tr("SBS version"), Bind::bound(&mut self.version)).sizing(Sizing::FillWidth).enabled(self.custom).show(ui);
            });
        });
    }
}

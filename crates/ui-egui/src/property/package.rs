use super::section;
use crate::{MaterialCraftApp, i18n::tr};
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::display::{Shade, Text};
use craft_ui::text::TextField;
use egui::Ui;

/// The package row's inspector: its name and where it is saved, read-only. The package description and metadata are
/// tracked in #458.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui, document: u64) {
    let Some((_, package, path, _)) = app.session.open_packages().into_iter().find(|(id, ..)| *id == document) else { return };
    let name = package.name.clone();
    let location = path.map_or_else(|| tr("Not saved yet").to_string(), str::to_string);

    section(ui, "package-attributes", tr("Package"), |ui| {
        read_only_field(ui, "name", "Name", &name);
        read_only_field(ui, "location", "Location", &location);

        let _ = Text::new(tr("Select a graph to edit its properties.")).shade(Shade::Muted).show(ui);
    });
}

pub(super) fn read_only_field(ui: &mut Ui, key: &'static str, label: &'static str, value: &str) {
    let _ = crate::properties::caption::field(ui, tr(label)).id_salt(key).show(ui, |ui, _| {
        let _ = TextField::new(tr(label), Bind::given(value.to_owned())).sizing(Sizing::FillWidth).enabled(false).show(ui);
    });
}

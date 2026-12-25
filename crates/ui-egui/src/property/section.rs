use craft_ui::contract::{Pad, Props as _, ShowContainer as _};
use craft_ui::layout_components::Stack;
use craft_ui::runtime::memory::SaveKey;
use craft_ui::sections::{HeaderStrength, Section};
use craft_ui::style::SurfaceKind;
use egui::Ui;

/// A collapsible section that starts open. The open state is remembered per section kind (`id`), not per target.
/// `title` arrives translated.
pub(crate) fn section(ui: &mut Ui, id: &str, title: &str, body: impl FnMut(&mut Ui)) {
    shown(ui, id, title, true, body);
}

/// A section that starts closed; otherwise as `section`.
pub(crate) fn section_closed(ui: &mut Ui, id: &str, title: &str, body: impl FnMut(&mut Ui)) {
    shown(ui, id, title, false, body);
}

fn shown(ui: &mut Ui, id: &str, title: &str, open: bool, mut body: impl FnMut(&mut Ui)) {
    frame(ui, title, |ui| {
        let _ = band(id, title, open).show(ui, |ui, _| contents(ui, &mut body));
    });
}

// Keep the translated group name in the accessibility tree. Only the disclosure uses display capitals.
fn frame(ui: &mut Ui, title: &str, mut show: impl FnMut(&mut Ui)) {
    Stack::new().label(title.to_owned()).fill_width().surface(SurfaceKind::Chrome).pad(Pad::Tight).show(ui, |ui, _| show(ui));
}

/// Let the header span the dock, while the fields share one inset on both sides.
fn contents(ui: &mut Ui, body: &mut impl FnMut(&mut Ui)) {
    Stack::new().fill_width().surface(SurfaceKind::Background).pad(Pad::Control).show(ui, |ui, _| body(ui));
}

fn band<'a>(id: &str, title: &str, open: bool) -> Section<'a> {
    Section::new(craft_i18n::to_display_upper(title))
        .strength(HeaderStrength::Section)
        .quiet_header()
        .initially_open(open)
        .remember(SaveKey::named(format!("materialcraft.properties.{id}")))
}

/// Use the same section header and saved state for sections with trailing actions.
pub(crate) fn with_controls(ui: &mut Ui, id: &str, title: &str, mut controls: impl FnMut(&mut Ui), mut body: impl FnMut(&mut Ui)) {
    frame(ui, title, |ui| {
        let _ = band(id, title, true).controls(|ui, _| controls(ui)).show(ui, |ui, _| contents(ui, &mut body));
    });
}

pub(super) fn with_add(ui: &mut Ui, id: &str, title: &str, action: &str, body: impl FnMut(&mut Ui)) -> bool {
    use craft_ui::contract::Show as _;
    let mut add = false;
    with_controls(
        ui,
        id,
        title,
        |ui| {
            add |= crate::toolbar::option_button(craft_ui::primitives::IconSpec::svg(craft_behavior::IconId::new("mc-plus")))
                .label(action.to_owned())
                .show(ui)
                .clicked();
        },
        body,
    );
    add
}

use super::caption;
use crate::appearance::InspectorThemes;
use craft_ui::contract::{Gap, Pad, PadEdges, Props as _, ShowContainer as _};
use craft_ui::layout_components::Stack;
use craft_ui::runtime::env::Env;
use craft_ui::runtime::memory::SaveKey;
use craft_ui::sections::{HeaderStrength, Section};
use craft_ui::style::SurfaceKind;
use egui::Ui;

const THEMES: &str = "materialcraft.properties.themes";

pub(super) fn themed(ui: &mut Ui, themes: InspectorThemes, mut body: impl FnMut(&mut Ui)) {
    let info = egui::UiStackInfo::default().with_tag_value(THEMES, themes.clone());
    ui.scope_builder(egui::UiBuilder::new().ui_stack_info(info), |ui| {
        Stack::new().fill().theme(themes.body).show(ui, |ui, _| body(ui));
    });
}

fn themes(ui: &Ui) -> InspectorThemes {
    ui.stack().iter().find_map(|parent| parent.tags().get_downcast::<InspectorThemes>(THEMES)).cloned().unwrap_or_default()
}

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
    caption::break_group(ui);
    let env = Env::of(ui);
    // Top-level sections touch. A nested heading needs room above it after a field editor.
    let gap = ui.cursor().top() - ui.min_rect().bottom();
    if ui.min_rect().height() > 0.0 {
        let inset = if caption::in_section(ui) { env.tokens.space.pad.control } else { 0.0 };
        ui.add_space(inset - gap.max(0.0));
    }

    // Inset the disclosure and title controls while the fill spans the full dock width.
    let room = ui.available_rect_before_wrap();
    let band = room.with_max_y(room.top() + env.tokens.size.panel_header);
    ui.painter().rect_filled(band, 0.0, craft_ui::style::rgba_color(env.tokens.color.surface.background));
    Stack::new().label(title.to_owned()).fill_width().theme(themes(ui).header).pad(Pad::Control).pad_edges(PadEdges::Inline).show(ui, |ui, _| show(ui));
}

/// Let the header span the dock, while the fields share one inset on both sides.
fn contents(ui: &mut Ui, body: &mut impl FnMut(&mut Ui)) {
    Stack::new()
        .fill_width()
        .theme(themes(ui).body)
        .surface(SurfaceKind::Chrome)
        .pad(Pad::Control)
        .pad_edges(PadEdges::Block)
        .show(ui, |ui, _| caption::variables(ui, &mut *body));
}

fn band<'a>(id: &str, title: &str, open: bool) -> Section<'a> {
    Section::new(craft_i18n::to_display_upper(title))
        .strength(HeaderStrength::Section)
        .quiet_header()
        .header_gap(Gap::None)
        .initially_open(open)
        .remember(SaveKey::named(format!("materialcraft.properties.{id}")))
}

/// Graph ports keep their own disclosure state and the authored case of each identifier.
pub(super) fn port(ui: &mut Ui, title: &str, id: impl egui::AsIdSalt + Copy, mut body: impl FnMut(&mut Ui)) {
    frame(ui, title, |ui| {
        let _ = Section::new(title.to_owned()).id_salt(id).quiet_header().header_gap(Gap::None).initially_open(false).show(ui, |ui, _| contents(ui, &mut body));
    });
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

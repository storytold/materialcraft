//! Match Graphite checkboxes to the square toolbar buttons, leaving icons and slider thumbs alone.

use craft_behavior::value::{EditEvent, EditEvents, Mixed};
use craft_theme::ControlSize;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, Gap, LeastHeight, Props as _, Show as _, ShowContainer as _};
use craft_ui::contract::{Component as _, Looks};
use craft_ui::display::Text;
use craft_ui::layout_components::Row;
use craft_ui::runtime::env::{Env, Label};
use craft_ui::style::UiTokens;
use egui::Ui;

pub(super) fn install(looks: &mut Looks) {
    looks.style::<Checkbox<'_>>(|cx, key| {
        if key.quiet || !crate::appearance::is_graphite_style(cx) {
            return Checkbox::style(cx, key);
        }

        // Craft draws the well at the icon size. Change just this style's copy of the tokens.
        let mut tokens = cx.tokens.tokens().as_ref().clone();
        let side = cx.control_of(ControlSize::Sm).height;
        tokens.size.icon.sm = side;
        tokens.size.icon.md = side;
        let tokens = UiTokens::new(tokens.into(), cx.mode(), cx.contrast(), cx.density());
        let mut sized = *cx;
        sized.tokens = &tokens;
        Checkbox::style(&sized, key)
    });
}

pub(crate) fn bound(ui: &mut Ui, label: &'static str, value: &mut bool) {
    if let Some(next) = toggle(ui, label, *value).committed() {
        *value = *next;
    }
}

pub(crate) fn toggle(ui: &mut Ui, label: &'static str, value: bool) -> EditEvents<bool> {
    if crate::appearance::is_graphite(&Env::of(ui)) {
        square(ui, label.into(), value, true, || Text::new(label))
    } else {
        Checkbox::new(Bind::given(value)).label(label).show(ui).events
    }
}

/// A field can supply the label separately from the square.
pub(crate) fn indicator(ui: &mut Ui, check: Checkbox<'_>) -> EditEvents<bool> {
    let env = Env::of(ui);
    if !crate::appearance::is_graphite(&env) {
        return check.show(ui).events;
    }
    let side = env.tokens.size.control.sm;
    let slot = Row::new().least_points(side).least_height(LeastHeight::Points(side)).show(ui, |_, _| {}).output.rect;
    check.size(ControlSize::Sm).show_at(ui, slot).events
}

/// Use a toolbar-sized checkbox in a full control row. Craft's default label
/// placement reserves only the icon width, which would clip both sides of the larger well.
pub(crate) fn square(ui: &mut Ui, label: Label, value: bool, enabled: bool, text: impl Fn() -> Text) -> EditEvents<bool> {
    let control = Env::of(ui).tokens.size.control;
    Row::new()
        .enabled(enabled)
        .gap(Gap::Tight)
        .show(ui, |ui, _| {
            let cell = |ui: &mut Ui, size: egui::Vec2| {
                let slot = Row::new().least_points(size.x).least_height(LeastHeight::Points(control.md.max(size.y))).show(ui, |_, _| {}).output.rect;
                egui::Rect::from_center_size(slot.center(), size)
            };
            let slot = cell(ui, egui::Vec2::splat(control.sm));
            let mut check = Checkbox::new(Bind::given(value)).size(ControlSize::Sm).label(label.clone()).show_at(ui, slot);
            let mut text = text();
            let size = text.measure_in(ui, craft_behavior::Proposal::Ideal);
            let label_rect = cell(ui, size);
            let caption = text.show_at(ui, label_rect);
            // Keep a single keyboard stop. Clicking the caption focuses and toggles the box.
            let env = Env::of(ui);
            if env.enabled
                && !env.read_only
                && caption.rect.is_positive()
                && !craft_ui::runtime::measure::active(ui.ctx())
                && ui.interact(caption.rect, caption.id.with("toggle"), egui::Sense::CLICK).clicked()
                && check.events.is_empty()
            {
                check.response.request_focus();
                check.events.push(EditEvent::set(Mixed::Same(value), !value, label.as_str().into(), None));
            }
            check.events
        })
        .inner
        .unwrap_or_default()
}

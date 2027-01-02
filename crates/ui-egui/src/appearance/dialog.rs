//! Dialog spacing follows New Graph. The shell supplies the outer margin, the
//! body adds a regular inset and section gaps. Related controls use a tight gap.

pub(crate) mod actions;
mod alert;
mod captions;
pub(crate) use alert::alert;
mod forms;
mod panes;
mod window;
pub(crate) use window::Window;

use craft_ui::contract::{Gap, InspectorLabelColumn, LabelScheme, LeastWidth, Pad, PadEdges, Show as _, ShowContainer as _};
use craft_ui::display::Text;
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Stack;
use craft_ui::runtime::env::{Env, Label, with_values};
use craft_ui::style::TypeRole;

use super::{is_graphite, panel_divider};
pub(crate) use forms::show_form;
pub(crate) use panes::{pane, rail, room, title_inset};

/// A floating tool panel uses the same inset as New Graph's gallery header.
pub(crate) fn popover<'a>(ui: &egui::Ui, popup: craft_ui::popover::Popover<'a>) -> craft_ui::popover::Popover<'a> {
    if is_graphite(&Env::of(ui)) { popup.pad(Pad::Dialog) } else { popup }
}

/// A popover already supplies its own outer margin.
pub(crate) fn fields() -> Stack<'static> {
    Stack::new().gap(Gap::Item)
}

/// Labeled fields use the same spacing as a stack of related controls.
pub(crate) fn field_group(ui: &egui::Ui, label: impl Into<Label>) -> FieldGroup {
    if is_graphite(&Env::of(ui)) { inspector_group(label) } else { FieldGroup::new(label) }
}

pub(crate) fn inspector_group(label: impl Into<Label>) -> FieldGroup {
    FieldGroup::new(label).labels(LabelScheme::Inspector).gap(Gap::Tight)
}

pub(crate) fn sections() -> Stack<'static> {
    Stack::new().fill_width().gap(Gap::Section)
}

pub(crate) fn body() -> Stack<'static> {
    sections().pad(Pad::Regular)
}

/// The surrounding pane or tab strip already supplies the vertical margins.
pub(crate) fn inset_sides() -> Stack<'static> {
    body().pad_edges(PadEdges::Inline)
}

/// Only the part of the toolbar below the shell's margin consumes body space.
pub(crate) fn header_height(env: &Env) -> f32 {
    (crate::toolbar::row_height(&env.tokens) - title_inset(env)).max(0.0)
}

/// A toolbar starts at the title edge and extends through the side margins.
pub(crate) fn header_row(ui: &mut egui::Ui, env: &Env) -> egui::Rect {
    let height = crate::toolbar::row_height(&env.tokens);

    // Measuring at full width would stretch a compact dialog across the screen
    let room = ui.available_rect_before_wrap();
    let top = room.top();
    ui.allocate_space(egui::vec2(0.0, height));
    egui::Rect::from_x_y_ranges(room.x_range(), top..=top + height).expand2(egui::vec2(env.tokens.space.pad.dialog, 0.0))
}

/// The shell supplies the side margins. Untabbed pages have the same
/// vertical inset as the space on either side of a section divider.
pub(crate) fn page() -> Stack<'static> {
    sections().pad(Pad::Dialog).pad_edges(PadEdges::Block)
}

pub(crate) fn columns_width(env: &Env) -> f32 {
    env.tokens.size.dialog.columns - 2.0 * env.tokens.space.pad.dialog
}

/// Keep input columns aligned across sections, including after a tab switch.
pub(crate) fn columns<T: Default>(ui: &mut egui::Ui, mut content: impl FnMut(&mut egui::Ui) -> T) -> T {
    const LABEL_SHARE: f32 = 0.22;
    let env = Env::of(ui);
    if !is_graphite(&env) {
        return content(ui);
    }

    let labels = InspectorLabelColumn::at_least((columns_width(&env) - 2.0 * env.tokens.space.pad.regular) * LABEL_SHARE);
    let form = with_values(
        ui,
        |values| {
            values.set(labels);
        },
        |ui| {
            // Keep the intrinsic height to prevent a scroll area filling the viewport
            let width = ui.available_width();
            let layout = inset_sides();
            let layout = if ui.is_sizing_pass() || craft_ui::runtime::measure::active(ui.ctx()) || !width.is_finite() {
                layout
            } else {
                layout.least_width(LeastWidth::Points(width.round() as u16))
            };
            layout.labels(LabelScheme::Inspector).show(ui, |ui, _| content(ui))
        },
    );
    form.inner.unwrap_or_default()
}

/// Add the page inset above and below an untabbed form.
pub(crate) fn form(ui: &mut egui::Ui, mut content: impl FnMut(&mut egui::Ui)) {
    if !is_graphite(&Env::of(ui)) {
        return content(ui);
    }

    columns(ui, |ui| {
        page().show(ui, |ui, _| content(ui));
    });
}

/// Short forms have room for a full-width field below each bold label, as in New Graph.
pub(crate) fn named_field(ui: &mut egui::Ui, label: &'static str, mut control: impl FnMut(&mut egui::Ui)) {
    if is_graphite(&Env::of(ui)) {
        fields().fill_width().show(ui, |ui, _| {
            Text::new(label).role(TypeRole::BodyStrong).show(ui);
            control(ui);
        });
    } else {
        Field::new(label).show(ui, |ui, _| control(ui));
    }
}

/// Longer forms keep labeled rows together under a common heading.
pub(crate) fn field_section(ui: &mut egui::Ui, label: &'static str, mut content: impl FnMut(&mut egui::Ui)) {
    if is_graphite(&Env::of(ui)) {
        named_field(ui, label, |ui| {
            inspector_group(label).show(ui, |ui, _| content(ui));
        });
    } else {
        FieldGroup::new(label).show(ui, |ui, _| content(ui));
    }
}

/// In a column of distinct sections give the divider a full gap on both sides.
pub(crate) fn separator(ui: &mut egui::Ui) {
    let env = Env::of(ui);
    let line = craft_ui::display::Divider::horizontal().show(ui).rect;
    if is_graphite(&env) && line.is_positive() && ui.is_rect_visible(line) {
        ui.painter().rect_filled(line, 0, panel_divider(&env));
    }
}

/// A full-width separator inside the dialog's frame, independent of the form's inset.
pub(crate) fn rule(ui: &egui::Ui, body: egui::Rect, y: f32) {
    let env = Env::of(ui);
    if !is_graphite(&env) || !body.is_positive() || !body.is_finite() || ui.is_sizing_pass() || craft_ui::runtime::measure::active(ui.ctx()) {
        return;
    }

    let edge = env.tokens.stroke.thin;
    let bleed = panes::bleed(&env);
    let line = egui::Rect::from_center_size(egui::pos2(body.center().x, y), egui::vec2(body.width() + 2.0 * bleed, edge));
    let clip = ui.clip_rect().expand2(egui::vec2(bleed, edge));
    ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(clip).rect_filled(line, 0, panel_divider(&env));
}

/// Divide panes right up to the title and footer. In a narrow dialog the
/// panes stack, so their divider instead meets the two sides of the frame.
pub(crate) fn split(ui: &egui::Ui, body: egui::Rect, a: egui::Rect, b: egui::Rect) {
    let env = Env::of(ui);
    if !is_graphite(&env) || !body.is_positive() || !body.is_finite() || !a.is_positive() || !b.is_positive() || a.intersects(b) {
        return;
    }

    if a.bottom() <= b.top() || b.bottom() <= a.top() {
        return rule(ui, body, (a.bottom().min(b.bottom()) + a.top().max(b.top())) * 0.5);
    }

    let x = (a.right().min(b.right()) + a.left().max(b.left())) * 0.5;
    let edge = env.tokens.stroke.thin;
    let line = egui::Rect::from_x_y_ranges(x - edge * 0.5..=x + edge * 0.5, body.y_range());
    let clip = ui.clip_rect();
    ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(clip).rect_filled(line, 0, panel_divider(&env));
}

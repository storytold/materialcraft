//! A parameter's caption above its control, and whether its value has unsaved changes.

use crate::MaterialCraftApp;
use craft_behavior::value::EditEvents;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{Bind, FieldLayout, Gap, LabelKind, LeastHeight, Props as _, Show as _, ShowContainer as _, SideLabel};
use craft_ui::display::Text;
use craft_ui::form::Field;
use craft_ui::layout_components::{Row, Stack};
use craft_ui::primitives::{ContentPainterCx, TextRun};
use craft_ui::runtime::env::{Env, Label};
use craft_ui::style::{DataColor, Ink, TypeRole, rgba_color};
use egui::{Ui, UiBuilder, UiStackInfo};
use materialcraft_engine::core::{Node, NodeId};
use std::sync::atomic::{AtomicBool, Ordering};

const VARIABLES: &str = "materialcraft.properties.variables";

/// Each pass through a section starts a fresh run. Individual variables may live in different
/// child UIs (disabled controls, parameter IDs), so keep the marker on their common ancestor.
pub(super) fn variables<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let info = UiStackInfo::default().with_tag_value(VARIABLES, AtomicBool::new(false));
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), body).inner
}

fn previous_variable(ui: &Ui) -> Option<&AtomicBool> {
    ui.stack().iter().find_map(|parent| parent.tags().get_downcast(VARIABLES))
}

pub(super) fn in_section(ui: &Ui) -> bool {
    previous_variable(ui).is_some()
}

/// A header, including a collapsed subgroup, interrupts the enclosing run of variables.
pub(super) fn break_group(ui: &Ui) {
    if let Some(previous) = previous_variable(ui) {
        previous.store(false, Ordering::Relaxed);
    }
}

/// `label` as a caption over its control: italic with a trailing " *" while the value has unsaved changes.
pub(crate) fn caption(ui: &mut Ui, label: &str, unsaved: bool) {
    let text = if unsaved { Text::new(marked(label, true)).italic() } else { Text::new(label.to_owned()) };
    let _ = setting(ui, text).show(ui);
}

fn setting(ui: &Ui, text: Text) -> Text {
    let text = text.role(TypeRole::BodyStrong);
    if crate::appearance::is_graphite(&Env::of(ui)) { text.hue(DataColor::new(rgba_color(crate::appearance::graphite::TITLE_TEXT)).into()) } else { text }
}

/// Separate adjacent parameters with function menus, including parameters already driven by a function.
pub(super) fn function_parameter(ui: &mut Ui) {
    if previous_variable(ui).is_some_and(|previous| previous.swap(true, Ordering::Relaxed)) {
        let pad = &Env::of(ui).tokens.space.pad;
        let space = (pad.regular + pad.control) * 0.5;
        ui.add_space(space);
        craft_ui::display::Divider::horizontal().show(ui);
        ui.add_space(space);
    }
}

/// A caption with no trailing actions.
pub(crate) fn variable(ui: &mut Ui, label: &str, unsaved: bool) {
    break_group(ui);
    caption(ui, label, unsaved);
}

/// Keep the field's accessible name on its editor. The visible heading uses the same
/// type role as the other variables, without a second label in the accessibility tree.
pub(crate) fn field(ui: &mut Ui, label: impl Into<Label>) -> Field<'static> {
    break_group(ui);
    let label = label.into();
    let env = Env::of(ui);
    ContentPainterCx::new(ui.painter().clone(), &env, Ink::OnPanel).with_draw(|draw| {
        let run = TextRun::new(label.as_str()).role(TypeRole::BodyStrong);
        let run = if crate::appearance::is_graphite(&env) { run.data_color(DataColor::new(rgba_color(crate::appearance::graphite::TITLE_TEXT))) } else { run };
        let layout = draw.layout(&run, ui.available_width());
        let (_, rect) = ui.allocate_space(layout.galley.size());
        draw.galley(egui::pos2(draw.text_x(rect, &run, &layout), rect.top()), &layout);
    });
    Field::new(label).layout(FieldLayout::Above).side(SideLabel::new().kind(LabelKind::Hidden))
}

/// A slider with a number field or a colour editor has multiple named controls under one visible caption.
pub(crate) fn compound_field(ui: &mut Ui, label: &'static str) -> Field<'static> {
    variable(ui, label, false);
    Field::new(label).layout(FieldLayout::Above).side(SideLabel::new().kind(LabelKind::Hidden))
}

/// Keep the visible text inside the checkbox's pointer and keyboard target.
pub(crate) fn checkbox(ui: &mut Ui, label: impl Into<Label>, value: bool, enabled: bool) -> EditEvents<bool> {
    let label = label.into();
    if crate::appearance::is_graphite(&Env::of(ui)) {
        let ink = DataColor::new(rgba_color(crate::appearance::graphite::TITLE_TEXT));
        return crate::toolbar::checkbox::square(ui, label.clone(), value, enabled, || Text::new(label.clone()).role(TypeRole::BodyStrong).hue(ink.into()));
    }
    Row::new()
        .enabled(enabled)
        .show(ui, |ui, body| {
            let side = SideLabel::new().kind(LabelKind::Hidden).layout(FieldLayout::After);
            let text = setting(ui, Text::new(label.clone()));
            body.labelled_with(ui, "flag", label.clone(), side, Checkbox::new(Bind::given(value)), text).events
        })
        .inner
        .unwrap_or_default()
}

/// A row's caption line: `lead` (the caption, or a check box naming itself) and `actions` at the line's end. Every
/// Properties row has its actions here, so its control below takes the panel's whole width.
/// Both closures run in every pass of the line's body, measuring passes included.
pub(crate) fn line<R>(ui: &mut Ui, mut lead: impl FnMut(&mut Ui) -> R, mut actions: impl FnMut(&mut Ui)) -> Option<R> {
    // Keep the label row's height when its compact actions are shorter.
    let env = Env::of(ui);
    let mut row = Row::new().gap(Gap::Tight).fill_width();
    if crate::appearance::is_graphite(&env) {
        row = row.least_height(LeastHeight::Points(env.tokens.size.button));
    }
    row.show(ui, |ui, _| {
        let shown = Stack::new().fill_width().show(ui, |ui, _| lead(ui)).inner;
        actions(ui);
        shown
    })
    .inner
    .flatten()
}

/// `title` with the unsaved mark: " *" at its end while `unsaved`.
pub(crate) fn marked(title: &str, unsaved: bool) -> String {
    if unsaved { format!("{title} *") } else { title.to_owned() }
}

/// Node `id` of the open graph as the package was last saved or opened; `None` for a node or graph added since, or
/// once the undo history no longer holds that state.
pub(crate) fn saved_node(app: &MaterialCraftApp, id: NodeId) -> Option<&Node> {
    let graph = app.session.graph().ok()?;
    let saved = app.session.saved_package()?.graphs.get(app.session.graph).filter(|saved| saved.name == graph.name)?;
    saved.node(id).ok()
}

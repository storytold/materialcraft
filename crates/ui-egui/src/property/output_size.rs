//! Local output exponents shared by material graphs and image nodes.

use super::parameter;
use crate::{
    MaterialCraftApp, edit_commit,
    i18n::{tr, trf},
};
use craft_behavior::Proposal;
use craft_ui::contract::{Bind, Props as _, Show as _, Sizing};
use craft_ui::display::{Shade, Text};
use craft_ui::runtime::env::Env;
use egui::{Rect, Ui, vec2};
use materialcraft_engine::core::{MAX_SIZE_LOG2, MIN_SIZE_LOG2, ParameterInheritance, SizeMode};

pub(super) fn initial(mode: ParameterInheritance) -> [i32; 2] {
    const DEFAULT_ABSOLUTE_EXPONENT: i32 = 8;
    if mode == ParameterInheritance::Absolute { [DEFAULT_ABSOLUTE_EXPONENT; 2] } else { [0; 2] }
}

/// Link state belongs to the inspector. Only a change to the exponents enters history.
pub(super) fn show(
    app: &mut MaterialCraftApp,
    ui: &mut Ui,
    size: [i32; 2],
    mode: SizeMode,
    linked: bool,
    command: &str,
    params: impl Fn([i32; 2]) -> serde_json::Value,
) -> bool {
    let mut next = linked;
    let labels = [tr("Width"), tr("Height")];
    let readouts = size.map(|value| readout(value, mode));
    let axes = AxisRows::new(ui, &labels, &readouts, true);
    for (axis, label) in labels.into_iter().enumerate() {
        let field = axes.row(ui, axis, label, &readouts[axis]);
        let events = parameter::slider(label, f64::from(size[axis]), bounds(mode), 0)
            .field_sizing(Sizing::Content)
            .enabled(!linked || axis == 0)
            .show_at(ui, field)
            .edit
            .events;
        let _ = edit_commit::send(app, &events, command, |exponent| {
            let mut edited = size;
            edited[axis] = exponent.round() as i32;
            if linked {
                edited[1] = edited[0];
            }
            params(edited)
        });
    }
    let label = tr("Link width and height");
    crate::app_icons::link_toggle(label, Bind::bound(&mut next)).tooltip(label).show_at(ui, axes.link());

    if next && !linked && size[0] != size[1] {
        return edit_commit::run_alone(app, command, params([size[0]; 2])).is_some();
    }

    next
}

fn bounds(mode: SizeMode) -> std::ops::RangeInclusive<f64> {
    const MIN_OFFSET: f64 = -12.0;
    let minimum = if mode == SizeMode::Absolute { f64::from(MIN_SIZE_LOG2) } else { MIN_OFFSET };
    minimum..=f64::from(MAX_SIZE_LOG2)
}

fn readout(exponent: i32, mode: SizeMode) -> String {
    let bounded = exponent.clamp(*bounds(mode).start() as i32, MAX_SIZE_LOG2 as i32);
    if mode == SizeMode::Absolute {
        trf("{pixels} px", &[("pixels", &(1u32 << bounded))])
    } else {
        let format = match (mode, bounded < 0) {
            (SizeMode::RelativeToInput, true) => "Input ÷ {factor}",
            (SizeMode::RelativeToInput, false) => "Input x {factor}",
            (_, true) => "Parent ÷ {factor}",
            (_, false) => "Parent x {factor}",
        };
        trf(format, &[("factor", &(1u32 << bounded.unsigned_abs()))])
    }
}

/// A slider field's ideal width is a full track plus a number. Give both axes
/// the same actual track space, reserving the readouts and one square link first.
pub(crate) struct AxisRows {
    rect: Rect,
    side: f32,
    gap: f32,
    caption: f32,
    suffix: f32,
    fields: f32,
    stacked: bool,
}

impl AxisRows {
    pub(crate) fn new(ui: &mut Ui, labels: &[&str], readouts: &[String], link: bool) -> Self {
        let tokens = &Env::of(ui).tokens;
        let side = tokens.size.control.md;
        let gap = tokens.space.gap.tight;
        let width = ui.available_width();
        let measure = |text: &str| Text::new(text.to_owned()).measure_in(ui, Proposal::Ideal).x.ceil();
        let caption = labels.iter().map(|label| measure(label)).fold(0.0, f32::max);
        let suffix = readouts.iter().map(|value| measure(value)).fold(0.0, f32::max);
        // Keep the value and its readout together, leaving a control gap before the independent link.
        let fields = if link { (width - side - tokens.space.gap.item).max(0.0) } else { width };
        let least = if link { 4.0 * side } else { 6.0 * side };
        let stacked = fields < caption + suffix + 2.0 * gap + least;
        let height = side * labels.len() as f32 * if stacked { 2.0 } else { 1.0 };
        let (_, rect) = ui.allocate_space(vec2(width, height));
        Self { rect, side, gap, caption, suffix, fields, stacked }
    }

    fn link(&self) -> Rect {
        Rect::from_center_size(self.rect.right_center() - vec2(self.side / 2.0, 0.0), egui::Vec2::splat(self.side))
    }

    pub(crate) fn row(&self, ui: &mut Ui, index: usize, label: &str, readout: &str) -> Rect {
        let top = self.rect.top() + self.side * index as f32 * if self.stacked { 2.0 } else { 1.0 };
        let row = Rect::from_min_size(egui::pos2(self.rect.left(), top), vec2(self.fields, self.side));
        let end = row.right() - self.suffix.min(self.fields);
        let cap = row.with_max_x((row.left() + self.caption).min(end));
        Text::new(label.to_owned()).show_at(ui, cap);
        if !readout.is_empty() {
            Text::new(readout.to_owned()).shade(Shade::Muted).show_at(ui, row.with_min_x(end));
        }
        if self.stacked { row.translate(vec2(0.0, self.side)) } else { row.with_min_x(cap.right() + self.gap).with_max_x(end - self.gap) }
    }
}

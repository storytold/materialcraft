use super::{Channels, ColorModes, channels, eyedropper, gray_channel, mode_checkboxes};
use crate::{MaterialCraftApp, i18n::tr};
use craft_behavior::value::{EditEvent, EditEvents, Mixed};
use craft_color_ui::ui::{ColorRamp, RampKind, RampPick};
use craft_theme::Srgba;
use craft_ui::choice::Swatch;
use craft_ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _, Sizing};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::runtime::env::Env;
use egui::Ui;
use materialcraft_engine::image::{linear_to_srgb, srgb_to_linear};

pub(super) struct ColorControl {
    pub(super) id: egui::Id,
    pub(super) color: Srgba,
    pub(super) graph_channels: bool,
    pub(super) channels: Channels,
    pub(super) events: EditEvents<Srgba>,
}

impl ColorControl {
    pub(super) fn new(id: egui::Id, color: Srgba, channels: Channels, graph_channels: bool) -> Self {
        Self { id, color, channels, graph_channels, events: EditEvents::new() }
    }

    /// Graph thumbnails and the default 2D view show stored levels directly.
    /// Interpret the same levels as linear light only when sRGB is unchecked.
    pub(super) fn preview(&self, color: Srgba, modes: &ColorModes) -> Srgba {
        if self.graph_channels && !modes.srgb { Srgba::from_rgb_array(color.to_rgb_array().map(linear_to_srgb)).with_alpha(color.a) } else { color }
    }

    pub(super) fn stored(&self, color: Srgba, modes: &ColorModes) -> Srgba {
        if self.graph_channels && !modes.srgb { Srgba::from_rgb_array(color.to_rgb_array().map(srgb_to_linear)).with_alpha(color.a) } else { color }
    }

    pub(super) fn picked(&self, sample: Srgba, modes: &ColorModes) -> Srgba {
        self.stored(sample.with_alpha(super::pick_alpha(self.color)), modes)
    }

    pub(super) fn set(&mut self, color: Srgba) {
        let color = match self.channels {
            Channels::Rgb => color.with_alpha(self.color.a),
            _ => color,
        };
        self.events.push(EditEvent::set(Mixed::Same(self.color), color, tr("Color").into(), None));
    }

    /// Returns whether the swatch opened the full editor.
    pub(super) fn row(&mut self, app: &mut MaterialCraftApp, ui: &mut Ui, label: &str, modes: &mut ColorModes) -> bool {
        let mut open = false;
        let color = self.color;
        modes.remember(self.preview(color, modes));
        Stack::new().fill_width().show(ui, |ui, _| {
            Row::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                eyedropper(app, ui, self.id);
                // Read the actual RGBA through the well and alpha track. Show the RGB unobscured
                // by the checker even for low-opacity frame fills.
                let preview = self.preview(color, modes);
                open = Swatch::new(label.to_owned(), preview).drawn(preview.with_alpha(1.0)).show(ui).clicked;
                let (name, kind) = if self.channels == Channels::Gray { ("Grayscale ramp", RampKind::Between) } else { ("Color spectrum", RampKind::Spectrum) };
                let visible = preview.with_alpha(1.0);
                let ramp = ColorRamp::new(tr(name), kind, Bind::given(RampPick::new(visible, false)))
                    .marked([visible; 2])
                    .sizing(Sizing::FillWidth)
                    .boxes(false)
                    .square_boxes(true);
                let picked = ramp.show(ui);
                preview_at_pointer(ui, &picked.edit.response, kind);
                if self.channels == Channels::Gray {
                    let rect = picked.edit.response.rect;
                    let x = egui::lerp(rect.x_range(), preview.r.clamp(0.0, 1.0));
                    let env = Env::of(ui);
                    let edge = craft_ui::style::rgba_color(env.tokens.color.text.normal);
                    let fill = craft_ui::style::rgba_color(env.tokens.color.surface.control);
                    let h = (rect.height() * 0.25).max(env.tokens.stroke.thin);
                    let tip = egui::pos2(x, rect.bottom() - h);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![tip, egui::pos2(x - h, rect.bottom()), egui::pos2(x + h, rect.bottom())],
                        fill,
                        egui::Stroke::new(env.tokens.stroke.thin, edge),
                    ));
                }
                let edits = picked.edit.events.map(|pick| self.picked(pick.color, modes));
                self.events.extend(edits);
            });
            Row::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                if self.channels == Channels::Gray {
                    mode_checkboxes(ui, modes, false);
                    gray_channel(self, ui, modes);
                    return;
                }

                mode_checkboxes(ui, modes, true);
                let hsv = modes.hsv;
                Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| channels(self, ui, modes, hsv, self.channels != Channels::Rgb));
            });
        });
        open
    }
}

/// Sample the same ramp as the editor without changing the binding as the pointer moves.
fn preview_at_pointer(ui: &Ui, response: &egui::Response, kind: RampKind) {
    if !response.hovered() && !response.dragged() {
        return;
    }
    let Some(pointer) = ui.ctx().pointer_hover_pos() else { return };
    let rect = response.rect;
    if !rect.is_positive() || !rect.contains(pointer) {
        return;
    }
    let position = (pointer - rect.min) / rect.size();
    let ends = [Srgba::rgb(0.0, 0.0, 0.0), Srgba::rgb(1.0, 1.0, 1.0)];
    let color = ColorRamp::color_at(kind, false, None, ends, position.x, position.y);
    let env = Env::of(ui);
    let tokens = &env.tokens;
    let layer = egui::LayerId::new(egui::Order::Tooltip, response.id.with("color-preview"));
    let painter = ui.ctx().layer_painter(layer);
    let side = tokens.size.control.md;
    let gap = tokens.space.gap.tight;
    let center = egui::pos2(pointer.x, rect.top() - gap - side * 0.5);
    let square = egui::Rect::from_center_size(center, egui::Vec2::splat(side));
    let radius = tokens.shape.radius.control;
    let ink = craft_ui::style::rgba_color(tokens.color.text.normal);
    painter.rect(square, radius, craft_ui::style::rgba_color(color.into()), egui::Stroke::new(tokens.stroke.thin, ink), egui::StrokeKind::Outside);
}

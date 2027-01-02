//! Frame and pane bounds for dialogs that lay out their own scrolling areas.

use craft_ui::runtime::env::Env;
use egui::{Rect, Ui, Vec2, pos2, vec2};

/// Limit the opening size to the viewport, leaving room around the frame.
pub(crate) fn room(ui: &Ui) -> Vec2 {
    ui.ctx().content_rect().shrink(Env::of(ui).tokens.space.pad.regular).size()
}

/// Extend a rule or background through the dialog margin up to its inner stroke.
pub(super) fn bleed(env: &Env) -> f32 {
    env.tokens.space.pad.dialog - env.tokens.stroke.thin
}

/// A divider reaches the lower edge of the title band.
pub(crate) fn title_inset(env: &Env) -> f32 {
    if super::is_graphite(env) { env.tokens.space.pad.dialog + env.tokens.space.gap.section } else { env.tokens.space.gap.row + env.tokens.stroke.thin }
}

/// Keep the vertical padding outside the scroll areas. Each pane supplies its own side margins.
pub(crate) fn pane(env: &Env, body: Rect) -> Rect {
    body.shrink2(vec2(0.0, env.tokens.space.pad.regular))
}

/// A rail runs from the title to the footer or to the bottom of the frame.
pub(crate) fn rail(env: &Env, body: Rect, split: f32, has_footer: bool) -> Rect {
    let margin = bleed(env);
    let top = if super::is_graphite(env) { 0.0 } else { title_inset(env) };
    let bottom = if has_footer { body.bottom() } else { body.bottom() + margin };
    Rect::from_min_max(body.min - vec2(margin, top), pos2(split, bottom))
}

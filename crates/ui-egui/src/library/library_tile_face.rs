//! Resource tiles in the Library, including the compact rows with an accent stripe.

use craft_behavior::IconId;
use craft_theme::Rgba;
use craft_ui::primitives::{CachedTexture, Checker, ContentPainterCx, IconSpec, PaintShape, TextRun, Wrap, fit_rect};
use craft_ui::style::{DataColor, TypeRole, rgba_color};
use egui::emath::GuiRounding as _;
use egui::{CornerRadius, Rect, pos2, vec2};

/// The width of the stripe along a cell's start edge.
const STRIPE: f32 = 2.0;

/// The room between the stripe and the picture, and between the picture and the name.
const GAP: f32 = 5.0;

/// The room above and below the picture of a two-line cell.
const INSET: f32 = 2.0;

/// Leave a margin on each side so a fallback glyph fits inside the thumbnail.
const GLYPH_MARGIN_FRACTION: f32 = 0.15;

/// What a Small or Tiny cell paints beside its picture.
pub(super) struct LibraryTileFace {
    /// The entry's name.
    pub(super) name: String,
    /// The lines the name may take before it is cut: two in Small, one in Tiny.
    pub(super) lines: u8,
    /// The colour of the stripe.
    pub(super) hue: DataColor,
    /// The glyph shown when the entry has no picture.
    pub(super) icon: IconId,
    pub(super) selected: bool,
}

/// Paints `face` in `rect`: the stripe, the picture `picture` paints (or the icon) in a square as tall as the cell, and
/// the name centred down the rest.
pub(super) fn paint(cx: &ContentPainterCx, rect: Rect, face: &LibraryTileFace, picture: Option<super::ThumbPainter>) {
    let side = rect.height();
    let stripe = Rect::from_min_size(rect.min, vec2(STRIPE, side));
    if face.selected {
        cx.painter.rect_filled(rect, CornerRadius::same(TILE_RADIUS), rgba_color(cx.style_cx().tokens.color.state.selected));
    }
    let inset = if face.lines > 1 { INSET } else { 0.0 };
    let square = Rect::from_min_size(pos2(stripe.right() + GAP, rect.top() + inset), vec2(side - 2.0 * inset, side - 2.0 * inset));

    cx.with_draw(|draw| draw.data_fill(&PaintShape::Rect(stripe, CornerRadius::ZERO), face.hue));
    match picture {
        Some(paint) => paint(cx, square),
        None if crate::appearance::is_graphite_style(&cx.style_cx()) => glyph(cx, square, face.icon.clone()),
        None => cx.with_draw(|draw| draw.icon(square.shrink(side * GLYPH_MARGIN_FRACTION), &IconSpec::svg(face.icon.clone()))),
    }

    let room = Rect::from_min_max(pos2(square.right() + GAP, rect.top()), rect.max);
    if room.width() <= 0.0 {
        return;
    }

    let wrap = if face.lines > 1 { Wrap::Clamp(face.lines) } else { Wrap::Elide };
    let run = TextRun::new(face.name.as_str()).role(TypeRole::Label).wrap(wrap);
    cx.with_draw(|draw| {
        let layout = draw.layout(&run, room.width());
        let top = room.center().y - layout.size().y / 2.0;
        draw.galley(pos2(room.left(), top), &layout);
    });
}

pub(super) const ITEMS: Rgba = Rgba::rgb(0x1b, 0x1b, 0x1d);
const TILE: Rgba = Rgba::rgb(0x29, 0x29, 0x2c);
const TILE_RADIUS: u8 = 7;

/// Preserve the aspect, transparency and source UVs for packed or stand-in pictures.
fn picture(cx: &ContentPainterCx, rect: Rect, texture: CachedTexture) {
    let target = fit_rect(rect, texture.size_vec2()).round_to_pixels(cx.painter.pixels_per_point());
    cx.checker_with(&Checker::new(), target, CornerRadius::same(TILE_RADIUS));
    cx.picture(texture.id, target, texture.uv(), f32::from(TILE_RADIUS));
}

/// All fallback icons use one background. A cooked preview keeps its own colors.
pub(super) fn glyph(cx: &ContentPainterCx, rect: Rect, icon: IconId) {
    let side = cx.style_cx().tokens.size.control.sm.min(rect.size().min_elem() * (1.0 - 2.0 * GLYPH_MARGIN_FRACTION));
    cx.painter.rect_filled(rect, CornerRadius::same(TILE_RADIUS), rgba_color(TILE));
    let glyph = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    cx.with_draw(|draw| draw.icon(glyph, &IconSpec::svg(icon)));
}

pub(super) fn square(cx: &ContentPainterCx, rect: Rect, texture: Option<CachedTexture>, icon: IconId, hovered: bool, selected: bool) {
    if let Some(texture) = texture {
        picture(cx, rect, texture);
    } else {
        glyph(cx, rect, icon);
    }

    let style = cx.style_cx();
    let tokens = style.tokens;
    let color = if hovered { if selected { tokens.color.text.normal } else { tokens.color.text.muted } } else { tokens.color.accent.fill };
    let width = if selected { tokens.stroke.thick } else { tokens.stroke.thin };
    cx.painter.rect_stroke(rect, CornerRadius::same(TILE_RADIUS), egui::Stroke::new(width, rgba_color(color)), egui::StrokeKind::Inside);
}

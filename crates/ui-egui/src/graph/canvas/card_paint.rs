//! Finish the graph's visible rows in their original paint order. Craft clips to its own small
//! handles and rounds the header separately from the image. Geometry, hit parts, wire
//! routing and selection stay with the graph.

use super::super::node_colors::NodeColors;
use super::super::node_kind::{CARD_CORNERS, GRAPH_UNIT, GRAPHITE_CORNERS, HEADER_HEIGHT, NODE_W};
use craft_ui::graph::{NodeKind, NodeShape};
use craft_ui::runtime::env::Env;
use craft_ui::style::{StyleCx, rgba_color};
use egui::{
    Pos2, Rect, Shape, Stroke, Ui,
    epaint::{ColorMode, RectShape},
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct CardPaint {
    cards: HashMap<[i64; 2], Rect>,
    previews: Option<HashMap<[i64; 2], Rect>>,
    selected_captions: HashSet<[i64; 2]>,
    ports: HashMap<[i64; 2], NodeShape>,
    dots: HashSet<[i64; 2]>,
}

fn point(at: Pos2) -> [i64; 2] {
    [at.x.round() as i64, at.y.round() as i64]
}

/// Craft uses one ink for both the marquee and selected wires. Only the marquee is
/// painted as a final run of dashes on the canvas layer, above the node layers.
fn accent_marquee(ui: &Ui, env: &Env) {
    let selection = rgba_color(env.tokens.color.accent.indicator);
    let accent = rgba_color(env.tokens.color.accent.fill);
    let layer = ui.layer_id();
    ui.ctx().graphics_mut(|graphics| {
        let Some(list) = graphics.get_mut(layer) else { return };
        for index in (0..list.next_idx().0).rev() {
            let mut dash = false;
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                if let Shape::LineSegment { stroke, .. } = &mut clipped.shape
                    && stroke.color == selection
                {
                    stroke.color = accent;
                    dash = true;
                }
            });
            if !dash {
                break;
            }
        }
    });
}

impl CardPaint {
    pub(super) fn material(graphite: bool) -> Self {
        Self { previews: graphite.then(HashMap::new), ..Self::default() }
    }

    pub(crate) fn add(&mut self, rect: Rect, kind: &dyn NodeKind<()>) {
        if kind.shape() == NodeShape::Card {
            self.cards.insert(point(rect.min), rect);
        } else {
            self.dots.insert(point(rect.center()));
        }
        for index in 0..kind.port_count() {
            self.ports.insert(point(rect.min + kind.port_offset(index, rect.size())), kind.shape());
        }
    }

    /// Keep the same square source when a title clears on hover. Only lift the clip.
    pub(super) fn add_material(&mut self, mut body: Rect, kind: &dyn NodeKind<()>, header: bool, selected: bool) {
        self.add(body, kind);
        let Some(previews) = &mut self.previews else { return };
        if kind.shape() != NodeShape::Card {
            return;
        }

        if let Some(footer) = kind.footer() {
            if selected {
                self.selected_captions.insert(point(body.center_bottom() - egui::vec2(0.0, footer.height * 0.5)));
            }
            body.max.y -= footer.height;
        }

        let center = point(body.center());
        if header {
            const HEADER_GAP: f32 = 4.0 * GRAPH_UNIT;
            body.min.y += HEADER_HEIGHT + HEADER_GAP;
        }
        previews.insert(center, body);
    }

    pub(crate) fn finish(self, ui: &Ui, canvas: Rect, radius: f32) {
        let env = Env::of(ui);
        if self.previews.is_some() && ui.input(|i| i.pointer.primary_down()) {
            accent_marquee(ui, &env);
        }
        if self.cards.is_empty() && self.ports.is_empty() {
            return;
        }
        let ctx = ui.ctx();
        let colors = StyleCx::of_env(ctx, &env).token_group::<NodeColors>();
        let layers: Vec<_> = ctx.memory(|memory| memory.areas().child_layers(ui.layer_id()).collect());
        for layer in layers {
            let transform = ctx.layer_transform_to_global(layer).unwrap_or_default();
            let clip = transform.inverse() * canvas.intersect(ui.clip_rect());
            let feather = 1.0 / (transform.scaling * ctx.pixels_per_point());
            ctx.graphics_mut(|graphics| {
                let Some(list) = graphics.get_mut(layer) else { return };
                for index in 0..list.next_idx().0 {
                    list.mutate_shape(egui::layers::ShapeIdx(index), |shape| {
                        self.adjust(shape, clip, feather, radius, &colors);
                    });
                }
            });
        }
    }

    fn adjust(&self, clipped: &mut egui::epaint::ClippedShape, clip: Rect, feather: f32, radius: f32, colors: &NodeColors) {
        let graphite = self.previews.is_some();
        let corners = if graphite { GRAPHITE_CORNERS } else { CARD_CORNERS };
        let center = match &mut clipped.shape {
            // The native footer retains its accessible description and truncation at every zoom
            Shape::Text(text) if !self.selected_captions.is_empty() => {
                let [x, y] = point(text.pos + text.galley.size() * 0.5);
                if (-1..=1).any(|dx| (-1..=1).any(|dy| self.selected_captions.contains(&[x.saturating_add(dx), y.saturating_add(dy)]))) {
                    text.override_text_color = Some(rgba_color(colors.selected_caption));
                }
                return;
            }
            Shape::Rect(fill) => {
                if let Some(card) = self.cards.get(&point(fill.rect.min))
                    && (card.width() - fill.rect.width()).abs() < 0.5
                {
                    if (card.height() - fill.rect.height()).abs() < 0.5 {
                        fill.corner_radius = corners;
                        if graphite && fill.stroke.color == rgba_color(colors.wire_selected) {
                            // The outer edge takes the place of Craft's two interior selection strokes
                            if fill.stroke_kind == egui::StrokeKind::Middle {
                                const OUTLINE: f32 = 2.0 * GRAPH_UNIT;
                                fill.stroke.width = OUTLINE.max(feather);
                            } else {
                                fill.stroke = Stroke::NONE;
                            }
                        }
                        if graphite && fill.fill == rgba_color(colors.card_fill) {
                            // The soft shadow belongs behind this card, above the existing wires
                            let shadow = |down: f32, blur: f32, ink| {
                                let rect = card.translate(egui::vec2(0.0, down * GRAPH_UNIT));
                                Shape::Rect(RectShape::filled(rect, corners, rgba_color(ink)).with_blur_width(blur * GRAPH_UNIT))
                            };
                            let far = shadow(6.0, 16.0, colors.card_shadow);
                            let near = shadow(1.5, 3.2, colors.contact_shadow);
                            clipped.clip_rect = clipped.clip_rect.union(far.visual_bounding_rect()).intersect(clip);
                            let body = std::mem::replace(&mut clipped.shape, Shape::Noop);
                            clipped.shape = Shape::Vec(vec![far, near, body]);
                        }
                    } else if (fill.rect.height() - HEADER_HEIGHT).abs() < 0.5 {
                        fill.corner_radius = egui::CornerRadius { sw: 0, se: 0, ..corners };
                    }
                }
                return;
            }
            // Keep the texture, tint and disabled opacity. Round the inset after clipping the header.
            Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() && mesh.vertices.len() == 4 => {
                let bounds = mesh.calc_bounds();
                let first = mesh.vertices[0];
                let mut uv = Rect::from_min_max(first.uv, mesh.vertices[3].uv);
                if let Some(body) = self.previews.as_ref().and_then(|previews| previews.get(&point(bounds.center())))
                    && (bounds.width() - NODE_W).abs() < 0.5
                {
                    const PREVIEW_PADDING: f32 = 5.0 * GRAPH_UNIT;
                    const PREVIEW_RADIUS: u8 = 3;
                    let square = bounds.shrink(PREVIEW_PADDING);
                    let image = square.intersect(*body);
                    uv.min.y = egui::remap(image.top(), square.y_range(), uv.y_range());
                    clipped.shape = Shape::Rect(RectShape::filled(image, PREVIEW_RADIUS, first.color).with_texture(mesh.texture_id, uv));
                } else if let Some(card) = self.cards.get(&point(bounds.min))
                    && card.max.distance(bounds.max) < 0.5
                {
                    clipped.shape = Shape::Rect(RectShape::filled(bounds, CARD_CORNERS, first.color).with_texture(mesh.texture_id, uv));
                }
                return;
            }
            Shape::Circle(circle) => {
                let key = point(circle.center);
                let socket = self.ports.get(&key);
                if (circle.radius - radius).abs() < 0.01 {
                    // Craft adds a thin stroke after filling the handle. Cards and Dot
                    // centres already paint their own rim. A Dot has no controls pass,
                    // so keep its native connector and put its only rim inside the disk.
                    let ground = rgba_color(colors.ground());
                    if socket == Some(&NodeShape::Dot) {
                        if circle.stroke.is_empty() {
                            circle.radius *= 0.75;
                        } else {
                            circle.stroke = egui::Stroke::new(radius * 0.25, ground);
                            circle.radius -= circle.stroke.width * 0.5;
                        }
                    } else {
                        // A second disk under an antialiased rim leaves a thin fringe
                        // even after removing its stroke. Keep just the intended rim.
                        let body = self.dots.contains(&key);
                        let selected = body && circle.fill == rgba_color(colors.hover_outline());
                        if (body || socket.is_some()) && circle.fill != ground && !selected {
                            clipped.shape = Shape::Noop;
                            return;
                        }
                    }
                }
                circle.center
            }
            // Follow the exact curve the graph hit-tests. Leave focused, hovered and loose
            // wires with their interactive look, and keep at least one device pixel at any zoom
            Shape::Path(path) if graphite && !path.closed && path.fill.a() == 0 => {
                const IDLE_WIDTH: f32 = 1.75 * GRAPH_UNIT;
                const SELECTED_WIDTH: f32 = 2.2 * GRAPH_UNIT;
                const UNDERLAY_WIDTH: f32 = 4.8 * GRAPH_UNIT;
                let (Some(start), Some(end)) = (path.points.first(), path.points.last()) else { return };
                if !self.ports.contains_key(&point(*start)) && !self.ports.contains_key(&point(*end)) {
                    return;
                }

                let width = if path.stroke.color == ColorMode::Solid(rgba_color(colors.wire_selected)) {
                    SELECTED_WIDTH
                } else if path.stroke.color == ColorMode::Solid(rgba_color(colors.wire)) {
                    IDLE_WIDTH
                } else {
                    return;
                };
                path.stroke.width = width.max(feather);
                let underlay = Shape::line(path.points.clone(), Stroke::new(UNDERLAY_WIDTH, rgba_color(colors.ground())));
                let line = std::mem::replace(&mut clipped.shape, Shape::Noop);
                clipped.shape = Shape::Vec(vec![underlay, line]);
                return;
            }
            // A two-type input has a second, half-disc fill with diametrically opposite ends.
            Shape::Path(path) if path.fill.a() > 0 => {
                let (Some(start), Some(end)) = (path.points.first(), path.points.last()) else { return };
                start.lerp(*end, 0.5)
            }
            _ => return,
        };
        let bounds = clipped.shape.visual_bounding_rect().expand(feather);
        if !clipped.clip_rect.contains_rect(bounds) && self.ports.contains_key(&point(center)) {
            clipped.clip_rect = clipped.clip_rect.union(bounds).intersect(clip);
        }
    }
}

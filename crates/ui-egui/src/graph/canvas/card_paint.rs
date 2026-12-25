//! Finish the graph's visible rows in their original paint order. Craft clips to its own small
//! handles and rounds the header separately from the image. Only the registered cards and
//! ports get adjusted. Their geometry, hit parts, wires and selection stay with the graph.

use super::super::node_colors::NodeColors;
use super::super::node_kind::{CARD_CORNERS, HEADER_HEIGHT};
use craft_ui::graph::{NodeKind, NodeShape};
use craft_ui::runtime::env::Env;
use craft_ui::style::{StyleCx, rgba_color};
use egui::{Pos2, Rect, Shape, Ui, epaint::RectShape};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct CardPaint {
    cards: HashMap<[i64; 2], Rect>,
    ports: HashMap<[i64; 2], NodeShape>,
    dots: HashSet<[i64; 2]>,
}

fn point(at: Pos2) -> [i64; 2] {
    [at.x.round() as i64, at.y.round() as i64]
}

impl CardPaint {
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

    pub(crate) fn finish(self, ui: &Ui, canvas: Rect, radius: f32) {
        if self.cards.is_empty() && self.ports.is_empty() {
            return;
        }
        let ctx = ui.ctx();
        let env = Env::of(ui);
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
        let center = match &mut clipped.shape {
            Shape::Rect(fill) => {
                if let Some(card) = self.cards.get(&point(fill.rect.min))
                    && (card.width() - fill.rect.width()).abs() < 0.5
                {
                    if (card.height() - fill.rect.height()).abs() < 0.5 {
                        fill.corner_radius = CARD_CORNERS;
                    } else if (fill.rect.height() - HEADER_HEIGHT).abs() < 0.5 {
                        fill.corner_radius = egui::CornerRadius { sw: 0, se: 0, ..CARD_CORNERS };
                    }
                }
                return;
            }
            // A preview is a textured quad. Keep the original crop, tint and disabled opacity.
            Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() && mesh.vertices.len() == 4 => {
                let bounds = mesh.calc_bounds();
                if let Some(card) = self.cards.get(&point(bounds.min))
                    && card.max.distance(bounds.max) < 0.5
                {
                    let first = mesh.vertices[0];
                    let uv = Rect::from_min_max(first.uv, mesh.vertices[3].uv);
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

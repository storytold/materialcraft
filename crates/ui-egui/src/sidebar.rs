//! Shared styling for the Explorer and Library trees.

use std::hash::Hash;

use craft_behavior::ItemSource;
use craft_ui::contract::{CollectionResponse, ShowCollection as _};
use craft_ui::list::{HueTarget, LabelLeast, List, ListRow, RowEvent};
use craft_ui::runtime::env::Env;
use craft_ui::style::{DataColor, StyleCx, rgba_color};
use egui::{Color32, Rect, Shape, Stroke, Ui, vec2};

const ROW_INSET: egui::Vec2 = vec2(6.0, 2.0);
const ROW_RADIUS: u8 = 5;
const DISCLOSURE_STROKE: f32 = 1.6;

/// Keep the shared list's row layout, hit targets, rename editor and focus rings.
/// Its tree rows are square, so inset just the painted fill, after the list has resolved selection.
pub(crate) fn tree<K: Clone + Eq + Hash + Send + Sync + 'static>(
    ui: &mut Ui,
    list: List<'_, K>,
    rows: &dyn ItemSource<K>,
    row: impl Fn(&K) -> ListRow<'static>,
) -> CollectionResponse<K, RowEvent> {
    let env = Env::of(ui);
    if !crate::appearance::is_graphite(&env) {
        return list.show_items(ui, rows, &mut |key, _| row(key));
    }

    let layer = ui.layer_id();
    let start = ui.ctx().graphics(|layers| layers.get(layer).map_or(0, |list| list.next_idx().0));
    let colors = &env.tokens.color;
    let muted = DataColor::new(rgba_color(colors.text.muted));
    let control = StyleCx::of_env(ui.ctx(), &env).control();
    let rtl = env.view().direction().is_rtl();
    let mut selected = None;
    let mut disclosures = Vec::new();
    let out = list.show_items(ui, rows, &mut |key, cx| {
        // On narrow splits, elide the name before it runs behind the scrollbar
        let item = row(key).label_least(LabelLeast::Short).hue(muted, HueTarget::Icon);
        if rows.has_children(cx.at) {
            let offset = control.pad_x + (cx.depth as f32 + 0.5) * control.icon;
            let x = if rtl { cx.rect.right() - offset } else { cx.rect.left() + offset };
            let center = egui::pos2(x, cx.rect.center().y);
            let ink = if cx.row.selected { colors.text.on_selected } else { colors.accent.fill };
            disclosures.push((Rect::from_center_size(center, egui::Vec2::splat(control.icon)), rgba_color(ink)));
        }
        if cx.row.selected {
            // The list paints its row in logical coordinates, even when a split falls between pixels
            selected = Some(cx.rect);
            item.strong(true)
        } else {
            item
        }
    });

    ui.ctx().graphics_mut(|layers| {
        let Some(shapes) = layers.get_mut(layer) else { return };
        for i in start..shapes.next_idx().0 {
            shapes.mutate_shape(egui::layers::ShapeIdx(i), |clipped| {
                tree_shape(&mut clipped.shape, selected, &disclosures);
            });
        }
    });
    out
}

fn tree_shape(shape: &mut Shape, selected: Option<Rect>, disclosures: &[(Rect, Color32)]) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                tree_shape(shape, selected, disclosures);
            }
        }
        Shape::Rect(fill) if Some(fill.rect) == selected && fill.stroke.is_empty() && fill.fill != Color32::TRANSPARENT => {
            let inset = fill.rect.shrink2(ROW_INSET);
            if inset.is_positive() {
                fill.rect = inset;
                fill.corner_radius = ROW_RADIUS.into();
            }
        }
        // Preserve the disclosure's animation and direction when drawing its chevron
        // A feathered triangle carries an inner and outer vertex for each corner
        Shape::Mesh(mesh) if mesh.texture_id == egui::TextureId::default() && matches!(mesh.vertices.len(), 3 | 6) => {
            let bounds = mesh.calc_bounds();
            let Some((_, ink)) = disclosures.iter().find(|(slot, _)| slot.contains_rect(bounds)) else { return };
            let corners = mesh.vertices.chunks_exact(mesh.vertices.len() / 3).map(|pair| pair[0].pos.lerp(pair[pair.len() - 1].pos, 0.5));
            *shape = Shape::line(corners.collect(), Stroke::new(DISCLOSURE_STROKE, *ink));
        }
        _ => {}
    }
}

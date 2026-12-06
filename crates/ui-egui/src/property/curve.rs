use crate::theme::Tokens;
use egui::{Pos2, Sense, Stroke, Ui, pos2, vec2};
use materialcraft_engine::core::Curve;

/// A tone curve editor: drag points, double-click to add one, right-click a point to remove it. Returns the new curve when it changed
pub fn curve_editor(ui: &mut Ui, id: &str, curve: &Curve) -> Option<Curve> {
    let tokens = Tokens::get(ui.ctx());
    let width = ui.available_width().min(240.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, width * 0.75), Sense::click_and_drag());
    crate::widgets::name(&response, egui::Role::Canvas, "Curve editor");
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, tokens.field);
    for i in 1..4 {
        let t = i as f32 / 4.0;
        painter.line_segment(
            [pos2(rect.left() + rect.width() * t, rect.top()), pos2(rect.left() + rect.width() * t, rect.bottom())],
            Stroke::new(1.0, tokens.separator),
        );
        painter.line_segment(
            [pos2(rect.left(), rect.top() + rect.height() * t), pos2(rect.right(), rect.top() + rect.height() * t)],
            Stroke::new(1.0, tokens.separator),
        );
    }
    let to_screen = |x: f32, y: f32| pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
    let from_screen = |s: Pos2| (((s.x - rect.left()) / rect.width()).clamp(0.0, 1.0), ((rect.bottom() - s.y) / rect.height()).clamp(0.0, 1.0));
    let curve_points: Vec<Pos2> = (0..=64).map(|i| i as f32 / 64.0).map(|x| to_screen(x, curve.eval(x).clamp(0.0, 1.0))).collect();
    painter.add(egui::Shape::line(curve_points, Stroke::new(2.0, tokens.accent)));
    let drag_id = ui.make_persistent_id(id).with("drag");
    let mut dragging: Option<usize> = ui.data(|d| d.get_temp(drag_id));
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let point_near = |pointer_position: Pos2| {
        curve
            .points
            .iter()
            .enumerate()
            .map(|(i, point)| (i, to_screen(point.x, point.y).distance(pointer_position)))
            .filter(|(_, d)| *d < 10.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    let nearest = pointer.and_then(point_near);
    let press_origin = ui.input(|i| i.pointer.press_origin());
    // Capture the point on the press, not when egui reports the drag after its threshold: by then
    // the pointer may have moved more than the 10-point grab radius and `nearest` is `None`, so
    // the drag would start with no point (#204). Use the press origin, not the frame's latest
    // pointer position, in case the press and a movement arrived in the same frame.
    if response.hovered() && ui.input(|input| input.pointer.primary_pressed()) {
        dragging = press_origin.or(pointer).and_then(point_near);
    }
    for (i, point) in curve.points.iter().enumerate() {
        let hot = Some(i) == nearest || Some(i) == dragging;
        painter.circle(
            to_screen(point.x, point.y),
            if hot { 5.0 } else { 4.0 },
            tokens.panel,
            Stroke::new(1.5, if hot { tokens.text_strong } else { tokens.text }),
        );
    }
    let mut edited_curve: Option<Curve> = None;
    if response.drag_started() && dragging.is_none() {
        // The press sample can be lost when egui replays a frame (a discarded layout pass). Recover
        // from the press origin (the total drag start), not the previous frame's position.
        dragging = press_origin.or(pointer).and_then(point_near);
    }
    if response.dragged()
        && let (Some(i), Some(pointer_position)) = (dragging, pointer)
    {
        let (x, y) = from_screen(pointer_position);
        let mut updated_curve = curve.clone();
        let last = updated_curve.points.len().saturating_sub(1);
        if let Some(point) = updated_curve.points.get_mut(i) {
            // End points keep their x
            if i != 0 && i != last {
                point.x = x;
            }
            point.y = y;
        }
        updated_curve.points.sort_by(|a, b| a.x.total_cmp(&b.x));
        edited_curve = Some(updated_curve);
    }
    if response.drag_stopped() || ui.input(|input| input.pointer.any_released()) {
        dragging = None;
    }
    ui.data_mut(|d| d.insert_temp(drag_id, dragging));
    if response.double_clicked()
        && let Some(pointer_position) = pointer
    {
        let (x, _) = from_screen(pointer_position);
        let mut updated_curve = curve.clone();
        updated_curve.points.push(materialcraft_engine::core::CurvePoint::new(x, curve.eval(x)));
        updated_curve.points.sort_by(|a, b| a.x.total_cmp(&b.x));
        edited_curve = Some(updated_curve);
    }
    if response.secondary_clicked()
        && let Some(i) = nearest
        && i != 0
        && i + 1 != curve.points.len()
    {
        let mut updated_curve = curve.clone();
        updated_curve.points.remove(i);
        edited_curve = Some(updated_curve);
    }
    edited_curve
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use materialcraft_engine::core::CurvePoint;

    struct State {
        curve: Curve,
        edited: Option<Curve>,
    }

    fn harness() -> Harness<'static, State> {
        let curve = Curve { points: vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(0.5, 0.5), CurvePoint::new(1.0, 1.0)] };
        Harness::builder().with_size(egui::vec2(320.0, 300.0)).allow_missing_glyphs().build_ui_state(
            |ui, state: &mut State| {
                if let Some(edited) = curve_editor(ui, "curve-test", &state.curve) {
                    state.edited = Some(edited);
                }
            },
            State { curve, edited: None },
        )
    }

    fn pointer(h: &mut Harness<'static, State>, pos: Pos2, pressed: bool) {
        h.event(egui::Event::PointerMoved(pos));
        h.run_steps(2);
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }

    /// #204: a press on a curve point starts the drag there. egui reports the drag only after its
    /// threshold, by which time the pointer has left the 10-point grab radius; the point must not
    /// be forgotten in between.
    #[test]
    fn dragging_a_curve_point_past_the_threshold_moves_it() {
        let mut h = harness();
        h.run_steps(2);
        let rect = h.get_by_label("Curve editor").rect();
        let point = pos2(rect.left() + rect.width() * 0.5, rect.bottom() - rect.height() * 0.5);
        pointer(&mut h, point, true);
        pointer(&mut h, point + egui::vec2(0.0, -20.0), false);
        let edited = h.state().edited.as_ref().expect("the drag edits the curve");
        assert!(edited.points[1].y > 0.55, "the middle point moved up: {:?}", edited.points);
    }

    /// A plain click on a point selects nothing and changes nothing.
    #[test]
    fn clicking_a_curve_point_without_dragging_leaves_it_alone() {
        let mut h = harness();
        h.run_steps(2);
        let rect = h.get_by_label("Curve editor").rect();
        let point = pos2(rect.left() + rect.width() * 0.5, rect.bottom() - rect.height() * 0.5);
        pointer(&mut h, point, true);
        pointer(&mut h, point, false);
        assert!(h.state().edited.is_none(), "a click does not edit the curve");
    }
}

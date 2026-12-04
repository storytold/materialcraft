use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, vec2};
use materialcraft_engine::new_session;

use super::frames::Frames;

fn scroll(frames: &mut Frames, unit: MouseWheelUnit, source: MouseWheelSource, modifiers: Modifiers) -> crate::state::GraphCamera {
    let center = frames.app.graph.view.center();
    frames.run(vec![Event::PointerMoved(center)], Modifiers::NONE);
    let before = frames.app.ui.graph_camera;
    let delta = if unit == MouseWheelUnit::Point { vec2(30.0, -40.0) } else { vec2(0.0, -1.0) };
    frames.run(vec![Event::MouseWheel { unit, delta, phase: TouchPhase::Move, source, modifiers }], modifiers);
    for _ in 0..10 {
        frames.run(Vec::new(), modifiers);
    }
    before
}

#[test]
fn a_two_finger_scroll_moves_the_view_without_zooming() {
    for source in [MouseWheelSource::Trackpad, MouseWheelSource::Unknown] {
        let mut frames = Frames::new(new_session());
        let before = scroll(&mut frames, MouseWheelUnit::Point, source, Modifiers::NONE);
        let after = frames.app.ui.graph_camera;
        assert_eq!(after.zoom, before.zoom, "{source:?} zoomed");
        assert!(after.pan[0] < before.pan[0] && after.pan[1] > before.pan[1], "{source:?}: the content follows the fingers, {before:?} -> {after:?}");
    }
}

#[test]
fn the_mouse_wheel_and_a_scroll_with_ctrl_still_zoom() {
    for (unit, source, modifiers) in [
        (MouseWheelUnit::Line, MouseWheelSource::Wheel, Modifiers::NONE),
        (MouseWheelUnit::Line, MouseWheelSource::Unknown, Modifiers::NONE),
        (MouseWheelUnit::Point, MouseWheelSource::Trackpad, Modifiers::COMMAND),
    ] {
        let mut frames = Frames::new(new_session());
        let before = scroll(&mut frames, unit, source, modifiers);
        assert_ne!(frames.app.ui.graph_camera.zoom, before.zoom, "{unit:?} {source:?} {modifiers:?} did not zoom");
    }
}

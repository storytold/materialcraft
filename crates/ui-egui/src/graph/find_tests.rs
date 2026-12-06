use egui::{Event, Key, Modifiers};
use materialcraft_engine::{core::NodeId, new_session};
use serde_json::json;

use super::frames::Frames;

fn key(frames: &mut Frames, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        frames.run(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }], modifiers);
    }
}

/// Ctrl+F, typing and Enter take the user to a node of another graph, selected and on screen
#[test]
fn find_by_keyboard_reveals_a_node_in_another_graph() {
    let mut frames = Frames::new(new_session());
    frames.app.run("file.new", json!({"template": "empty", "name": "Elsewhere"}));
    let graph = frames.app.session.graph;
    let needle =
        NodeId(frames.app.run("graph.node.add", json!({"def": "levels", "at": [4000, 3000]})).and_then(|added| added["id"].as_u64()).unwrap_or_default());
    frames.app.run("graph.node.rename", json!({"id": needle.0, "label": "Needle"}));
    // Framing the whole graph would leave the needle off centre
    frames.app.run("graph.node.add", json!({"def": "levels", "at": [-4000, -3000]}));
    frames.app.run("graph.open", json!({"graph": 0}));
    assert_ne!(frames.app.session.graph, graph);
    frames.run(Vec::new(), Modifiers::NONE);

    key(&mut frames, Key::F, Modifiers::COMMAND);
    assert!(frames.app.find.is_some(), "Ctrl+F opens Find in graphs");
    frames.run(vec![Event::Text("needle".into())], Modifiers::NONE);
    key(&mut frames, Key::Enter, Modifiers::NONE);
    frames.run(Vec::new(), Modifiers::NONE);

    assert!(frames.app.find.is_none(), "picking a match closes the window");
    assert_eq!(frames.app.session.graph, graph);
    assert_eq!(frames.app.session.selection, vec![needle]);
    let (center, view) = (frames.center(needle), frames.app.graph.view);
    assert!((center - view.center()).length() < view.width() * 0.05, "the view is centred on the revealed node: {center:?} in {view:?}");
}

/// Escape closes the window without leaving the open graph
#[test]
fn escape_closes_find_in_graphs() {
    let mut frames = Frames::new(new_session());
    let graph = frames.app.session.graph;
    key(&mut frames, Key::F, Modifiers::COMMAND);
    assert!(frames.app.find.is_some());
    key(&mut frames, Key::Escape, Modifiers::NONE);
    assert!(frames.app.find.is_none());
    assert_eq!(frames.app.session.graph, graph);
}

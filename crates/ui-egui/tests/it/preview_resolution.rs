//! Node cards distinguish editing previews from configured graph resolution.
use egui::{Event, vec2};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use materialcraft_engine::core::{Graph, NodeId, OutputFormat, SizeMode, Value};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::json;

fn harness(preview: u32) -> (Harness<'static, MaterialCraftApp>, NodeId) {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
    app.ui.prefs.preview_size = preview;
    app.ui.graph_camera.zoom = 1.0;
    let id = NodeId(app.run("graph.node.add", json!({"def":"uniform"})).unwrap()["id"].as_u64().unwrap());
    app.apply_prefs();
    app.session.cook();
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            MaterialCraftApp::install_headless_runtime(ctx, None).expect("runtime");
        })
        .build_ui_state(
            |ui, app: &mut MaterialCraftApp| {
                app.step(&ui.ctx().clone());
                app.draw(ui);
            },
            app,
        );
    h.run_steps(10);
    (h, id)
}

/// The node card's footer caption, which the node publishes as its accessible description.
fn footer(h: &Harness<'static, MaterialCraftApp>) -> String {
    let node = h.get(By::new().role(egui::accesskit::Role::GraphicsObject).label("Uniform color"));
    node.accesskit_node().description().map(|text| text.to_string()).unwrap_or_default()
}

#[test]
fn node_resolution_explains_the_preview_cap() {
    let (mut h, id) = harness(512);
    h.state_mut().run("graph.node.base", json!({"id": id.0, "sizeMode": "absolute", "size": [11, 10]})).unwrap();
    h.state_mut().session.cook();
    h.run_steps(10);
    let img = h.state().session.cooked.image(id, 0).unwrap();
    assert_eq!((img.width(), img.height()), (512, 256));
    let graph = h.state().session.graph().unwrap();
    let parent_size = graph.size_px();
    let bit_count = h.state().session.graph().unwrap().format.bits();
    let limit = h.state().session.preview_size.expect("the preference caps previews");
    let rect = h.state().graph.rects.iter().find(|(node, _)| *node == id).unwrap().1;
    let footer = footer(&h);
    assert!(footer.contains(&img.width().to_string()) && footer.contains(&img.height().to_string()));
    // The footer marks the preview; the tooltip carries the format
    assert!(footer.contains("Preview"), "{footer}");
    h.event(Event::PointerMoved(rect.center()));
    h.run_steps(90);
    let tree = format!("{:?}", h.kittest_state().root());
    assert!(tree.contains("Output size: 2048 x 1024"), "{tree}");
    assert!(tree.contains("Preview size: 512 x 256"), "{tree}");
    assert!(tree.contains(&limit.to_string()), "{tree}");
    assert!(tree.contains(&parent_size[0].to_string()) && tree.contains(&parent_size[1].to_string()), "{tree}");
    assert!(tree.contains(&bit_count.to_string()), "{tree}");

    let full = h.state().session.cook_full(0);
    let img = full.image(id, 0).unwrap();
    assert_eq!((img.width(), img.height()), (2048, 1024));
}

#[test]
fn preview_details_use_the_displayed_instance_output() {
    let (mut h, _) = harness(512);
    let session = &mut h.state_mut().session;
    let mut child = Graph::new("Child");
    for (name, size, format) in [("output", [6, 5], OutputFormat::F32), ("small", [2, 3], OutputFormat::U8)] {
        let source = child.add_node("uniform", [0.0; 2]);
        let base = &mut child.node_mut(source).unwrap().base;
        base.size_mode = SizeMode::Absolute;
        base.size = size;
        base.format = format;
        let output = child.add_node("output", [150.0, 0.0]);
        child.node_mut(output).unwrap().params.insert("identifier".into(), Value::Text(name.into()));
        child.connect(source, "output", output, "input").unwrap();
    }
    session.pkg.graphs.push(child);
    let parent = session.graph_mut().unwrap();
    let id = parent.add_node("graph_instance", [150.0, 0.0]);
    let instance = parent.node_mut(id).unwrap();
    instance.params.insert("graph".into(), Value::Text("Child".into()));
    instance.base.format = OutputFormat::U8;
    session.cook();
    h.run_steps(10);

    let result = &h.state().session.cooked.nodes[&id];
    let output = result.output_base(0).unwrap();
    assert_eq!(output.size, [64, 32]);
    assert_eq!(output.format, OutputFormat::F32);
    let other_output = result.output_base(1).unwrap();
    assert_eq!(other_output.size, [4, 8]);
    assert_eq!(other_output.format, OutputFormat::U8);
    assert_ne!(h.state().session.graph().unwrap().size_px(), output.size);
    let rect = h.state().graph.rects.iter().find(|(node, _)| *node == id).unwrap().1;
    h.event(Event::PointerMoved(rect.center()));
    h.run_steps(90);
    let tree = format!("{:?}", h.kittest_state().root());
    assert!(tree.contains("Output size: 64 x 32"), "{tree}");
    assert!(tree.contains("32Fbpc"), "{tree}");
}

#[test]
fn full_size_mode_retains_the_resolution_and_format() {
    let (mut h, id) = harness(0);
    let img = h.state().session.cooked.image(id, 0).unwrap();
    assert_eq!((img.width(), img.height()), (1024, 1024));
    let capped = format!("{}x{} Preview", img.width(), img.height());
    let footer = footer(&h);
    assert!(footer.contains(&img.width().to_string()) && footer.contains(&img.height().to_string()), "{footer}");
    assert!(footer.contains(h.state().session.graph().unwrap().format.bits()), "{footer}");
    let rect = h.state().graph.rects.iter().find(|(node, _)| *node == id).unwrap().1;
    h.event(Event::PointerMoved(rect.center()));
    h.run_steps(90);
    // Neither the card nor its tooltip calls the full-size image a preview (the status bar names the setting)
    assert!(!footer.contains("Preview") && !format!("{:?}", h.kittest_state().root()).contains(&capped));
}

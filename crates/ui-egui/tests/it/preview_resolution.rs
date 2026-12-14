//! Node cards report the size and format of the actual cooked image.
use egui::vec2;
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use materialcraft_engine::core::{Graph, NodeId, OutputFormat, SizeMode, Value};
use materialcraft_ui_egui::{MaterialCraftApp, UiState};
use serde_json::json;

fn harness(size: [u32; 2], ui: UiState) -> (Harness<'static, MaterialCraftApp>, NodeId) {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), ui);
    app.run("graph.size", json!({"width": size[0], "height": size[1]})).unwrap();
    app.ui.graph_camera.zoom = 1.0;
    app.ui.library_category = "Graph items".into();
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
fn an_old_preview_preference_cannot_override_the_authored_parent() {
    let ui: UiState = serde_json::from_value(json!({"prefs": {"previewSize": 64}})).unwrap();
    let (h, id) = harness([1024, 512], ui);
    let img = h.state().session.cooked.image(id, 0).unwrap();
    assert_eq!([img.width(), img.height()], [1024, 512]);
    let full = h.state().session.cook_full(0);
    let exported = full.image(id, 0).unwrap();
    assert_eq!([img.width(), img.height()], [exported.width(), exported.height()]);
    let footer = footer(&h);
    assert!(footer.contains("1024x512") && footer.contains(h.state().session.graph().unwrap().format.bits()), "{footer}");
    assert!(!footer.contains("Preview"), "{footer}");
}

#[test]
fn a_graph_instance_describes_the_first_visible_output_on_its_node_card() {
    let (mut h, _) = harness([1024, 512], UiState::default());
    let mut child = Graph::new("Child");
    let mut add_output = |name: &str, size, format| {
        let source = child.add_node("uniform", [0.0; 2]);
        let base = &mut child.node_mut(source).unwrap().base;
        base.size_mode = SizeMode::Absolute;
        base.size = size;
        base.format = format;

        let output = child.add_node("output", [150.0, 0.0]);
        child.node_mut(output).unwrap().params.insert("identifier".into(), Value::Text(name.into()));
        child.connect(source, "output", output, "input").unwrap();
        output
    };
    let first_output = add_output("output", [6, 5], OutputFormat::F32);
    add_output("small", [2, 3], OutputFormat::U8);

    let session = &mut h.state_mut().session;
    session.pkg.graphs.push(child);
    let parent = session.graph_mut().unwrap();
    let id = parent.add_node("graph_instance", [150.0, 0.0]);
    let instance = parent.node_mut(id).unwrap();
    instance.params.insert("graph".into(), Value::Text("Child".into()));
    instance.base.format = OutputFormat::U8;

    for (visible_if, preview_slot) in [("true", 0), ("false", 1)] {
        h.state_mut().run("graph.node.port_settings", json!({"graph":"Child","id":first_output,"visibleIf":visible_if})).unwrap();
        h.state_mut().session.cook();
        h.run();

        // Hiding a port must leave both images in their original cook slots
        let result = &h.state().session.cooked.nodes[&id];
        let outputs = [0, 1].map(|slot| {
            let base = result.output_base(slot).unwrap();
            assert_eq!(result.outputs[slot].image_info().unwrap().0, base.size);
            base
        });
        assert_eq!((outputs[0].size, outputs[0].format), ([64, 32], OutputFormat::F32));
        assert_eq!((outputs[1].size, outputs[1].format), ([4, 8], OutputFormat::U8));
        let parent = h.state().session.graph().unwrap();
        assert_ne!(parent.size_px(), outputs[0].size);
        assert_ne!(parent.format, outputs[0].format);

        let node = h.get(By::new().role(egui::accesskit::Role::GraphicsObject).label("Child"));
        let description = node.accesskit_node().description().expect("the node exposes its footer without hover");
        let [width, height] = outputs[preview_slot].size;
        let dimensions = format!("{width}x{height}");
        let depth = format!("C{}", outputs[preview_slot].format.bits());
        assert!(description.split_whitespace().any(|field| field == dimensions), "{description}");
        assert!(description.split_whitespace().any(|field| field == depth), "{description}");
    }
}

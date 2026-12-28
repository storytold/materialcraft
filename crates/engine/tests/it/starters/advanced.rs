//! Exercise the exposed controls and actual cooked results of the larger starter graphs.
use super::reopened;
use materialcraft_engine::{
    Session,
    core::{NodeId, Value},
    execute, new_session,
};
use serde_json::json;

fn project(template: &str) -> Session {
    let mut session = new_session();
    execute(&mut session, "file.new", &json!({"template":template,"size":64,"newPackage":true})).unwrap();
    reopened(&session.pkg)
}

fn port(session: &Session, name: &str) -> NodeId {
    let target = Value::Text(name.into());
    session.graph().unwrap().nodes.iter().find(|node| node.is_graph_port() && node.params.get("identifier") == Some(&target)).unwrap().id
}

fn pixels(session: &mut Session, name: &str) -> Vec<f32> {
    let id = port(session, name);
    session.cook().image(id, 0).unwrap().data().to_vec()
}

#[test]
fn strip_controls_change_relief_and_paint_without_changing_the_silhouette() {
    for (template, control, setting) in [("tube", "profile", 1), ("strap", "stitchPosition", 12)] {
        let mut session = reopened(&super::fixture::package(template, 6));
        let height = pixels(&mut session, "height");
        let paint = pixels(&mut session, "baseColor");
        let silhouette = pixels(&mut session, "opacity");

        execute(&mut session, "graph.exposed.set", &json!({"id":control,"value":setting})).unwrap();

        assert_ne!(height, pixels(&mut session, "height"), "{template}");
        assert_ne!(paint, pixels(&mut session, "baseColor"), "{template}");
        assert_eq!(silhouette, pixels(&mut session, "opacity"), "{template}");
    }
}

#[test]
fn measurement_switches_affect_independent_outputs() {
    for template in ["measured_metal", "measured_gloss"] {
        let mut session = project(template);
        let rotation = pixels(&mut session, "anisotropyAngle");
        let tint = pixels(&mut session, "specularEdgeColor");

        execute(&mut session, "graph.exposed.set", &json!({"id":"directional","value":false})).unwrap();
        let neutral = pixels(&mut session, "anisotropyAngle");
        assert_ne!(rotation, neutral);
        assert_eq!(tint, pixels(&mut session, "specularEdgeColor"));

        execute(&mut session, "graph.exposed.set", &json!({"id":"edgeTint","value":false})).unwrap();
        assert_ne!(tint, pixels(&mut session, "specularEdgeColor"));
        assert_eq!(neutral, pixels(&mut session, "anisotropyAngle"));
    }
}

#[test]
fn measured_material_keeps_typed_model_outputs_alongside_textures() {
    let mut session = project("measured");
    let diffuse = pixels(&mut session, "diffuse");
    let extra = port(&session, "secondaryLobe");
    let variant = port(&session, "selected_coatModel");
    assert_eq!(session.cook().value(extra, 0), Some(&Value::Bool(false)));

    execute(&mut session, "graph.exposed.set", &json!({"id":"coating","value":true})).unwrap();
    execute(&mut session, "graph.exposed.set", &json!({"id":"coatModel","value":2})).unwrap();

    let cooked = session.cook();
    assert_eq!(cooked.value(extra, 0), Some(&Value::Bool(true)));
    assert_eq!(cooked.value(variant, 0), Some(&Value::Int(2)));
    assert_eq!(diffuse, pixels(&mut session, "diffuse"));
}

#[test]
fn lighting_preserves_radiance_and_the_loop_emits_distinct_terraces() {
    let environment = pixels(&mut project("panorama"), "environment");
    assert!(environment.iter().all(|channel| channel.is_finite()));
    assert!(environment.iter().any(|channel| *channel > 1.0));

    let mut terraces = pixels(&mut project("loop"), "height");
    let sample_count = terraces.len();
    terraces.sort_by(f32::total_cmp);
    terraces.dedup();
    assert!(terraces.len() > 2 && terraces.len() < sample_count / 2);
}

#[test]
fn raising_scan_depth_increases_gloss_and_decreases_roughness() {
    for (template, finish) in [("scan_metal", "roughness"), ("scan_gloss", "glossiness")] {
        let mut session = project(template);
        let depth = port(&session, "in_height");
        let initial = pixels(&mut session, finish);

        execute(&mut session, "graph.node.param", &json!({"id":depth,"param":"default","value":[0.8,0.8,0.8,1.0]})).unwrap();
        let corrected = pixels(&mut session, finish);

        assert_ne!(initial, corrected);
        assert_eq!(corrected[0] > initial[0], finish == "glossiness");
    }
}

//! Old MaterialCraft projects for import and editing regressions only.
use materialcraft_engine::{core::Package, execute, formats::project, samples};
use serde_json::json;
use std::{fs, path::Path};

pub(super) const RETIRED: &[&str] =
    &["timber", "metal", "masonry", "polymer", "tile", "terrain", "leather", "quilt", "weave", "hardware", "fabric", "tube", "strap"];

pub(super) fn package(id: &str, log2: u32) -> Package {
    let file = format!("{id}.mcraft");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/starters/projects");
    let read = project::read(&fs::read(folder.join(&file)).unwrap(), &file).unwrap();
    assert!(read.warnings.is_empty(), "{id}: {:?}", read.warnings);
    let mut pkg = read.pkg;
    assert_eq!(pkg.graphs.len(), 1);
    assert_eq!(pkg.graphs[0].name, id);
    pkg.graphs[0].size = [log2; 2];
    pkg
}

#[test]
fn retired_identifiers_do_not_shadow_user_templates() {
    for id in ["metal", "filter_channels"] {
        let mut graph = samples::template("filter_gray", id, 5).unwrap();
        graph.template.enabled = true;
        let mut package = Package::new("Workshop");
        package.graphs.push(graph);
        let mut s = super::reopened(&package);

        let entries = execute(&mut s, "graph.templates", &json!({})).unwrap();
        let entries = entries.as_array().unwrap();
        assert!(entries.iter().all(|entry| entry["id"] != id));

        let before = s.pkg.graphs.clone();
        assert!(execute(&mut s, "file.new", &json!({"template":id})).is_err());
        assert_eq!(s.pkg.graphs, before);

        let local = entries.iter().find(|e| e["source"].is_object()).unwrap();
        execute(&mut s, "file.new", &json!({"template":local["id"]})).unwrap();
        assert_ne!(s.graph().unwrap().name, id);
        assert_eq!(s.pkg.graphs[0].nodes, s.graph().unwrap().nodes);
        assert_eq!(s.pkg.graphs[0].primary_input, s.graph().unwrap().primary_input);
    }
}

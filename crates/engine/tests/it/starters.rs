//! Exercise the same catalog and project writer available to headless clients.

mod advanced;
mod fixture;
mod interface;

use materialcraft_engine::{
    Session,
    core::{Graph, Package, UsageBinding, Value},
    execute, file_cmds,
    formats::{material, project},
    new_session,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn reopened(package: &Package) -> Session {
    let bytes = project::ProjectFiles::build(package, project::SBS_ENTRY, true).unwrap().zip().unwrap();
    Session::new(project::read(&bytes, "starter.mcraft").unwrap().pkg)
}

#[test]
fn starter_instances_link_shared_graphs_in_projects_and_travel_with_published_materials() {
    let offline = || Session::with_library(Package::new("Blank"), Default::default());
    let mut source = offline();
    for template in ["loop", "layered"] {
        execute(&mut source, "file.new", &json!({"template":template,"name":template,"size":32})).unwrap();
    }
    execute(&mut source, "edit.undo", &json!({})).unwrap();
    assert_eq!(source.pkg.graphs.len(), 1);
    execute(&mut source, "edit.redo", &json!({})).unwrap();
    assert_eq!(source.pkg.graphs.len(), 2);
    let files = project::ProjectFiles::build(&source.pkg, "surface.mcraft", true).unwrap();
    assert!(files.sidecars.is_empty());
    assert!(files.files.keys().all(|name| name == &files.entry));
    let mut archive = offline();
    file_cmds::open_bytes_scoped(&mut archive, &files.zip().unwrap(), "surface.mcraft", &|_| None).unwrap();
    assert!(archive.load_warnings.is_empty(), "{:?}", archive.load_warnings);

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("surface.sbs");
    execute(&mut source, "file.save", &json!({"path":path})).unwrap();
    let xml = std::fs::read_to_string(&path).unwrap();
    assert!(!xml.contains("mcraft://") && !xml.contains("starter://"));
    assert!(source.pkg.graphs[0].instances().next().is_some());
    for instance in source.pkg.graphs.iter().flat_map(Graph::instances) {
        assert!(instance.package.starts_with("sbs://") && xml.contains(&instance.package), "Missing saved helper {}", instance.package);
        assert!(archive.pkg.dependencies[&instance.package].graph_by_name(&instance.graph).is_some());
    }
    assert!(!directory.path().join("resources/packages").exists());
    let mut plain = offline();
    execute(&mut plain, "file.open", &json!({"path":path})).unwrap();
    assert!(plain.load_warnings.is_empty(), "{:?}", plain.load_warnings);
    assert_eq!(plain.pkg.graphs.len(), source.pkg.graphs.len());

    let pixels = |session: &mut Session, graph: usize| {
        execute(session, "graph.open", &json!({"graph":graph})).unwrap();
        let output = session.graph().unwrap().nodes.iter().find(|node| node.def == "output").unwrap().id;
        let cook = session.cook();
        for result in cook.nodes.values() {
            assert!(result.error.is_none(), "{:?}", result.error);
        }
        cook.image(output, 0).unwrap().data().to_vec()
    };
    for index in 0..source.pkg.graphs.len() {
        let expected = pixels(&mut source, index);
        assert_eq!(pixels(&mut archive, index), expected);
        assert_eq!(pixels(&mut plain, index), expected);
        let bytes = materialcraft_engine::material_cmds::material_bytes(&plain, index).unwrap();
        let (material, entry) = material::read_material(&bytes).unwrap();
        assert!(material.graphs.iter().flat_map(Graph::instances).all(|instance| instance.package.is_empty()));
        let mut published = Session::with_library(material, Default::default());
        assert_eq!(pixels(&mut published, entry), expected);
    }
}

#[test]
fn creation_uses_the_editable_starter_projects() {
    use materialcraft_engine::samples::STARTERS;
    use std::{fs, path::Path};

    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sbs/starters");
    let files = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|file| file.ends_with(".mcraft"))
        .collect::<BTreeSet<_>>();
    let mut used = BTreeSet::new();
    for card in STARTERS.iter().filter(|card| card.id != "empty") {
        let file = format!("{}.mcraft", card.id);
        let bytes = fs::read(folder.join(&file)).unwrap();
        let files = project::unpack(&bytes).unwrap();
        assert!(files.files.keys().all(|name| name == &files.entry), "{file} contains private helpers");
        let mut opened = Session::with_library(Package::new("Blank"), Default::default());
        file_cmds::open_bytes_scoped(&mut opened, &bytes, &format!("starter://{file}"), &|_| None).unwrap();
        assert!(opened.load_warnings.is_empty(), "{file}: {:?}", opened.load_warnings);
        assert!(opened.pkg.resources.is_empty());
        let [source] = opened.pkg.graphs.as_slice() else { panic!("Unexpected graph count in {file}") };
        assert_eq!(source.name, card.id);
        assert_eq!(source.attributes.label, card.label);
        assert_eq!(source.attributes.description, card.description);
        assert_eq!(source.attributes.category, card.category);
        assert_eq!(source.attributes.graph_type, card.graph_type);
        assert_eq!(source.material_model, card.material_model);

        let mut session = new_session();
        execute(&mut session, "file.new", &json!({"template":card.id, "name":"First", "newPackage":true, "size":128})).unwrap();
        let mut expected = source.clone();
        expected.attributes.label.clear();
        expected.name = "First".into();
        assert_eq!(session.graph().unwrap(), &expected, "{file}");
        session.graph_mut().unwrap().nodes.clear();
        execute(&mut session, "file.new", &json!({"template":card.id,"name":"Second","size":32,"height":64})).unwrap();
        expected.name = "Second".into();
        expected.size = [5, 6];
        assert_eq!(session.graph().unwrap(), &expected, "{file}");
        assert!(session.pkg.graphs[0].nodes.is_empty());
        assert!(used.insert(file));
    }
    assert_eq!(files, used);
}

type PortSettings<'a> = (&'a str, Option<&'a Value>, bool, Vec<UsageBinding>);

fn ports(graph: &Graph) -> BTreeMap<(&str, &str), PortSettings<'_>> {
    graph
        .nodes
        .iter()
        .filter(|node| node.is_graph_port())
        .map(|node| {
            let identifier = match node.params.get("identifier") {
                Some(Value::Text(name)) => name.as_str(),
                _ => panic!("missing port identifier in {}", graph.name),
            };
            let settings = (node.label.as_str(), node.params.get("group"), graph.primary_input == Some(node.id), node.usage_bindings());
            ((node.def.as_str(), identifier), settings)
        })
        .collect()
}

type Socket<'a> = (usize, &'a str, &'a str);

fn wires(graph: &Graph) -> Vec<(Socket<'_>, Socket<'_>)> {
    // File UIDs change on save. Ordinals distinguish two nodes of the same
    // type, so swapping their output channels cannot pass this comparison.
    let index = |id| graph.nodes.iter().position(|node| node.id == id).unwrap();
    let mut rows = graph
        .connections
        .iter()
        .map(|wire| {
            let from = graph.node(wire.from).unwrap();
            let to = graph.node(wire.to).unwrap();
            ((index(wire.from), from.def.as_str(), wire.from_port.as_str()), (index(wire.to), to.def.as_str(), wire.to_port.as_str()))
        })
        .collect::<Vec<_>>();
    rows.sort();
    rows
}

#[test]
fn catalog_projects_reopen_with_their_interfaces_and_executable_bodies() {
    let mut session = new_session();
    let mut catalog = execute(&mut session, "graph.templates", &json!({})).unwrap();
    let choices = catalog.as_array_mut().unwrap();
    assert!(choices.iter().all(|entry| entry["kind"] == "material" && !matches!(entry["id"].as_str(), Some("pbr" | "atomics"))));
    // Standalone functions and blank packages have their own creation commands.
    choices.extend([json!({"id":"function","kind":"function"}), json!({"id":"package","kind":"package"})]);
    let mut ids = BTreeSet::new();
    for entry in choices {
        let id = entry["id"].as_str().unwrap();
        assert!(ids.insert(id), "duplicate starter {id}");
        let mut session = new_session();
        execute(&mut session, "file.new", &json!({"template":id,"kind":entry["kind"],"size":32,"newPackage":true})).unwrap();
        compare_reopened(session, id, entry["kind"] == "package");
    }
    assert!(ids.contains("function") && ids.contains("package") && ids.contains("empty"));
}

fn compare_reopened(mut session: Session, id: &str, blank_package: bool) {
    let mut loaded = reopened(&session.pkg);
    if blank_package {
        assert!(session.pkg.graphs.is_empty() && loaded.pkg.graphs.is_empty());
        return;
    }
    let graph = session.graph().unwrap();
    let restored = loaded.graph().unwrap();
    assert_eq!(graph.kind(), restored.kind(), "{id}");
    assert_eq!(graph.attributes.graph_type, restored.attributes.graph_type, "{id}");
    assert_eq!(ports(graph), ports(restored), "{id}");
    let inputs = |g: &Graph| g.exposed.iter().map(|p| (p.id.clone(), p.group.clone())).collect::<BTreeSet<_>>();
    assert_eq!(inputs(graph), inputs(restored), "{id}");
    assert_eq!(inputs(graph).len(), graph.exposed.len(), "{id}");
    assert_eq!(wires(graph), wires(restored), "{id}");
    if graph.function.is_some() {
        assert!(restored.function.as_ref().unwrap().output.is_none());
        return;
    }
    if graph.connections.is_empty() {
        assert!(material::write_material(&loaded.pkg, 0).is_err(), "{id} has no connected outputs");
    }

    for s in [&mut session, &mut loaded] {
        for (node, result) in &s.cook().nodes {
            assert!(result.error.is_none(), "{id} node {node:?}: {:?}", result.error);
        }
    }
}

#[test]
fn retired_starters_reopen_as_existing_projects_only() {
    let mut session = new_session();
    let catalog = execute(&mut session, "graph.templates", &json!({})).unwrap();
    let mut failures = Vec::new();
    for &id in fixture::RETIRED {
        assert!(catalog.as_array().unwrap().iter().all(|entry| entry["id"] != id));
        assert!(execute(&mut session, "file.new", &json!({"template":id})).is_err());
        let source = Session::new(fixture::package(id, 5));
        compare_sbs(&source, id, &mut failures);
        compare_reopened(source, id, false);
    }
    assert!(failures.is_empty(), "Saved project differences {failures:?}");
}

#[test]
fn a_blank_package_can_accept_a_graph_without_changing_an_identically_named_package() {
    let mut s = new_session();
    let mut ids = Vec::new();
    for _ in 0..2 {
        execute(&mut s, "file.newPackage", &json!({"name":"Same","empty":true})).unwrap();
        assert!(s.has_package() && s.graph().is_err());
        ids.push(s.document_id);
    }
    let (other, document) = (ids[0], ids[1]);
    execute(&mut s, "file.new", &json!({"document":other,"template":"empty"})).unwrap();
    assert!(s.graph().unwrap().nodes.is_empty());
    assert_eq!(s.document_id, other);
    assert!(s.package(document).unwrap().graphs.is_empty());
    assert!(execute(&mut s, "file.new", &json!({"document":document,"template":"package"})).is_err());
    assert_eq!(s.document_id, other);
}

#[test]
fn panorama_defaults_to_wide_and_honors_explicit_height() {
    let mut session = new_session();
    execute(&mut session, "file.new", &json!({"template":"panorama","size":128})).unwrap();
    let [width, height] = session.graph().unwrap().size;
    assert_eq!(1 << width, 2 << height);
    execute(&mut session, "file.new", &json!({"template":"panorama","size":128,"height":256})).unwrap();
    let [width, height] = session.graph().unwrap().size;
    assert!(height > width);
}

#[test]
fn changing_the_lattice_controls_repositions_the_stamps_after_reopening() {
    let mut source = new_session();
    execute(&mut source, "file.new", &json!({"template":"lattice","size":64,"newPackage":true})).unwrap();
    let mut session = reopened(&source.pkg);
    let id = session.graph().unwrap().nodes.iter().find(|node| node.def == "output").unwrap().id;
    let mut samples = session.cook().image(id, 0).unwrap().data().to_vec();
    for (input, value) in [("x_amount", 5), ("y_amount", 3)] {
        execute(&mut session, "graph.exposed.set", &json!({"id":input,"value":value})).unwrap();
        let next = session.cook().image(id, 0).unwrap().data().to_vec();
        assert_ne!(samples, next, "{input}");
        samples = next;
    }
}

#[test]
fn metal_controls_still_drive_their_respective_outputs_after_reopening() {
    let mut session = reopened(&fixture::package("metal", 5));
    let channels = |session: &mut Session| {
        session.cook();
        let maps = session.material_maps().into_iter().collect::<BTreeMap<_, _>>();
        (maps["baseColor"].mean(), maps["roughness"].mean())
    };
    let (base, roughness) = channels(&mut session);

    execute(&mut session, "graph.exposed.set", &json!({"id":"tint","value":[0.3,0.7,0.6]})).unwrap();
    let (tinted, unchanged) = channels(&mut session);
    assert_ne!(base, tinted);
    assert_eq!(roughness, unchanged);

    execute(&mut session, "graph.exposed.set", &json!({"id":"roughness","value":0.9})).unwrap();
    let (same, rougher) = channels(&mut session);
    assert_eq!(tinted, same);
    assert!(rougher[0] > roughness[0]);

    execute(&mut session, "graph.exposed.set", &json!({"id":"coverage","value":0.0})).unwrap();
    assert_ne!(channels(&mut session).0, tinted);
}

#[test]
fn changing_preview_model_preserves_type_topology_and_manual_shader() {
    let mut s = new_session();
    let initial = s.graph().unwrap().clone();
    let default = s.view3d.shader;
    let info = execute(&mut s, "graph.properties", &json!({})).unwrap();
    let choices = info["materialModels"].as_array().unwrap();
    assert!(choices.iter().any(|model| model["id"] == "lambert" && !model["channels"].as_array().unwrap().is_empty()));

    execute(&mut s, "graph.attributes", &json!({"materialModel":"lambert"})).unwrap();
    assert_eq!(s.rendered_view3d().shader.id(), "lambert");
    assert_eq!(s.graph().unwrap().attributes.graph_type, initial.attributes.graph_type);
    assert_eq!(s.graph().unwrap().nodes, initial.nodes);
    execute(&mut s, "edit.undo", &json!({})).unwrap();
    assert_eq!(s.rendered_view3d().shader, default);
    execute(&mut s, "edit.redo", &json!({})).unwrap();
    execute(&mut s, "view.3d", &json!({"shader":"blinn"})).unwrap();
    execute(&mut s, "graph.attributes", &json!({"type":"filter","materialModel":"unlit"})).unwrap();
    assert_eq!(s.rendered_view3d().shader.id(), "blinn");
    execute(&mut s, "view.3d", &json!({"followGraphModel":true})).unwrap();
    assert_eq!(s.rendered_view3d().shader.id(), "unlit");
    assert!(execute(&mut s, "graph.attributes", &json!({"materialModel":"future"})).is_err());
    s.graph_mut().unwrap().material_model = "future".into();
    let mut restored = reopened(&s.pkg);
    let info = execute(&mut restored, "graph.properties", &json!({})).unwrap();
    assert_eq!(info["materialModel"], "future");
    assert!(!info["identityWarnings"].as_array().unwrap().is_empty());
    assert_eq!(restored.rendered_view3d().shader, restored.view3d.shader);
}

// Original drawing for the resource reference tests. No external files.
fn badge() -> materialcraft_engine::core::Resource {
    use materialcraft_engine::core::{Resource, ResourceBytes};
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><path d="M4 0 L8 8 L0 8 Z"/></svg>"#;
    Resource::new("badge", "triangle.svg", ResourceBytes::new(svg.to_vec()))
}

#[test]
fn graph_icons_follow_renames_and_survive_portable_publication() {
    let mut s = new_session();
    execute(&mut s, "file.new", &json!({"template":"standard","newPackage":true})).unwrap();
    s.pkg.resources.push(badge());
    s.pkg.resources.push(materialcraft_engine::core::Resource::new("broken", "empty.png", Default::default()));
    for name in ["missing", "broken"] {
        assert!(execute(&mut s, "graph.attributes", &json!({"icon":name, "label":"Bad"})).is_err());
        assert!(s.graph().unwrap().attributes.label.is_empty());
    }
    execute(&mut s, "graph.attributes", &json!({"icon":"badge", "materialModel":"lambert", "hideInLibrary":true})).unwrap();
    execute(&mut s, "resource.attributes", &json!({"resource":"badge","identifier":"newBadge","hideInLibrary":false})).unwrap();
    assert_eq!(s.graph().unwrap().icon, "newBadge");

    let bytes = material::write_material(&s.pkg, 0).unwrap();
    let (published, at) = material::read_material(&bytes).unwrap();
    let graph = &published.graphs[at];
    let icon = published.resource(&graph.icon).unwrap();

    assert_eq!(graph.material_model, "lambert");
    assert!(graph.attributes.hide_in_library);
    assert!(!icon.attributes.hide_in_library);
    assert_eq!(icon.bytes, badge().bytes);
    s.pkg.resources.clear();
    assert!(material::write_material(&s.pkg, 0).is_err());
}

#[test]
fn local_template_copies_all_work_and_its_dependencies_as_one_edit() {
    let mut s = new_session();
    s.pkg.resources.push(badge());
    let helper = materialcraft_engine::samples::template("standard", "Helper", 5).unwrap();
    s.pkg.graphs.push(helper);
    let root = s.graph_mut().unwrap();
    root.size = [6, 5];
    let instance = root.add_node("graph_instance", [0.0; 2]);
    root.node_mut(instance).unwrap().params.insert("graph".into(), Value::Text("Helper".into()));
    root.add_node("blur", [100.0; 2]);
    execute(
        &mut s,
        "graph.attributes",
        &json!({
            "materialModel":"lambert","icon":"badge","category":"Library category",
            "template":{"enabled":true,"category":"Projects","description":"A\nB"}
        }),
    )
    .unwrap();
    let mut source = reopened(&s.pkg);
    let info = execute(&mut source, "graph.templates", &json!({})).unwrap();
    let choice = info.as_array().unwrap().iter().find(|choice| choice["source"].is_object()).unwrap();
    assert_eq!(choice["category"], "Projects");
    assert_eq!(choice["description"], "A\nB");
    let id = &choice["id"];
    let before = source.pkg.clone();
    execute(&mut source, "file.new", &json!({"template":id,"name":"Helper"})).unwrap();
    let copied = source.graph().unwrap();
    assert_eq!(copied.nodes.len(), before.graphs[0].nodes.len());
    assert_ne!(copied.name, "Helper");
    assert!(!copied.template.enabled);
    assert_eq!(copied.size, before.graphs[0].size);
    assert_eq!(copied.attributes.category, "Library category");
    assert_eq!(copied.material_model, "lambert");
    assert_ne!(copied.icon, before.graphs[0].icon);
    let reference = copied
        .instances()
        .next()
        .map(|instance| instance.graph.as_str())
        .or_else(|| {
            let n = copied.nodes.iter().find(|n| n.def == "graph_instance")?;
            if let Some(Value::Text(name)) = n.params.get("graph") { Some(name.as_str()) } else { None }
        })
        .unwrap();
    let (index, _) = source.pkg.graph_by_name(reference).unwrap();
    assert!(index >= before.graphs.len());
    assert_eq!(source.pkg.resource(&copied.icon).unwrap().bytes, badge().bytes);
    execute(&mut source, "edit.undo", &json!({})).unwrap();
    assert_eq!(source.pkg.graphs, before.graphs);
    assert_eq!(source.pkg.resources, before.resources);
    execute(&mut source, "edit.redo", &json!({})).unwrap();
    let origin = source.document_id;
    execute(&mut source, "file.new", &json!({"template":id,"newPackage":true})).unwrap();
    execute(&mut source, "package.close", &json!({"document":origin,"discard":true})).unwrap();
    assert!(execute(&mut source, "file.new", &json!({"template":id})).is_err());
    let copy = reopened(&source.pkg);
    assert_eq!(copy.pkg.graphs.len(), before.graphs.len());
    assert_eq!(copy.pkg.resources.len(), before.resources.len());
    assert!(copy.pkg.graphs.iter().all(|graph| !graph.template.enabled));
}

#[test]
fn function_templates_keep_the_body_without_material_controls() {
    let mut s = new_session();
    execute(&mut s, "file.new", &json!({"kind":"function","newPackage":true})).unwrap();
    assert!(execute(&mut s, "graph.attributes", &json!({"materialModel":"unlit"})).is_err());
    s.graph_mut().unwrap().function = Some(materialcraft_engine::core::FunctionGraph::constant(Value::Float(0.25)));
    execute(&mut s, "graph.attributes", &json!({"template":{"enabled":true}})).unwrap();
    let mut s = reopened(&s.pkg);
    let info = execute(&mut s, "graph.templates", &json!({})).unwrap();
    let entry = info.as_array().unwrap().iter().find(|entry| entry["kind"] == "function").unwrap();
    execute(&mut s, "file.new", &json!({"template":entry["id"]})).unwrap();
    assert_eq!(s.pkg.graphs[0].function, s.graph().unwrap().function);
    assert_ne!(s.pkg.graphs[0].name, s.graph().unwrap().name);
    assert!(!s.graph().unwrap().template.enabled);
}

/// Capture the real persisted interface, including implicit declared defaults.
#[test]
fn native_sbs_catalog_round_trip() {
    let mut source = new_session();
    let catalog = execute(&mut source, "graph.templates", &json!({})).unwrap();
    let mut failures = Vec::new();
    for entry in catalog.as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        let mut session = new_session();
        execute(&mut session, "file.new", &json!({"template":id,"newPackage":true,"size":128})).unwrap();
        compare_sbs(&session, id, &mut failures);
    }
    assert!(failures.is_empty(), "Native starter differences {failures:?}");
}

fn compare_sbs(session: &Session, id: &str, failures: &mut Vec<String>) {
    use materialcraft_engine::formats::sbs;
    let bytes = sbs::write_sbs(&session.pkg).unwrap();
    let read = sbs::read_sbs(&bytes, "starter.sbs", &|_| None).unwrap();
    let graph = session.graph().unwrap();
    let restored = read.pkg.graph(0).unwrap();
    let xml = interface::without_extensions(std::str::from_utf8(&bytes).unwrap());
    interface::check_declarations(graph, &xml);
    let plain = sbs::read_sbs(xml.as_bytes(), "standard.sbs", &|_| None).unwrap();
    let standard = plain.pkg.graph(0).unwrap();
    let counts = |g: &Graph| {
        let mut types = BTreeMap::new();
        for node in &g.nodes {
            *types.entry(node.def.clone()).or_insert(0usize) += 1;
        }
        types
    };
    let inputs = |g: &Graph| g.exposed.iter().map(|p| (p.id.clone(), (p.group.clone(), p.default.clone(), p.visible_if.clone()))).collect::<BTreeMap<_, _>>();
    let images = |g: &Graph| {
        g.nodes
            .iter()
            .filter(|n| matches!(n.def.as_str(), "input_color" | "input_grayscale" | "input_value"))
            .map(|node| {
                let key = match node.params.get("identifier") {
                    Some(Value::Text(name)) => name.clone(),
                    _ => panic!("unnamed input {id}"),
                };
                (key, node.params.get("default").cloned())
            })
            .collect::<BTreeMap<_, _>>()
    };
    let summary = |g: &Graph| (g.nodes.len(), g.connections.len(), g.nodes.iter().filter(|n| n.def == "output").count(), images(g).len(), g.exposed.len());
    let actual = interface::describe(standard);
    let original = interface::describe(graph);
    if actual != original {
        failures.push(format!("{id} interface without extensions changed from {original} to {actual}"));
    }
    for (condition, label) in [
        (original == interface::describe(restored), "ordered port or parameter settings"),
        (counts(graph) == counts(standard) && wires(graph) == wires(standard), "standard SBS topology without extensions"),
        (session.pkg.graphs.len() == read.pkg.graphs.len(), "graph count"),
        (summary(graph) == summary(restored), "interface counts"),
        (graph.material_model == restored.material_model && graph.attributes.graph_type == restored.attributes.graph_type, "model or type"),
        (graph.size == restored.size && graph.format == restored.format && graph.tiling == restored.tiling, "graph defaults"),
        (counts(graph) == counts(restored), "node types"),
        (wires(graph) == wires(restored), "wire endpoints"),
        (ports(graph) == ports(restored), "port identifiers, labels, groups, primary input or usage bindings"),
        (images(graph) == images(restored), "image input defaults"),
        (inputs(graph) == inputs(restored), "typed input defaults"),
    ] {
        if !condition {
            failures.push(format!("{id} {label}"));
        }
    }
}

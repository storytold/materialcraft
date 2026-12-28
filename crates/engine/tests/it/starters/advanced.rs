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

fn port(session: &Session, definition: &str, name: &str) -> NodeId {
    let target = Value::Text(name.into());
    let graph = session.graph().unwrap();
    graph
        .nodes
        .iter()
        .find(|node| node.def == definition && node.params.get("identifier") == Some(&target))
        .unwrap_or_else(|| panic!("Missing {definition} {name} in {}", graph.name))
        .id
}

fn pixels(session: &mut Session, name: &str) -> Vec<f32> {
    let id = port(session, "output", name);
    session.cook().image(id, 0).unwrap().data().to_vec()
}

#[test]
fn starter_components_keep_all_maps_values_and_visibility_when_published_offline() {
    use materialcraft_engine::{eval::identifier, formats::material, graph_visibility::GraphVisibility, material_cmds};

    let outputs = |session: &mut Session| {
        let graph = session.graph().unwrap();
        assert!(graph.instances().next().is_some());
        let visibility = GraphVisibility::new(graph);
        let ports: Vec<_> = graph
            .nodes
            .iter()
            .filter(|node| node.def == "output")
            .map(|node| (node.id, identifier(node), node.usage_bindings(), visibility.port_visible(node)))
            .collect();
        assert!(!ports.is_empty());
        let cook = session.cook();
        for result in cook.nodes.values() {
            assert!(result.error.is_none(), "{:?}", result.error);
        }
        ports
            .into_iter()
            .map(|(id, name, roles, visible)| {
                let output = &cook.nodes[&id].outputs[0];
                let image = output.as_image().map(|image| image.data().to_vec());
                let value = output.as_value().cloned();
                assert!(image.is_some() || value.is_some(), "Missing {name}");
                (name, roles, visible, output.image_info(), image, value)
            })
            .collect::<Vec<_>>()
    };
    for template in [
        "layered",
        "layered_direction",
        "layered_coat",
        "layered_scatter",
        "layered_fibers",
        "layered_full",
        "panorama",
        "convolution",
        "loop",
        "measured_metal",
        "measured_gloss",
        "scan_metal",
        "scan_gloss",
    ] {
        let mut fresh = new_session();
        execute(&mut fresh, "file.new", &json!({"template":template,"size":32,"newPackage":true})).unwrap();
        let expected = outputs(&mut fresh);
        let mut saved = reopened(&fresh.pkg);
        assert!(outputs(&mut saved) == expected, "{template} changed on reopening");
        let bytes = material_cmds::material_bytes(&saved, 0).unwrap();
        let (package, entry) = material::read_material(&bytes).unwrap();
        let mut published = Session::with_library(package, Default::default());
        execute(&mut published, "graph.open", &json!({"graph":entry})).unwrap();
        assert!(outputs(&mut published) == expected, "{template} changed on publication");
        if template == "loop" {
            let profile = published.graph().unwrap().nodes.iter().find(|node| node.instance.is_some()).unwrap().id;
            execute(&mut published, "graph.node.param", &json!({"id":profile,"param":"falloff","value":4.0})).unwrap();
            assert!(outputs(&mut published) != expected, "The profile must still drive the published loop");
        }
    }
}

#[test]
fn layered_material_exports_keep_compatible_aliases_for_the_same_channel() {
    use materialcraft_engine::material_bake;

    let mut session = project("layered");
    let request = json!({"profile":"materialx", "outputs":["base_metalness", "specular_roughness"]});
    let export = |session: &Session| material_bake::export(session, &request, material_bake::read_input).unwrap();

    let (files, report) = export(&session);
    let document = files.iter().find(|file| file.file == "material.mtlx").unwrap();
    let xml = std::str::from_utf8(&document.bytes).unwrap();
    for (name, usage) in [("base_metalness", "metallic"), ("specular_roughness", "roughness")] {
        let map = report["maps"].as_array().unwrap().iter().find(|map| map["identifier"] == name).unwrap();
        assert_eq!(map["usage"], usage);
        assert!(xml.contains(map["file"].as_str().unwrap()));
    }

    let id = port(&session, "output", "base_metalness");
    for (primary, mask, space) in [("any", "R", "raw"), ("custom", "G", "raw"), ("custom", "R", "srgb")] {
        let usages = json!([{"name":primary,"components":"R","colorSpace":"raw"},{"name":"metallic","components":mask,"colorSpace":space}]);
        execute(&mut session, "graph.node.output_settings", &json!({"id":id, "usages":usages})).unwrap();

        let (_, report) = export(&session);
        assert_eq!(report["unmapped"], json!(["base_metalness"]));
    }
}

#[test]
fn a_specific_filter_instance_routes_basecolor_in_both_directions_after_reopening() {
    let mut session = project("filter_surface");
    let source = session.graph().unwrap().name.clone();
    let document = session.document_id;
    let input = port(&session, "input_color", "basecolor");
    let output = port(&session, "output", "basecolor");
    execute(&mut session, "graph.connect", &json!({"from":input, "to":output})).unwrap();

    execute(&mut session, "file.new", &json!({"name":"Caller", "template":"empty", "size":32})).unwrap();
    let color = execute(&mut session, "graph.node.add", &json!({"def":"uniform"})).unwrap();
    let instance = execute(
        &mut session,
        "graph.instance.add",
        &json!({"document":document, "graph":source, "connectFrom":{"node":color["id"], "port":"output", "instancePort":"basecolor"}}),
    )
    .unwrap();
    execute(
        &mut session,
        "graph.node.add",
        &json!({"def":"output", "params":{"identifier":"result"}, "connectFrom":{"node":instance["id"], "port":"basecolor"}}),
    )
    .unwrap();

    let mut session = reopened(&session.pkg);
    execute(&mut session, "graph.open", &json!({"graph":"Caller"})).unwrap();
    let color = session.graph().unwrap().nodes.iter().find(|node| node.def == "uniform").unwrap().id;
    let before = pixels(&mut session, "result");
    execute(&mut session, "graph.node.param", &json!({"id":color, "param":"color", "value":[0.25,0.5,0.75,1.0]})).unwrap();

    assert_ne!(before, pixels(&mut session, "result"));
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
    for (template, reflection) in [("measured_metal", "specularlevel"), ("measured_gloss", "fresnel")] {
        let mut session = project(template);
        execute(&mut session, "graph.exposed.set", &json!({"id":"models_specular_is_anisotropic","value":true})).unwrap();
        execute(&mut session, "graph.exposed.set", &json!({"id":"models_specular_has_fresnel","value":true})).unwrap();
        for (name, level) in [("anisorotation", 0.375), ("fresnel", 0.8)] {
            let id = port(&session, "input_grayscale", name);
            execute(&mut session, "graph.node.param", &json!({"id":id,"param":"default","value":[level,level,level,1.0]})).unwrap();
        }

        let rotation = pixels(&mut session, "anisotropyangle");
        let strength = pixels(&mut session, reflection);

        execute(&mut session, "graph.exposed.set", &json!({"id":"models_specular_is_anisotropic","value":false})).unwrap();
        let neutral = pixels(&mut session, "anisotropyangle");
        assert_ne!(rotation, neutral);
        assert_eq!(strength, pixels(&mut session, reflection));

        execute(&mut session, "graph.exposed.set", &json!({"id":"models_specular_has_fresnel","value":false})).unwrap();
        assert_ne!(strength, pixels(&mut session, reflection));
        assert_eq!(neutral, pixels(&mut session, "anisotropyangle"));
    }
}

#[test]
fn measured_material_keeps_typed_model_outputs_alongside_textures() {
    let coating = "characteristics_has_clear_coat";
    let transmission = "extensions_clear_coat_models_transmission_qualified_variant";
    let mut session = project("measured");
    let diffuse = pixels(&mut session, "diffusecolor");
    let enabled = port(&session, "output", coating);
    let variant = port(&session, "output", transmission);
    let size = port(&session, "output", "physical_size");
    assert_eq!(session.cook().value(enabled, 0), Some(&Value::Bool(false)));
    assert_eq!(session.cook().value(size, 0), Some(&Value::Float3([1.0, 1.0, 0.0])));

    execute(&mut session, "graph.exposed.set", &json!({"id":coating,"value":true})).unwrap();
    execute(&mut session, "graph.exposed.set", &json!({"id":transmission,"value":2})).unwrap();
    execute(&mut session, "graph.context", &json!({"physicalSize":[20,10,0.5]})).unwrap();

    let cooked = session.cook();
    assert_eq!(cooked.value(enabled, 0), Some(&Value::Bool(true)));
    assert_eq!(cooked.value(variant, 0), Some(&Value::Int(2)));
    assert_eq!(cooked.value(size, 0), Some(&Value::Float3([20.0, 10.0, 0.5])));
    assert_eq!(diffuse, pixels(&mut session, "diffusecolor"));
}

#[test]
fn measured_maps_preserve_hdr_and_signed_values_after_reopening() {
    let mut session = project("measured");
    let ior = port(&session, "input_grayscale", "clearcoatior");
    assert_eq!(session.cook().image(ior, 0).unwrap().get_gray(0, 0, false), 1.2);
    assert_eq!(pixels(&mut session, "clearcoatior")[0], 1.2);
    for output in ["diffusenormal", "clearcoatnormal"] {
        assert_eq!(&pixels(&mut session, output)[..4], &[0.0, 0.0, 1.0, 1.0], "{output}");
    }

    let normal = port(&session, "input_color", "normal");
    let rotation = port(&session, "input_grayscale", "anisorotation");
    execute(&mut session, "graph.node.param", &json!({"id":normal,"param":"default","value":[-0.6,0.0,0.8,1.0]})).unwrap();
    execute(&mut session, "graph.node.param", &json!({"id":rotation,"param":"default","value":-1.25})).unwrap();

    let mut restored = reopened(&session.pkg);
    // Allow rounding through the two editable Levels conversions
    let tolerance = 8.0 * f32::EPSILON;
    assert!((pixels(&mut restored, "diffusenormal")[0] + 0.6).abs() < tolerance);
    assert!((pixels(&mut restored, "anisorotation")[0] + 1.25).abs() < tolerance);
    assert_eq!(&pixels(&mut restored, "clearcoatnormal")[..4], &[0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn lighting_preserves_radiance_and_the_loop_emits_distinct_terraces() {
    let environment = pixels(&mut project("panorama"), "output");
    assert!(environment.iter().all(|channel| channel.is_finite()));
    assert!(environment.iter().any(|channel| *channel > 1.0));

    let mut terraces = pixels(&mut project("loop"), "output");
    let sample_count = terraces.len();
    terraces.sort_by(f32::total_cmp);
    terraces.dedup();
    assert!(terraces.len() > 2 && terraces.len() < sample_count / 2);
}

#[test]
fn standard_preview_uses_connected_layers_without_overriding_shader_choices() {
    use materialcraft_engine::geom::view::Shader;

    for (template, layers) in [
        ("directional", &["anisotropyLevel", "anisotropyAngle"][..]),
        ("sheen", &["sheenOpacity", "sheenColor", "sheenRoughness"]),
        ("full", &["coatOpacity", "sheenOpacity", "anisotropyLevel", "scattering"]),
        ("interchange", &["coatOpacity", "coatRoughness"]),
    ] {
        let mut session = project(template);
        let declared = session.graph().unwrap().material_model.clone();
        let original = session.view3d.clone();
        session.cook();
        let automatic = session.rendered_view3d();
        let info = execute(&mut session, "session.inspect", &json!({})).unwrap();
        assert_eq!(info["effectiveShader"], automatic.shader.id());
        for &layer in layers {
            let binding = info["material3d"]["channels"].as_array().unwrap().iter().find(|binding| binding["channel"] == layer).unwrap();
            assert!(binding["size"].is_array(), "{template} {layer}");
            assert_eq!(binding["enabledSlots"], json!([0]), "{template} {layer}");
        }
        if matches!(template, "full" | "interchange") {
            assert!(automatic.material.contains_key("specularIor"), "{template}");
        }
        assert_eq!(session.view3d, original);
        execute(&mut session, "view.3d", &json!({"shader":declared})).unwrap();
        assert_eq!(session.rendered_view3d().shader.id(), declared);
        assert_ne!(session.rendered_view3d().shader, automatic.shader);
        execute(&mut session, "view.3d", &json!({"followGraphModel":true})).unwrap();
        assert_eq!(session.rendered_view3d().shader, automatic.shader);
        assert_eq!(session.graph().unwrap().material_model, declared);
        execute(&mut session, "graph.attributes", &json!({"materialModel":"lambert"})).unwrap();
        assert_eq!(session.rendered_view3d().shader, Shader::Lambert);
    }

    for template in ["standard", "coat", "scatter", "scan_metal"] {
        let session = project(template);
        assert_eq!(session.rendered_view3d().shader.id(), session.graph().unwrap().material_model, "{template}");
    }
    let mut session = project("directional");
    let weight = port(&session, "output", "anisotropylevel");
    assert!(session.graph_mut().unwrap().disconnect(weight, "input"));
    assert_eq!(session.rendered_view3d().shader.id(), session.graph().unwrap().material_model);
}

#[test]
fn graph_scattering_is_enabled_by_default_and_respects_the_renderer_switch() {
    for template in ["scatter", "full", "layered_scatter"] {
        let mut session = project(template);
        session.cook();
        let enabled = |session: &mut Session| {
            let inspect = execute(session, "session.inspect", &json!({})).unwrap();
            let channels = inspect["material3d"]["channels"].as_array().unwrap();
            channels.iter().find(|channel| channel["channel"] == "scattering").unwrap()["enabledSlots"] == json!([0])
        };
        assert!(enabled(&mut session), "{template}");
        execute(&mut session, "view.3d", &json!({"sss":false})).unwrap();
        assert!(!enabled(&mut session), "{template}");
        execute(&mut session, "view.3d", &json!({"sss":true})).unwrap();
        assert!(enabled(&mut session), "{template}");
        execute(&mut session, "view.3d", &json!({"channels":{"scatter":false}})).unwrap();
        assert!(!enabled(&mut session), "{template}");
        execute(&mut session, "view.3d", &json!({"channels":{"scatter":true},"material":{"scatter":false}})).unwrap();
        assert!(!enabled(&mut session), "{template}");
        execute(&mut session, "view.3d", &json!({"material":{"scatter":null}})).unwrap();
        assert!(enabled(&mut session), "{template}");
    }
}

#[test]
fn scattering_and_opacity_values_follow_the_saved_graph_until_manually_overridden() {
    use materialcraft_engine::{core::FunctionGraph, geom::view::MaterialValue};

    let change = |session: &mut Session, output: &str, value: Value| {
        let endpoint = port(session, "output", output);
        let owner = session.graph().unwrap().input_of(endpoint, "input").unwrap().from;
        let function = Value::Function(Box::new(FunctionGraph::constant(value)));
        session.graph_mut().unwrap().node_mut(owner).unwrap().params.insert("function".into(), function);
    };
    let mut surface = project("scatter");
    surface.cook();
    let initial = surface.rendered_view3d();
    assert_eq!(initial.material["scatter"], MaterialValue::Toggle(true));
    assert_eq!(initial.material["scatteringRedShift"], MaterialValue::Number(0.4));
    change(&mut surface, "output", Value::Bool(false));
    change(&mut surface, "output_1", Value::Float(0.75));
    let mut surface = reopened(&surface.pkg);
    surface.cook();
    assert!(!surface.rendered_view3d().scattering_enabled(None));
    execute(&mut surface, "view.3d", &json!({"material":{"scatter":true,"scatteringRedShift":0.0}})).unwrap();
    let manual = surface.rendered_view3d();
    assert!(manual.scattering_enabled(None));
    assert_eq!(manual.material["scatteringRedShift"], MaterialValue::Number(0.0));
    let inspect = execute(&mut surface, "session.inspect", &json!({})).unwrap();
    assert_eq!(inspect["material3d"]["graphValues"]["scatter"], false);
    assert_eq!(inspect["material3d"]["graphValues"]["scatteringRedShift"], 0.75);
    assert_eq!(inspect["view3d"]["material"]["scatter"], true);
    execute(&mut surface, "view.3d", &json!({"sss":false})).unwrap();
    assert!(!surface.rendered_view3d().scattering_enabled(None));
    execute(&mut surface, "view.3d", &json!({"sss":true,"material":{"scatter":null,"scatteringRedShift":null}})).unwrap();
    assert!(!surface.rendered_view3d().scattering_enabled(None));
    assert_eq!(surface.rendered_view3d().material["scatteringRedShift"], MaterialValue::Number(0.75));

    let mut usd = project("interchange");
    usd.cook();
    assert_eq!(usd.rendered_view3d().material["opacityThreshold"], MaterialValue::Number(0.0));
    change(&mut usd, "opacityThreshold", Value::Float(0.625));
    let mut usd = reopened(&usd.pkg);
    usd.cook();
    for shader in ["metallicRoughness", "openPbr"] {
        execute(&mut usd, "view.3d", &json!({"shader":shader,"material":{"opacityThreshold":0.0}})).unwrap();
        assert_eq!(usd.rendered_view3d().material["opacityThreshold"], MaterialValue::Number(0.0));
        let inspect = execute(&mut usd, "session.inspect", &json!({})).unwrap();
        assert_eq!(inspect["material3d"]["graphValues"]["opacityThreshold"], 0.625);
        execute(&mut usd, "view.3d", &json!({"material":{"opacityThreshold":null}})).unwrap();
        assert_eq!(usd.rendered_view3d().material["opacityThreshold"], MaterialValue::Number(0.625));
    }
}

#[test]
fn surface_weight_edits_reach_the_live_shader_after_reopening() {
    for (template, output, channel) in [
        ("scatter", "translucency", "scattering"),
        ("layered_scatter", "subsurface_weight", "scattering"),
        ("layered_full", "specular_weight", "specularLevel"),
        ("layered_full", "transmission_weight", "transmissive"),
        ("layered_full", "thin_film_weight", "thinFilm"),
        ("layered_full", "base_diffuse_roughness", "diffuseRoughness"),
        ("layered_coat", "coat_roughness_anisotropy", "coatAnisotropy"),
    ] {
        let mut session = project(template);
        let id = port(&session, "output", output);
        let source = session.graph().unwrap().input_of(id, "input").unwrap().from;
        let usage = session.graph().unwrap().node(id).unwrap().usage_bindings();
        let level = |session: &mut Session| {
            session.cook();
            let maps = session.material_maps();
            let (_, image) = maps.iter().find(|(name, _)| *name == channel).unwrap_or_else(|| panic!("{template} is missing {channel}"));
            image.mean()[0]
        };
        let initial = level(&mut session);
        let next = 1.0 - initial;
        execute(&mut session, "graph.node.param", &json!({"id":source,"param":"color","value":[next,next,next,1.0]})).unwrap();
        let changed = level(&mut session);
        assert_ne!(changed, initial, "{output}");
        assert!((changed - next).abs() < 0.001, "{output}");

        let inspect = execute(&mut session, "session.inspect", &json!({})).unwrap();
        let channels = inspect["material3d"]["channels"].as_array().unwrap();
        let binding = channels.iter().find(|item| item["channel"] == channel).unwrap();
        assert_eq!(binding["enabledSlots"], json!([0]), "{template} {output}");
        assert_eq!(binding["usage"]["name"], usage[0].name);
    }
}

#[test]
fn layered_value_instances_keep_their_overrides_separate_after_reopening() {
    use materialcraft_engine::geom::view::MaterialValue;

    let mut session = project("layered_full");
    let specular = port(&session, "output", "specular_ior");
    let coat = port(&session, "output", "coat_ior");
    let thin = port(&session, "output", "thin_walled");
    let dispersion = port(&session, "output", "transmission_dispersion_scale");
    let abbe = port(&session, "output", "transmission_dispersion_abbe_number");
    let initial_coat = session.cook().value(coat, 0).cloned().unwrap();
    assert_ne!(session.cook().value(specular, 0), Some(&initial_coat));
    for (output, value) in [(specular, json!(2.25)), (thin, json!(true)), (dispersion, json!(0.75)), (abbe, json!(42.0))] {
        let source = session.graph().unwrap().input_of(output, "input").unwrap().from;
        execute(&mut session, "graph.node.param", &json!({"id":source,"param":"value","value":value})).unwrap();
    }

    let mut restored = reopened(&session.pkg);
    let specular = port(&restored, "output", "specular_ior");
    let coat = port(&restored, "output", "coat_ior");
    let thin = port(&restored, "output", "thin_walled");
    let cooked = restored.cook();
    assert_eq!(cooked.value(specular, 0), Some(&Value::Float(2.25)));
    assert_eq!(cooked.value(thin, 0), Some(&Value::Bool(true)));
    assert_eq!(cooked.value(coat, 0), Some(&initial_coat));
    let preview = restored.rendered_view3d();
    assert_eq!(preview.material["transmissionDispersionScale"], MaterialValue::Number(0.75));
    assert_eq!(preview.material["transmissionDispersionAbbeNumber"], MaterialValue::Number(42.0));
}

#[test]
fn raising_scan_depth_increases_gloss_and_decreases_roughness() {
    for (template, finish) in [("scan_metal", "roughness"), ("scan_gloss", "glossiness")] {
        let mut session = project(template);
        let height = pixels(&mut session, "height");
        let normal = pixels(&mut session, "normal");
        let initial = pixels(&mut session, finish);
        assert!(height.iter().any(|level| *level != height[0]));

        execute(&mut session, "graph.context", &json!({"physicalSize":[1,1,0.8]})).unwrap();
        let corrected = pixels(&mut session, finish);

        assert_ne!(initial, corrected);
        assert_eq!(corrected[0] > initial[0], finish == "glossiness");
        assert_ne!(normal, pixels(&mut session, "normal"));
        assert_ne!(height, pixels(&mut session, "height"));
    }
}

#[test]
fn scan_combiner_controls_isolate_the_two_lighting_directions() {
    let mut session = project("scan_metal");
    let output = port(&session, "output", "normal");
    let graph = session.graph().unwrap();
    let scanner = graph.input_of(output, "input").unwrap().from;
    let horizontal = graph.input_of(scanner, "horizontal").unwrap().from;
    let varies = |pixels: &[f32], axis: usize| pixels.as_chunks::<4>().0.iter().any(|rgba| (rgba[axis] - 0.5).abs() > 0.01);
    let initial = pixels(&mut session, "normal");
    assert!(varies(&initial, 0) && varies(&initial, 1));

    execute(&mut session, "graph.node.param", &json!({"id":horizontal,"param":"contrast","value":0.0})).unwrap();
    let corrected = pixels(&mut session, "normal");
    assert!(!varies(&corrected, 0));
    assert!(varies(&corrected, 1));
}

//! Audit the actual exported SBS interface, including data visible to readers
//! which know nothing about the project's extra attributes.

use materialcraft_engine::{
    core::{Graph, GraphPort, Value, ValueType},
    nodes::graph_interface::graph_ports,
};
use serde_json::json;

#[test]
fn generic_filter_keeps_its_primary_input_name_and_label() {
    use materialcraft_engine::{execute, formats::sbs, new_session};

    let mut session = new_session();
    execute(&mut session, "file.new", &json!({"template":"filter_gray","newPackage":true})).unwrap();

    let check = |graph: &Graph| {
        let input = graph.node(graph.primary_input.unwrap()).unwrap();
        assert_eq!(input.params.get("identifier"), Some(&Value::Text("input".into())));
        assert_eq!(input.label, "Input");
    };
    check(session.graph().unwrap());
    check(super::reopened(&session.pkg).graph().unwrap());

    let bytes = sbs::write_sbs(&session.pkg).unwrap();
    let native = without_extensions(std::str::from_utf8(&bytes).unwrap());
    let restored = sbs::read_sbs(native.as_bytes(), "filter.sbs", &|_| None).unwrap();
    check(restored.pkg.graph(0).unwrap());
}

pub(super) fn describe(graph: &Graph) -> serde_json::Value {
    let (inputs, outputs) = graph_ports(graph);
    let rows = |ports: Vec<GraphPort>, output: bool| {
        let nodes = graph.nodes.iter().filter(|node| node.is_graph_port() && (node.def == "output") == output);
        nodes
            .zip(ports)
            .map(|(node, port)| {
                let kind = match port.type_code {
                    1 => "color",
                    2 => "grayscale",
                    code => ValueType::from_code(code).unwrap().label(),
                };
                let mut row = json!({"id":port.identifier, "label":node.label, "type":kind, "roles":node.usage_bindings()});
                row["group"] = json!(node.params.get("group"));
                row["visibleIf"] = json!(node.port_metadata.as_ref().map_or("", |metadata| metadata.visible_if.as_str()));
                if output {
                    row["source"] = json!(graph.input_of(node.id, "input").map(|wire| (&graph.node(wire.from).unwrap().def, &wire.from_port)));
                } else {
                    row["primary"] = json!(graph.primary_input == Some(node.id));
                    row["default"] = json!(node.params.get("default"));
                }
                row
            })
            .collect::<Vec<_>>()
    };
    let controls = graph
        .exposed
        .iter()
        .map(|input| {
            json!({
                "id":input.id, "label":input.label, "group":input.group, "type":ValueType::of(&input.default),
                "default":input.default, "visibleIf":input.visible_if, "min":input.min, "max":input.max, "clamp":input.clamp
            })
        })
        .collect::<Vec<_>>();
    json!({"inputs":rows(inputs,false), "controls":controls, "outputs":rows(outputs,true)})
}

/// Work only on the compact, escaped document just emitted by the writer.
/// Removing complete extension elements prevents an extension from satisfying
/// the interface comparison in place of native port and parameter declarations.
pub(super) fn without_extensions(xml: &str) -> String {
    let mut rest = xml;
    let mut standard = String::new();
    while let Some((before, tail)) = rest.split_once("<materialcraft") {
        standard.push_str(before);
        let (tag, after) = tail.split_once('>').unwrap();
        rest = if tag.ends_with('/') {
            after
        } else {
            let name = tag.split_ascii_whitespace().next().unwrap();
            after.split_once(&format!("</materialcraft{name}>")).unwrap().1
        };
    }
    standard.push_str(rest);
    standard
}

pub(super) fn check_declarations(graph: &Graph, xml: &str) {
    let (inputs, outputs) = graph_ports(graph);
    let mut declared = xml.split("<paraminput>").skip(1);
    let controls = graph.exposed.iter().map(|input| GraphPort { identifier: input.id.clone(), type_code: ValueType::of(&input.default).unwrap() as u32 });
    for input in inputs.into_iter().chain(controls) {
        let row = declared.next().unwrap().split_once("</paraminput>").unwrap().0;
        let name = input.identifier;
        assert!(row.contains(&format!(r#"<identifier v="{name}"/>"#)), "{name}");
        assert!(row.contains(&format!(r#"<type v="{}"/>"#, input.type_code)), "{name}");
        assert!(row.contains("<defaultValue><constantValue"), "{name}");
    }
    assert!(declared.next().is_none());
    let mut declared = xml.split("<graphoutput>").skip(1);
    for output in outputs {
        let row = declared.next().unwrap().split_once("</graphoutput>").unwrap().0;
        let name = output.identifier;
        assert!(row.contains(&format!(r#"<identifier v="{name}"/>"#)), "{name}");
        assert!(row.contains(&format!(r#"<channels v="{}"/>"#, output.type_code)), "{name}");
        let node = graph.nodes.iter().find(|node| node.def == "output" && node.params.get("identifier") == Some(&Value::Text(name.clone()))).unwrap();
        for role in node.usage_bindings() {
            if role.components.as_deref() == Some("RGB") {
                assert_eq!(output.type_code, 1, "{name} requires a color image even when unwired");
            }
            assert!(row.contains(&format!(r#"<name v="{}"/>"#, role.name)), "{name}");
        }
    }
    assert!(declared.next().is_none());
}

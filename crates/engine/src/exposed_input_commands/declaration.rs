//! Change one declaration without rebuilding unrelated widget options, values or presets.
use crate::{
    GraphTarget, Result, Session,
    commands::{bad, strp},
};
use materialcraft_core::{ExposedParameter, GraphInputWidget, ParameterEditor, Value, ValueType};
use serde_json::{Value as Json, json};

const COMMAND: &str = "graph.exposed.edit";

pub(super) fn reset(session: &mut Session, parameters: &Json) -> Result<Json> {
    let target = GraphTarget::resolve(session, parameters)?;
    let id = strp(parameters, "id");
    if parameters.get("id").is_some() && !target.get(session)?.exposed.iter().any(|entry| Some(entry.id.as_str()) == id) {
        return Err(bad("graph.exposed.reset", "select a graph input"));
    }
    target.edit(session, "Reset graph input", |package| {
        let graph = package.graph_mut(target.graph)?;
        if let Some(id) = id {
            graph.inputs.remove(id);
        } else {
            let names: Vec<_> = graph.exposed.iter().map(|entry| entry.id.clone()).collect();
            for name in names {
                graph.inputs.remove(&name);
            }
        }
        Ok(Json::Null)
    })
}

fn widget(input: &mut ExposedParameter, kind: ValueType) -> &mut GraphInputWidget {
    let name = match input.editor() {
        ParameterEditor::Angle => "angle",
        ParameterEditor::Input => "inputfield",
        ParameterEditor::Function => "functionbutton",
        ParameterEditor::Dropdown => "dropdownlist",
        ParameterEditor::Color => "color",
        ParameterEditor::Text => "text",
        ParameterEditor::Toggle => "buttons",
        ParameterEditor::Slider => "slider",
    };
    input.widget.get_or_insert_with(|| Box::new(GraphInputWidget { value_type: kind, name: name.into(), options: Vec::new() }))
}

fn settings(input: &mut ExposedParameter, parameters: &Json, function: bool) -> Result<()> {
    for (key, slot) in [
        ("label", &mut input.label),
        ("description", &mut input.description),
        ("group", &mut input.group),
        ("userData", &mut input.user_data),
        ("visibleIf", &mut input.visible_if),
    ] {
        if let Some(value) = parameters.get(key) {
            *slot = value.as_str().ok_or_else(|| bad(COMMAND, format!("{key} must be text")))?.into();
        }
    }
    if let Some(value) = parameters.get("connectable") {
        if !function {
            return Err(bad(COMMAND, "add a value input node for a material socket"));
        }
        input.connectable = value.as_bool().ok_or_else(|| bad(COMMAND, "connectable must be a Boolean"))?;
    }
    if let Some(value) = parameters.get("default") {
        input.default = input.default.coerce_json(value).ok_or_else(|| bad(COMMAND, "wrong default type"))?;
        crate::graph_validation::value(&input.default).map_err(|error| bad(COMMAND, error))?;
    }
    let kind = ValueType::of(&input.default).ok_or_else(|| bad(COMMAND, "unsupported input type"))?;
    if let Some(value) = parameters.get("choices") {
        let choices = serde_json::from_value::<Vec<(i32, String)>>(value.clone()).map_err(|_| bad(COMMAND, "expected integer values and labels"))?;
        let mut codes = std::collections::HashSet::new();
        if kind != ValueType::Integer || choices.is_empty() || choices.iter().any(|(n, s)| !codes.insert(*n) || s.contains(';')) {
            return Err(bad(COMMAND, "supply distinct integer choices and labels without semicolons"));
        }
        let selected = choices.iter().position(|(code, _)| Some(*code) == input.default.as_i32()).unwrap_or(0);
        let mut text = selected.to_string();
        for (code, label) in &choices {
            use std::fmt::Write as _;
            let _ = write!(text, ";{code};{label}");
        }
        let button_group = input.widget.as_ref().is_some_and(|widget| widget.name == "enumbuttons");
        if !codes.contains(&input.default.as_i32().unwrap_or_default()) || matches!(input.default, Value::Enum(_)) {
            input.default = Value::Int(choices[selected].0);
        }
        (input.option_values, input.options) = choices.into_iter().unzip();
        input.editor = Some(ParameterEditor::Dropdown);
        let widget = widget(input, kind);
        widget.name = if button_group { "enumbuttons" } else { "dropdownlist" }.into();
        widget.set_option("parameters", text);
    }
    if let Some(value) = parameters.get("editor") {
        let editor = serde_json::from_value::<ParameterEditor>(value.clone()).map_err(|_| bad(COMMAND, "unknown editor"))?;
        if !input.editor_choices().contains(&editor) {
            return Err(bad(COMMAND, "editor unavailable for this type"));
        }
        if input.editor() != editor {
            input.editor = Some(editor);
            input.widget = None;
        }
    }
    if let Some(value) = parameters.get("widgetOption") {
        let (key, text) = serde_json::from_value::<(String, String)>(value.clone()).map_err(|_| bad(COMMAND, "expected a widget name and value"))?;
        match key.as_str() {
            "buttonGroup" if kind == ValueType::Boolean || input.has_integer_list() => {
                let name = if text == "1" {
                    "enumbuttons"
                } else if kind == ValueType::Boolean {
                    "buttons"
                } else {
                    "dropdownlist"
                };
                widget(input, kind).name = name.into();
            }
            "label0" | "label1" | "label2" | "label3" | "multiline" => widget(input, kind).set_option(&key, text),
            _ => return Err(bad(COMMAND, "unsupported widget option")),
        }
    }
    for (key, slot) in [("min", &mut input.min), ("max", &mut input.max)] {
        if let Some(value) = super::number(parameters, key)? {
            *slot = value;
        }
    }
    if let Some(value) = parameters.get("clamp") {
        input.clamp = value.as_bool().ok_or_else(|| bad(COMMAND, "clamp must be a Boolean"))?;
    }
    if parameters.get("step").is_some() {
        input.step = super::number(parameters, "step")?;
    }
    if input.min > input.max || input.step.is_some_and(|step| step <= 0.0) {
        return Err(bad(COMMAND, "check the range and supply a positive step"));
    }
    input.clamp_default();
    Ok(())
}

pub(super) fn edit(session: &mut Session, parameters: &Json) -> Result<Json> {
    let target = GraphTarget::resolve(session, parameters)?;
    let graph = target.get(session)?;
    let id = strp(parameters, "id").ok_or_else(|| bad(COMMAND, "select a declaration"))?;
    let mut entries = graph.exposed.iter().enumerate().filter(|(_, entry)| entry.id == id);
    let Some((index, entry)) = entries.next() else { return Err(bad(COMMAND, "no matching declaration")) };
    if entries.next().is_some() {
        return Err(bad(COMMAND, "ambiguous declaration identifier"));
    }
    let mut input = entry.clone();
    let destination = parameters
        .get("index")
        .map(|value| value.as_u64().and_then(|v| usize::try_from(v).ok()).filter(|i| *i < graph.exposed.len()).ok_or_else(|| bad(COMMAND, "invalid position")))
        .transpose()?
        .unwrap_or(index);
    if let Some(value) = parameters.get("identifier") {
        let name = value
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
            .ok_or_else(|| bad(COMMAND, "use letters, numbers and underscores"))?;
        if name != id
            && (graph.exposed.iter().any(|item| item.id == name)
                || graph.inputs.contains_key(name)
                || graph.presets.iter().any(|preset| preset.values.contains_key(name)))
        {
            return Err(bad(COMMAND, "identifier already in use"));
        }
        input.id = name.to_string();
    }
    if let Some(value) = parameters.get("type") {
        let kind = serde_json::from_value::<ValueType>(value.clone()).map_err(|_| bad(COMMAND, "unknown type"))?;
        if ValueType::of(&input.default) != Some(kind) {
            if graph.inputs.contains_key(id) || graph.presets.iter().any(|preset| preset.values.contains_key(id)) {
                return Err(bad(COMMAND, "reset this input and remove its preset values before changing type"));
            }
            input.default = kind.default_value();
            input.widget = None;
            input.options.clear();
            input.option_values.clear();
            input.editor = None;
        }
    }
    if input.id != id || ValueType::of(&input.default) != ValueType::of(&entry.default) {
        let bound = graph.functions().flat_map(|f| &f.nodes).any(|n| n.op.starts_with("get_") && matches!(&n.value,Some(Value::Text(key)) if key==id))
            || graph.nodes.iter().any(|node| node.bindings.values().any(|value| value == id))
            || graph.exposed.iter().any(|other| other.visible_if.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_').any(|token| token == id));
        let owner = target.package(session)?;
        let source_path = session.open_packages().into_iter().find(|entry| entry.0 == target.document).and_then(|entry| entry.2);
        let used = session.open_packages().into_iter().any(|(document, package, _, _)| {
            package.graphs.iter().flat_map(|graph| graph.instances()).any(|instance| {
                let source = if instance.package.is_empty() { document == target.document } else { Some(instance.package.as_str()) == source_path };
                source && owner.graph_by_name(&instance.graph).is_some_and(|(index, _)| index == target.graph)
            })
        });
        if bound || used {
            return Err(bad(COMMAND, "disconnect references before changing the input identifier or type"));
        }
    }

    settings(&mut input, parameters, graph.function.is_some())?;
    target.edit_merged(session, &format!("declaration:{}:{id}", target.graph), "Edit graph input", |package| {
        let graph = package.graph_mut(target.graph)?;
        if input.id != id {
            if let Some(value) = graph.inputs.remove(id) {
                graph.inputs.insert(input.id.clone(), value);
            }
            for preset in &mut graph.presets {
                if let Some(value) = preset.values.remove(id) {
                    preset.values.insert(input.id.clone(), value);
                }
            }
        }
        if let Some(value) = graph.inputs.get_mut(&input.id) {
            input.clamp_value(value);
        }
        graph.exposed.remove(index);
        graph.exposed.insert(destination, input);
        Ok(json!({"index":destination}))
    })
}

pub(super) fn preset(session: &mut Session, parameters: &Json) -> Result<Json> {
    const PRESET: &str = "graph.preset.edit";
    let target = GraphTarget::resolve(session, parameters)?;
    let name = strp(parameters, "name").ok_or_else(|| bad(PRESET, "select a preset"))?;
    let presets = &target.get(session)?.presets;
    let index = presets.iter().position(|preset| preset.name == name).ok_or_else(|| bad(PRESET, "unknown preset"))?;
    let duplicate = parameters.get("duplicate").is_some();
    let new_name = parameters
        .get("duplicate")
        .or_else(|| parameters.get("rename"))
        .map(|value| value.as_str().map(str::trim).filter(|name| !name.is_empty()).ok_or_else(|| bad(PRESET, "supply a new name")))
        .transpose()?
        .unwrap_or(name);
    if (duplicate || new_name != name) && presets.iter().any(|preset| preset.name == new_name) {
        return Err(bad(PRESET, "preset name in use"));
    }
    let destination = parameters
        .get("index")
        .map(|v| {
            v.as_u64()
                .and_then(|number| usize::try_from(number).ok())
                .filter(|index| *index < presets.len() + usize::from(duplicate))
                .ok_or_else(|| bad(PRESET, "invalid preset position"))
        })
        .transpose()?
        .unwrap_or(if duplicate { index + 1 } else { index });
    target.edit(session, "Edit preset", |package| {
        let presets = &mut package.graph_mut(target.graph)?.presets;
        let mut preset = if duplicate { presets[index].clone() } else { presets.remove(index) };
        preset.name = new_name.into();
        presets.insert(destination, preset);
        Ok(Json::Null)
    })
}

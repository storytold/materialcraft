//! Presentation rules for graph inputs and outputs. The complete interface stays available for editing and cooking.
use materialcraft_core::{Graph, Node, Value, visibility};
use std::{
    borrow::Cow,
    cell::OnceCell,
    collections::{BTreeMap, HashMap},
};

/// Resolve declaration defaults once per graph snapshot, only when a condition actually references an input.
pub struct GraphVisibility<'a> {
    graph: &'a Graph,
    overrides: Option<&'a BTreeMap<String, Value>>,
    defaults: OnceCell<HashMap<Cow<'a, str>, &'a Value>>,
}

impl<'a> GraphVisibility<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph, overrides: None, defaults: OnceCell::new() }
    }

    /// A published variation applies its preset and explicit values over the graph's stored values.
    pub(crate) fn with_overrides(mut self, values: &'a BTreeMap<String, Value>) -> Self {
        self.overrides = Some(values);
        self
    }

    /// Exposed inputs take precedence over value ports with the same identifier, as in the evaluator.
    pub fn input(&self, id: &str) -> Option<&'a Value> {
        let defaults = self.defaults.get_or_init(|| {
            let mut values = HashMap::with_capacity(self.graph.exposed.len());
            for input in &self.graph.exposed {
                values.entry(Cow::Borrowed(input.id.as_str())).or_insert(&input.default);
            }
            for port in self.graph.nodes.iter().filter(|node| node.def == "input_value") {
                static IMPLICIT_DEFAULT: Value = Value::Float(0.0);
                let default = port.params.get("default").unwrap_or(&IMPLICIT_DEFAULT);
                values.entry(Cow::Owned(materialcraft_eval::identifier(port))).or_insert(default);
            }
            values
        });
        let default = *defaults.get(id)?;
        Some(self.overrides.and_then(|values| values.get(id)).or_else(|| self.graph.inputs.get(id)).unwrap_or(default))
    }

    pub fn evaluate(&self, condition: &str) -> Option<bool> {
        visibility::evaluate(condition, |id| self.input(id).and_then(condition_number))
    }

    pub fn port_visible(&self, node: &Node) -> bool {
        node.port_metadata.as_ref().is_none_or(|metadata| self.evaluate(&metadata.visible_if) != Some(false))
    }
}

/// Read integers exactly and floats as their shortest decimal so a stored 0.1 equals the condition literal 0.1.
pub fn condition_number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(value) => Some(f64::from(*value)),
        Value::Enum(value) => Some(f64::from(*value)),
        other => other.as_f32()?.to_string().parse().ok(),
    }
}

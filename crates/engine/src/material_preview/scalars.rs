use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use materialcraft_core::{MaterialChannel, NodeId, Package, Value};
use materialcraft_geom::view::{MaterialParameter, MaterialValue, PARAMETERS, Shader, View3d};

use super::MaterialPreview;
use crate::{MaterialSource, Session};

pub(super) struct ScalarBinding {
    parameter: &'static MaterialParameter,
    graph: usize,
    node: NodeId,
}

/// Cooked scalar outputs travel with their images when a preview is pinned.
#[derive(Default)]
pub struct MaterialScalars(Vec<(&'static MaterialParameter, MaterialValue)>);

impl MaterialScalars {
    pub(super) fn resolve(bindings: &[ScalarBinding], session: &Session) -> Self {
        let mut values = Self::default();
        for binding in bindings {
            let parameter = binding.parameter;
            if values.0.iter().any(|(p, _)| p.id == parameter.id) {
                continue;
            }
            let Some(result) = session.preview_cooked(binding.graph).and_then(|cook| cook.nodes.get(&binding.node)) else { continue };
            if result.error.is_some() {
                continue;
            }
            let value = match result.outputs.first().and_then(|output| output.as_value()) {
                Some(Value::Float(value)) => MaterialValue::Number(*value),
                Some(Value::Int(value)) => MaterialValue::Number(*value as f32),
                Some(Value::Bool(value)) => MaterialValue::Toggle(*value),
                _ => continue,
            };
            if let Some(value) = parameter.kind.accepted(value) {
                values.0.push((parameter, value));
            }
        }
        values
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn luminance(&self) -> Option<f32> {
        self.0.iter().find_map(|(parameter, value)| match value {
            MaterialValue::Number(value) if parameter.id == "emissionLuminance" => Some(*value),
            _ => None,
        })
    }

    /// Apply only to a derived view. Each material keeps its own shader, overrides and switches.
    pub fn apply_to(&self, view: &mut View3d) {
        let apply = |shader: Shader, disabled: &BTreeSet<String>, material: &mut BTreeMap<String, MaterialValue>| {
            for &(parameter, value) in &self.0 {
                if parameter.applies_to(shader) && !disabled.contains(parameter.id) && !material.contains_key(parameter.id) {
                    material.insert(parameter.id.to_owned(), value);
                }
            }
        };
        apply(view.shader, &view.disabled, &mut view.material);
        for added in &mut view.materials {
            apply(added.shader, &added.disabled, &mut added.material);
        }
    }
}

impl Hash for MaterialScalars {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for &(parameter, value) in &self.0 {
            parameter.id.hash(state);
            match value {
                MaterialValue::Number(number) => number.to_bits().hash(state),
                MaterialValue::Toggle(on) => on.hash(state),
                MaterialValue::Pair(pair) => pair.map(f32::to_bits).hash(state),
                MaterialValue::Color(rgb) => rgb.map(f32::to_bits).hash(state),
            }
        }
    }
}

impl MaterialPreview {
    /// A texture replaces its corresponding scalar. Luminance follows the emissive map
    /// when the user assigns that image from another graph.
    pub(super) fn scalar_bindings(&self, package: &Package, images: &BTreeMap<MaterialChannel, MaterialSource>) -> Arc<[ScalarBinding]> {
        let base = self.graph.or_else(|| self.channels.values().next().map(|source| source.graph));
        let emitter = images.get(&MaterialChannel::Emissive).map(|source| source.graph).or(base);
        let mut bindings = Vec::new();
        for index in base.into_iter().chain(emitter.filter(|index| Some(*index) != base)) {
            let Some(graph) = package.graphs.get(index) else { continue };
            for node in graph.nodes.iter().filter(|node| node.def == "output" && graph.input_of(node.id, "input").is_some()) {
                for usage in node.usage_bindings() {
                    let Some(parameter) = PARAMETERS.iter().find(|p| p.graph_scalar_usages().iter().any(|name| name.eq_ignore_ascii_case(usage.name.trim())))
                    else {
                        continue;
                    };
                    let owner = if parameter.id == "emissionLuminance" { emitter } else { base };
                    if owner != Some(index) || parameter.usage.and_then(MaterialChannel::from_id).is_some_and(|channel| images.contains_key(&channel)) {
                        continue;
                    }
                    bindings.push(ScalarBinding { parameter, graph: index, node: node.id });
                }
            }
        }
        bindings.into()
    }

    /// Read the live cook even when the node and its role have not changed.
    pub fn scalar_values(&self, session: &Session) -> MaterialScalars {
        let bindings = if self == &session.material_preview {
            session.material_bindings().scalars
        } else {
            self.scalar_bindings(&session.pkg, &self.sources(&session.pkg))
        };
        MaterialScalars::resolve(&bindings, session)
    }
}

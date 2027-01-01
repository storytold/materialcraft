//! The Function graph's node kind: the card the framework node graph draws for a Function node.

use craft_ui::graph::{NodeHeader, NodeKind, NodeShape, PortDirection};
use craft_ui::primitives::{Draw, HAlign, PaintShape, TextRun};
use craft_ui::style::{DataColor, StyleCx, TypeRole, rgba_color};
use egui::{CornerRadius, Rect, Vec2, pos2, vec2};
use materialcraft_engine::core::FunctionNode;
use materialcraft_engine::nodes::function as functions;

use super::node_face::{self, PADDING};
use super::port_label::port_label;
use crate::graph::node_colors::NodeColors;
use crate::graph::{NODE_W, port_y};

/// The side of a Dot, centred on its position.
const DOT_SIDE: f32 = 14.0;

/// A Function node as the framework node graph draws it: a square card that shows its value or its operation's
/// symbol. Values are edited in the Properties panel, not on the node.
pub(crate) struct FunctionKind<'a> {
    node: &'a FunctionNode,
    inputs: Vec<&'a str>,
    /// The node is the graph's output node: its body takes the output colour.
    output: bool,
}

impl<'a> FunctionKind<'a> {
    /// The kind of `node`; `output` when it is its graph's output node.
    pub(super) fn new(node: &'a FunctionNode, output: bool) -> Self {
        FunctionKind { node, inputs: functions::input_identifiers(node).collect(), output }
    }

    /// The card of `node` at `pos`, in graph units: the `NODE_W` square every graph's cards share, or a small circle
    /// centred on `pos` for a Dot.
    pub(super) fn rect(node: &FunctionNode, pos: [f32; 2]) -> Rect {
        let pos = pos2(pos[0], pos[1]);
        if is_dot(node) {
            return Rect::from_center_size(pos, Vec2::splat(DOT_SIDE));
        }
        Rect::from_min_size(pos, Vec2::splat(NODE_W))
    }

    fn dot(&self) -> bool {
        is_dot(self.node)
    }

    /// The index of `node`'s output port: after every input.
    pub(crate) fn output_port_of(node: &FunctionNode) -> usize {
        functions::input_identifiers(node).count()
    }

    fn output_port(&self) -> usize {
        self.inputs.len()
    }

    /// An unknown operation, or an instance whose source graph did not load.
    fn missing(&self) -> bool {
        self.node.missing.is_some() || (self.node.instance.is_some() && !matches!(self.node.source, Some(Ok(_))))
    }
}

/// A passthrough node is drawn as a Dot.
fn is_dot(node: &FunctionNode) -> bool {
    node.op == "passthrough"
}

/// The display label of a function node: native operation labels are translated in the `"function"` context,
/// while user-defined instance names and unknown operations are preserved unchanged.
pub(super) fn node_label(node: &FunctionNode) -> &str {
    node_label_with(node, |label| crate::i18n::tc("function", label))
}

fn node_label_with<'a>(node: &'a FunctionNode, translate: impl FnOnce(&'a str) -> &'a str) -> &'a str {
    if node.instance.is_none()
        && node.missing.is_none()
        && let Some(definition) = functions::definition(&node.op)
    {
        return translate(definition.label);
    }
    functions::node_label(node)
}

impl NodeKind<()> for FunctionKind<'_> {
    fn title(&self) -> &str {
        node_label(self.node)
    }

    fn port_count(&self) -> usize {
        self.inputs.len() + 1
    }

    fn port_name(&self, port: usize) -> String {
        port_label(self.inputs.get(port).copied().unwrap_or("output")).to_owned()
    }

    /// Inputs down the left edge, centred on the body; the output on the right; a Dot's two ports at its middle.
    fn port_offset(&self, port: usize, node_size: Vec2) -> Vec2 {
        let output = port == self.output_port();
        let x = if output { node_size.x } else { 0.0 };
        if self.dot() {
            return vec2(x, node_size.y / 2.0);
        }
        let (index, count) = if output { (0, 1) } else { (port, self.inputs.len()) };
        vec2(x, port_y(index, count, node_size.y))
    }

    fn port_direction(&self, port: usize) -> PortDirection {
        if port == self.output_port() { PortDirection::Output } else { PortDirection::Input }
    }

    /// A press on a connected input leaves its wire alone, as the function canvas always did.
    fn port_detaches(&self, _port: usize) -> bool {
        false
    }

    fn paint_body(&self, draw: &Draw<'_>, rect: Rect, cx: &StyleCx<'_>) {
        if self.dot() {
            return;
        }
        let colors = cx.token_group::<NodeColors>();
        let body = rect;
        let mut ink = None;
        if self.output {
            let tone = DataColor::new(rgba_color(colors.function_output()));
            draw.data_fill(&PaintShape::Rect(body, CornerRadius::ZERO), tone);
            ink = Some(cx.ink_on(tone));
        }
        let shown: Option<String> = if self.missing() {
            Some(crate::i18n::tr("MISSING").to_owned())
        } else if let Some(value) = &self.node.value {
            Some(crate::graph::value_text::value_text(value))
        } else if self.node.instance.is_some() {
            Some("ƒ".to_owned())
        } else {
            Some(node_face::symbol(&self.node.op).to_owned())
        };
        if let Some(shown) = shown {
            let run = TextRun::new(shown).role(TypeRole::Heading).align(HAlign::Center).elide();
            let run = match ink {
                Some(ink) => run.color(ink),
                None => run,
            };
            draw.text(body.shrink(PADDING), &run);
        }
    }

    fn header(&self, cx: &StyleCx<'_>) -> Option<NodeHeader> {
        if self.dot() {
            return None;
        }
        let colors = cx.token_group::<NodeColors>();
        let tone = if self.missing() {
            colors.function_missing()
        } else if self.node.instance.is_some() {
            colors.header("graph_instance")
        } else {
            colors.function_category(functions::definition(&self.node.op).map_or("", |definition| definition.category))
        };
        Some(crate::graph::node_header(tone, cx))
    }

    fn port_tone(&self, _port: usize, cx: &StyleCx<'_>) -> Option<DataColor> {
        Some(DataColor::new(rgba_color(cx.token_group::<NodeColors>().port(materialcraft_engine::nodes::PortKind::Value))))
    }

    fn shape(&self) -> NodeShape {
        if self.dot() { NodeShape::Dot } else { NodeShape::Card }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use materialcraft_engine::core::GraphInstance;

    fn sample_node(op: &str, instance: Option<GraphInstance>, missing: Option<Vec<String>>) -> FunctionNode {
        FunctionNode {
            id: 1,
            type_code: 0,
            op: op.to_owned(),
            missing,
            missing_data: String::new(),
            instance,
            source: None,
            inputs: Vec::new(),
            value: None,
            pos: [0.0, 0.0],
        }
    }

    #[test]
    fn node_label_translates_native_ops_and_preserves_instance_names() {
        let i18n = crate::i18n::host_i18n();
        let turkish = i18n.from_code("tr").filter(|lang| i18n.code(*lang) == "tr").expect("embedded tr catalog");

        let native_tan = sample_node("tan", None, None);
        assert_eq!(node_label_with(&native_tan, |label| i18n.tc(turkish, "function", label)), "Tanjant");

        let instance_named_tangent = sample_node(
            "graph_instance",
            Some(GraphInstance {
                label: "Tangent".to_owned(),
                package: String::new(),
                graph: "pkg/tangent".to_owned(),
                inputs: Vec::new(),
                outputs: Vec::new(),
                defaults: Default::default(),
            }),
            None,
        );
        assert_eq!(node_label_with(&instance_named_tangent, |label| i18n.tc(turkish, "function", label)), "Tangent");

        let instance_fallback_graph = sample_node(
            "graph_instance",
            Some(GraphInstance {
                label: String::new(),
                package: String::new(),
                graph: "pkg/Tangent".to_owned(),
                inputs: Vec::new(),
                outputs: Vec::new(),
                defaults: Default::default(),
            }),
            None,
        );
        assert_eq!(node_label_with(&instance_fallback_graph, |label| i18n.tc(turkish, "function", label)), "Tangent");

        let missing_op = sample_node("tan", None, Some(Vec::new()));
        assert_eq!(node_label_with(&missing_op, |label| i18n.tc(turkish, "function", label)), "Tangent");
    }
}

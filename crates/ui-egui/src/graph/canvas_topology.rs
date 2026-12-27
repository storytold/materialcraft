use super::{WireRef, wire_id};
use craft_ui::graph::{NodeId as GraphNodeId, PortRef, Wire};
use materialcraft_engine::Session;
use materialcraft_engine::core::{Graph, GraphData, GraphIndex, Node, NodeId};
use materialcraft_engine::eval::{Port, ports_with_connections};
use materialcraft_engine::nodes::PortKind;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Weak;

/// Authored and localized data for a card. Cook results can change while this stays valid.
pub(super) struct MaterialCard {
    pub title: String,
    pub description: Option<&'static str>,
    pub def: Cow<'static, str>,
    pub inputs: Box<[Port]>,
    pub outputs: Box<[Port]>,
    pub primary: Option<usize>,
    pub dot: bool,
    pub disabled: bool,
}

impl MaterialCard {
    fn new(node: &Node, inputs: Vec<Port>, outputs: Vec<Port>) -> Self {
        let definition = materialcraft_engine::nodes::find(&node.def);
        let description = definition.map(|def| crate::i18n::tr(def.description)).filter(|text| !text.is_empty());

        // Value inputs can precede images. Respect the explicit main input (e.g. Blend's
        // background), otherwise mark the first image rather than a parameter
        let primary = definition
            .and_then(|def| def.primary_input)
            .and_then(|id| inputs.iter().position(|port| port.id == id))
            .or_else(|| inputs.iter().position(|port| port.kind != PortKind::Value));
        Self {
            title: super::node_style::node_label(node),
            description,
            def: definition.map_or_else(|| Cow::Owned(node.def.clone()), |def| Cow::Borrowed(def.id)),
            inputs: inputs.into_boxed_slice(),
            outputs: outputs.into_boxed_slice(),
            primary,
            dot: node.def == "dot",
            disabled: node.disabled,
        }
    }
}

/// The authored rows, ports and connections shared by successive frames of the material canvas.
pub(super) struct CanvasTopology {
    document: u64,
    revision: u64,
    library: u64,
    language: craft_i18n::Lang,
    graph: Weak<GraphData>,
    pub ids: Vec<NodeId>,
    pub rows: HashMap<NodeId, usize>,
    pub cards: Vec<MaterialCard>,
    pub wires: Vec<Wire>,
    pub refs: Vec<WireRef>,
}

impl CanvasTopology {
    pub fn matches(&self, session: &Session, graph: &Graph) -> bool {
        self.document == session.document_id
            && self.revision == session.revision()
            && self.library == session.library_generation()
            && self.language == crate::i18n::lang()
            && self.graph.ptr_eq(&graph.weak_snapshot())
    }

    pub fn new(session: &Session, graph: &Graph) -> Self {
        let index = GraphIndex::new(graph);
        let mut topology = Self {
            document: session.document_id,
            revision: session.revision(),
            library: session.library_generation(),
            language: crate::i18n::lang(),
            graph: graph.weak_snapshot(),
            ids: Vec::with_capacity(graph.nodes.len()),
            rows: HashMap::with_capacity(graph.nodes.len()),
            cards: Vec::with_capacity(graph.nodes.len()),
            wires: Vec::with_capacity(graph.connections.len()),
            refs: Vec::with_capacity(graph.connections.len()),
        };
        for node in &graph.nodes {
            let (inputs, outputs) = ports_with_connections(&session.pkg, node, index.incoming(node.id).iter().copied());
            topology.rows.entry(node.id).or_insert(topology.ids.len());
            topology.ids.push(node.id);
            topology.cards.push(MaterialCard::new(node, inputs, outputs));
        }

        for connection in &graph.connections {
            let (Some(&from), Some(&to)) = (topology.rows.get(&connection.from), topology.rows.get(&connection.to)) else { continue };
            let source_card = &topology.cards[from];
            let Some(out) = source_card.outputs.iter().position(|port| port.id == connection.from_port) else { continue };
            let Some(input) = topology.cards[to].inputs.iter().position(|port| port.id == connection.to_port) else { continue };

            let reference = (connection.to, connection.to_port.clone());
            let source = PortRef::new(GraphNodeId::new(from as u32), source_card.inputs.len() + out);
            let target = PortRef::new(GraphNodeId::new(to as u32), input);
            topology.wires.push(Wire::new(wire_id(&reference), source, target));
            topology.refs.push(reference);
        }
        topology
    }
}

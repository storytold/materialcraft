//! Craft accepts a drop inside a row. Half a socket -- or all of a Dot's connector -- can
//! lie outside that row. Resolve a loose endpoint there before offering the node search.

use craft_behavior::CanvasView;
use craft_ui::contract::CollectionEvent;
use craft_ui::graph::{NodeEvent, NodeGraphResponse, NodeId, NodeKind, PortDirection, PortRef};
use egui::Rect;

#[derive(Clone, Copy, Default)]
pub(crate) struct PortDrop(Option<(PortRef, PortRef, bool)>);

impl PortDrop {
    pub(crate) fn outside(response: &NodeGraphResponse<()>, view: &CanvasView, cards: &[Rect], kinds: &[&dyn NodeKind<()>], radius: f32) -> Self {
        for event in &response.collection.events {
            let CollectionEvent::Item(_, NodeEvent::WireEnded { from, loose: Some(at), op: None, refused: None, .. }) = event else { continue };
            if !view.rect.contains(super::to_screen(view, *at)) {
                continue;
            }
            let Some(source) = kinds.get(from.node.0 as usize) else { continue };
            let direction = source.port_direction(from.port);
            for (row, (rect, kind)) in cards.iter().zip(kinds).enumerate().rev() {
                if !rect.expand(radius + crate::graph::DOT_PORT_OFFSET).contains(*at) {
                    continue;
                }
                for port in 0..kind.port_count() {
                    let center = rect.min + kind.port_offset(port, rect.size());
                    if center.distance_sq(*at) > radius * radius {
                        continue;
                    }
                    let to = PortRef::new(NodeId::new(row as u32), port);
                    if from.node == to.node || kind.port_direction(port) == direction {
                        return Self::default();
                    }
                    return Self(Some((*from, to, direction == PortDirection::Input)));
                }
            }
        }
        Self::default()
    }

    /// Use the regular connection command for either end of a reverse drag as well.
    pub(crate) fn resolve(self, event: &NodeEvent<()>) -> Option<(PortRef, PortRef, Option<u64>)> {
        match event {
            NodeEvent::Wired { from, to, detached, .. } => Some((*from, *to, *detached)),
            NodeEvent::WireEnded { from, op: None, detached, .. } => {
                let (source, target, reverse) = self.0?;
                (*from == source).then_some(if reverse { (target, source, *detached) } else { (source, target, *detached) })
            }
            _ => None,
        }
    }
}

//! Material graph node kinds and their data colours.

use craft_behavior::IconId;
use craft_ui::{
    graph::{NodeFooter, NodeHeader, NodeKind, NodeShape, PortDirection},
    primitives::{Draw, IconSpec, PaintShape, StrokePlace, StrokeWidth, TextRun, Thumbnails},
    style::{DataColor, StyleCx, rgba_color},
};
use materialcraft_engine::{
    core::{Node, NodeId},
    eval::{NodeOutput, Port},
    nodes::PortKind,
};
use std::cell::{Cell, OnceCell};
use std::sync::{Arc, LazyLock};

use super::{NodePalette, NodeType};
use crate::{MaterialCraftApp, graph::node_colors::NodeColors, thumbs::NodeThumb};

/// The width and minimum height of a node card.
pub(crate) const NODE_W: f32 = materialcraft_engine::NODE_CARD_SIDE;
/// One point on the 144-point Graphite card, in the engine's fixed graph units.
pub(super) const GRAPH_UNIT: f32 = NODE_W / 144.0;
pub(super) const GRAPHITE_CORNERS: egui::CornerRadius = egui::CornerRadius::same(6);
pub(crate) const HEADER_HEIGHT: f32 = NODE_W / 5.0;
/// Use one silhouette for the preview, header and all edge states.
pub(super) const CARD_CORNERS: egui::CornerRadius = egui::CornerRadius::same(5);
/// The height of the resolution caption under a card.
pub(crate) const FOOTER_HEIGHT: f32 = materialcraft_engine::NODE_CAPTION_HEIGHT;
pub(crate) const DOT_DIAMETER: f32 = materialcraft_engine::DOT_NODE_DIAMETER;

/// A socket accepts either image type when its disk is split diagonally. The primary image
/// input also has a centre mark. The foreground hover repeats both independent indications.
#[derive(Clone, Copy, Default)]
pub(super) struct InputMark {
    pub(super) split: bool,
    pub(super) primary: bool,
}

impl InputMark {
    /// The accent half of the disk, shared by the card and its screen-space hover plate.
    pub(super) fn half(center: egui::Pos2, radius: f32) -> Vec<egui::Pos2> {
        static ARC: LazyLock<[egui::Vec2; 17]> = LazyLock::new(|| std::array::from_fn(|i| egui::Vec2::angled(std::f32::consts::PI * (0.25 + i as f32 / 16.0))));
        ARC.iter().map(|&v| center + v * radius).collect()
    }
}

/// The wire, target and visible socket share the same centre. Short stacks stay grouped
/// around the centre of the whole card, independent of the title's hover state.
pub(crate) fn port_y(index: usize, count: usize, height: f32) -> f32 {
    let gap = (NODE_W / 4.5).min(height / (count + 1) as f32);
    height * 0.5 + (index as f32 - (count as f32 - 1.0) * 0.5) * gap
}

/// Appearance for one visible card. The graph owns hit testing, selection and the
/// accessible ports. Its row callback runs before the kind paints the card.
#[derive(Default)]
pub(crate) struct CardFace {
    over: Cell<bool>,
    selected: Cell<bool>,
    failed: Cell<bool>,
    title_size: Cell<f32>,
}

impl CardFace {
    pub(crate) fn prepare(&self, over: bool, selected: bool, failed: bool, title_size: f32) {
        self.over.set(over);
        self.selected.set(selected);
        self.failed.set(failed);
        self.title_size.set(title_size);
    }

    /// Draw the edge after the header and preview, keeping the sockets above the edge.
    /// A failed node keeps Craft's error outline even while hovered or selected.
    pub(crate) fn finish(&self, ui: &craft_ui::contract::PaintUi<'_>, controls: egui::Rect, kind: &dyn NodeKind<()>) {
        self.finish_with(ui, controls, kind, |_| InputMark::default());
    }

    fn finish_with(&self, ui: &craft_ui::contract::PaintUi<'_>, controls: egui::Rect, kind: &dyn NodeKind<()>, mark: impl Fn(usize) -> InputMark) {
        ui.with_style(craft_theme::Variant::GHOST, |cx| {
            let draw = ui.draw();
            let mut card = controls.expand(cx.control().pad_x);
            card.min.y -= HEADER_HEIGHT;
            if let Some(footer) = kind.footer().filter(|footer| !footer.below) {
                card.max.y += (footer.height - cx.control().pad_x).max(0.0);
            }

            let colors = NodeColors::for_ports(cx);
            let dark = DataColor::new(rgba_color(colors.ground()));
            let active = self.selected.get() || self.over.get();
            if !self.failed.get() && (active || !crate::appearance::is_graphite_style(cx)) {
                let ink = if self.selected.get() {
                    cx.tokens.color.accent.indicator
                } else if self.over.get() {
                    colors.hover_outline()
                } else {
                    colors.ground()
                };
                let shape = PaintShape::Rect(card, CARD_CORNERS);
                let width = if active { StrokeWidth::Thick } else { StrokeWidth::Medium };
                draw.stroke_placed(&shape, StrokePlace::Centre, width, DataColor::new(craft_ui::style::rgba_color(ink)));
            }

            for port in 0..kind.port_count() {
                let Some(tone) = kind.port_tone(port, cx) else { continue };
                let at = card.min + kind.port_offset(port, card.size());
                let radius = port_radius(cx);
                let inner = radius * 0.75;
                let mark = mark(port);
                draw.data_fill(&PaintShape::Circle(at, radius), dark);
                draw.data_fill(&PaintShape::Circle(at, inner), tone);
                if mark.split {
                    draw.data_fill(&PaintShape::Polygon(InputMark::half(at, inner)), DataColor::new(rgba_color(colors.port(PortKind::Color))));
                }
                if mark.primary {
                    draw.data_fill(&PaintShape::Circle(at, radius * 0.25), DataColor::new(rgba_color(colors.port_primary)));
                }
            }
        });
    }

    /// Craft keeps a dot's wire endpoints interactive even when the dot is idle.
    pub(crate) fn dot_port(&self, colors: &NodeColors, active: craft_theme::Rgba) -> craft_theme::Rgba {
        if self.over.get() || self.selected.get() { active } else { colors.dot_body }
    }
}

/// Craft uses this handle's diameter when resolving a node's press and wire target.
pub(crate) fn port_radius(cx: &StyleCx<'_>) -> f32 {
    cx.tokens.size.handle.md * 0.5
}

/// Craft keeps the title for accessibility. The graph paints its own emphasis face.
pub(crate) fn node_header(tone: craft_theme::Rgba) -> NodeHeader {
    NodeHeader::new(DataColor::new(rgba_color(tone)), HEADER_HEIGHT).ink(DataColor::new(egui::Color32::TRANSPARENT))
}

/// Size the title and port labels once in display pixels. Craft rasterises at the
/// layer zoom, so return the corresponding size in graph units.
pub(crate) fn title_size(cx: &StyleCx<'_>, zoom: f32, material: bool) -> f32 {
    let graphite = crate::appearance::is_graphite_style(cx);
    let height = if graphite { HEADER_HEIGHT * 0.5 } else { HEADER_HEIGHT * 0.46 };
    let size = cx.tokens.typography.caption.size.min(height);
    let mut screen = size * zoom;
    if graphite {
        let pixels = cx.frame_ctx().pixels_per_point();
        if screen * pixels >= 1.0 {
            screen = (screen * pixels).round() / pixels;
        }
    }
    if material {
        let (least, most) = super::canvas::node_text(zoom).title;
        screen = screen.clamp(least, most);
    }
    screen / zoom
}

impl CardFace {
    /// Keep the title above the inline controls, with their horizontal padding.
    pub(crate) fn paint_title(
        &self,
        ui: &craft_ui::contract::PaintUi<'_>,
        controls: egui::Rect,
        title: &str,
        ink: impl FnOnce(&StyleCx<'_>) -> craft_theme::Rgba,
    ) {
        use craft_ui::style::TypeRole;
        ui.with_style(craft_theme::Variant::GHOST, |cx| {
            let bottom = controls.top() - cx.control().pad_x;
            let band = egui::Rect::from_x_y_ranges(controls.x_range(), bottom - HEADER_HEIGHT..=bottom);
            let scale = self.title_size.get() / cx.tokens.typography.body_strong.size;
            let run = TextRun::new(title).role(TypeRole::BodyStrong).size_scale(scale).elide();
            ui.draw().text(band, &run.data_color(DataColor::new(craft_ui::style::rgba_color(ink(cx)))));
        });
    }
}

/// Leave space between the move handle and each connector, including its hover rim.
/// This offset also sets the wire anchor and drag target in all three editors.
pub(crate) const DOT_PORT_OFFSET: f32 = NODE_W * 0.1;

/// Paints a dot inside its selection and error outlines.
pub(crate) fn paint_dot(draw: &Draw<'_>, rect: egui::Rect, face: &CardFace, cx: &StyleCx<'_>) {
    let colors = cx.token_group::<NodeColors>();
    let rim = if face.selected.get() { colors.hover_outline() } else { colors.ground() };
    let radius = rect.width() * 0.5;
    let center = if face.over.get() { colors.dot_hover } else { colors.dot_body };
    draw.data_fill(&PaintShape::Circle(rect.center(), radius), DataColor::new(rgba_color(rim)));
    draw.data_fill(&PaintShape::Circle(rect.center(), radius * 0.75), DataColor::new(rgba_color(center)));
}

/// A material graph node rendered by the framework graph.
pub(crate) struct MaterialKind {
    title: String,
    def: String,
    ins: Arc<[Port]>,
    outs: Arc<[Port]>,
    primary: Option<usize>,
    graphite: bool,
    footer: Option<String>,
    tooltip: Option<String>,
    preview_port: usize,
    texture: OnceCell<Option<(egui::TextureId, egui::Rect)>>,
    pub(super) face: CardFace,
    pub(super) dragging: Cell<bool>,
    rendered: Option<Arc<Vec<NodeOutput>>>,
    value: Option<String>,
    status: Option<String>,
    dot: bool,
    disabled: bool,
}

impl NodeKind<()> for MaterialKind {
    fn title(&self) -> &str {
        &self.title
    }
    fn port_count(&self) -> usize {
        self.ins.len() + self.outs.len()
    }
    fn port_name(&self, port: usize) -> String {
        self.ins.get(port).or_else(|| self.outs.get(port.saturating_sub(self.ins.len()))).map_or_else(String::new, |p| p.label.clone())
    }
    fn port_direction(&self, port: usize) -> PortDirection {
        if port < self.ins.len() { PortDirection::Input } else { PortDirection::Output }
    }
    fn port_offset(&self, port: usize, size: egui::Vec2) -> egui::Vec2 {
        let input = port < self.ins.len();
        let (count, index) = if input { (self.ins.len(), port) } else { (self.outs.len(), port - self.ins.len()) };
        if self.dot {
            return egui::vec2(if input { -DOT_PORT_OFFSET } else { size.x + DOT_PORT_OFFSET }, size.y * 0.5);
        }

        egui::vec2(if input { 0.0 } else { size.x }, port_y(index, count, size.y))
    }
    fn port_tone(&self, port: usize, cx: &StyleCx<'_>) -> Option<DataColor> {
        let socket = self.ins.get(port).or_else(|| self.outs.get(port.saturating_sub(self.ins.len())))?;
        let colors = NodeColors::for_ports(cx);
        let tone = match socket.kind {
            PortKind::Any if port < self.ins.len() => colors.port(PortKind::Gray),
            // A generic image input accepts both types. Its output has a concrete
            // type once evaluated, including on the GPU where no readback is needed.
            PortKind::Any => match self.rendered.as_ref().and_then(|images| images.get(port - self.ins.len())).and_then(|output| output.image_info()) {
                Some((_, materialcraft_engine::image::Kind::Gray)) => colors.port(PortKind::Gray),
                Some(_) => colors.port(PortKind::Color),
                None => colors.port(PortKind::Any),
            },
            PortKind::Value => colors.value_port(socket.value_type, false),
            kind => colors.port(kind),
        };
        Some(DataColor::new(rgba_color(if self.dot { self.face.dot_port(&colors, tone) } else { tone })))
    }

    fn header(&self, cx: &StyleCx<'_>) -> Option<NodeHeader> {
        if self.dot {
            return None;
        }

        let palette = NodePalette::from_style(cx);
        let tone = palette.tone(NodeType::Material(&self.def));
        let header = node_header(tone);
        Some(if self.dragging.get() { header } else { header.overlay() })
    }

    fn controls(&self, ui: &mut craft_ui::contract::PaintUi<'_>, rect: egui::Rect) -> Option<()> {
        if self.dragging.get() || !self.face.over.get() {
            self.face.paint_title(ui, rect, &self.title, |cx| {
                let palette = NodePalette::from_style(cx);
                let tone = palette.tone(NodeType::Material(&self.def));
                if self.graphite {
                    palette.swatch_ink(tone, cx)
                } else if matches!(self.def.as_str(), "fx_map" | "pixel_processor" | "value_processor")
                    && craft_theme::contrast_ratio(tone, craft_theme::Rgba::WHITE) >= craft_theme::non_text_contrast_min(cx.contrast())
                {
                    cx.token_group::<NodeColors>().header_title()
                } else {
                    palette.material_title_ink(tone, cx.contrast())
                }
            });
        }
        self.face.finish_with(ui, rect, self, |port| self.input_mark(port));
        None
    }
    fn footer(&self) -> Option<NodeFooter<'_>> {
        self.footer.as_deref().map(|text| {
            let caption = NodeFooter::new(text, FOOTER_HEIGHT);
            if self.graphite { caption } else { caption.below() }
        })
    }
    fn shape(&self) -> NodeShape {
        if self.dot { NodeShape::Dot } else { NodeShape::Card }
    }
    fn tooltip(&self) -> Option<String> {
        self.tooltip.clone()
    }

    fn paint_body(&self, draw: &Draw<'_>, rect: egui::Rect, cx: &StyleCx<'_>) {
        if self.dot {
            paint_dot(draw, rect, &self.face, cx);
            if let Some(status) = &self.status {
                Self::paint_status(draw, rect, cx, status);
            }
            return;
        }

        // A fixed header gives Craft a shorter body. Keep the preview under it
        // at the same size and position it had before the drag.
        let mut rect = rect;
        if self.dragging.get() {
            rect.min.y -= HEADER_HEIGHT;
        }
        if let Some((id, uv)) = self.texture.get().copied().flatten() {
            // A long list of ports can lengthen the card. Keep the thumbnail square.
            let rect = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.width().min(rect.height())));
            if self.disabled {
                draw.faded(1.0 - craft_theme::Opacity::DISABLED, |draw| draw.texture(rect, id, uv));
            } else {
                draw.texture(rect, id, uv);
            }
        } else {
            // Only thumbnails extend underneath the title band
            let mut body = rect;
            body.min.y += HEADER_HEIGHT;
            if let Some(value) = &self.value {
                super::value_text::paint_card_text(draw, body, cx, value, None);
            } else if let Some(status) = &self.status {
                Self::paint_status(draw, body, cx, status);
            } else if let Some(icon) = NodeType::Material(&self.def).icon() {
                let side = cx.tokens.size.control.md.min(body.width()).min(body.height());
                let glyph = IconSpec::svg(icon);
                let glyph = if let Some(ink) = NodePalette::card_ink(cx) { glyph.color(ink) } else { glyph };
                draw.icon(egui::Rect::from_center_size(body.center(), egui::Vec2::splat(side)), &glyph);
            }
        }
    }
}

impl MaterialKind {
    pub(super) fn input_mark(&self, index: usize) -> InputMark {
        InputMark { split: self.ins.get(index).is_some_and(|port| port.kind == PortKind::Any), primary: self.primary == Some(index) }
    }

    fn paint_status(draw: &Draw<'_>, rect: egui::Rect, cx: &StyleCx<'_>, status: &str) {
        let icon = if status == "warning" { "warning" } else { "hourglass-medium" };
        let side = cx.tokens.size.control.md.min(rect.width()).min(rect.height());
        draw.icon(egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side)), &IconSpec::svg(IconId::new(icon)));
    }

    /// Card, wire and automation port indices all list inputs before outputs.
    pub(super) fn ports(&self) -> impl Iterator<Item = (&Port, bool)> {
        self.ins.iter().map(|port| (port, false)).chain(self.outs.iter().map(|port| (port, true)))
    }

    /// Build the graph face from a node and the evaluated port lists.
    pub(super) fn new(app: &MaterialCraftApp, node: &Node, ins: Arc<[Port]>, outs: Arc<[Port]>, graphite: bool) -> Self {
        let result = crate::cook::display_node(app, node.id);

        // A graph instance may expose values before its first image. The caption and thumbnail
        // describe the same output, including its own precision
        let preview_port = result.and_then(|r| r.outputs.iter().position(|output| !output.is_value())).unwrap_or(0);

        // A failed cook's fallback image or value must leave the warning visible
        let output = result.filter(|r| r.error.is_none()).and_then(|r| r.outputs.get(preview_port));
        // Values already appear in the body. Only image outputs have a size and pixel format.
        let value = output.and_then(NodeOutput::ready_value).map(super::value_text::value_text).filter(|text| !text.trim().is_empty());
        let format = output.filter(|_| app.ui.prefs.display_node_format).and_then(|output| {
            let ([w, h], kind) = output.image_info()?;
            let bits = result?.output_base(preview_port)?.format.bits();
            let channels = if kind == materialcraft_engine::image::Kind::Gray { "L" } else { "C" };
            Some(format!("{w}x{h} - {channels}{bits}"))
        });

        // Lead with the last cook time so it survives caption clipping
        let timing = result.filter(|_| app.ui.prefs.display_timings).map(|r| format!("{:.1} ms", r.ms));
        let footer = match (format, timing) {
            (Some(format), Some(timing)) => Some(format!("{timing} · {format}")),
            (format, timing) => format.or(timing),
        };

        let status = result
            .map(|r| if r.error.is_some() { "warning".to_string() } else { "".to_string() })
            .filter(|s| !s.is_empty())
            .or_else(|| result.is_none().then(|| "hourglass".to_string()));
        let title = super::node_style::node_label(node);
        let tooltip = tooltip(app, node);
        // Value inputs can precede images. Respect the explicit main input (e.g. Blend's
        // background), otherwise mark the first image rather than a parameter.
        let primary = materialcraft_engine::nodes::find(&node.def)
            .and_then(|definition| definition.primary_input)
            .and_then(|id| ins.iter().position(|port| port.id == id))
            .or_else(|| ins.iter().position(|port| port.kind != PortKind::Value));
        Self {
            title,
            def: node.def.clone(),
            graphite,
            ins,
            outs,
            primary,
            footer,
            tooltip,
            preview_port,
            texture: OnceCell::new(),
            face: CardFace::default(),
            dragging: Cell::new(false),
            rendered: result.map(|r| r.outputs.clone()),
            value,
            status,
            dot: node.def == "dot",
            disabled: node.disabled,
        }
    }

    /// Request a node picture only when the graph builds its visible row.
    pub(crate) fn prepare_thumbnail(&self, app: &MaterialCraftApp, ctx: &egui::Context, id: NodeId, store: &Thumbnails<NodeThumb>) {
        if self.dot || self.status.as_deref() == Some("warning") {
            return;
        }

        self.texture.get_or_init(|| {
            let result = crate::cook::display_node(app, id)?;
            let output = result.outputs.get(self.preview_port)?;
            if let NodeOutput::DeviceValue(value) = output {
                if app.ui.prefs.display_node_format || app.graph.inspected_node == Some(id) {
                    let ctx = ctx.clone();
                    value.request_host(move || ctx.request_repaint());
                }
                return None;
            }

            if !super::node_style::shows_preview(&self.outs) {
                return None;
            }

            output.image_info()?;
            let key = NodeThumb { cook: result.key, port: self.preview_port };
            let state = app.thumbs.node_face(ctx, store, &key, output);
            state.shown().map(|texture| (texture.id, texture.uv()))
        });
    }

    /// A card starts at `pos` and grows down to fit its interface. A Dot is centred on `pos`.
    pub(crate) fn rect(&self, pos: [f32; 2]) -> egui::Rect {
        let position = egui::pos2(pos[0], pos[1]);
        if self.dot {
            return egui::Rect::from_center_size(position, egui::vec2(DOT_DIAMETER, DOT_DIAMETER));
        }

        // The alignment commands already reserve a caption below every card. Bring it inside the
        // outline even before the cook completes, so a caption appearing never moves a socket
        let caption = if self.graphite { FOOTER_HEIGHT } else { 0.0 };
        let height = materialcraft_engine::node_card_height(self.ins.len(), self.outs.len()) + caption;
        egui::Rect::from_min_size(position, egui::vec2(NODE_W, height))
    }
}

/// The localized description of a node or its cook error.
fn tooltip(app: &MaterialCraftApp, node: &Node) -> Option<String> {
    if let Some(error) = crate::cook::display_node(app, node.id).and_then(|result| result.error.as_ref()) {
        return Some(error.clone());
    }
    // The hint names the node over its description.
    let description = materialcraft_engine::nodes::find(&node.def).map(|definition| crate::i18n::tr(definition.description).to_string());
    description.filter(|text| !text.is_empty()).map(|text| format!("{}\n{text}", super::node_style::node_label(node)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn node_format_omits_empty_values_and_failed_image_fallbacks() {
        fn card(app: &MaterialCraftApp, id: NodeId) -> MaterialKind {
            let graph = app.session.graph().unwrap();
            let node = graph.node(id).unwrap();
            let (inputs, outputs) = materialcraft_engine::eval::ports(&app.session.pkg, graph, node);
            MaterialKind::new(app, node, inputs.into(), outputs.into(), true)
        }

        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
        let text = json!({"def": "input_value", "params": {"default": {"t": "text", "v": ""}}});
        let empty = NodeId(app.run("graph.node.add", text).unwrap()["id"].as_u64().unwrap());
        let image = NodeId(app.run("graph.node.add", json!({"def": "uniform"})).unwrap()["id"].as_u64().unwrap());
        app.session.cook();

        assert!(app.session.cooked.nodes[&empty].outputs[0].is_value());
        assert!(card(&app, empty).footer().is_none());
        let result = &app.session.cooked.nodes[&image];
        let ([w, h], _) = result.outputs[0].image_info().unwrap();
        let bits = result.output_base(0).unwrap().format.bits();
        assert_eq!(card(&app, image).footer().unwrap().text, format!("{w}x{h} - C{bits}"));

        // Timings remain available independently of an image format.
        app.ui.prefs.display_timings = true;
        assert!(card(&app, empty).footer().unwrap().text.ends_with(" ms"));
        app.ui.prefs.display_timings = false;

        // Simulate a failed cook retaining an earlier image or scalar
        app.session.cooked.nodes.get_mut(&empty).unwrap().outputs = Arc::new(vec![NodeOutput::Value(materialcraft_engine::core::Value::Float(1.0))]);
        for id in [image, empty] {
            app.session.cooked.nodes.get_mut(&id).unwrap().error = Some("Cook failed".into());
            let failed = card(&app, id);
            assert!(failed.footer().is_none() && failed.value.is_none());
            assert_eq!(failed.tooltip().as_deref(), Some("Cook failed"));
        }
    }
}

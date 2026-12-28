use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, Weak};

use craft_texture::{Image, Kind};
use materialcraft_core::{GraphData, MaterialChannel, NodeId, Package};
use materialcraft_eval::NodeOutput;
use materialcraft_geom::view::Shader;
use serde::{Deserialize, Serialize};

use crate::{MaterialSource, Session};

mod scalars;
pub use scalars::MaterialScalars;

/// Automatic graph outputs with explicit channel overrides
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialPreview {
    pub graph: Option<usize>,
    pub channels: BTreeMap<MaterialChannel, MaterialSource>,
}

struct Binding {
    channel: MaterialChannel,
    source: MaterialSource,
    port: Option<usize>,
    mask: &'static str,
}

/// Only the graph topology and assignments determine ports. Images and their cook keys are read live.
pub(crate) struct MaterialBindings {
    preview: MaterialPreview,
    graphs: Vec<Weak<GraphData>>,
    sources: BoundSources,
}

#[derive(Clone)]
struct BoundSources {
    channels: Arc<[Binding]>,
    scalars: Arc<[scalars::ScalarBinding]>,
    model: Option<Shader>,
}

impl MaterialPreview {
    /// The declared shader of the graph that supplies the panel's material.
    pub fn graph_model(&self, package: &Package) -> Option<Shader> {
        let index = self.graph.or_else(|| self.channels.values().next().map(|source| source.graph))?;
        let graph = package.graphs.get(index).filter(|graph| graph.function.is_none())?;
        Shader::from_id(&graph.material_model)
    }

    /// The generic metallic model needs the layered shader for these connected weights.
    /// Keep the authored model, including any specialized shader, unchanged in the graph.
    pub fn preview_model(&self, package: &Package, images: &BTreeMap<MaterialChannel, MaterialSource>) -> Option<Shader> {
        let declared = self.graph_model(package)?;
        if declared != Shader::MetallicRoughness {
            return Some(declared);
        }
        let layers = [MaterialChannel::AnisotropyLevel, MaterialChannel::SheenOpacity, MaterialChannel::CoatOpacity, MaterialChannel::Scattering];
        let connected = layers
            .iter()
            .filter_map(|role| images.get(role))
            .any(|source| package.graphs.get(source.graph).is_some_and(|graph| graph.input_of(source.node, "input").is_some()));
        Some(if connected { Shader::OpenPbr } else { declared })
    }

    pub fn for_graph(package: &Package, graph: usize) -> Self {
        Self { graph: package.graphs.get(graph).filter(|graph| graph.function.is_none()).map(|_| graph), channels: BTreeMap::new() }
    }

    pub fn sources(&self, package: &Package) -> BTreeMap<MaterialChannel, MaterialSource> {
        let mut sources = BTreeMap::new();
        if let Some(index) = self.graph
            && let Some(graph) = package.graphs.get(index)
        {
            for node in graph.nodes.iter().filter(|node| node.def == "output") {
                let source = MaterialSource { graph: index, node: node.id, port: "output".into() };
                if source.is_image(package) {
                    for usage in node.usage_bindings() {
                        if let Some(channel) = MaterialChannel::from_usage(&usage.name)
                            && MaterialSource::component_mask(&usage).is_some()
                        {
                            sources.entry(channel).or_insert_with(|| source.clone());
                        }
                    }
                }
            }
        }
        sources.extend(self.channels.clone());
        sources
    }

    pub fn graphs(&self) -> BTreeSet<usize> {
        self.graph.into_iter().chain(self.channels.values().map(|source| source.graph)).collect()
    }

    pub(crate) fn remove_graph(&mut self, graph: usize) {
        self.graph = self.graph.filter(|index| *index != graph).map(|index| if index > graph { index - 1 } else { index });
        self.channels.retain(|_, source| source.graph != graph);
        for source in self.channels.values_mut() {
            if source.graph > graph {
                source.graph -= 1;
            }
        }
    }
}

fn mask_for(source: &MaterialSource, package: &Package, channel: MaterialChannel) -> &'static str {
    source.usage(package, channel).as_ref().and_then(MaterialSource::component_mask).unwrap_or("RGBA")
}

/// Keep the full source available for 2D, exports and assignments to other channels.
fn extract(image: &Image, mask: &str, cancel: Option<&AtomicBool>) -> Option<NodeOutput> {
    let kind = if mask.len() == 1 { Kind::Gray } else { Kind::Color };
    let component = "RGBA".find(mask)?;
    let mut samples = Vec::new();
    let pixels = (image.width() as usize).checked_mul(image.height() as usize)?;
    samples.try_reserve_exact(pixels.checked_mul(if kind == Kind::Gray { 1 } else { 4 })?).ok()?;
    for y in 0..i64::from(image.height()) {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return None;
        }
        for x in 0..i64::from(image.width()) {
            let pixel = image.get(x, y, false);
            if kind == Kind::Gray {
                samples.push(pixel[component]);
            } else {
                samples.extend_from_slice(&[pixel[0], pixel[1], if mask == "RGB" { pixel[2] } else { 0.0 }, 1.0]);
            }
        }
    }
    let image = Image::from_data(image.width(), image.height(), kind, samples, &craft_texture::Limits::default()).ok()?;
    Some(NodeOutput::Image(image))
}

fn channel_plane<'a>(cooked: &'a materialcraft_eval::Cooked, node: NodeId, port: usize, mask: &'static str) -> Option<&'a NodeOutput> {
    let output = cooked.nodes.get(&node)?.outputs.get(port)?;
    if mask == "RGBA" {
        return Some(output);
    }
    let plane = cooked.material_planes.get(&(node, mask))?;
    if let Some(ready) = plane.get() {
        return ready.as_ref();
    }
    let image = output.as_image()?;
    plane.get_or_init(|| extract(image, mask, None)).as_ref()
}

/// Prepare the first automatic assignments in the worker. A later explicit choice can use
/// another output without cooking the graph again. Repeated usages share the same plane.
pub(crate) fn prepare_planes(package: &Package, graph: usize, cooked: &mut materialcraft_eval::Cooked, material: bool, cancel: Option<&AtomicBool>) {
    if cooked.cancelled {
        return;
    }
    let Some(graph) = package.graphs.get(graph) else {
        return;
    };
    let mut assigned = BTreeSet::new();
    for node in graph.nodes.iter().filter(|node| node.def == "output") {
        for usage in node.usage_bindings() {
            let Some(channel) = MaterialChannel::from_usage(&usage.name) else { continue };
            let Some(mask) = MaterialSource::component_mask(&usage) else { continue };
            let active = material && assigned.insert(channel);
            if mask != "RGBA" {
                let plane = cooked.material_planes.entry((node.id, mask)).or_default();
                if active
                    && plane.get().is_none()
                    && let Some(image) = cooked.nodes.get(&node.id).and_then(|n| n.outputs.first()).and_then(NodeOutput::as_image)
                {
                    plane.get_or_init(|| extract(image, mask, cancel));
                    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                        cooked.cancelled = true;
                        return;
                    }
                }
            }
        }
    }
}

/// Scene units across a built-in mesh: a meter
const MESH_SIZE: f32 = 100.0;

impl Session {
    fn material_bindings(&self) -> BoundSources {
        let mut held = self.material_bindings.lock().unwrap_or_else(PoisonError::into_inner);
        let graphs = &self.pkg.graphs;
        if let Some(old) = held.as_ref()
            && old.preview == self.material_preview
            && old.graphs.len() == graphs.len()
            && old.graphs.iter().zip(graphs).all(|(snapshot, graph)| std::ptr::eq(snapshot.as_ptr(), &**graph))
        {
            return old.sources.clone();
        }
        let images = self.material_preview.sources(&self.pkg);
        let model = self.material_preview.preview_model(&self.pkg, &images);
        let scalars = self.material_preview.scalar_bindings(&self.pkg, &images);
        let bindings: Arc<[_]> = images
            .into_iter()
            .map(|(channel, source)| {
                let port = source.port_index(&self.pkg);
                let mask = mask_for(&source, &self.pkg, channel);
                Binding { channel, source, port, mask }
            })
            .collect();
        let sources = BoundSources { channels: bindings, scalars, model };
        *held = Some(MaterialBindings {
            preview: self.material_preview.clone(),
            graphs: graphs.iter().map(|graph| graph.weak_snapshot()).collect(),
            sources: sources.clone(),
        });
        sources
    }

    /// The shader to use while following the current material graph.
    pub fn preview_model(&self) -> Option<Shader> {
        self.material_bindings().model
    }

    /// The 3D view as it renders. With `physical_size` on, the material is sized by the physical
    /// size of the graph it comes from: a graph a meter wide covers the mesh once, one half a
    /// meter wide twice
    pub fn rendered_view3d(&self) -> crate::View3d {
        self.rendered_view3d_for(&self.material_preview, &self.pkg)
    }

    /// Apply the physical scale of the material displayed by a particular view.
    pub fn rendered_view3d_for(&self, material: &MaterialPreview, package: &Package) -> crate::View3d {
        let current = std::ptr::eq(package, &self.pkg);
        let (model, scalars) = if current && material == &self.material_preview {
            let bindings = self.material_bindings();
            (bindings.model, MaterialScalars::resolve(&bindings.scalars, self))
        } else {
            let images = material.sources(package);
            let scalars = if current { MaterialScalars::resolve(&material.scalar_bindings(package, &images), self) } else { MaterialScalars::default() };
            (material.preview_model(package, &images), scalars)
        };
        self.rendered_view3d_with_inputs(material, package, model, &scalars)
    }

    /// A pinned view retains its graph values alongside the images while another document is active.
    pub fn rendered_view3d_with_inputs(
        &self,
        material: &MaterialPreview,
        package: &Package,
        model: Option<Shader>,
        scalars: &MaterialScalars,
    ) -> crate::View3d {
        let mut view = self.view3d.clone();
        if view.follow_graph_model
            && let Some(model) = model
        {
            view.shader = model;
        }
        scalars.apply_to(&mut view);
        if !view.physical_size {
            return view;
        }

        let graph = material.graph.or_else(|| material.channels.values().next().map(|source| source.graph));
        let Some([width, height, _]) = graph.and_then(|index| package.graphs.get(index)).map(|graph| graph.physical_size) else { return view };

        // A graph without a physical size leaves the material as it is
        let (lowest, highest) = (*crate::View3d::REPEATS.start(), *crate::View3d::REPEATS.end());
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            view.uv_scale = [(view.uv_scale[0] * MESH_SIZE / width).clamp(lowest, highest), (view.uv_scale[1] * MESH_SIZE / height).clamp(lowest, highest)];
        }
        view
    }

    /// Show a material graph on open, retaining the material while editing functions
    pub(crate) fn open_material_preview(&mut self) {
        if self.view_outputs_on_open && self.graph().is_ok_and(|graph| graph.function.is_none()) {
            self.material_preview = MaterialPreview::for_graph(&self.pkg, self.graph);
        }
        self.select_cooked_graph();
    }

    /// Node identifiers are local to a graph. Only a preview published for this graph can fill its editor.
    pub(crate) fn select_cooked_graph(&mut self) {
        if self.cooked_graph == Some(self.graph) {
            return;
        }

        self.preview_generation = self.preview_generation.wrapping_add(1);
        let selected = self.material_cooked.remove(&self.graph);
        let keep = self.material_preview.graphs();
        self.material_cooked.retain(|graph, _| keep.contains(graph));
        let old = std::mem::take(&mut self.cooked);
        if let Some(graph) = self.cooked_graph.take().filter(|graph| keep.contains(graph)) {
            self.material_cooked.insert(graph, old);
        }

        if let Some(cooked) = selected {
            self.cooked = cooked;
            self.cooked_graph = Some(self.graph);
        }
    }

    pub(crate) fn clear_preview_results(&mut self) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.cooked = Default::default();
        self.cooked_graph = None;
        self.material_cooked.clear();
    }

    /// Published pixels can change between edits when a background cook finishes.
    pub fn preview_generation(&self) -> u64 {
        self.preview_generation
    }

    /// Release results no longer needed by either preview panel without disturbing the editor.
    pub fn retain_background_previews(&mut self, graphs: &BTreeSet<usize>) {
        let previous = self.material_cooked.len();
        self.material_cooked.retain(|graph, _| graphs.contains(graph));
        if self.material_cooked.len() != previous {
            self.preview_generation = self.preview_generation.wrapping_add(1);
        }
    }

    pub fn material_image(&self, source: &MaterialSource) -> Option<&Image> {
        self.material_output(source)?.as_image()
    }

    /// The cooked port of an explicit channel source, including a device-resident image.
    pub fn material_output(&self, source: &MaterialSource) -> Option<&NodeOutput> {
        let port = source.port_index(&self.pkg)?;
        let cooked = self.preview_cooked(source.graph)?;
        cooked.nodes.get(&source.node)?.outputs.get(port)
    }

    /// Material view of this port, with its channel-specific component mask applied.
    pub fn channel_output(&self, channel: MaterialChannel, source: &MaterialSource) -> Option<&NodeOutput> {
        channel_plane(self.preview_cooked(source.graph)?, source.node, source.port_index(&self.pkg)?, mask_for(source, &self.pkg, channel))
    }

    /// Last published preview for a graph in the active package, including additional displayed graphs.
    pub fn preview_cooked(&self, graph: usize) -> Option<&materialcraft_eval::Cooked> {
        if self.cooked_graph == Some(graph) { Some(&self.cooked) } else { self.material_cooked.get(&graph) }
    }

    /// Assigned image channels, including sources outside the open graph
    pub fn material_maps(&self) -> Vec<(&'static str, &Image)> {
        self.material_bindings()
            .channels
            .iter()
            .filter_map(|binding| {
                let cooked = self.preview_cooked(binding.source.graph)?;
                Some((binding.channel.id(), channel_plane(cooked, binding.source.node, binding.port?, binding.mask)?.as_image()?))
            })
            .collect()
    }

    /// Nodes in this graph assigned to the material, including while their images are cooking.
    pub fn material_source_nodes(&self, graph: usize) -> BTreeSet<NodeId> {
        self.material_bindings().channels.iter().filter(|binding| binding.source.graph == graph).map(|binding| binding.source.node).collect()
    }

    /// Unmasked channels retain the original device-backed pixels.
    pub fn material_outputs(&self) -> Vec<(&'static str, &NodeOutput)> {
        self.material_bindings()
            .channels
            .iter()
            .filter_map(|binding| {
                let cooked = self.preview_cooked(binding.source.graph)?;
                let output = channel_plane(cooked, binding.source.node, binding.port?, binding.mask)?;
                output.image_info()?;
                Some((binding.channel.id(), output))
            })
            .collect()
    }

    /// A source's identity, selected port and cooked content
    pub fn material_source_key(&self, source: &MaterialSource) -> u64 {
        self.source_key_at(source, source.port_index(&self.pkg), "RGBA")
    }

    pub fn channel_source_key(&self, channel: MaterialChannel, source: &MaterialSource) -> u64 {
        self.source_key_at(source, source.port_index(&self.pkg), mask_for(source, &self.pkg, channel))
    }

    fn source_key_at(&self, source: &MaterialSource, port: Option<usize>, mask: &str) -> u64 {
        let result = self.preview_cooked(source.graph).and_then(|cooked| cooked.nodes.get(&source.node));
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (source, port, mask, result.map(|result| result.key)).hash(&mut hash);
        hash.finish()
    }

    /// The current source and cook key for one assignment, as used for displacement.
    pub fn material_channel_key(&self, channel: MaterialChannel) -> Option<u64> {
        let bindings = self.material_bindings();
        let binding = bindings.channels.iter().find(|binding| binding.channel == channel)?;
        Some(self.source_key_at(&binding.source, binding.port, binding.mask))
    }

    /// Assignment and cooked content both invalidate the rendered preview
    pub fn material_key(&self) -> u64 {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let bindings = self.material_bindings();
        MaterialScalars::resolve(&bindings.scalars, self).hash(&mut hash);
        for binding in bindings.channels.iter() {
            (binding.channel, self.source_key_at(&binding.source, binding.port, binding.mask)).hash(&mut hash);
        }
        hash.finish()
    }
}

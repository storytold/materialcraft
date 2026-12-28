//! Embedded MaterialCraft projects for the New dialog, CLI and headless sessions.
mod catalog;
mod starter;

use crate::{EngineError, Result};
pub use catalog::{CatalogEntry, TemplateSource, catalog};
pub(crate) use catalog::{instantiate, resolve};
use materialcraft_core::Graph;
use materialcraft_formats::project;
pub use starter::{CATEGORIES, STARTERS, Starter, starter};

/// Opaque sample cases for clients exercising the older material template API.
pub const TEMPLATES: &[(&str, &str)] = &[("empty", "Empty"), ("layered", "Base"), ("standard", "Metallic Roughness"), ("layered_direction", "Anisotropy")];

pub fn valid_name(name: &str) -> bool {
    crate::folder_path::name(name).is_ok()
}

pub fn template(id: &str, name: &str, size_log2: u32) -> Result<Graph> {
    let entry = starter(id).ok_or_else(|| EngineError::Other(format!("unknown template `{id}`")))?;
    let mut graph = match entry.id {
        "package" => return Err(EngineError::Other("an empty package has no graph".into())),
        "function" => {
            let mut graph = Graph::new(name);
            graph.function = Some(Default::default());
            return Ok(graph);
        }
        "empty" => Graph::new(name),
        _ => read_project(entry, name)?,
    };
    let side = size_log2.min(materialcraft_core::MAX_SIZE_LOG2);
    graph.size = [side, entry.linked_height(1 << side).ilog2()];
    Ok(graph)
}

/// Starters are single, self-contained graphs. Never drop helpers or assets
/// silently if an edited starter no longer satisfies that contract.
fn read_project(entry: &Starter, name: &str) -> Result<Graph> {
    let file = format!("{}.mcraft", entry.id);
    let read = project::read(entry.archive, &file)?;
    if !read.warnings.is_empty() {
        return Err(EngineError::Other(format!("Cannot load {file}: {}", read.warnings.join(", "))));
    }
    let [source] = read.pkg.graphs.as_slice() else {
        return Err(EngineError::Other(format!("Expected a single graph in {file}")));
    };
    if !read.pkg.resources.is_empty() || source.function.is_some() || source.instances().next().is_some() {
        return Err(EngineError::Other(format!("Expected a self-contained material graph in {file}")));
    }
    let mut graph = source.clone();
    graph.name = name.into();
    // Use the new graph's own name in Explorer and graph tabs.
    graph.attributes.label.clear();
    Ok(graph)
}

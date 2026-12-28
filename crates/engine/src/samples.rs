//! Embedded MaterialCraft projects for the New dialog, CLI and headless sessions.
mod catalog;
mod starter;

use crate::{EngineError, Result};
pub use catalog::{CatalogEntry, TemplateSource, catalog};
pub(crate) use catalog::{instantiate, resolve};
use materialcraft_core::{Graph, Package};
use materialcraft_formats::project;
pub use starter::{CATEGORIES, STARTERS, Starter, starter};

/// Opaque sample cases for clients exercising the older material template API.
pub const TEMPLATES: &[(&str, &str)] = &[("empty", "Empty"), ("layered", "Base"), ("standard", "Metallic Roughness"), ("layered_direction", "Anisotropy")];

pub fn valid_name(name: &str) -> bool {
    crate::folder_path::name(name).is_ok()
}

/// Inspect the starter's root. Use `template_package` when cooking or saving so private helpers travel with it.
pub fn template(id: &str, name: &str, size_log2: u32) -> Result<Graph> {
    template_package(id, name, size_log2)?.graphs.pop().ok_or_else(|| EngineError::Other(format!("No root graph in template `{id}`")))
}

/// Build a single editable root with any graph instances backed by private archive members.
pub fn template_package(id: &str, name: &str, size_log2: u32) -> Result<Package> {
    let entry = starter(id).ok_or_else(|| EngineError::Other(format!("unknown template `{id}`")))?;
    let mut package = match entry.id {
        "package" => return Err(EngineError::Other("an empty package has no graph".into())),
        "function" | "empty" => {
            let mut package = Package::new(name);
            let mut graph = Graph::new(name);
            if entry.id == "function" {
                graph.function = Some(Default::default());
            }
            package.graphs.push(graph);
            package
        }
        _ => read_project(entry)?,
    };
    let graph = package.graph_mut(0)?;
    graph.name = name.into();
    // Use the new graph's own name in Explorer and graph tabs.
    graph.attributes.label.clear();
    if graph.function.is_none() {
        let side = size_log2.min(materialcraft_core::MAX_SIZE_LOG2);
        graph.size = [side, entry.linked_height(1 << side).ilog2()];
    }
    Ok(package)
}

/// A starter is self-contained. A missing graph or a dependency outside the archive is an error.
fn read_project(entry: &Starter) -> Result<Package> {
    let file = format!("{}.mcraft", entry.id);
    let archive = project::unpack(entry.archive)?;
    // A user can open a different archive with the very same filename before or after creating this graph.
    let identity = format!("starter://{file}");
    let read = project::read_files(&archive, &identity, None, &|_| None)?;
    if !read.warnings.is_empty() {
        return Err(EngineError::Other(format!("Cannot load {file}: {}", read.warnings.join(", "))));
    }
    let mut package = read.pkg;
    let [source] = package.graphs.as_slice() else {
        return Err(EngineError::Other(format!("Expected a single graph in {file}")));
    };
    // Archive reads keep an alias for the root. The editable root must never call that snapshot.
    let prefix = project::dependency_prefix(&identity);
    package.dependencies.remove(&format!("{prefix}{}", archive.entry));
    let complete = |owner: &Package| {
        owner.resources.is_empty()
            && crate::linked_packages::references(owner).all(|path| path.starts_with(&prefix) && package.dependencies.contains_key(path))
            && owner.graphs.iter().flat_map(Graph::instances).all(|instance| {
                let target = if instance.package.is_empty() { Some(owner) } else { package.dependencies.get(&instance.package).map(AsRef::as_ref) };
                target.is_some_and(|package| package.graph_by_name(&instance.graph).is_some())
            })
    };
    if source.function.is_some() || !complete(&package) || !package.dependencies.values().all(|dependency| complete(dependency)) {
        return Err(EngineError::Other(format!("Expected a self-contained material graph in {file}")));
    }
    // Resolve instance labels and typed defaults as when opening the same project in a session.
    let dependencies = std::mem::take(&mut package.dependencies);
    crate::linked_packages::interfaces(&mut package, &dependencies);
    package.dependencies = dependencies;
    Ok(package)
}

//! Keep the author's spelling on each reference while cooks share the actual source file.
use materialcraft_core::{DependencyAliases, DependencySite, FunctionGraph, MetadataEntry, Package, Value};
use std::{collections::BTreeMap, sync::Arc};

fn records(package: &Package) -> impl Iterator<Item = &DependencyAliases> {
    std::iter::once(&package.dependency_aliases).chain(
        package.graphs.iter().flat_map(|graph| std::iter::once(&graph.dependency_aliases).chain(graph.nodes.iter().map(|node| &node.dependency_aliases))),
    )
}

pub(super) fn has_aliases(package: &Package) -> bool {
    records(package).any(Option::is_some)
}

pub(crate) fn alias_targets(package: &Package) -> BTreeMap<String, String> {
    records(package).flatten().flat_map(|rows| rows.iter()).map(|(_, alias, target)| (alias.clone(), target.clone())).collect()
}

pub(crate) fn apply_aliases(package: &mut Package, targets: &BTreeMap<String, String>) {
    if !targets.is_empty() {
        remap(package, Some(targets));
    }
}

pub(crate) fn restore_aliases(package: &mut Package) {
    if has_aliases(package) {
        remap(package, None);
    }
}

type Targets<'a> = Option<&'a BTreeMap<String, String>>;

fn replace(site: DependencySite, file: &mut String, records: &mut DependencyAliases, targets: Targets<'_>) {
    if let Some(targets) = targets {
        if file.starts_with("sbs://")
            && let Some(target) = targets.get(file)
        {
            let alias = std::mem::replace(file, target.clone());
            Arc::make_mut(records.get_or_insert_with(Arc::default)).push((site, alias, target.clone()));
        }
    } else if let Some(rows) = records
        && let Some((_, alias, _)) = rows.iter().find(|(key, _, target)| key == &site && target == file)
    {
        file.clone_from(alias);
    }
}

fn metadata(entries: &mut [MetadataEntry], records: &mut DependencyAliases, targets: Targets<'_>) {
    for item in entries {
        if item.dependency().is_some() {
            replace(DependencySite::Metadata { key: item.key.clone() }, &mut item.package, records, targets);
        }
    }
}

fn function(body: &mut FunctionGraph, function: usize, records: &mut DependencyAliases, targets: Targets<'_>) {
    for node in &mut body.nodes {
        if let Some(instance) = &mut node.instance {
            replace(DependencySite::Function { function, node: node.id }, &mut instance.package, records, targets);
        }
    }
}

fn remap(package: &mut Package, targets: Targets<'_>) {
    metadata(&mut package.metadata, &mut package.dependency_aliases, targets);
    if targets.is_none() {
        package.dependency_aliases = None;
    }
    for owner in &mut package.graphs {
        // Only copy shared graphs that actually contain affected links
        let affected = if let Some(targets) = targets {
            owner.instances().any(|instance| targets.contains_key(&instance.package))
                || owner.metadata.iter().filter_map(MetadataEntry::dependency).any(|file| targets.contains_key(file))
                || owner.nodes.iter().flat_map(|node| node.metadata_dependencies()).any(|file| targets.contains_key(file))
        } else {
            owner.dependency_aliases.is_some() || owner.nodes.iter().any(|node| node.dependency_aliases.is_some())
        };
        if !affected {
            continue;
        }

        let graph = &mut **owner;
        metadata(&mut graph.metadata, &mut graph.dependency_aliases, targets);
        for (index, body) in [&mut graph.function, &mut graph.output_size_function, &mut graph.seed_function].into_iter().enumerate() {
            if let Some(body) = body {
                function(body, index, &mut graph.dependency_aliases, targets);
            }
        }
        if targets.is_none() {
            graph.dependency_aliases = None;
        }

        for node in &mut graph.nodes {
            if targets.is_none() && node.dependency_aliases.is_none() {
                continue;
            }

            let mut records = node.dependency_aliases.take();
            if let Some(instance) = &mut node.instance {
                let source = node.params.get_mut("sbs_package").filter(|value| matches!(value, Value::Text(file) if *file == instance.package));
                replace(DependencySite::Instance, &mut instance.package, &mut records, targets);
                if let Some(Value::Text(file)) = source {
                    file.clone_from(&instance.package);
                }
            }
            if let Some(port) = &mut node.port_metadata
                && port.entries.iter().any(|item| item.dependency().is_some())
            {
                metadata(&mut Arc::make_mut(port).entries, &mut records, targets);
            }
            for (index, body) in node.functions_mut().enumerate() {
                function(body, index, &mut records, targets);
            }
            if targets.is_some() {
                node.dependency_aliases = records;
            }
        }
    }
}

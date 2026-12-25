use super::{SBS_ENTRY, bad, references, remap};
use crate::{Result, sbs};
use materialcraft_core::{Package, ResourceBytes};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Seek, Write};

const MAX_RESOURCE_STEM_CHARS: usize = 40;
const MAX_RESOURCE_EXTENSION_CHARS: usize = 16;

fn resource_bytes(package: &Package) -> usize {
    package.resources.iter().map(|resource| resource.bytes.len()).fold(0, usize::saturating_add)
}

/// Each SBS writer builds the XML body and the complete document in memory.
/// Limit the number of simultaneous copies even on a many-core machine.
fn batch_sizes(workers: usize, package: &Package, paths: &BTreeSet<String>) -> (usize, usize) {
    const MAX_WRITERS: usize = 4;
    if cfg!(target_arch = "wasm32") || paths.len() < 2 || workers < 2 {
        return (1, 1);
    }

    // Only the digest embeds assets. Fit parallel inputs within one resource budget.
    // A larger dependency still writes alone, as in a serial save.
    let width = workers.min(MAX_WRITERS).min(std::thread::available_parallelism().map_or(1, usize::from));
    let largest = paths.iter().filter_map(|path| package.dependencies.get(path)).map(|source| resource_bytes(source)).max().unwrap_or(0);
    let digest_width = width.min((crate::MAX_RESOURCE as usize / largest.max(1)).max(1));
    (digest_width, width)
}

/// Keep resource checks and publication in path order. Only independent XML writes
/// overlap, with one on the saving thread and a serial fallback if spawning fails.
fn write_batch<'a, P: Borrow<Package> + Sync>(mut entries: impl ExactSizeIterator<Item = Result<(&'a str, P)>>) -> Result<Vec<(&'a str, Vec<u8>)>> {
    let write = |(path, package): &(&'a str, P)| sbs::write_sbs(package.borrow()).map(|bytes| (*path, bytes));
    if entries.len() < 2 {
        return entries.map(|entry| write(&entry?)).collect();
    }

    let mut pending = Vec::with_capacity(entries.len());
    let prepared: Result<()> = entries.try_for_each(|entry| {
        pending.push(entry?);
        Ok(())
    });

    // Small stubs rarely justify a thread. Compressing embedded assets can, even in a small graph.
    const MIN_BATCH_NODES: usize = 32;
    const MIN_EMBEDDED_BYTES: usize = 256 << 10;
    let nodes = pending.iter().flat_map(|(_, package)| &package.borrow().graphs).map(|graph| graph.nodes.len()).fold(0, usize::saturating_add);
    let compress = pending.iter().any(|(_, package)| resource_bytes(package.borrow()) >= MIN_EMBEDDED_BYTES);
    let files = if let Some((first, rest)) = pending.split_first()
        && !rest.is_empty()
        && (nodes >= MIN_BATCH_NODES || compress)
    {
        std::thread::scope(|scope| {
            let handles: Vec<_> = rest.iter().map(|entry| std::thread::Builder::new().spawn_scoped(scope, move || write(entry))).collect();
            let mut files = vec![write(first)];
            for (entry, handle) in rest.iter().zip(handles) {
                files.push(match handle {
                    Ok(handle) => handle.join().unwrap_or_else(|_| Err(bad("A package writer failed"))),
                    Err(_) => write(entry),
                });
            }
            files.into_iter().collect::<Result<Vec<_>>>()
        })?
    } else {
        pending.iter().map(write).collect::<Result<Vec<_>>>()?
    };

    // A writer error in the prefix takes precedence over a later missing resource.
    prepared?;
    Ok(files)
}

/// Files relative to the directory containing `entry`. Assets keep their original bytes.
pub struct ProjectFiles {
    pub entry: String,
    pub files: BTreeMap<String, ResourceBytes>,
}

impl ProjectFiles {
    pub fn build(package: &Package, filename: &str, archive: bool) -> Result<Self> {
        Self::build_with_dependency_paths(package, filename, archive, false).map(|(files, _)| files)
    }

    /// Save inside an authorized library tree without duplicating its shared linked resources.
    pub fn build_linked(package: &Package, filename: &str) -> Result<Self> {
        Self::build_with_dependency_paths(package, filename, false, true).map(|(files, _)| files)
    }

    /// Dependency packages written alongside the entry SBS or inside an archive.
    pub fn bundled_dependency_paths(package: &Package, archive: bool) -> Result<BTreeSet<String>> {
        let mut paths = BTreeSet::new();
        let mut pending = references(package);
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if !visited.insert(path.clone()) || (!archive && !path.starts_with("mcraft://")) {
                continue;
            }

            // Installed library aliases remain valid without copying the whole standard library
            let Some(source) = package.dependencies.get(&path) else {
                if path.starts_with("sbs://") {
                    continue;
                }

                return Err(bad(format!("Cannot package missing dependency `{path}`")));
            };

            paths.insert(path);
            pending.extend(references(source));
        }

        Ok(paths)
    }

    /// Return the files and the exact relative filenames assigned to bundled dependencies.
    pub fn build_with_dependency_paths(package: &Package, filename: &str, archive: bool, preserve_links: bool) -> Result<(Self, BTreeMap<String, String>)> {
        Self::build_with_workers(package, filename, archive, preserve_links, 1)
    }

    /// Prepare bundled dependencies using at most `workers` writers, including the caller.
    pub fn build_with_workers(
        package: &Package,
        filename: &str,
        archive: bool,
        preserve_links: bool,
        workers: usize,
    ) -> Result<(Self, BTreeMap<String, String>)> {
        let filename = crate::safe_file_name(filename);
        let stem = filename.rsplit_once('.').map_or(filename.as_str(), |(stem, _)| stem);
        let entry = if archive { SBS_ENTRY.to_string() } else { format!("{stem}.sbs") };
        let paths = Self::bundled_dependency_paths(package, archive)?;
        let (digest_width, width) = batch_sizes(workers, package, &paths);
        let dependency = |source: &str| package.dependencies.get(source).map(|value| value.as_ref()).ok_or_else(|| bad("Missing package dependency"));

        // Dependency edits need a new directory so saved inter-package references remain intact
        let mut digest = std::collections::hash_map::DefaultHasher::new();
        let mut sources = paths.iter();
        while sources.len() > 0 {
            let batch = sources.by_ref().take(digest_width).map(|source| Ok((source.as_str(), dependency(source)?)));
            for (source, bytes) in write_batch(batch)? {
                source.hash(&mut digest);
                bytes.hash(&mut digest);
            }
        }

        let directory = format!("resources/packages/{:016x}", digest.finish());
        let names: BTreeMap<_, _> = paths.into_iter().enumerate().map(|(index, source)| (source, format!("{directory}/{}.sbs", index + 1))).collect();

        let mut result = Self { entry: entry.clone(), files: BTreeMap::new() };
        let root = sbs::write_sbs(&result.prepare_package(package, &entry, &names, preserve_links)?)?;
        result.files.insert(entry, ResourceBytes::new(root));

        let mut dependencies = names.iter();
        while dependencies.len() > 0 {
            let batch =
                dependencies.by_ref().take(width).map(|(source, file)| Ok((file.as_str(), result.prepare_package(dependency(source)?, file, &names, false)?)));
            for (file, bytes) in write_batch(batch)? {
                result.files.insert(file.into(), ResourceBytes::new(bytes));
            }
        }

        Ok((result, names))
    }

    fn prepare_package(&mut self, package: &Package, file: &str, names: &BTreeMap<String, String>, preserve_links: bool) -> Result<Package> {
        let mut package = package.clone();
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        remap(&mut package, names, folder);

        for resource in &mut package.resources {
            if resource.bytes.is_empty() {
                if !resource.source.is_empty() {
                    return Err(bad(format!("Cannot save missing resource `{}`: {}", resource.name, resource.source)));
                }

                return Err(bad(format!("Resource `{}` has no data", resource.name)));
            }

            if preserve_links && !resource.source.is_empty() {
                resource.bytes = ResourceBytes::default();
                continue;
            }

            let name = crate::safe_file_name(&resource.file);
            let extension = name.rsplit_once('.').map_or("bin", |(_, extension)| extension);
            let stem = crate::safe_file_name(&resource.name).chars().take(MAX_RESOURCE_STEM_CHARS).collect::<String>().to_ascii_lowercase();
            let extension = extension.chars().take(MAX_RESOURCE_EXTENSION_CHARS).collect::<String>().to_ascii_lowercase();

            // Lowercase paths match archive duplicate checks without changing resource identifiers
            // Content hashes prevent failed saves or sibling packages from overwriting saved assets
            let relative = format!("resources/{stem}-{:016x}.{extension}", resource.bytes.content_hash());
            let path = if folder.is_empty() { relative.clone() } else { format!("{folder}/{relative}") };
            if let Some(existing) = self.files.get(&path) {
                if existing != &resource.bytes {
                    return Err(bad("Resource filename collision"));
                }
            } else {
                self.files.insert(path, resource.bytes.clone());
            }

            resource.source = relative;
            resource.bytes = ResourceBytes::default();
        }

        Ok(package)
    }

    pub fn zip(&self) -> Result<Vec<u8>> {
        Ok(self.write_zip(Cursor::new(Vec::new()))?.into_inner())
    }

    /// Replace a native archive atomically and report its saved byte length.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_archive(&self, path: &std::path::Path) -> Result<usize> {
        let mut length = 0;
        craft_atomic::atomic_write_with(path, |file| {
            self.write_zip(std::io::BufWriter::new(&mut *file)).map_err(std::io::Error::other)?.flush()?;
            length = usize::try_from(file.metadata()?.len()).map_err(std::io::Error::other)?;
            Ok(())
        })
        .map_err(|error| crate::FormatError::Io(format!("{}: {error}", path.display())))?;

        Ok(length)
    }

    /// Write an archive to a seekable destination without buffering the whole archive
    pub fn write_zip<W: Write + Seek>(&self, destination: W) -> Result<W> {
        let mut writer = craft_zip::Writer::to_writer(destination);
        writer.add_directory("resources/").map_err(|error| bad(error.to_string()))?;
        for (name, bytes) in &self.files {
            let is_text = name.ends_with(".sbs") || name.ends_with(".svg");
            let compression = if is_text { craft_zip::Compression::Deflated } else { craft_zip::Compression::Stored };

            writer.add(name, bytes.as_slice(), compression).map_err(|error| bad(error.to_string()))?;
        }

        writer.finish_into().map_err(|error| bad(error.to_string()))
    }

    pub fn xml(&self) -> Result<&[u8]> {
        self.files.get(&self.entry).map(ResourceBytes::as_slice).ok_or_else(|| bad("The entry SBS is missing"))
    }
}

#[cfg(test)]
#[path = "project_files.test.rs"]
mod tests;

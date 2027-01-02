use super::project_archive::{ARCHIVE_LIMITS, ArchiveLimits};
use super::{SBS_ENTRY, bad, references, remap};
use crate::{Result, sbs};
use materialcraft_core::{Package, ResourceBytes};
use std::borrow::{Borrow, Cow};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Seek, SeekFrom, Write};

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

    // Only the digest embeds all assets
    let width = workers.min(MAX_WRITERS).min(std::thread::available_parallelism().map_or(1, usize::from));
    let largest = paths.iter().filter_map(|path| package.dependencies.get(path)).map(|source| resource_bytes(source)).max().unwrap_or(0);
    let digest_width = width.min((crate::MAX_RESOURCE as usize / largest.max(1)).max(1));
    (digest_width, width)
}

/// Keep resource checks and publication in path order. Only independent XML writes
/// overlap, with one on the saving thread and a serial fallback if spawning fails.
fn write_batch<'a, P: Borrow<Package> + Sync>(
    mut entries: impl ExactSizeIterator<Item = Result<(&'a str, P)>>,
    encode: fn(&Package) -> Result<Vec<u8>>,
) -> Result<Vec<(&'a str, Vec<u8>)>> {
    let write = |(path, package): &(&'a str, P)| encode(package.borrow()).map(|bytes| (*path, bytes));
    if entries.len() < 2 {
        return entries.map(|entry| write(&entry?)).collect();
    }

    let mut pending = Vec::with_capacity(entries.len());
    let prepared: Result<()> = entries.try_for_each(|entry| {
        pending.push(entry?);
        Ok(())
    });

    // A small graph can still compress large embedded assets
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

    // A writer error in the prefix takes precedence over a later missing resource
    prepared?;
    Ok(files)
}

/// Files relative to the directory containing `entry`. Assets keep their original bytes.
pub struct ProjectFiles {
    pub entry: String,
    pub files: BTreeMap<String, ResourceBytes>,
    /// Legacy private packages and their assets must be saved beside a new project archive.
    pub sidecars: BTreeMap<String, ResourceBytes>,
}

impl ProjectFiles {
    pub fn build(package: &Package, filename: &str, archive: bool) -> Result<Self> {
        Self::build_with_dependency_paths(package, filename, archive, false).map(|(files, _)| files)
    }

    /// Save inside an authorized library tree without duplicating its shared linked resources.
    pub fn build_linked(package: &Package, filename: &str) -> Result<Self> {
        Self::build_with_dependency_paths(package, filename, false, true).map(|(files, _)| files)
    }

    /// Only private members of earlier archives have no source file of their own.
    pub fn bundled_dependency_paths(package: &Package) -> Result<BTreeSet<String>> {
        let mut paths = BTreeSet::new();
        let mut pending = references(package);
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if !path.starts_with("mcraft://") || !visited.insert(path.clone()) {
                continue;
            }

            let Some(source) = package.dependencies.get(&path) else {
                return Err(bad(format!("Cannot package missing dependency `{path}`")));
            };

            paths.insert(path);
            pending.extend(references(source));
        }

        Ok(paths)
    }

    /// Return the files and the relative filenames assigned to migrated dependencies.
    pub fn build_with_dependency_paths(package: &Package, filename: &str, archive: bool, preserve_links: bool) -> Result<(Self, BTreeMap<String, String>)> {
        Self::build_with_workers(package, filename, archive, preserve_links, 1)
    }

    /// Prepare private dependencies using at most `workers` writers, including the caller.
    pub fn build_with_workers(
        package: &Package,
        filename: &str,
        archive: bool,
        preserve_links: bool,
        workers: usize,
    ) -> Result<(Self, BTreeMap<String, String>)> {
        let write_root = if archive { sbs::write_project_source } else { sbs::write_linked_sbs };
        Self::build_files(package, filename, archive, preserve_links, workers, write_root)
    }

    /// A published material embeds a native source but packages its resources separately.
    pub(crate) fn material_source(package: &Package) -> Result<Self> {
        Self::build_files(package, craft_mcmat::SOURCE_ENTRY, false, false, 1, sbs::write_project_source).map(|(files, _)| files)
    }

    fn build_files(
        package: &Package,
        filename: &str,
        archive: bool,
        preserve_links: bool,
        workers: usize,
        write_root: fn(&Package) -> Result<Vec<u8>>,
    ) -> Result<(Self, BTreeMap<String, String>)> {
        let filename = crate::safe_file_name(filename);
        let stem = filename.rsplit_once('.').map_or(filename.as_str(), |(stem, _)| stem);
        let entry = if archive { SBS_ENTRY.to_string() } else { format!("{stem}.sbs") };
        let paths = Self::bundled_dependency_paths(package)?;
        let (digest_width, width) = batch_sizes(workers, package, &paths);
        let dependency = |source: &str| package.dependencies.get(source).map(|value| value.as_ref()).ok_or_else(|| bad("Missing package dependency"));

        // Dependency edits need a new directory so saved inter-package references remain intact
        let mut digest = std::collections::hash_map::DefaultHasher::new();
        let mut sources = paths.iter();
        while sources.len() > 0 {
            let batch = sources.by_ref().take(digest_width).map(|source| Ok((source.as_str(), dependency(source)?)));
            for (source, bytes) in write_batch(batch, sbs::write_sbs)? {
                source.hash(&mut digest);
                bytes.hash(&mut digest);
            }
        }

        let directory = format!("resources/packages/{:016x}", digest.finish());
        let names: BTreeMap<_, _> = paths.into_iter().enumerate().map(|(index, source)| (source, format!("{directory}/{}.sbs", index + 1))).collect();

        let mut result = Self { entry: entry.clone(), files: BTreeMap::new(), sidecars: BTreeMap::new() };
        let prepared = Self::prepare_package(&mut result.files, package, &entry, &names, preserve_links && !archive)?;
        let mut root = write_root(&prepared)?;
        if archive && references(&prepared).iter().any(|path| !path.starts_with("sbs://")) {
            sbs::check_size(root.len() + super::EXTERNAL_PACKAGES.len(), craft_sbs::MAX_SBS_BYTES)?;
            root.extend_from_slice(super::EXTERNAL_PACKAGES);
        }

        result.files.insert(entry, ResourceBytes::new(root));

        // Charge each archive member once, including the XML and its inline copies
        if archive {
            let expanded_bytes = result.files.values().map(|bytes| bytes.len() as u64).fold(0, u64::saturating_add);
            if expanded_bytes > super::MAX_TOTAL_EXPANDED_BYTES {
                return Err(bad("The expanded archive exceeds the project reader's size limit"));
            }
        }

        // Keep the root's own resources in the archive and migrate only private dependencies
        let sidecars = if archive { &mut result.sidecars } else { &mut result.files };
        let mut dependencies = names.iter();
        while dependencies.len() > 0 {
            let batch = dependencies
                .by_ref()
                .take(width)
                .map(|(source, file)| Ok((file.as_str(), Self::prepare_package(sidecars, dependency(source)?, file, &names, false)?)));
            for (file, bytes) in write_batch(batch, sbs::write_linked_sbs)? {
                sidecars.insert(file.into(), ResourceBytes::new(bytes));
            }
        }

        Ok((result, names))
    }

    fn prepare_package<'a>(
        files: &mut BTreeMap<String, ResourceBytes>,
        package: &'a Package,
        file: &str,
        names: &BTreeMap<String, String>,
        preserve_links: bool,
    ) -> Result<Cow<'a, Package>> {
        if names.is_empty() && package.resources.is_empty() {
            return Ok(Cow::Borrowed(package));
        }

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
            if let Some(existing) = files.get(&path) {
                if existing != &resource.bytes {
                    return Err(bad("Resource filename collision"));
                }
            } else {
                files.insert(path, resource.bytes.clone());
            }

            resource.source = relative;
        }

        Ok(Cow::Owned(package))
    }

    pub fn zip(&self) -> Result<Vec<u8>> {
        Ok(self.write_zip(Cursor::new(Vec::new()))?.into_inner())
    }

    /// Replace a native archive atomically and report its saved byte length.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_archive(&self, path: &std::path::Path) -> Result<usize> {
        self.write_archive_with_options(path, craft_atomic::WriteOptions::default())
    }

    /// A recovery copy uses private permissions for the archive and any migrated packages.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_archive_with_options(&self, path: &std::path::Path, options: craft_atomic::WriteOptions) -> Result<usize> {
        self.write_archive_with_limits(path, options, ARCHIVE_LIMITS)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_archive_with_limits(&self, path: &std::path::Path, options: craft_atomic::WriteOptions, limits: ArchiveLimits) -> Result<usize> {
        let mut length = 0;
        let mut sidecar_result = Ok(());
        let archive_result = options.atomic_write_with(path, |file| {
            let (mut destination, size) = self.write_members(std::io::BufWriter::new(file), limits).map_err(std::io::Error::other)?;
            destination.flush()?;
            length = usize::try_from(size).map_err(std::io::Error::other)?;

            // Publish sidecars only after the finished ZIP passes all limits.
            if !self.sidecars.is_empty() {
                sidecar_result = super::write_resources(path, &self.sidecars, "", options.new_file_permissions);
                sidecar_result.as_ref().map_err(|error| std::io::Error::other(error.to_string()))?;
            }
            Ok(())
        });
        // Keep the original sidecar error after the atomic writer discards the staged archive.
        sidecar_result?;
        archive_result.map_err(|error| crate::FormatError::Io(format!("{}: {error}", path.display())))?;

        Ok(length)
    }

    /// Write an archive to a seekable destination without buffering the whole archive
    pub fn write_zip<W: Write + Seek>(&self, destination: W) -> Result<W> {
        Ok(self.write_zip_with_limits(destination, ARCHIVE_LIMITS)?.0)
    }

    fn write_zip_with_limits<W: Write + Seek>(&self, destination: W, limits: ArchiveLimits) -> Result<(W, u64)> {
        if !self.sidecars.is_empty() {
            return Err(bad(
                "This project has private packages. Download the .sbs ZIP, extract it, then open the .sbs file in the desktop app and save as .mcraft.",
            ));
        }

        self.write_members(destination, limits)
    }

    fn write_members<W: Write + Seek>(&self, destination: W, limits: ArchiveLimits) -> Result<(W, u64)> {
        // The ZIP also contains the resources directory.
        if self.files.len() as u64 >= limits.entries {
            return Err(bad(format!("The archive exceeds the limit of {} entries", limits.entries)));
        }
        let mut remaining = limits.expanded_bytes;
        for bytes in self.files.values() {
            let size = bytes.len() as u64;
            if size > limits.entry_bytes {
                return Err(bad(format!("An archive entry exceeds the {}-byte limit", limits.entry_bytes)));
            }
            remaining = remaining.checked_sub(size).ok_or_else(|| bad(format!("Archive entries exceed the {}-byte expanded limit", limits.expanded_bytes)))?;
        }

        let mut writer = craft_zip::Writer::to_writer(destination);
        writer.add_directory("resources/").map_err(|error| bad(error.to_string()))?;
        for (name, bytes) in &self.files {
            let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
            let compression = match extension.as_deref() {
                Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "exr" | "woff" | "woff2") => craft_zip::Compression::Stored,
                _ => craft_zip::Compression::Deflated,
            };

            writer.add(name, bytes.as_slice(), compression).map_err(|error| bad(error.to_string()))?;
        }

        let mut destination = writer.finish_into().map_err(|error| bad(error.to_string()))?;
        let size = destination.seek(SeekFrom::End(0)).map_err(|error| bad(error.to_string()))?;
        if size > limits.encoded_bytes {
            return Err(bad(format!("The finished archive exceeds the {}-byte file limit", limits.encoded_bytes)));
        }
        Ok((destination, size))
    }

    pub fn xml(&self) -> Result<&[u8]> {
        self.files.get(&self.entry).map(ResourceBytes::as_slice).ok_or_else(|| bad("The entry SBS is missing"))
    }
}

#[cfg(test)]
#[path = "project_files.test.rs"]
mod tests;

#[cfg(test)]
mod archive_limit_tests {
    use super::*;
    use crate::project::{self, ProjectArchive};

    const SWATCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;

    fn swatch_project() -> ProjectFiles {
        let mut package = Package::new("Swatches");
        package.graphs.push(materialcraft_core::Graph::new("Swatches"));
        package.resources.push(materialcraft_core::Resource::new("Swatch", "swatch.svg", ResourceBytes::new(SWATCH.to_vec())));
        ProjectFiles::build(&package, "swatches.mcraft", true).unwrap()
    }

    #[test]
    fn archive_writer_obeys_member_and_file_limits() {
        let files = swatch_project();
        let xml = files.xml().unwrap().len() as u64;
        let asset = SWATCH.len() as u64;
        let limits = ArchiveLimits { entries: 3, entry_bytes: xml.max(asset), expanded_bytes: xml + asset, encoded_bytes: files.zip().unwrap().len() as u64 };
        let (out, size) = files.write_zip_with_limits(Cursor::new(Vec::new()), limits).unwrap();
        assert_eq!(size, limits.encoded_bytes);
        let bytes = out.into_inner();
        let reopened = ProjectArchive::open_with_limits(&bytes, limits).unwrap().unpack().unwrap();
        assert_eq!(reopened.files, files.files);
        let read = project::read(&bytes, "swatches.mcraft").unwrap();
        assert_eq!(read.pkg.resource("Swatch").unwrap().bytes.as_slice(), SWATCH);

        for smaller in [
            ArchiveLimits { entries: 2, ..limits },
            ArchiveLimits { entry_bytes: limits.entry_bytes - 1, ..limits },
            ArchiveLimits { expanded_bytes: limits.expanded_bytes - 1, ..limits },
            ArchiveLimits { encoded_bytes: size - 1, ..limits },
        ] {
            assert!(files.write_zip_with_limits(Cursor::new(Vec::new()), smaller).is_err());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_oversized_save_does_not_replace_the_existing_archive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saved.mcraft");
        let mut previous = Package::new("Previous");
        previous.graphs.push(materialcraft_core::Graph::new("Keep"));
        let length = ProjectFiles::build(&previous, "saved.mcraft", true).unwrap().write_archive(&path).unwrap();
        let saved = crate::read_capped(&path, length as u64).unwrap();

        let mut replacement = swatch_project();
        let size = replacement.zip().unwrap().len() as u64;
        let name = "resources/packages/1.sbs";
        let sidecar = ResourceBytes::new(sbs::write_sbs(&previous).unwrap());
        replacement.sidecars.insert(name.into(), sidecar.clone());
        let mut output = Cursor::new(Vec::new());
        assert!(replacement.write_zip(&mut output).is_err());
        assert!(output.into_inner().is_empty());

        let options = craft_atomic::WriteOptions::default().with_new_file_permissions(craft_atomic::NewFilePermissions::Private).with_private_replacement(true);
        for (limits, message) in [
            (ArchiveLimits { entries: 2, ..ARCHIVE_LIMITS }, "entries"),
            (ArchiveLimits { encoded_bytes: size - 1, ..ARCHIVE_LIMITS }, "finished archive"),
        ] {
            let error = replacement.write_archive_with_limits(&path, options, limits).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
            assert!(!dir.path().join("resources").exists());
        }
        let reopened = crate::read_capped(&path, length as u64).unwrap();
        assert_eq!(reopened, saved);
        assert!(project::read(&reopened, "saved.mcraft").unwrap().pkg.graphs.iter().any(|graph| graph.name == "Keep"));

        let length = replacement.write_archive_with_options(&path, options).unwrap();
        assert_eq!(length as u64, size);
        let written = crate::read_capped(&path, size).unwrap();
        assert_eq!(project::unpack(&written).unwrap().files, replacement.files);
        let sidecar_path = dir.path().join(name);
        assert_eq!(crate::read_capped(&sidecar_path, sidecar.len() as u64).unwrap().as_slice(), sidecar.as_slice());
        #[cfg(unix)]
        for file in [path, sidecar_path] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(file).unwrap().permissions().mode() & 0o077, 0);
        }
    }
}

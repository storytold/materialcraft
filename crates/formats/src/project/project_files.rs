use super::project_archive::{ARCHIVE_LIMITS, ArchiveLimits};
use super::{SBS_ENTRY, bad, references, remap};
use crate::{Result, sbs};
use materialcraft_core::{Package, ResourceBytes};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Seek, SeekFrom, Write};

const MAX_RESOURCE_STEM_CHARS: usize = 40;
const MAX_RESOURCE_EXTENSION_CHARS: usize = 16;

/// Files relative to the directory containing `entry`. Assets keep their original bytes.
pub struct ProjectFiles {
    pub entry: String,
    pub files: BTreeMap<String, ResourceBytes>,
}

impl ProjectFiles {
    pub fn build(package: &Package, filename: &str, archive: bool) -> Result<Self> {
        Self::build_with_links(package, filename, archive, false)
    }

    /// Save inside an authorized library tree without duplicating its shared linked resources.
    pub fn build_linked(package: &Package, filename: &str) -> Result<Self> {
        Self::build_with_links(package, filename, false, true)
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

    fn build_with_links(package: &Package, filename: &str, archive: bool, preserve_links: bool) -> Result<Self> {
        let filename = crate::safe_file_name(filename);
        let stem = filename.rsplit_once('.').map_or(filename.as_str(), |(stem, _)| stem);
        let entry = if archive { SBS_ENTRY.to_string() } else { format!("{stem}.sbs") };
        let paths = Self::bundled_dependency_paths(package, archive)?;

        // Dependency edits need a new directory so saved inter-package references remain intact
        let mut digest = std::collections::hash_map::DefaultHasher::new();
        for source in &paths {
            source.hash(&mut digest);
            let source = package.dependencies.get(source).ok_or_else(|| bad("Missing package dependency"))?;
            sbs::write_sbs(source)?.hash(&mut digest);
        }

        let directory = format!("resources/packages/{:016x}", digest.finish());
        let names = paths.into_iter().enumerate().map(|(index, source)| (source, format!("{directory}/{}.sbs", index + 1))).collect();

        let mut result = Self { entry: entry.clone(), files: BTreeMap::new() };
        result.add_package(package, &entry, &names, preserve_links)?;
        for (source, file) in &names {
            let package = package.dependencies.get(source).ok_or_else(|| bad("Package dependency disappeared"))?;
            result.add_package(package, file, &names, false)?;
        }

        Ok(result)
    }

    fn add_package(&mut self, package: &Package, file: &str, names: &BTreeMap<String, String>, preserve_links: bool) -> Result<()> {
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

        self.files.insert(file.into(), ResourceBytes::new(sbs::write_sbs(&package)?));
        Ok(())
    }

    pub fn zip(&self) -> Result<Vec<u8>> {
        Ok(self.write_zip(Cursor::new(Vec::new()))?.into_inner())
    }

    /// Replace a native archive atomically and report its saved byte length.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_archive(&self, path: &std::path::Path) -> Result<usize> {
        self.write_archive_with_limits(path, ARCHIVE_LIMITS)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_archive_with_limits(&self, path: &std::path::Path, limits: ArchiveLimits) -> Result<usize> {
        let mut length = 0;
        craft_atomic::atomic_write_with(path, |file| {
            let (mut destination, size) = self.write_zip_with_limits(std::io::BufWriter::new(file), limits).map_err(std::io::Error::other)?;
            destination.flush()?;
            length = usize::try_from(size).map_err(std::io::Error::other)?;
            Ok(())
        })
        .map_err(|error| crate::FormatError::Io(format!("{}: {error}", path.display())))?;

        Ok(length)
    }

    /// Write an archive to a seekable destination without buffering the whole archive
    pub fn write_zip<W: Write + Seek>(&self, destination: W) -> Result<W> {
        Ok(self.write_zip_with_limits(destination, ARCHIVE_LIMITS)?.0)
    }

    fn write_zip_with_limits<W: Write + Seek>(&self, destination: W, limits: ArchiveLimits) -> Result<(W, u64)> {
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
            let is_text = name.ends_with(".sbs") || name.ends_with(".svg");
            let compression = if is_text { craft_zip::Compression::Deflated } else { craft_zip::Compression::Stored };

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
mod tests {
    use super::*;
    use crate::project::{self, ProjectArchive};

    const SWATCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;

    fn swatch_project() -> ProjectFiles {
        let mut package = Package::new("Swatches");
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

        let replacement = swatch_project();
        let limits = ArchiveLimits { encoded_bytes: replacement.zip().unwrap().len() as u64 - 1, ..ARCHIVE_LIMITS };
        let error = replacement.write_archive_with_limits(&path, limits).unwrap_err();
        assert!(error.to_string().contains("finished archive"), "{error}");
        let reopened = crate::read_capped(&path, length as u64).unwrap();
        assert_eq!(reopened, saved);
        assert!(project::read(&reopened, "saved.mcraft").unwrap().pkg.graph_by_name("Keep").is_some());
    }
}

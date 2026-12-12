use super::{MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_TOTAL_EXPANDED_BYTES, SBS_ENTRY, bad, references, remap};
use crate::{Result, sbs};
use materialcraft_core::{Package, ResourceBytes};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Seek, SeekFrom, Write};

const MAX_RESOURCE_STEM_CHARS: usize = 40;
const MAX_RESOURCE_EXTENSION_CHARS: usize = 16;

#[derive(Clone, Copy)]
struct ArchiveLimits {
    entries: usize,
    entry_bytes: u64,
    expanded_bytes: u64,
    encoded_bytes: u64,
}

const ARCHIVE_LIMITS: ArchiveLimits =
    ArchiveLimits { entries: MAX_ENTRIES, entry_bytes: MAX_ENTRY_BYTES, expanded_bytes: MAX_TOTAL_EXPANDED_BYTES, encoded_bytes: crate::MAX_FILE };

impl ArchiveLimits {
    fn check_members(self, count: usize, sizes: impl IntoIterator<Item = u64>) -> Result<()> {
        // The writer always adds a resources directory, even when there are no assets.
        if count >= self.entries {
            return Err(bad(format!("A MaterialCraft archive cannot contain more than {} entries", self.entries)));
        }
        let mut total = 0u64;
        for size in sizes {
            if size > self.entry_bytes {
                return Err(bad(format!("An archive entry exceeds the {}-byte limit", self.entry_bytes)));
            }
            total = total
                .checked_add(size)
                .filter(|total| *total <= self.expanded_bytes)
                .ok_or_else(|| bad(format!("Archive entries exceed the {}-byte expanded limit", self.expanded_bytes)))?;
        }
        Ok(())
    }
}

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

    fn build_with_links(package: &Package, filename: &str, archive: bool, preserve_links: bool) -> Result<Self> {
        let filename = crate::safe_file_name(filename);
        let stem = filename.rsplit_once('.').map_or(filename.as_str(), |(stem, _)| stem);
        let entry = if archive { SBS_ENTRY.to_string() } else { format!("{stem}.sbs") };

        let mut names = BTreeMap::new();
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

            names.insert(path, format!("resources/packages/{}.sbs", names.len() + 1));
            pending.extend(references(source));
        }

        // Dependency edits need a new directory so saved inter-package references remain intact
        let mut digest = std::collections::hash_map::DefaultHasher::new();
        for source in names.keys() {
            source.hash(&mut digest);
            let source = package.dependencies.get(source).ok_or_else(|| bad("Missing package dependency"))?;
            sbs::write_sbs(source)?.hash(&mut digest);
        }
        let directory = format!("resources/packages/{:016x}", digest.finish());
        for (index, file) in names.values_mut().enumerate() {
            *file = format!("{directory}/{}.sbs", index + 1);
        }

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
        let local_names = names
            .iter()
            .map(|(old, new)| {
                let new = if folder.is_empty() { new.clone() } else { new.strip_prefix(&format!("{folder}/")).unwrap_or(new).to_string() };
                (old.clone(), new)
            })
            .collect();
        remap(&mut package, &local_names);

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

    /// Write an archive within the opener's bounds to a seekable destination.
    pub fn write_zip<W: Write + Seek>(&self, destination: W) -> Result<W> {
        Ok(self.write_zip_with_limits(destination, ARCHIVE_LIMITS)?.0)
    }

    fn write_zip_with_limits<W: Write + Seek>(&self, destination: W, limits: ArchiveLimits) -> Result<(W, u64)> {
        limits.check_members(self.files.len(), self.files.values().map(|bytes| bytes.as_slice().len() as u64))?;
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

    fn archive() -> ProjectFiles {
        ProjectFiles {
            entry: SBS_ENTRY.into(),
            files: BTreeMap::from([
                (SBS_ENTRY.into(), ResourceBytes::new(b"root".to_vec())),
                ("resources/swatches.bin".into(), ResourceBytes::new(b"asset".to_vec())),
            ]),
        }
    }

    #[test]
    fn archive_writer_obeys_member_and_file_limits() {
        let project = archive();
        let limits = ArchiveLimits { entries: 3, entry_bytes: 5, expanded_bytes: 9, encoded_bytes: u64::MAX };
        let (out, size) = project.write_zip_with_limits(Cursor::new(Vec::new()), limits).unwrap();
        let bytes = out.into_inner();
        let mut reopened = craft_zip::Archive::open(&bytes, craft_zip::Limits { max_entries: 3, max_total_bytes: 9 }).unwrap();
        assert_eq!(reopened.len(), 3, "the resources directory is a member");
        let index = (0..reopened.len()).find(|&i| reopened.entry_name(i).unwrap().as_deref() == Some("resources/swatches.bin")).unwrap();
        assert_eq!(reopened.read_index(index, 5).unwrap().unwrap(), b"asset");

        for max in [
            ArchiveLimits { entries: 2, ..limits },
            ArchiveLimits { entry_bytes: 4, ..limits },
            ArchiveLimits { expanded_bytes: 8, ..limits },
            ArchiveLimits { encoded_bytes: size - 1, ..limits },
        ] {
            assert!(project.write_zip_with_limits(Cursor::new(Vec::new()), max).is_err());
        }
        assert!(project.write_zip_with_limits(Cursor::new(Vec::new()), ArchiveLimits { encoded_bytes: size, ..limits }).is_ok());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_oversized_save_does_not_replace_the_existing_archive() {
        let folder = std::env::temp_dir().join(format!("mc-save-limits-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("saved.mcraft");
        let mut project = archive();
        project.write_archive(&path).unwrap();
        let saved = std::fs::read(&path).unwrap();
        project.files.insert("resources/replacement.bin".into(), ResourceBytes::new(b"replacement".to_vec()));
        let limits = ArchiveLimits { encoded_bytes: saved.len() as u64, ..ARCHIVE_LIMITS };
        let error = project.write_archive_with_limits(&path, limits).unwrap_err();
        assert!(error.to_string().contains("finished archive"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

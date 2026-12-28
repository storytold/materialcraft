//! Write numbered recovery copies and retain the newest copies for each document

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use craft_atomic::{NewFilePermissions, WriteOptions};
use materialcraft_engine::core::Package;
use materialcraft_engine::formats::project::ProjectFiles;
use sha2::{Digest, Sha256};

const EXTENSION: &str = ".mcraft";
const LOCK_FILE: &str = ".recovery.lock";

/// Saved documents share history by normalized path; untitled documents use workspace-local IDs
pub(crate) fn folder(root: &Path, path: Option<&str>, workspace: u64, document: u64) -> PathBuf {
    let key = match path.filter(|path| !path.contains("://")) {
        Some(path) => format!("file-{:x}", Sha256::digest(path.as_bytes())),
        None => format!("untitled-{workspace:016x}-{document}"),
    };
    root.join(key)
}

fn copies(folder: &Path) -> io::Result<impl Iterator<Item = io::Result<(u64, OsString)>>> {
    Ok(std::fs::read_dir(folder)?.filter_map(|entry| {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => return Some(Err(error)),
        };

        let filename = entry.file_name();
        let number = filename.to_str()?.strip_suffix(EXTENSION)?.parse().ok()?;
        match entry.file_type() {
            Ok(kind) if kind.is_file() => Some(Ok((number, filename))),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        }
    }))
}

fn next_path(folder: &Path) -> io::Result<PathBuf> {
    let mut version = copies(folder)?.try_fold(0, |latest, copy| copy.map(|(number, _)| latest.max(number)))?;
    loop {
        version = version.checked_add(1).ok_or_else(|| io::Error::other("autosave versions exhausted"))?;
        let path = folder.join(format!("{version}{EXTENSION}"));

        // A directory or link can occupy a name without counting toward retention
        if path.with_extension("sidecars").try_exists()? {
            continue;
        }
        match path.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
            Ok(_) => continue,
        }
    }
}

fn has_recovery_footer(path: &Path) -> io::Result<bool> {
    // The recovery writer emits uncommented ZIP32 and ZIP64 end records
    const ZIP_FOOTER_BYTES: usize = 22;
    const ZIP64_FOOTER_BYTES: usize = 56;
    const ZIP64_LOCATOR_BYTES: usize = 20;
    let mut footer = [0; ZIP_FOOTER_BYTES];
    let mut file = File::open(path)?;
    if file.metadata()?.len() < ZIP_FOOTER_BYTES as u64 {
        return Ok(false);
    }

    let footer_offset = file.seek(SeekFrom::End(-(ZIP_FOOTER_BYTES as i64)))?;
    file.read_exact(&mut footer)?;
    if !footer.starts_with(b"PK\x05\x06") || !footer.ends_with(&[0, 0]) {
        return Ok(false);
    }

    let directory_size = u64::from(u32::from_le_bytes(footer[12..16].try_into().unwrap_or_default()));
    let directory_offset = u64::from(u32::from_le_bytes(footer[16..20].try_into().unwrap_or_default()));
    if directory_matches(&mut file, directory_offset, directory_size, footer_offset)? {
        return Ok(true);
    }

    let Some(zip64_offset) = footer_offset.checked_sub((ZIP64_FOOTER_BYTES + ZIP64_LOCATOR_BYTES) as u64) else {
        return Ok(false);
    };

    let mut zip64_footer = [0; ZIP64_FOOTER_BYTES];
    let mut locator = [0; ZIP64_LOCATOR_BYTES];
    file.seek(SeekFrom::Start(zip64_offset))?;
    file.read_exact(&mut zip64_footer)?;
    file.read_exact(&mut locator)?;
    if !zip64_footer.starts_with(b"PK\x06\x06") || !locator.starts_with(b"PK\x06\x07") || locator[8..16] != zip64_offset.to_le_bytes() {
        return Ok(false);
    }

    let directory_size = u64::from_le_bytes(zip64_footer[40..48].try_into().unwrap_or_default());
    let directory_offset = u64::from_le_bytes(zip64_footer[48..56].try_into().unwrap_or_default());
    directory_matches(&mut file, directory_offset, directory_size, zip64_offset)
}

fn directory_matches(file: &mut File, offset: u64, size: u64, end: u64) -> io::Result<bool> {
    // A nested ZIP in a torn copy can have a footer without pointing at the outer directory
    let mut signature = [0; 4];
    if size < signature.len() as u64 || offset.checked_add(size) != Some(end) {
        return Ok(false);
    }

    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut signature)?;
    Ok(&signature == b"PK\x01\x02")
}

fn prune(folder: &Path, keep: u32, mut remove: impl FnMut(&Path) -> io::Result<()>) -> io::Result<()> {
    let keep = keep.clamp(1, crate::state::Prefs::MAX_AUTOSAVE_VERSIONS) as usize;
    let mut newest = BTreeSet::new();

    // Retain only the newest candidates before deleting anything
    for copy in copies(folder)? {
        let copy = copy?;
        if newest.len() == keep && newest.first().is_some_and(|oldest| &copy < oldest) {
            continue;
        }

        if has_recovery_footer(&folder.join(&copy.1))? {
            newest.insert(copy);
            if newest.len() > keep {
                newest.pop_first();
            }
        }
    }

    if newest.len() < keep {
        return Ok(());
    }

    let Some(oldest) = newest.into_iter().next() else {
        return Ok(());
    };

    // A second scan lets even an oversized folder be pruned with bounded storage
    let mut first_error = None;
    for copy in copies(folder)? {
        let result = copy.and_then(|copy| {
            if copy < oldest {
                let path = folder.join(copy.1);
                if has_recovery_footer(&path)? {
                    return remove(&path);
                }
            }

            Ok(())
        });
        if let Err(error) = result
            && error.kind() != ErrorKind::NotFound
        {
            first_error.get_or_insert(error);
        }
    }

    first_error.map_or(Ok(()), Err)
}

/// Private package files have content-derived paths, so different versions may share them.
/// Keep an inventory beside each affected archive instead of loading every recovery ZIP.
fn sidecars(path: &Path) -> io::Result<BTreeMap<String, [u8; 32]>> {
    let inventory = path.with_extension("sidecars");
    match inventory.symlink_metadata() {
        Ok(meta) if meta.is_file() => serde_json::from_reader(File::open(inventory)?).map_err(io::Error::other),
        Ok(_) => Err(io::Error::other("Invalid recovery inventory")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error),
    }
}

fn remove_sidecars(folder: &Path, archive: &Path) -> io::Result<()> {
    let mut unused = sidecars(archive)?;
    if unused.is_empty() {
        return Ok(());
    }
    for copy in copies(folder)? {
        let retained = sidecars(&folder.join(copy?.1))?;
        unused.retain(|path, _| !retained.contains_key(path));
        if unused.is_empty() {
            break;
        }
    }
    let root = folder.canonicalize()?;
    for (name, expected) in unused {
        // Never follow a replaced directory or let an edited inventory reach outside the
        // generated package tree. Unlisted files and directories belong to the user.
        let parts = name.split('/').collect::<Vec<_>>();
        let (hash, file) = match parts.as_slice() {
            ["resources", "packages", hash, file] | ["resources", "packages", hash, "resources", file] => (*hash, *file),
            _ => continue,
        };
        if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) || file.contains(['\\', ':']) || matches!(file, "" | "." | "..") {
            continue;
        }
        let path = root.join(&name);
        if !path.try_exists()? || path.canonicalize()? != path {
            continue;
        }
        let mut digest = Sha256::new();
        std::io::copy(&mut File::open(&path)?, &mut digest)?;
        if <[u8; 32]>::from(digest.finalize()) != expected {
            continue;
        }
        std::fs::remove_file(&path)?;
        let directory = root.join("resources").join("packages").join(hash);
        let _ = std::fs::remove_dir(directory.join("resources"));
        let _ = std::fs::remove_dir(directory);
    }
    std::fs::remove_file(archive.with_extension("sidecars"))
}

pub(crate) fn save(folder: &Path, package: &Package, keep: u32) -> io::Result<()> {
    let files = ProjectFiles::build(package, "autosave.mcraft", true).map_err(io::Error::other)?;
    std::fs::create_dir_all(folder)?;

    // Keep the lock file in place so concurrent processes lock the same file
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(folder.join(LOCK_FILE))?;
    lock.lock()?;

    let path = next_path(folder)?;

    // Publish by rename so the numbered file is never visible during copying
    let options = WriteOptions::default().with_new_file_permissions(NewFilePermissions::Private);
    if !files.sidecars.is_empty() || folder.join("resources").join("packages").is_dir() {
        // Reopening a recovery turns its generated files into ordinary external links.
        // Keep the complete dependency set, including its resources, for those links.
        let mut referenced = BTreeSet::new();
        for path in package.dependencies.keys() {
            if let Some((_, relative)) = path.replace('\\', "/").rsplit_once("resources/packages/")
                && let Some((hash, _)) = relative.split_once('/')
            {
                referenced.insert(hash.to_owned());
            }
        }
        // Do not claim ownership of files that were here before autosave started.
        let mut names = BTreeMap::new();
        for copy in copies(folder)? {
            let owned = sidecars(&folder.join(copy?.1))?;
            names.extend(
                owned.into_iter().filter(|(name, _)| files.sidecars.contains_key(name) || name.split('/').nth(2).is_some_and(|hash| referenced.contains(hash))),
            );
        }
        for (name, bytes) in &files.sidecars {
            if !folder.join(name).try_exists()? {
                names.insert(name.clone(), <[u8; 32]>::from(Sha256::digest(bytes.as_slice())));
            }
        }
        if !names.is_empty() {
            options.atomic_write(&path.with_extension("sidecars"), &serde_json::to_vec(&names).map_err(io::Error::other)?)?;
        }
    }
    if let Err(error) = files.write_archive_with_options(&path, options) {
        remove_sidecars(folder, &path)?;
        return Err(io::Error::other(error));
    }
    prune(folder, keep, |path| {
        std::fs::remove_file(path)?;
        remove_sidecars(folder, path)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_keeps_external_links_and_extracts_legacy_private_packages() {
        use materialcraft_engine::{
            Session,
            core::{Graph, GraphInstance},
            file_cmds, formats,
        };

        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recovery");
        let external = dir.path().join("external.sbs");
        let mut helper = Package::new("Helper");
        helper.graphs.push(Graph::new("Source"));
        std::fs::write(&external, formats::sbs::write_sbs(&helper).unwrap()).unwrap();
        let private = "mcraft://legacy!/private.sbs";
        let mut project = Package::new("Project");
        project.dependencies.insert(private.to_owned(), std::sync::Arc::new(helper));
        let mut graph = Graph::new("Surface");
        for package in [private.to_owned(), external.canonicalize().unwrap().to_string_lossy().into_owned()] {
            let id = graph.add_node("graph_instance", [0.0; 2]);
            graph.node_mut(id).unwrap().instance = Some(GraphInstance {
                label: String::new(),
                package,
                graph: "Source".into(),
                inputs: Vec::new(),
                outputs: Vec::new(),
                defaults: Default::default(),
            });
        }
        project.graphs.push(graph);

        save(&folder, &project, 1).unwrap();
        let archive = folder.join("1.mcraft");
        let mut restored = Session::new(Package::new("Initial"));
        file_cmds::open_file(&mut restored, archive.to_str().unwrap()).unwrap();

        assert!(restored.load_warnings.is_empty(), "{:?}", restored.load_warnings);
        let links: Vec<_> = restored.graph().unwrap().instances().map(|instance| Path::new(&instance.package)).collect();
        assert_eq!(links.len(), 2);
        assert!(links.contains(&external.canonicalize().unwrap().as_path()));
        assert!(links.iter().any(|link| link.is_file() && link.starts_with(folder.canonicalize().unwrap())));
        assert_eq!(formats::project::unpack(&std::fs::read(archive).unwrap()).unwrap().files.len(), 1);

        let extracted = links.into_iter().find(|path| path.starts_with(folder.canonicalize().unwrap())).unwrap();
        save(&folder, &project, 1).unwrap();
        assert!(extracted.is_file(), "a retained version still references the same package");
        save(&folder, &restored.pkg, 1).unwrap();
        assert!(extracted.is_file(), "the reopened recovery still links to its extracted package");
        save(&folder, &Package::new("Empty"), 1).unwrap();
        assert!(!extracted.parent().unwrap().exists());
        assert!(external.is_file());
    }

    #[test]
    fn retention_keeps_distinct_packages_and_ignores_directories() {
        let root = tempfile::tempdir().unwrap();
        let wood = Package::new("Wood");
        let first = folder(root.path(), Some("/first/wood.sbs"), 1, 0);
        let second = folder(root.path(), Some("/second/wood.sbs"), 1, 1);
        let untitled = folder(root.path(), None, 1, 0);
        assert_ne!(untitled, folder(root.path(), None, 2, 0));
        assert_ne!(untitled, folder(root.path(), None, 1, 1));
        assert_eq!(first, folder(root.path(), Some("/first/wood.sbs"), 2, 1));

        for _ in 0..5 {
            save(&first, &wood, 2).unwrap();
        }
        save(&second, &wood, 1).unwrap();
        std::fs::create_dir(first.join("99.mcraft")).unwrap();
        std::fs::rename(first.join("4.mcraft"), first.join("04.mcraft")).unwrap();
        save(&first, &wood, 2).unwrap();

        assert!(!first.join("04.mcraft").exists());
        assert!(first.join("5.mcraft").is_file());
        assert!(first.join("6.mcraft").is_file());
        assert!(first.join("99.mcraft").is_dir());
        assert!(second.join("1.mcraft").is_file());
        let archive = std::fs::read(first.join("6.mcraft")).unwrap();
        assert!(materialcraft_engine::formats::project::read(&archive, "autosave.mcraft").is_ok());
    }

    #[test]
    fn an_occupied_version_name_does_not_block_recovery() {
        let root = tempfile::tempdir().unwrap();
        let occupied = root.path().join("1.mcraft");
        std::fs::create_dir(&occupied).unwrap();

        save(root.path(), &Package::new("Wood"), 1).unwrap();

        assert!(occupied.is_dir());
        let bytes = std::fs::read(root.path().join("2.mcraft")).unwrap();
        assert!(materialcraft_engine::formats::project::read(&bytes, "autosave.mcraft").is_ok());
    }

    #[test]
    fn simultaneous_writes_publish_distinct_versions() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path();
        let barrier = std::sync::Barrier::new(4);

        std::thread::scope(|scope| {
            for number in 0..4 {
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    let mut package = Package::new("Same filename");
                    package.graphs.push(materialcraft_engine::core::Graph::new(&format!("Graph {number}")));
                    save(folder, &package, 4).unwrap();
                });
            }
        });

        let mut names = Vec::new();
        for copy in copies(folder).unwrap() {
            let (_, filename) = copy.unwrap();
            let archive = std::fs::read(folder.join(filename)).unwrap();
            names.push(materialcraft_engine::formats::project::read(&archive, "autosave.mcraft").unwrap().pkg.graphs[0].name.clone());
        }

        names.sort_unstable();
        assert_eq!(names, ["Graph 0", "Graph 1", "Graph 2", "Graph 3"]);
    }

    #[test]
    fn a_truncated_legacy_copy_does_not_displace_a_complete_version() {
        let root = tempfile::tempdir().unwrap();
        let package = Package::new("Wood");
        save(root.path(), &package, 2).unwrap();
        let first = root.path().join("1.mcraft");
        let archive = std::fs::read(&first).unwrap();
        let incomplete = root.path().join("2.mcraft");
        std::fs::write(&incomplete, &archive[..archive.len() / 2]).unwrap();
        let embedded = root.path().join("3.mcraft");
        std::fs::write(&embedded, [&archive[..archive.len() / 2], &archive].concat()).unwrap();

        save(root.path(), &package, 2).unwrap();

        assert_eq!(std::fs::read(first).unwrap(), archive);
        assert!(incomplete.is_file());
        assert!(embedded.is_file());
        let latest = std::fs::read(root.path().join("4.mcraft")).unwrap();
        assert!(materialcraft_engine::formats::project::read(&latest, "autosave.mcraft").is_ok());
    }

    #[test]
    fn zip64_end_records_are_accepted() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("1.mcraft");
        std::fs::write(&path, craft_zip::zip64_entry_count_sample(1)).unwrap();

        assert!(has_recovery_footer(&path).unwrap());
    }

    #[test]
    fn pruning_continues_after_a_deletion_error() {
        let root = tempfile::tempdir().unwrap();
        let package = Package::new("Wood");
        for _ in 0..4 {
            save(root.path(), &package, 4).unwrap();
        }

        let error = prune(root.path(), 1, |path| {
            if path.ends_with("1.mcraft") {
                return Err(io::Error::new(ErrorKind::PermissionDenied, "injected deletion denial"));
            }

            std::fs::remove_file(path)
        })
        .unwrap_err();

        assert_eq!(error.kind(), ErrorKind::PermissionDenied);
        assert!(root.path().join("1.mcraft").is_file());
        assert!(!root.path().join("2.mcraft").exists());
        assert!(!root.path().join("3.mcraft").exists());
        assert!(root.path().join("4.mcraft").is_file());
    }
}

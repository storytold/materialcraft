use super::recovery;
use materialcraft_core::Package;
use materialcraft_formats::sbs::SbsRead;
use std::{collections::BTreeMap, io, sync::Arc};

/// Share the read allowance across saved paths, alternative names and transitive links.
pub(super) struct DependencyReader<'a> {
    read: &'a dyn Fn(&str) -> io::Result<SbsRead>,
    failures: BTreeMap<String, io::Error>,
    remaining: usize,
    pub(super) exhausted: bool,
}

impl<'a> DependencyReader<'a> {
    pub(super) fn new(read: &'a dyn Fn(&str) -> io::Result<SbsRead>, remaining: usize) -> Self {
        Self { read, failures: BTreeMap::new(), remaining, exhausted: false }
    }

    /// A cache hit needs traversal but no disk read. Repeated misses spend the allowance once.
    fn load(&mut self, path: &str, sources: &BTreeMap<String, Arc<Package>>) -> Result<Option<SbsRead>, io::ErrorKind> {
        if sources.contains_key(path) {
            return Ok(None);
        }

        if let Some(error) = self.failures.get(path) {
            return Err(error.kind());
        }

        if self.remaining == 0 {
            self.exhausted = true;
            return Err(io::ErrorKind::QuotaExceeded);
        }

        self.remaining -= 1;
        (self.read)(path).map(Some).map_err(|error| {
            let kind = error.kind();
            self.failures.insert(path.to_owned(), error);
            kind
        })
    }

    /// An existing file with a parse error must never be replaced by a different package.
    pub(super) fn resolve(
        &mut self,
        path: &str,
        caller_path: Option<&str>,
        caller: &Package,
        sources: &BTreeMap<String, Arc<Package>>,
    ) -> Option<(String, Option<SbsRead>)> {
        match self.load(path, sources) {
            Ok(loaded) => return Some((path.to_owned(), loaded)),
            Err(io::ErrorKind::NotFound) => {}
            Err(_) => return None,
        }

        for sibling in recovery::candidates(caller_path?, path) {
            let loaded = match self.load(&sibling, sources) {
                Ok(loaded) => loaded,
                Err(io::ErrorKind::NotFound) => continue,
                Err(_) => return None,
            };

            let candidate = loaded.as_ref().map(|read| &read.pkg).or_else(|| sources.get(&sibling).map(AsRef::as_ref))?;
            return materialcraft_formats::project::link_recovery::accepts(caller, path, candidate).then_some((sibling, loaded));
        }

        None
    }

    pub(super) fn warning(&self, path: &str) -> Option<String> {
        self.failures.get(path).map(|error| format!("Could not resolve {path}: {error}"))
    }
}

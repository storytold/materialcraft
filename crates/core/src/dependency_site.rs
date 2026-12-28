/// An authored link that can share its resolved file with differently spelled references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencySite {
    Instance,
    Function { function: usize, node: u32 },
    Metadata { key: String },
}

/// Original library alias and resolved file per link. Shared across copies and undo snapshots.
pub type DependencyAliases = Option<std::sync::Arc<Vec<(DependencySite, String, String)>>>;

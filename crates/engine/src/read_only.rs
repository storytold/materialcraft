//! A host-controlled read-only session: an application that embeds the engine can stop every change to the open packages for a reason
//! it owns (a licence that ran out, a file another session holds) without closing them. While it is on, a command that changes a package
//! or writes a file is refused with that reason; looking, navigating, selecting, copying, measuring and opening go on. Changes made
//! before it was turned on are kept, unsaved, with their history. It is off by default, so nothing changes for the desktop app or the CLI.

use crate::Session;

/// Commands that stay available while a session is read-only: they change neither a package nor a file. Everything else is refused, so a
/// command added later is refused until it is listed here.
const STAYS_AVAILABLE: [&str; 36] = [
    // reading and inspecting
    "session.inspect",
    "session.environment",
    "graph.templates",
    "graph.cook",
    "graph.properties",
    "folder.properties",
    "graph.node.info",
    "graph.node.parameterInfo",
    "graph.function.node.info",
    "graph.function.variables",
    "graph.exposed.prepare",
    "graph.instance.reference",
    "library.list",
    "library.tree",
    // navigating and selecting (the selection is not part of a package)
    "graph.open",
    "package.activate",
    "graph.select",
    "graph.selectUpstream",
    "graph.selectDownstream",
    "graph.annotation.select",
    "edit.selectAll",
    "edit.selectNone",
    "edit.copy",
    "explorer.copy",
    "edit.finish",
    // the views
    "view.2d",
    "view.3d",
    "view.3d.reset",
    "view.3d.resetCamera",
    "view.3d.resetEnvironment",
    "view.3d.resetLights",
    "view.3d.resetMaterial",
    "view.3d.viewpoint",
    "view.3d.frame",
    "view.previewSize",
    // opening a file reads it
    "file.open",
];

impl Session {
    /// Make the open packages read-only for `reason` (shown to whoever runs a refused command), or writable again with `None`. An empty
    /// reason counts as `None`.
    pub fn set_read_only(&mut self, reason: Option<String>) {
        self.read_only = reason.map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
    }

    /// Why the session is read-only, while it is.
    pub fn read_only(&self) -> Option<&str> {
        self.read_only.as_deref()
    }
}

/// Why the command `id` is refused before it runs, if it is: the session is read-only and the command is not one that stays available.
pub(crate) fn refusal<'a>(session: &'a Session, id: &str) -> Option<&'a str> {
    session.read_only().filter(|_| !STAYS_AVAILABLE.contains(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A listed id that is not a command any more is a stale entry.
    #[test]
    fn every_listed_command_exists() {
        for id in STAYS_AVAILABLE {
            assert!(crate::commands::find(id).is_some(), "{id} is on the read-only list but is not a command");
        }
    }
}

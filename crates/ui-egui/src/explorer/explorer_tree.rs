use super::{
    ExplorerState, ExplorerTarget, context_menu,
    read_only_package::{READ_ONLY_HINT, ReadOnlyPackage},
};
use crate::{MaterialCraftApp, graph_drag_payload::GraphDragPayload, i18n::tr};
use craft_behavior::{DisplayOrder, EditEvent, IconId, ItemSource, Selection, SelectionChange};
use craft_theme::variant::Tone;
use craft_ui::{
    contract::{Bind, CollectionEvent, DropAt, DropKind, DropPlace, HoverKeys, LeadSource, ListDrag, Props as _, SelectMode, ShowContainer as _, ShownRow},
    list::{List, ListRow},
    menu::Menu,
    primitives::IconSpec,
    runtime::env::Env,
    style::{StyleCx, rgba_color},
};
use egui::Ui;
use materialcraft_engine::{
    GraphTarget, Session,
    core::{Graph, NodeId, Package, Resource},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

/// What one pass of the tree asks the Explorer to do once the list has been shown.
#[derive(Default)]
pub(super) struct Output {
    /// A row command to run on its target: a double click or Enter, or Delete.
    pub action: Option<(ExplorerTarget, &'static str)>,
    /// A port row was activated: its document, graph and node.
    pub opened_node: Option<(u64, usize, NodeId)>,
    /// A drop onto a package or folder row: the target moved and the folder it moves to.
    pub movement: Option<(ExplorerTarget, String)>,
    /// A graph row was picked.
    pub inspected_graph: Option<GraphTarget>,
    /// A package row was picked: its document.
    pub inspected_package: Option<u64>,
    /// A port row was picked: its document, graph and node.
    pub picked_node: Option<(u64, usize, NodeId)>,
    /// A folder row was picked: its document and path.
    pub inspected_folder: Option<(u64, String)>,
    /// A resource name is unique within its document, even when moved to another folder.
    pub inspected_resource: Option<(u64, String)>,
    /// A rename the in-place editor committed.
    pub renamed: Option<(ExplorerTarget, String)>,
}

/// One row of the tree.
struct Row {
    target: ExplorerTarget,
    name: String,
    icon: &'static str,
    depth: usize,
    has_children: bool,
    open: bool,
    warning: String,
    /// The package's saved path, shown as the row's hover text.
    path: Option<String>,
    /// The package has unsaved changes.
    modified: bool,
}

/// Links between visible tree rows, including siblings separated by an expanded subtree.
#[derive(Clone, Copy, Default)]
struct Branch {
    parent: Option<usize>,
    continues: bool,
}

/// The rows of every open package, in display order; rebuilt each pass from the session.
struct ExplorerRows {
    rows: Vec<Row>,
    /// Each row's place in `rows`, so drawing a row finds it without a scan.
    index: HashMap<ExplorerTarget, usize>,
    /// The `.sbs` path of each graph row, which a graph drag carries.
    graph_paths: Arc<HashMap<ExplorerTarget, String>>,
}

/// One package's walk: what its folders and graphs need to build rows.
struct Walk<'a> {
    document: u64,
    package: &'a Package,
    folders: BTreeSet<String>,
    warnings: Vec<String>,
    closed: &'a HashSet<ExplorerTarget>,
}

/// The name a package's row shows: its file name, else the package name, with `*` while it has unsaved changes.
pub(crate) fn package_row_name(package: &materialcraft_engine::core::Package, path: Option<&str>, modified: bool) -> String {
    let name = path.and_then(|path| path.rsplit(['/', '\\']).next()).unwrap_or(&package.name);
    format!("{name}{}", if modified { "*" } else { "" })
}

impl ExplorerRows {
    fn new(session: &Session, closed: &HashSet<ExplorerTarget>) -> Self {
        let mut rows = Vec::new();
        let mut graph_paths = HashMap::new();
        for (document, package, path, modified) in session.open_packages() {
            for (index, graph) in package.graphs.iter().enumerate() {
                graph_paths.insert(ExplorerTarget::Graph { document, index }, graph.sbs_path());
            }

            let warnings: Vec<String> = package
                .graphs
                .iter()
                .map(|graph| {
                    materialcraft_engine::function_inspection::warnings(graph).into_iter().flat_map(|(_, messages)| messages).collect::<Vec<_>>().join("\n")
                })
                .collect();
            let package_warning = warnings.iter().filter(|warning| !warning.is_empty()).cloned().collect::<Vec<_>>().join("\n");

            let name = package_row_name(package, path, modified);
            let walk = Walk { document, package, folders: package.folder_paths(), warnings, closed };
            let target = ExplorerTarget::Package { document };
            let mut children = Vec::new();
            let open = !closed.contains(&target);
            let has_children = walk.children(&mut children, open);

            rows.push(Row { target, name, icon: "mc-cube", depth: 0, has_children, open, warning: package_warning, path: path.map(str::to_string), modified });
            rows.append(&mut children);
        }

        let index = rows.iter().enumerate().map(|(at, row)| (row.target.clone(), at)).collect();
        ExplorerRows { rows, index, graph_paths: Arc::new(graph_paths) }
    }

    fn row(&self, key: &ExplorerTarget, ctx: &egui::Context, graphite: bool) -> ListRow<'static> {
        let Some(row) = self.index.get(key).and_then(|at| self.rows.get(*at)) else { return ListRow::spacer() };

        // The image used on a node has extra padding. Use the full icon slot in the Explorer.
        let icon = match (&row.target, row.icon) {
            (ExplorerTarget::Package { .. }, _) if graphite => "package",
            (_, "mc-node-bitmap") if graphite => "image-bold",
            (_, "mc-node-input-value") if graphite => "wave-sine-bold",
            _ => row.icon,
        };
        let line = ListRow::new(row.name.clone()).depth(row.depth).icon(IconSpec::svg(IconId::new(icon)));
        let line = if matches!(row.target, ExplorerTarget::Package { .. }) { line.strong(true).italic(row.modified) } else { line };
        let line = if row.has_children { line.group(row.open) } else { line };

        let line = match &row.path {
            Some(path) if ReadOnlyPackage::for_path(ctx, path) => {
                let hint = tr(READ_ONLY_HINT);
                line.icon(IconSpec::glyph(&ReadOnlyPackage)).description(hint).tooltip(format!("{path}\n{hint}"))
            }
            Some(path) => line.tooltip(path.clone()),
            None => line,
        };

        if row.warning.is_empty() { line } else { line.trailing_icon(IconSpec::svg(IconId::new("mc-warning")), row.warning.clone()).trailing_tone(Tone::Warn) }
    }

    /// Keep the last row at each depth on the current path. A peer continues its branch
    /// through the preceding subtree, even if those descendants are scrolled out of view.
    fn branch_links(&self) -> Vec<Branch> {
        let mut links = vec![Branch::default(); self.rows.len()];
        let mut path: Vec<usize> = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            if let Some(&peer) = path.get(row.depth) {
                links[peer].continues = true;
            }
            path.truncate(row.depth);
            links[at].parent = path.last().copied();
            path.push(at);
        }
        links
    }

    /// Keep the elbow to the left of the disclosure, at the same column for every sibling.
    /// The list retains all hit areas, focus and drag handling.
    fn branches(&self, ui: &Ui, env: &Env, shown: &[ShownRow<ExplorerTarget>], selection: &Selection<ExplorerTarget>) {
        let control = StyleCx::of_env(ui.ctx(), env).control();
        let colors = &env.tokens.color;
        let rtl = env.view().direction().is_rtl();
        let links = self.branch_links();
        for item in shown {
            let Some(&at) = self.index.get(&item.key) else { continue };
            let row = &self.rows[at];
            if row.depth == 0 || !item.visible_rect.is_positive() {
                continue;
            }

            // A deep tree gives up its indent before the icon and label. Leave compressed rows clear.
            let disclosure = control.pad_x + (row.depth as f32 + 0.5) * control.icon;
            let label = env.tokens.size.control.sm;
            if disclosure + 1.5 * control.icon + control.gap + label + control.pad_x > item.rect.width() {
                continue;
            }
            let painter = ui.painter().with_clip_rect(item.visible_rect);
            let column = |depth: usize| {
                let offset = control.pad_x + (depth as f32 - 0.5) * control.icon;
                if rtl { item.rect.right() - offset } else { item.rect.left() + offset }
            };
            let x = column(row.depth);
            let y = item.rect.center().y;
            let end = if links[at].continues { item.rect.bottom() } else { y };
            let ink = if selection.contains(&item.key) { colors.text.on_selected } else { colors.line.control_edge };
            let stroke = egui::Stroke::new(env.tokens.stroke.thin, rgba_color(ink));
            let mut parent = links[at].parent;
            while let Some(ancestor) = parent {
                let depth = self.rows[ancestor].depth;
                if depth > 0 && links[ancestor].continues {
                    painter.vline(column(depth), item.rect.y_range(), stroke);
                }
                parent = links[ancestor].parent;
            }
            let arm = control.icon * if row.has_children { 0.4 } else { 1.4 };
            painter.vline(x, item.rect.top()..=end, stroke);
            painter.hline(if rtl { x - arm..=x } else { x..=x + arm }, y, stroke);
        }
    }
}

enum PackageItem<'a> {
    Folder(&'a str),
    Resource(&'a Resource),
    Graph(usize, &'a Graph),
}

impl Walk<'_> {
    /// Index direct children once and emit visible rows in folder, resource, graph order.
    fn children(&self, rows: &mut Vec<Row>, open: bool) -> bool {
        let mut children: HashMap<&str, Vec<PackageItem<'_>>> = HashMap::new();
        for folder in &self.folders {
            let parent = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
            children.entry(parent).or_default().push(PackageItem::Folder(folder));
        }
        for resource in &self.package.resources {
            children.entry(&resource.folder).or_default().push(PackageItem::Resource(resource));
        }
        for (index, graph) in self.package.graphs.iter().enumerate() {
            children.entry(&graph.folder).or_default().push(PackageItem::Graph(index, graph));
        }

        let mut root = children.remove("").unwrap_or_default();

        // Hide the implicit Resources group while it is empty
        root.retain(|item| !matches!(item, PackageItem::Folder(path) if path.eq_ignore_ascii_case("Resources") && !children.contains_key(path)));
        let has_children = !root.is_empty();
        if !open {
            return has_children;
        }

        let document = self.document;

        let mut pending: Vec<_> = root.into_iter().rev().map(|item| (item, 1)).collect();
        while let Some((item, depth)) = pending.pop() {
            match item {
                PackageItem::Folder(path) => {
                    let target = ExplorerTarget::Folder { document, path: path.to_string() };
                    let open = !self.closed.contains(&target);
                    let contents = children.remove(path).unwrap_or_default();

                    rows.push(Row {
                        name: path.rsplit('/').next().unwrap_or(path).to_string(),
                        target,
                        icon: "mc-folder",
                        depth,
                        has_children: !contents.is_empty(),
                        open,
                        warning: String::new(),
                        path: None,
                        modified: false,
                    });
                    if open {
                        pending.extend(contents.into_iter().rev().map(|item| (item, depth + 1)));
                    }
                }
                PackageItem::Resource(resource) => rows.push(Row {
                    target: ExplorerTarget::Resource { document, name: resource.name.clone() },
                    name: resource.name.clone(),
                    icon: if resource.is_mesh() { "mc-cube" } else { "mc-node-bitmap" },
                    depth,
                    has_children: false,
                    open: false,
                    warning: if resource.bytes.is_empty() { tr("Missing resource").to_string() } else { String::new() },
                    path: None,
                    modified: false,
                }),
                PackageItem::Graph(index, graph) => self.graph_rows(rows, depth, index, graph),
            }
        }
        has_children
    }

    fn graph_rows(&self, rows: &mut Vec<Row>, depth: usize, index: usize, graph: &Graph) {
        let document = self.document;
        let target = ExplorerTarget::Graph { document, index };
        let mut ports = graph.nodes.iter().filter(|node| matches!(node.def.as_str(), "output" | "input_color" | "input_grayscale" | "input_value")).peekable();
        let has_children = graph.function.is_none() && ports.peek().is_some();
        let open = !self.closed.contains(&target);

        rows.push(Row {
            name: graph.name.clone(),
            icon: if graph.function.is_some() { "mc-function-graph" } else { "mc-graph" },
            depth,
            has_children,
            open,
            warning: self.warnings.get(index).cloned().unwrap_or_default(),
            path: None,
            modified: false,
            target,
        });

        if open && has_children {
            rows.extend(ports.map(|node| Row {
                target: ExplorerTarget::Node { document, graph: index, node: node.id },
                name: crate::graph::node_label(node),
                icon: if node.def == "input_value" { "mc-node-input-value" } else { "mc-node-bitmap" },
                depth: depth + 1,
                has_children: false,
                open: false,
                warning: String::new(),
                path: None,
                modified: false,
            }));
        }
    }
}

impl DisplayOrder<ExplorerTarget> for ExplorerRows {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, at: usize) -> ExplorerTarget {
        self.rows[at].target.clone()
    }

    fn depth(&self, at: usize) -> usize {
        self.rows[at].depth
    }

    fn has_children(&self, at: usize) -> bool {
        self.rows[at].has_children
    }

    fn open(&self, at: usize) -> bool {
        self.rows[at].open
    }

    /// The row's name, which the rename field opens with and is named by.
    fn text(&self, at: usize) -> Option<std::borrow::Cow<'_, str>> {
        Some(self.rows[at].name.as_str().into())
    }
}

impl ItemSource<ExplorerTarget> for ExplorerRows {}

/// Record a row pick for inspection or port selection.
fn pick(state: &mut ExplorerState, out: &mut Output, target: ExplorerTarget) {
    match &target {
        ExplorerTarget::Graph { document, index } => out.inspected_graph = Some(GraphTarget { document: *document, graph: *index }),
        ExplorerTarget::Folder { document, path } => out.inspected_folder = Some((*document, path.clone())),
        ExplorerTarget::Package { document } => out.inspected_package = Some(*document),
        ExplorerTarget::Node { document, graph, node } => out.picked_node = Some((*document, *graph, *node)),
        ExplorerTarget::Resource { document, name } => out.inspected_resource = Some((*document, name.clone())),
    }
    state.selected = Some(target);
}

/// The id the tree's `List` is built with, which a rename request names.
pub(super) fn list_id() -> egui::Id {
    egui::Id::NULL.with("materialcraft.explorer.tree")
}

/// Whether a drop can land on the row: packages and folders take drops.
fn takes_drops(target: &ExplorerTarget) -> bool {
    matches!(target, ExplorerTarget::Package { .. } | ExplorerTarget::Folder { .. })
}

/// Shows the open packages as one tree list and reports what the user did.
pub(super) fn show(app: &mut MaterialCraftApp, ui: &mut Ui) -> Output {
    let mut out = Output::default();

    // Block Backspace deletion and leave remapped row keys to the command board
    use craft_ui::runtime::keys::{Intent, intents_of, settle};
    let mut intents = intents_of(ui.ctx(), Some(list_id()), false);
    let mut taken = intents.take_exact(&Intent::delete(false, craft_behavior::Granularity::Unit));
    for (id, intent) in [
        ("ui.explorer.openRow", Intent::Activate),
        ("ui.explorer.renameRow", Intent::Rename),
        ("ui.explorer.removeRow", Intent::delete(true, craft_behavior::Granularity::Unit)),
    ] {
        if app.ui.shortcut_overrides.get(id).is_some() && super::row_shortcut(app, id).is_some() {
            taken |= intents.take_exact(&intent);
        }
    }
    if taken {
        settle(ui.ctx(), Some(list_id()), &intents);
    }

    let list = {
        let session = &app.session;
        let state = &app.ui.explorer;
        let rows = ExplorerRows::new(session, &state.closed);

        // Highlight the open graph until the user picks a row
        let selected = state.selected.clone().or_else(|| {
            let open = ExplorerTarget::Graph { document: session.document_id, index: session.graph };
            rows.index.contains_key(&open).then_some(open)
        });
        let mut selection = selected.map_or_else(Selection::default, Selection::single);
        let paths = Arc::clone(&rows.graph_paths);
        let ctx = ui.ctx().clone();
        let list = List::<ExplorerTarget>::new(tr("Explorer"))
            .id(list_id())
            .select(SelectMode::Single)
            .tree(true)
            .rename(true)
            .deletable(true)
            .hover_keys(HoverKeys::ALL)
            .can_rename(|key| match key {
                ExplorerTarget::Graph { .. } => true,
                ExplorerTarget::Folder { .. } => !key.is_resources_root(),
                _ => false,
            })
            .drag_payload(move |drag: &ListDrag<ExplorerTarget>| match &drag.grabbed {
                ExplorerTarget::Graph { document, .. } => paths.get(&drag.grabbed).map(|name| GraphDragPayload { document: *document, name: name.clone() }),
                _ => None,
            })
            .drag_payload(|drag: &ListDrag<ExplorerTarget>| match &drag.grabbed {
                ExplorerTarget::Folder { .. } if !drag.grabbed.is_resources_root() => Some(drag.grabbed.clone()),
                ExplorerTarget::Resource { .. } => Some(drag.grabbed.clone()),
                _ => None,
            })
            .takes_drop(DropKind::new(DropPlace::Onto, |payload: &GraphDragPayload, at: &DropAt<ExplorerTarget>| {
                matches!(at, DropAt::Onto(target) if takes_drops(target) && !target.is_resources() && target.document() == payload.document)
            }))
            .takes_drop(DropKind::new(DropPlace::Onto, |payload: &ExplorerTarget, at: &DropAt<ExplorerTarget>| {
                matches!(at, DropAt::Onto(target) if takes_drops(target) && target.document() == payload.document())
            }))
            .selection(Bind::bound(&mut selection));
        let env = Env::of(ui);
        let graphite = crate::appearance::is_graphite(&env);
        let response = crate::sidebar::tree(ui, list, &rows, |key| rows.row(key, &ctx, graphite));
        if graphite {
            rows.branches(ui, &env, &response.shown, &selection);
        }
        response
    };

    let (session, state) = (&app.session, &mut app.ui.explorer);
    for event in list.events {
        match event {
            CollectionEvent::Picked { key, .. } => pick(state, &mut out, key),
            CollectionEvent::Selection { change, by, .. } => {
                let key = match change {
                    SelectionChange::Set(keys) => keys.into_iter().last(),
                    SelectionChange::Toggle(key) => Some(key),
                    _ => None,
                };
                if let Some(key) = key {
                    if matches!(by, LeadSource::Pointer) {
                        pick(state, &mut out, key);
                    } else {
                        state.selected = Some(key);
                    }
                }
            }
            CollectionEvent::ContextMenu(request) => pick(state, &mut out, request.key),
            CollectionEvent::Activate(target) => match target {
                ExplorerTarget::Graph { .. } => out.action = Some((target, "graph.open")),
                ExplorerTarget::Package { .. } | ExplorerTarget::Folder { .. } => out.action = Some((target, "activate")),
                ExplorerTarget::Node { document, graph, node } => out.opened_node = Some((document, graph, node)),

                // Enter also inspects images. Activating a mesh still opens it in the 3D view
                ExplorerTarget::Resource { document, ref name } => {
                    if session.package(document).is_ok_and(|package| package.resource(name).is_some_and(materialcraft_engine::core::Resource::is_mesh)) {
                        out.action = Some((target, "view.3d.useResource"));
                    } else {
                        pick(state, &mut out, target);
                    }
                }
            },
            CollectionEvent::Open(change) => {
                if change.open {
                    state.closed.remove(&change.key);
                } else {
                    state.closed.insert(change.key);
                }
            }
            CollectionEvent::Delete(keys) => {
                // Require an explicit row selection before deleting a graph
                let deletion = keys.into_iter().filter(|key| state.selected.as_ref() == Some(key)).find_map(|key| match &key {
                    ExplorerTarget::Graph { .. } => Some((key, "graph.delete")),
                    ExplorerTarget::Folder { .. } if !key.is_resources_root() => Some((key, "folder.remove")),
                    _ => None,
                });
                if deletion.is_some() {
                    out.action = deletion;
                }
            }
            CollectionEvent::Rename(EditEvent::Commit { after, .. }) => out.renamed = Some((after.key, after.name)),
            CollectionEvent::Dropped { at: DropAt::Onto(target), payload, .. } => {
                let Ok(package) = session.package(target.document()) else { continue };
                let Some(parent) = target.folder(package) else { continue };
                if let Some(graph) = payload.get::<GraphDragPayload>()
                    && graph.document == target.document()
                    && let Some((index, _)) = package.graph_by_name(&graph.name)
                {
                    out.movement = Some((ExplorerTarget::Graph { document: graph.document, index }, parent));
                } else if let Some(moved) = payload.get::<ExplorerTarget>()
                    && moved.document() == target.document()
                {
                    out.movement = Some((moved.clone(), parent));
                }
            }
            _ => {}
        }
    }

    // Menu::context needs the request on every pass while the menu is open
    if let Some(request) = &list.menu {
        match &request.key {
            ExplorerTarget::Node { document, graph, node } => {
                if *document == app.session.document_id {
                    let rows = crate::material_preview_menu::rows(app, *graph, *node);
                    let _ = Menu::context(tr("Port menu"), &list.response).show(ui, |ui, _| craft_menu::context::rows(ui, &rows));
                }
            }
            target => {
                context_menu::show(ui, &list.response, target, super::graph_path(app, target).as_deref(), super::bundled(app, ui.ctx(), target.document()))
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_graph_continues_the_package_branch_past_material_outputs() {
        let mut material = Graph::new("Material");
        let node = material.add_node("output", [0.0; 2]);
        let mut function = Graph::new("Function");
        function.function = Some(Default::default());
        let mut package = Package::new("Graphs");
        package.graphs.extend([material, function]);
        let session = Session::new(package);
        let document = session.document_id;
        let rows = ExplorerRows::new(&session, &HashSet::new());
        let links = rows.branch_links();
        let graph = rows.index[&ExplorerTarget::Graph { document, index: 0 }];
        let function = rows.index[&ExplorerTarget::Graph { document, index: 1 }];
        let output = rows.index[&ExplorerTarget::Node { document, graph: 0, node }];

        assert_eq!(links[graph].parent, links[function].parent);
        assert_eq!(links[output].parent, Some(graph));
        assert!(links[graph].continues);
        assert!(!links[output].continues && !links[function].continues);
    }

    #[test]
    fn a_deeply_filed_graph_and_its_ports_remain_reachable_when_expanded() {
        let mut graph = Graph::new("Leaf");
        graph.folder = (0..80).map(|i| format!("Group{i}")).collect::<Vec<_>>().join("/");
        let node = graph.add_node("output", [0.0; 2]);
        let mut package = Package::new("Deep folders");
        package.graphs.push(graph);
        let session = Session::new(package);
        let document = session.document_id;
        let target = ExplorerTarget::Graph { document, index: 0 };
        let port = ExplorerTarget::Node { document, graph: 0, node };

        let expanded = ExplorerRows::new(&session, &HashSet::new());
        let graph_row = expanded.index[&target];
        assert_eq!(expanded.key(graph_row + 1), port);
        assert!(expanded.depth(graph_row + 1) > expanded.depth(graph_row));

        let folder = ExplorerTarget::Folder { document, path: "Group0".to_string() };
        let collapsed = ExplorerRows::new(&session, &HashSet::from([folder.clone()]));
        assert!(collapsed.has_children(collapsed.index[&folder]));
        assert!(!collapsed.index.contains_key(&target));
    }
}

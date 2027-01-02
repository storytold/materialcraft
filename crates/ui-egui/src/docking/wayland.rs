//! Wayland lets the compositor move windows but does not expose desktop positions.
//! DockArea needs positions for cross-window drops. Mount its floating groups separately
//! so their title bars start an OS move and their Dock buttons restore the saved layout.

use super::*;
use craft_behavior::dock::Floating;
use craft_host::target::WindowChrome;
use craft_ui::contract::{Props as _, Sizing};
use craft_ui::docking::{FloatingGroup, native};
use craft_ui::runtime::windows::WindowHost;
use craft_ui::sections::HeaderAction;

// Keep legacy columns with more than one group and their collapse controls in DockArea
fn standalone(window: &Floating<Panel>) -> Option<Panel> {
    let [group] = window.column.groups.as_slice() else { return None };
    let [panel] = group.panels.as_slice() else { return None };
    (!window.column.iconic && !group.minimized).then_some(*panel)
}

pub(super) fn partition(ui: &Ui, config: &DockConfig, shown: &Workspace, root: &mut Option<Tracked<BTreeSet<PanelKey>>>) {
    let host = WindowHost::of(ui.ctx());
    let floating = &shown.layout().floating;
    if floating.is_empty() || !config.native_windows || host.positions_reported() || !host.viewports_available() {
        *root = None;
        return;
    }

    let keep = root.get_or_insert_with(Tracked::default);
    for panel in Panel::ALL {
        let key = PanelKey::of(&panel);
        let detached = floating.iter().any(|window| standalone(window) == Some(panel));
        if detached && keep.contains(&key) {
            keep.remove(&key);
        } else if !detached && !keep.contains(&key) {
            keep.insert(key);
        }
    }
}

impl Panels<'_> {
    pub(super) fn show_wayland_windows(&mut self, ui: &mut Ui, shown: &Workspace, specs: &Specs, focus: Option<Panel>, raise: Option<Panel>) {
        for window in &shown.layout().floating {
            if let Some(panel) = standalone(window) {
                let spec = specs.spec(&panel);
                let native = native::spec_for(std::slice::from_ref(&spec)).chrome(WindowChrome::Integrated).over_full_screen(true);
                let mut group = FloatingGroup::new(spec.label, window.rect)
                    .id(ui.make_persistent_id(("floating panel", window.id)))
                    .limits(spec.limits)
                    .sized(Sizing::Fill)
                    .grip(true)
                    .native(native);
                if focus == Some(panel) || raise == Some(panel) {
                    group = group.raise();
                }

                let output = group
                    .show_group(ui, |ui, cx| {
                        self.group_view(&[panel], 0, ui, GroupAt::Show(cx.rect), cx);
                        crate::toolbar::finish(ui);
                    })
                    .output;

                if output.action == Some(HeaderAction::Close) {
                    title_actions::invoke(self.app, title_actions::PanelTitleTarget::Panel(panel), title_actions::PanelTitleAction::Close);
                } else if let Some(placed) = output.placed
                    && placed.rect.size() != window.rect.size()
                    && title_actions::is_floating(self.app, title_actions::PanelTitleTarget::Panel(panel))
                {
                    let rect = egui::Rect::from_min_size(window.rect.min, placed.rect.size());
                    self.app.ui.dock.apply(Action::move_floating(panel, rect));
                }
            }
        }
    }
}

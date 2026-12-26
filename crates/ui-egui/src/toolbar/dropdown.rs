//! Toolbar buttons are compact. Open their rows in the same menu layer as the main menu bar.

use craft_theme::ControlSize;
use craft_ui::contract::{Bind, POPUP_PAD, Props as _, Show as _, ShowContainer as _, ThemeScope, Trigger};
use craft_ui::layout_components::Stack;
use craft_ui::menu::{Menu, MenuItem, layer};
use craft_ui::popover::Popover;
use craft_ui::runtime::env::{Env, Label, with_env};
use egui::{Response, Ui};

pub(crate) fn show(ui: &mut Ui, label: impl Into<Label>, button: &Response, rows: impl FnMut(&mut Ui)) {
    bound(ui, label, button, None, rows);
}

pub(crate) fn values(ui: &mut Ui, label: impl Into<Label>, button: &Response, rows: impl FnMut(&mut Ui)) {
    dropdown(ui, label.into(), button, None, true, rows);
}

/// A manual open request replaces the button trigger. Report the close to the caller.
pub(crate) fn bound(ui: &mut Ui, label: impl Into<Label>, button: &Response, open: Option<&mut bool>, rows: impl FnMut(&mut Ui)) -> bool {
    dropdown(ui, label.into(), button, open, false, rows)
}

fn dropdown(ui: &mut Ui, label: Label, button: &Response, open: Option<&mut bool>, values: bool, mut rows: impl FnMut(&mut Ui)) -> bool {
    let (trigger, open) = match open {
        Some(open) => (Trigger::Manual, Bind::bound(open)),
        None => (Trigger::Press, Bind::kept()),
    };

    let shown = Popover::new(label.clone(), open).pad(POPUP_PAD).overlay(|_| layer(false).opened_by(button, trigger)).show(ui, |ui, _| {
        body(ui, Stack::new(), |ui| {
            let menu = Menu::inline(label.clone()).wraps(true);
            let menu = if values { menu.values() } else { menu };
            menu.show(ui, |ui, _| rows(ui));
        });
    });
    shown.output.closed.is_some()
}

/// Give manually anchored menus the same font, palette and row size as a menu button.
pub(crate) fn body(ui: &mut Ui, stack: Stack<'_>, mut contents: impl FnMut(&mut Ui)) {
    let mut theme = ThemeScope::new();
    if crate::appearance::is_graphite(&Env::of(ui))
        && let Some(root) = crate::appearance::graphite::ROOT.as_ref()
    {
        theme = theme.theme(root.clone());
    }
    with_env(
        ui,
        |scope| scope.size = Some(ControlSize::Md),
        |ui| {
            stack.theme(theme).show(ui, |ui, _| contents(ui));
        },
    );
}

/// A menu heading shares its neighbours' label column and body font. The default heading
/// uses the smaller shortcut font. Keep it out of keyboard navigation and expose its role.
pub(crate) fn heading(ui: &mut Ui, label: &'static str) {
    if !crate::appearance::is_graphite(&Env::of(ui)) {
        MenuItem::heading(label).show(ui);
        return;
    }
    let row = MenuItem::new(label).enabled(false).show(ui);
    ui.ctx().accesskit_node_builder(row.response.id, |node| {
        node.set_role(egui::accesskit::Role::Heading);
        node.clear_disabled();
    });
}

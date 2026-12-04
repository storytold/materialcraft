//! Find in graphs (Ctrl+F): search every graph of every open package for nodes, frames, comments
//! and pins, and reveal the one picked. The search and the reveal are the engine's `graph.find` and
//! `graph.reveal` commands.

use egui::{Align2, Key, RichText, vec2};
use egui_phosphor::regular as icon;
use serde_json::{Value, json};

use crate::MaterialCraftApp;
use crate::i18n::tr;
use crate::shell::modality::Modality;
use crate::theme::Tokens;

pub(crate) struct FindWindow {
    text: String,
    /// The query `found` answers
    searched: Option<String>,
    found: Vec<Value>,
    selected: usize,
    /// Give the search field the keyboard on the next pass
    focus: bool,
}

/// Open the window, or give its field the keyboard again when it is open
pub(crate) fn open(app: &mut MaterialCraftApp) {
    match &mut app.find {
        Some(find) => find.focus = true,
        None => app.find = Some(FindWindow { text: String::new(), searched: None, found: Vec::new(), selected: 0, focus: true }),
    }
}

fn icon_of(kind: &str) -> &'static str {
    match kind {
        "frame" => icon::FRAME_CORNERS,
        "comment" => icon::CHAT_TEXT,
        "pin" => icon::MAP_PIN,
        _ => icon::CUBE,
    }
}

/// The untranslated name of a match's kind, for its row's accessible name
fn kind_name(kind: &str) -> &'static str {
    match kind {
        "frame" => "Frame",
        "comment" => "Comment",
        "pin" => "Pin",
        _ => "Node",
    }
}

/// Where a match is: its graph, and its package when more than one is open
fn location(found: &Value, packages: usize) -> String {
    let graph = found["graphName"].as_str().unwrap_or_default();
    if packages > 1 { format!("{graph} · {}", found["package"].as_str().unwrap_or_default()) } else { graph.to_string() }
}

fn status(find: &FindWindow) -> String {
    match find.found.len() {
        _ if find.text.trim().is_empty() => tr("Type to find nodes, frames, comments and pins").to_string(),
        0 => tr("No match").to_string(),
        1 => tr("1 match").to_string(),
        count => format!("{count} {}", tr("matches")),
    }
}

pub(crate) fn show(app: &mut MaterialCraftApp, ctx: &egui::Context) {
    let Some(mut find) = app.find.take() else { return };
    if find.searched.as_deref() != Some(find.text.as_str()) {
        find.found = app.run("graph.find", json!({"query": find.text})).and_then(|found| found.as_array().cloned()).unwrap_or_default();
        find.searched = Some(find.text.clone());
        find.selected = 0;
    }

    let blocked = Modality::capture(app, ctx).is_blocked();
    let packages = app.session.open_packages().len();
    let tokens = Tokens::get(ctx);
    let mut open = true;
    let mut pick = None;
    let mut close = false;
    egui::Window::new(tr("Find in graphs"))
        .id(egui::Id::unique("find-in-graphs"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_TOP, vec2(0.0, 64.0))
        .default_width(360.0)
        .show(ctx, |ui| {
            if blocked {
                ui.disable();
            }

            let (up, down, enter) = ui.input(|input| {
                let pressed = |key| !blocked && input.key_pressed(key);
                (pressed(Key::ArrowUp), pressed(Key::ArrowDown), pressed(Key::Enter))
            });
            let field =
                ui.add(egui::TextEdit::singleline(&mut find.text).hint_text(tr("Find nodes, frames, comments and pins...")).desired_width(f32::INFINITY));
            crate::widgets::name(&field, egui::Role::SearchInput, tr("Find in graphs"));
            if find.focus && !blocked {
                field.request_focus();
                find.focus = false;
            }

            let in_field = field.has_focus() || field.lost_focus();
            if in_field && down {
                find.selected = (find.selected + 1).min(find.found.len().saturating_sub(1));
            }
            if in_field && up {
                find.selected = find.selected.saturating_sub(1);
            }
            if in_field && enter && field.lost_focus() {
                pick = find.found.get(find.selected).cloned();
            }
            if !blocked && crate::framework::escape_pressed(ui.ctx()) {
                close = true;
            }

            let status = ui.label(RichText::new(status(&find)).color(tokens.text_dim));
            // Screen readers hear the count change while the user types
            ui.ctx().accesskit_node_builder(status.id, |node| node.set_live(egui::accesskit::Live::Polite));

            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (index, found) in find.found.iter().enumerate() {
                    let kind = found["kind"].as_str().unwrap_or_default();
                    let label = found["label"].as_str().unwrap_or_default();
                    let shown = if label.is_empty() { tr("(untitled)") } else { label };
                    let place = location(found, packages);
                    let row = ui.add(
                        egui::Button::selectable(index == find.selected, format!("{}  {shown}", icon_of(kind)))
                            .min_size(vec2(ui.available_width(), 0.0))
                            .right_text(RichText::new(&place).size(10.0).color(tokens.text_dim)),
                    );
                    crate::widgets::name(&row, egui::Role::Button, &format!("{shown}, {}, {place}", tr(kind_name(kind))));
                    if index == find.selected && (up || down) {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() {
                        pick = Some(found.clone());
                    }
                }
            });
        });

    if let Some(found) = pick.filter(|_| !blocked)
        && crate::graph::reveal(app, &found)
    {
        crate::framework::focus_canvas(ctx);
        return;
    }
    if !open || close {
        crate::framework::focus_canvas(ctx);
        return;
    }

    app.find = Some(find);
}

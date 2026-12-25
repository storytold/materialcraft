use super::{base_params, image_input, marked, section, tr};
use crate::MaterialCraftApp;
use craft_behavior::IconId;
use craft_theme::variant::Tone;
use craft_ui::contract::{Props as _, Show as _};
use craft_ui::primitives::IconSpec;
use craft_ui::runtime::env::Env;
use craft_ui::style::StyleCx;
use egui::Ui;

/// Base controls can be replayed while the pointer edits a node-specific parameter.
#[derive(craft_ui::contract::MemoProps)]
struct BaseSection<'a> {
    target: (u64, usize, u64),
    authored: u64,
    unsaved: [bool; 6],
    warning: Option<String>,
    linked: Option<bool>,
    image_input: Option<bool>,
    inherited: Option<(u8, i32, [bool; 2])>,
    driven: Option<(u64, bool, Option<u64>)>,
    language: String,
    live_edit: Option<u64>,
    #[memo_props(covered_by = "authored", reason = "only the node's base parameters and input-size inheritance are shown")]
    node: &'a materialcraft_engine::core::Node,
    #[memo_props(covered_by = "driven", reason = "the other inputs are the saved marks, link, inherited fields, language and scripted requests above")]
    app: &'a mut MaterialCraftApp,
}

pub(super) fn base_section(app: &mut MaterialCraftApp, ui: &mut Ui, node: &materialcraft_engine::core::Node, unsaved: [bool; 6], warning: Option<String>) {
    let target = (app.session.document_id, app.session.graph, node.id.0);
    let key = (materialcraft_engine::GraphTarget::active(&app.session), node.id);

    // A function-driven row also reads graph bindings and the latest successful evaluation
    let result = app.session.cooked.nodes.get(&node.id);
    let driven = (!node.base.functions.is_empty())
        .then(|| (app.session.revision(), crate::cook::preview_ready(app), result.filter(|r| r.error.is_none()).map(|r| r.key)));
    let controls = app.node_controls.entry(key).or_default();
    let authored = if let Some((revision, _, _)) = driven {
        revision
    } else {
        let (base, version) = controls.base.get_or_insert_with(|| (node.base.clone(), app.session.revision()));
        if *base != node.base {
            base.clone_from(&node.base);
            *version = version.wrapping_add(1);
        }

        *version
    };
    let view = BaseSection {
        target,
        authored,
        unsaved,
        warning,
        driven,
        linked: controls.linked,
        image_input: image_input(app, node),
        inherited: result.map(|r| (r.base.format as u8, r.base.pixel_ratio, r.base.tiling)),
        language: app.ui.prefs.language.clone(),
        live_edit: (app.hooks.parameter_menu.is_some() || app.pending_text.is_some()).then(|| ui.ctx().cumulative_pass_nr()),
        node,
        app,
    };
    craft_ui::contract::MemoView::new("base-properties", view, |view, ui| {
        let title = marked(tr("Base parameters"), view.unsaved.contains(&true));
        let body = |ui: &mut Ui| base_params(view.app, ui, view.node, view.image_input);
        if let Some(message) = &view.warning {
            let mut pressed = false;
            crate::properties::with_controls(ui, "base", &title, |ui| pressed |= warning_button(ui, message), body);
            if pressed {
                view.app.toast_only(message.clone(), true);
            }
        } else {
            section(ui, "base", &title, body);
        }
    })
    .shown_out_of_view()
    .show(ui);
}

/// Show the same warning as Explorer. Keyboard activation also announces the diagnostic.
fn warning_button(ui: &mut Ui, message: &str) -> bool {
    let ink = StyleCx::of_env(ui.ctx(), &Env::of(ui)).tone(Tone::Warn);
    let icon = IconSpec::svg(IconId::new("mc-warning")).color(ink);
    crate::toolbar::option_button(icon).label(message.to_owned()).tooltip(message.to_owned()).show(ui).clicked()
}

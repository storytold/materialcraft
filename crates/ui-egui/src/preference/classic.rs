//! The framework's classic page and dialog. Its standard classic window omits Apply.
//! MaterialCraft keeps Apply in the same action column as OK and Cancel.

use std::cell::RefCell;

use craft_theme::variant::Tone;
use craft_ui::contract::{Bind, Show as _, ShowContainer as _};
use craft_ui::dialog::{ButtonPlace, Dialog};
use craft_ui::notices::{Notice, NoticeLayout};
use craft_ui::patterns::preferences::{MIN_SIZE, PreferencesDraft, PreferencesLayout, PreferencesPage, PreferencesState, PreferencesWords};
use craft_ui::runtime::env::Env;
use craft_ui::runtime::memory::SaveKey;
use craft_ui::runtime::overlay::CloseReason;
use craft_ui::runtime::words::CommonWords;
use craft_ui::sections::{DialogRole, FooterButton};
use egui::{Ui, Vec2, vec2};

use super::PrefsDraft;

pub(super) fn show(ui: &mut Ui, state: &mut PreferencesState, model: PrefsDraft<'_>) -> bool {
    // Craft's Classic opening dimensions are private to PreferencesWindow.
    const CLASSIC_SIZE: Vec2 = vec2(1030.0, 660.0);
    let env = Env::of(ui);
    let words = env.words::<PreferencesWords>();
    let common = env.words::<CommonWords>();
    let buttons = [
        FooterButton::new(common.ok.clone(), DialogRole::Accept).key("ok"),
        FooterButton::new(common.cancel.clone(), DialogRole::Cancel).key("cancel"),
        FooterButton::new(words.apply.clone(), DialogRole::Other).stays_open(true).enabled(model.differs()).key("apply"),
    ];

    // The body, footer and button callbacks run in sequence over the same draft.
    let session = RefCell::new((model, state));
    let mut open = true;
    let shown = Dialog::new(words.title.clone())
        .collection_body()
        .roomy(true)
        .opened(Bind::bound(&mut open))
        .resizable(true)
        .remember(SaveKey::new("materialcraft.preferences"))
        .overlay(|overlay| overlay.size(CLASSIC_SIZE).min_size(MIN_SIZE))
        .button_place(ButtonPlace::Side)
        .buttons(buttons)
        .close_on_enter(true)
        .on_pick(|button, _| {
            if matches!(button.part(), Some("ok" | "apply")) {
                let (model, state) = &mut *session.borrow_mut();
                state.error = model.apply().err();
            }
        })
        .close_guard(|button, _| button.role() != DialogRole::Accept || session.borrow().1.error.is_none())
        .footer(|ui, _| {
            if let Some(error) = &session.borrow().1.error {
                Notice::new(Tone::Bad, error.clone()).layout(NoticeLayout::Inline).show(ui);
            }
        })
        .show(ui, |ui, cx| {
            let (model, state) = &mut *session.borrow_mut();
            // The page's own search sits above the category list and keeps its keyboard suggestions.
            let result = PreferencesPage::new(Bind::bound(state)).layout(PreferencesLayout::Classic).show(ui, model);
            if result.escaped {
                cx.request_close();
            }
        });
    if let Some(reason) = shown.output.closed {
        if reason != CloseReason::Activated {
            session.borrow_mut().0.cancel();
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::{MaterialCraftApp, UiState};
    use egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn classic_page_selection_keeps_materialcraft_edits_staged() {
        let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), UiState::default());
        app.ui.windows.preferences = true;
        app.ui.preferences_page = "general".into();
        let initial = app.ui.prefs.invert_zoom;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1400.0, 960.0))
            .with_context_setup(|ctx| {
                MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
            })
            .build_ui_state(|ui, app| super::super::show(app, ui), app);
        h.run_steps(4);
        let search = h.get_by_role_and_label(Role::TextInput, "Search settings").rect();
        let general = h.get_by_role_and_label(Role::ListItem, "General").rect();
        assert!(search.bottom() <= general.top() && search.x_range().contains(general.center().x), "search {search:?} above categories {general:?}");
        h.get_by_role_and_label(Role::CheckBox, "Invert zoom in views").click();
        h.run_steps(3);
        assert!(h.query_by_role_and_label(Role::Button, "Prev").is_none());
        assert!(h.query_by_role_and_label(Role::Button, "Next").is_none());
        h.get_by_role_and_label(Role::ListItem, "Projects").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.preferences_page, "projects");
        h.get_by_role_and_label(Role::ListItem, "General").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.preferences_page, "general");
        assert_eq!(h.state().ui.prefs.invert_zoom, initial);
        h.get_by_role_and_label(Role::Button, "Apply").click();
        h.run_steps(3);
        assert_ne!(h.state().ui.prefs.invert_zoom, initial);
        assert!(h.state().ui.windows.preferences);
    }
}

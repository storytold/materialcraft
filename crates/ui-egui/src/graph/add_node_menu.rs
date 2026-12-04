use egui::{Button, Event, Key, Ui};

use crate::MaterialCraftApp;
use crate::i18n::tr;
use crate::shell::modality::Modality;

pub(crate) fn show(app: &MaterialCraftApp, ui: &mut Ui, entries: impl IntoIterator<Item = (&'static str, &'static str, &'static str)>) -> Option<&'static str> {
    menu(app, ui, entries, tr)
}

/// The menu with its labels shown through `translate`, so tests can show a language without
/// switching the process-wide one.
fn menu(
    app: &MaterialCraftApp,
    ui: &mut Ui,
    entries: impl IntoIterator<Item = (&'static str, &'static str, &'static str)>,
    translate: impl Fn(&'static str) -> &'static str,
) -> Option<&'static str> {
    let blocked = Modality::capture(app, ui.ctx()).is_blocked();
    let filter_id = ui.make_persistent_id("add-node-filter");
    let frame = ui.ctx().cumulative_frame_nr();
    let previous = ui.ctx().data_mut(|data| data.get_temp::<(u64, Vec<char>)>(filter_id));
    let mut filter = previous.filter(|(last_frame, _)| frame <= last_frame.saturating_add(1)).map(|(_, letters)| letters).unwrap_or_default();

    if !blocked {
        ui.input(|input| {
            // One keystroke can bring both a key and the text it types: on a Russian layout the
            // B key types «и». Both letters of the latest keystroke make up the filter; a later
            // keystroke in the same frame replaces them.
            let mut typed = Vec::new();
            let mut after_letter_key = false;
            for event in &input.events {
                match event {
                    Event::Key { key, pressed: true, modifiers, .. } if !(modifiers.ctrl || modifiers.alt || modifiers.command) => {
                        after_letter_key = false;
                        if *key == Key::Backspace {
                            typed.clear();
                            filter.clear();
                        } else if key.name().len() == 1 {
                            typed = key.name().chars().next().map(|letter| letter.to_ascii_lowercase()).into_iter().collect();
                            after_letter_key = true;
                        }
                    }
                    Event::Text(text) if !(input.modifiers.ctrl || input.modifiers.alt || input.modifiers.command) => {
                        let mut chars = text.chars();
                        if let (Some(letter), None) = (chars.next(), chars.next())
                            && letter.is_alphanumeric()
                        {
                            // The text of the key just pressed joins its letter; text on its own
                            // (an input method) starts a new keystroke.
                            if !after_letter_key {
                                typed.clear();
                            }
                            typed.extend(letter.to_lowercase().next());
                        }
                        after_letter_key = false;
                    }
                    _ => {}
                }
            }
            if !typed.is_empty() {
                filter = typed;
            }
        });
    }

    let mut selected = None;
    let enter = !filter.is_empty() && ui.input(|input| input.key_pressed(Key::Enter));
    ui.set_min_width(220.0);
    let height = (ui.ctx().content_rect().height() - 16.0).max(100.0);
    ui.set_max_height(height);
    egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
        let mut previous_category = None;
        for (id, label, category) in entries {
            if previous_category != Some(category) {
                if previous_category.is_some() {
                    ui.separator();
                }
                previous_category = Some(category);
            }

            let shown = translate(label);
            let enabled = !blocked && (filter.is_empty() || starts_with_typed(&filter, label, shown));
            if ui.add_enabled(enabled, Button::new(shown)).clicked() || (enter && enabled && selected.is_none()) {
                selected = Some(id);
            }
        }
    });

    if selected.is_some() {
        ui.ctx().data_mut(|data| data.remove::<(u64, Vec<char>)>(filter_id));
        ui.close();
    } else {
        ui.ctx().data_mut(|data| data.insert_temp(filter_id, (frame, filter)));
    }
    selected
}

/// Whether an entry starts with a typed letter. The English label keeps the letter keys
/// working in every language (B still finds Blur when it reads «Размытие»), and the shown label
/// lets the typed text pick the translation (Р finds «Размытие»).
fn starts_with_typed(typed: &[char], english: &str, shown: &str) -> bool {
    let initial = |label: &str| label.chars().next().and_then(|first| first.to_lowercase().next());
    let (english, shown) = (initial(english), initial(shown));
    typed.iter().any(|letter| Some(*letter) == english || Some(*letter) == shown)
}

#[cfg(test)]
mod tests {
    use egui_kittest::{
        Harness,
        kittest::{By, NodeT, Queryable},
    };

    fn app() -> crate::MaterialCraftApp {
        crate::MaterialCraftApp::headless(materialcraft_engine::sample_session(), crate::UiState::english())
    }

    #[test]
    fn entries_are_disabled_behind_a_prompt() {
        let mut app = app();
        app.ui.windows.unsaved = Some(crate::unsaved::Guarded::Quit);
        let mut harness = Harness::builder().build_ui(move |ui| {
            super::show(&app, ui, [("svg", "SVG", "Atomic nodes")]);
        });
        harness.run_steps(3);
        assert!(harness.get(By::new().role(egui::accesskit::Role::Button).label("SVG")).accesskit_node().is_disabled());
    }

    #[test]
    fn ordered_entries_keep_the_catalog_sequence() {
        let app = app();
        let mut harness = Harness::builder().build_ui(move |ui| {
            super::show(&app, ui, [("second", "Second", "Native"), ("first", "First", "Native"), ("third", "Third", "Native")]);
        });
        harness.run_steps(3);
        let rows: Vec<_> = ["Second", "First", "Third"]
            .iter()
            .map(|label| harness.get(By::new().role(egui::accesskit::Role::Button).label(label)).rect().center().y)
            .collect();

        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "catalog order must survive rendering: {rows:?}");
    }

    #[test]
    fn letters_typed_behind_a_prompt_do_not_become_the_filter() {
        let mut harness = Harness::builder().build_ui_state(
            |ui, app: &mut crate::MaterialCraftApp| {
                super::show(app, ui, [("svg", "SVG", "Atomic nodes"), ("grayscale", "Grayscale conversion", "Atomic nodes")]);
            },
            app(),
        );
        harness.run_steps(3);
        harness.state_mut().ui.windows.unsaved = Some(crate::unsaved::Guarded::Quit);
        harness.run_steps(3);
        harness.key_press(egui::Key::S);
        harness.run_steps(3);
        harness.state_mut().ui.windows.unsaved = None;
        harness.run_steps(3);
        assert!(!harness.get(By::new().role(egui::accesskit::Role::Button).label("Grayscale conversion")).accesskit_node().is_disabled());
    }

    #[test]
    fn letters_disable_other_initials_without_removing_entries() {
        let app = app();
        let mut harness = Harness::builder().build_ui_state(
            move |ui, selected: &mut Option<&'static str>| {
                if let Some(id) = super::show(
                    &app,
                    ui,
                    [("svg", "SVG", "Atomic nodes"), ("sharpen", "Sharpen", "Atomic nodes"), ("grayscale", "Grayscale conversion", "Atomic nodes")],
                ) {
                    *selected = Some(id);
                }
            },
            None,
        );
        harness.run_steps(3);
        harness.key_press(egui::Key::S);
        harness.run_steps(3);

        let button = |label| By::new().role(egui::accesskit::Role::Button).label(label);
        assert!(!harness.get(button("SVG")).accesskit_node().is_disabled());
        assert!(!harness.get(button("Sharpen")).accesskit_node().is_disabled());
        assert!(harness.get(button("Grayscale conversion")).accesskit_node().is_disabled());

        harness.key_press(egui::Key::G);
        harness.run_steps(3);
        assert!(harness.get(button("SVG")).accesskit_node().is_disabled());
        assert!(!harness.get(button("Grayscale conversion")).accesskit_node().is_disabled());

        harness.key_press(egui::Key::Backspace);
        harness.run_steps(3);
        for label in ["SVG", "Sharpen", "Grayscale conversion"] {
            assert!(!harness.get(button(label)).accesskit_node().is_disabled());
        }

        harness.key_press(egui::Key::S);
        harness.key_press(egui::Key::Enter);
        harness.step();
        assert_eq!(*harness.state(), Some("svg"));
    }

    /// Keys that arrive in one frame filter by the last of them, as they would one frame apart.
    #[test]
    fn the_last_keystroke_of_a_frame_sets_the_filter() {
        let app = app();
        let mut harness = Harness::builder().build_ui_state(
            move |ui, selected: &mut Option<&'static str>| {
                if let Some(id) = super::show(&app, ui, [("svg", "SVG", "Atomic nodes"), ("grayscale", "Grayscale conversion", "Atomic nodes")]) {
                    *selected = Some(id);
                }
            },
            None,
        );
        harness.run_steps(3);
        harness.key_press(egui::Key::S);
        harness.event(egui::Event::Text("s".into()));
        harness.key_press(egui::Key::G);
        harness.event(egui::Event::Text("g".into()));
        harness.key_press(egui::Key::Enter);
        harness.step();
        assert_eq!(*harness.state(), Some("grayscale"));
    }

    /// In Russian the B key still finds Blur by its English name, and typing «р» finds the
    /// entries whose Russian label starts with Р.
    #[test]
    fn russian_labels_answer_to_the_english_key_and_to_the_typed_letter() {
        let app = app();
        let russian = |label: &'static str| match label {
            "Blur" => "Размытие",
            "Sharpen" => "Резкость",
            "Grayscale conversion" => "Преобразование в оттенки серого",
            other => other,
        };
        let mut harness = Harness::builder().build_ui_state(
            move |ui, selected: &mut Option<&'static str>| {
                let entries = [("blur", "Blur", "Atomic nodes"), ("sharpen", "Sharpen", "Atomic nodes"), ("grayscale", "Grayscale conversion", "Atomic nodes")];
                if let Some(id) = super::menu(&app, ui, entries, russian) {
                    *selected = Some(id);
                }
            },
            None,
        );
        harness.run_steps(3);
        let button = |label| By::new().role(egui::accesskit::Role::Button).label(label);

        harness.key_press(egui::Key::B);
        harness.run_steps(3);
        assert!(!harness.get(button("Размытие")).accesskit_node().is_disabled());
        assert!(harness.get(button("Резкость")).accesskit_node().is_disabled());
        assert!(harness.get(button("Преобразование в оттенки серого")).accesskit_node().is_disabled());

        harness.event(egui::Event::Text("р".into()));
        harness.run_steps(3);
        assert!(!harness.get(button("Размытие")).accesskit_node().is_disabled());
        assert!(!harness.get(button("Резкость")).accesskit_node().is_disabled());
        assert!(harness.get(button("Преобразование в оттенки серого")).accesskit_node().is_disabled());

        harness.key_press(egui::Key::B);
        harness.key_press(egui::Key::Enter);
        harness.step();
        assert_eq!(*harness.state(), Some("blur"));
    }

    #[test]
    fn a_typed_letter_matches_either_label() {
        assert!(super::starts_with_typed(&['b'], "Blur", "Размытие"));
        assert!(super::starts_with_typed(&['р'], "Blur", "Размытие"));
        assert!(super::starts_with_typed(&['b', 'и'], "Blur", "Размытие"));
        assert!(!super::starts_with_typed(&['и'], "Blur", "Размытие"));
        assert!(!super::starts_with_typed(&[], "Blur", "Размытие"));
    }
}

//! Isolate process-global language switching from tests that construct the UI.
use materialcraft_ui_egui::i18n::{current, is_rtl, set_language, tr, trf};
use std::sync::Mutex;

static LANGUAGE: Mutex<()> = Mutex::new(());

#[test]
fn language_switching_and_arabic_translations_work() {
    let _language = LANGUAGE.lock().unwrap();
    set_language("en");
    assert_eq!(current().code, "en");
    assert_eq!(tr("Properties"), "Properties");
    assert!(!is_rtl());

    set_language("ar");
    assert_eq!(current().code, "ar");
    assert_eq!(tr("Properties"), "الخصائص");
    assert_eq!(tr("Preferences"), "التفضيلات");
    assert_eq!(tr("New graph"), "مخطط جديد");
    assert_eq!(tr("Export outputs"), "تصدير المخرجات");
    assert_eq!(tr("Welcome to MaterialCraft"), "مرحباً بك في MaterialCraft");
    assert!(is_rtl());

    // The update menu item and dialogs use the same catalog
    assert_eq!(tr("Check for updates..."), "التحقق من وجود تحديثات...");
    #[cfg(not(target_arch = "wasm32"))]
    {
        use materialcraft_ui_egui::updates_ui::translate;
        assert_eq!(translate("Cancel", &[]), "إلغاء");
        assert_eq!(translate("{app} update", &[("app", "MaterialCraft")]), "MaterialCraft update");
    }

    // Live formatting
    let formatted = trf("Hello {name}", &[("name", &"World")]);
    assert_eq!(formatted, "Hello World");

    // Fallback for unknown text
    assert_eq!(tr("Unknown untranslated string 1234"), "Unknown untranslated string 1234");

    // Reset to English
    set_language("en");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn startup_uses_a_readable_language_and_keeps_the_preference() {
    use materialcraft_ui_egui::{MaterialCraftApp, UiState, fonts::UiFonts, i18n::os_language};

    let _language = LANGUAGE.lock().unwrap();
    let probe_ctx = egui::Context::default();
    materialcraft_ui_egui::framework::install_headless(&probe_ctx);
    let mut fonts = UiFonts::default();
    fonts.update(&probe_ctx, "en", true);

    for (requested, saved_preference) in [(os_language(), false), ("zh-Hans", true), ("ar", true)] {
        let mut stored = MemoryStorage::default();
        if saved_preference {
            let mut saved = UiState::default();
            saved.prefs.language = requested.into();
            eframe::set_value(&mut stored, "ui", &saved);

            // Headless startup has no installed fallbacks, regardless of system fonts.
            let _headless = MaterialCraftApp::headless(materialcraft_engine::new_session(), saved);
            assert_eq!(current().code, "en");
        }

        let ctx = egui::Context::default();
        materialcraft_ui_egui::framework::install_headless(&ctx);
        let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
        cc.storage = saved_preference.then_some(&stored as &dyn eframe::Storage);
        let mut app = MaterialCraftApp::new(&cc, materialcraft_engine::new_session());
        // Keep offscreen frames out of the user's thumbnail cache
        app.thumbs = Default::default();
        app.ui.windows.home = false;
        let expected = if fonts.covers_language(requested) { requested } else { "en" };
        assert_eq!(current().code, expected);

        for preferences_open in [false, true, false] {
            app.ui.windows.preferences = preferences_open;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                app.step(ui.ctx());
                assert_eq!(current().code, expected);
                let expected_label = match expected {
                    "ar" => "التفضيلات",
                    "zh-Hans" => "首选项",
                    _ => "Preferences",
                };
                let label = tr("Preferences");
                assert_eq!(label, expected_label);
                if requested == "zh-Hans" {
                    for family in [
                        egui::FontFamily::Proportional,
                        egui::FontFamily::Monospace,
                        craft_ui::fonts::FontRef::signature().family(),
                        egui::FontFamily::Name(craft_ui::fonts::SEMIBOLD.into()),
                    ] {
                        let font = egui::FontId::new(14.0, family);
                        assert!(ui.fonts_mut(|fonts| label.chars().all(|c| fonts.has_glyph(&font, c))), "{font:?} could not draw {label}");
                    }
                }
                app.draw(ui);
            })
            .textures_delta
            .clear();
        }

        let mut after = MemoryStorage::default();
        eframe::App::save(&mut app, &mut after);
        assert_eq!(eframe::get_value::<UiState>(&after, "ui").unwrap().prefs.language, requested);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn headless_waits_until_the_frame_after_font_installation_to_process_commands_and_draw() {
    use materialcraft_ui_egui::{ControlRequest, MaterialCraftApp, UiState, framework};
    use std::sync::mpsc;

    let _language = LANGUAGE.lock().unwrap();
    let ctx = egui::Context::default();
    framework::install_headless(&ctx);
    let mut state = UiState::default();
    state.prefs.language = "zh-Hans".into();
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), state);
    let (sender, requests) = mpsc::channel();
    app.control = Some(requests);
    let (request, reply) = ControlRequest::new("ui.inspect".into(), serde_json::json!({}));
    sender.send(request).unwrap();

    let mut passes = 0;
    let mut first = ctx.run_ui(egui::RawInput::default(), |ui| {
        app.step(ui.ctx());
        app.draw(ui);
        passes += 1;
        if passes == 1 {
            ui.ctx().request_discard("exercise a second pass on the font installation frame");
        }
    });
    first.textures_delta.clear();
    assert!(passes > 1);
    assert_eq!(reply.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert!(!first.shapes.iter().any(|s| matches!(s.shape, egui::Shape::Text(_))));

    let mut next = ctx.run_ui(egui::RawInput::default(), |ui| {
        app.step(ui.ctx());
        app.draw(ui);
    });
    next.textures_delta.clear();
    assert_eq!(reply.try_recv().unwrap()["ok"], true);
    assert!(next.shapes.iter().any(|s| matches!(s.shape, egui::Shape::Text(_))));
}

#[derive(Default)]
struct MemoryStorage(std::collections::HashMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

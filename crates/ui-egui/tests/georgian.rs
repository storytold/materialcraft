//! Georgian is offered only when this build can both translate and draw it. Its own test binary: the UI language is
//! process-wide.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};
use materialcraft_ui_egui::{MaterialCraftApp, UiState, i18n};

fn offers_georgian() -> bool {
    i18n::offered().iter().any(|language| language.code == "ka")
}

/// Whether this build embeds a craft-fonts face: `CRAFT_FONTS_DIR` was set when it was built.
fn embeds_face() -> bool {
    option_env!("CRAFT_FONTS_DIR").is_some_and(|dir| !dir.is_empty())
}

fn harness() -> Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::sample_session(), UiState::default());
    app.ui.prefs.language = "ka".to_owned();
    app.ui.prefs.preview_size = 16;
    app.apply_prefs();
    app.ui.windows.home = false;
    let mut harness = Harness::builder().with_size(vec2(1600.0, 960.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
        let stack = MaterialCraftApp::install_headless_runtime(&cc.egui_ctx, None).expect("runtime");
        // The face the build embeds draws Georgian without the system's fonts.
        assert!(stack.covers_language("ka", false), "the embedded face covers Georgian");
        app
    });
    harness.run_steps(6);
    harness
}

/// A build without the Georgian catalog (no `CRAFT_I18N_DIR`) never lists "ქართული": the picker would offer an
/// all-English language. A build with the catalog lists it once the interface can draw it, and then shows translated
/// labels.
#[test]
fn georgian_is_offered_only_with_its_catalog_and_a_face() {
    if option_env!("CRAFT_I18N_DIR").is_none_or(str::is_empty) {
        assert!(!offers_georgian(), "no catalog is embedded, so the picker must not offer Georgian");
        i18n::set_language("ka");
        assert_eq!(i18n::current().code, "en", "an unoffered language falls back to English");
        return;
    }
    if !embeds_face() {
        // No craft-fonts face: offered only where the system has a Georgian font; either answer must be consistent.
        i18n::set_language("ka");
        assert_eq!(i18n::current().code == "ka", offers_georgian());
        return;
    }
    assert!(offers_georgian(), "catalog and face are embedded");
    let harness = harness();
    assert_eq!(i18n::current().code, "ka");
    let translated = i18n::tr("2D View");
    assert_ne!(translated, "2D View", "the catalog translates a known row");
    assert!(harness.query_all(By::new().label_contains(translated)).next().is_some(), "the translated label is on screen");
}

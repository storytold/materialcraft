use super::*;
use crate::shell::modality::{Blocker, Modality};
use egui_kittest::kittest::{By, NodeT as _, Queryable};

fn harness(path: &std::path::Path) -> egui_kittest::Harness<'static, MaterialCraftApp> {
    let mut app = MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
    let document = app.session.document_id;
    SbsSaveDialog::open(&mut app, document, false, path.display().to_string());
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(700.0, 400.0))
        .with_context_setup(|ctx| {
            MaterialCraftApp::install_headless_runtime(ctx, None).unwrap();
        })
        .build_ui_state(|ui, app: &mut MaterialCraftApp| SbsSaveDialog::show(app, ui), app);
    harness.run_steps(4);
    harness
}

fn version_field() -> By<'static> {
    By::new().role(egui::accesskit::Role::TextInput).label("SBS version")
}

#[test]
fn the_version_is_off_until_asked_for_and_an_unusable_one_cannot_be_saved() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("options.sbs");
    let mut harness = harness(&path);
    assert_eq!(Modality::capture(harness.state(), &harness.ctx), Modality::Blocked(Blocker::Dialog));
    assert!(harness.get(version_field()).accesskit_node().is_disabled());

    harness.get_by_label("Set a custom SBS version").focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::Space);
    harness.run_steps(3);
    assert!(!harness.get(version_field()).accesskit_node().is_disabled());

    harness.get(version_field()).focus();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get(version_field()).type_text("latest");
    harness.run_steps(3);
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    harness.get_by_label_contains("four numbers");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.state().ui.windows.sbs_save.is_none());
    assert!(!path.exists());
}

#[test]
fn a_custom_version_reaches_the_saved_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("options.sbs");
    let mut harness = harness(&path);

    harness.get_by_label("Set a custom SBS version").click();
    harness.run_steps(3);
    harness.get_by_label("Save").click();
    harness.run_steps(3);

    assert!(harness.state().ui.windows.sbs_save.is_none());
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(&format!("<formatVersion v=\"{}\"/>", materialcraft_engine::formats::sbs::SbsVersion::SUGGESTED)));
}

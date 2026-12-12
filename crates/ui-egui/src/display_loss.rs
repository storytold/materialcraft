//! One last desktop recovery write when the device that owns the window is lost.
//! Compute devices have their own retry policy and never signal this path.

use crate::MaterialCraftApp;
use eframe::wgpu::DeviceLostReason;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub(crate) struct Recovery {
    lost: Arc<AtomicBool>,
    destination: Option<PathBuf>,
    notify: Option<Box<dyn FnOnce(String)>>,
}

impl Recovery {
    fn listener(&self, ctx: egui::Context) -> impl Fn(DeviceLostReason, String) + Send + 'static {
        let lost = self.lost.clone();
        move |reason, _| {
            // The driver can call us during submission. Never touch the session or disk here.
            if reason != DeviceLostReason::Destroyed && !lost.swap(true, Ordering::Relaxed) {
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
        }
    }
}

impl MaterialCraftApp {
    /// Install a native notification that works even when the window can no longer paint.
    pub fn watch_display(&mut self, cc: &eframe::CreationContext<'_>, notify: impl FnOnce(String) + 'static) {
        if let Some(state) = &cc.wgpu_render_state {
            // A timer job can finish later and prune older versions. Keep this run separate.
            let run = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), ());
            self.display_loss.destination = Some(crate::user_dir("autosave").join(format!("gpu-loss-{run:016x}")));
            self.display_loss.notify = Some(Box::new(notify));
            state.device.set_device_lost_callback(self.display_loss.listener(cc.egui_ctx.clone()));
        }
    }

    /// Stop accepting edits as soon as the loss is visible. Logic, paint and shutdown can
    /// all see the same fault, but only the first caller owns the recovery directory.
    pub(crate) fn recover_display_loss(&mut self) -> bool {
        if !self.display_loss.lost.load(Ordering::Relaxed) {
            return false;
        }
        let Some(root) = self.display_loss.destination.take() else { return true };
        crate::cook::cancel(self);
        if !std::thread::panicking() {
            crate::edit_commit::flush_pending_text(self);
        }

        let mut saved = 0;
        let mut failed = 0;
        for (id, package, _, modified) in self.session.open_packages() {
            if !modified {
                continue;
            }
            match crate::autosave_versions::save(&root.join(format!("document-{id}")), package, 1) {
                Ok(()) => saved += 1,
                Err(error) => {
                    failed += 1;
                    log::error!("Display recovery write failed ({})", error.kind());
                }
            }
        }
        log::error!("Display device lost. Recovery copies saved {saved}, failed {failed}");
        if !std::thread::panicking()
            && let Some(notify) = self.display_loss.notify.take()
        {
            use crate::i18n::{tr, trf};
            let mut message = tr("MaterialCraft lost its graphics device and will close.").to_owned();
            if saved > 0 {
                message.push_str("\n\n");
                message.push_str(&trf("Open the recovered .mcraft files in the subfolders of {folder}", &[("folder", &root.display())]));
            }
            if failed > 0 {
                message.push_str("\n\n");
                message.push_str(&trf("Recovery failed for {count} modified package(s).", &[("count", &failed)]));
            }
            notify(message);
        }
        true
    }
}

// A backend error can unwind out of the paint call before another frame or on_exit.
impl Drop for MaterialCraftApp {
    fn drop(&mut self) {
        self.recover_display_loss();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::UiState;
    use materialcraft_engine::{execute, sample_session};
    use serde_json::json;
    use std::path::Path;

    fn open_another(app: &mut MaterialCraftApp, name: &str) -> u64 {
        execute(&mut app.session, "file.new", &json!({"newPackage":true, "name":name, "template":"empty", "size":64})).unwrap();
        app.session.modified = true;
        app.session.document_id
    }

    fn recovered(root: &Path, id: u64) -> String {
        let file = std::fs::read(root.join(format!("document-{id}/1.mcraft"))).unwrap();
        materialcraft_engine::formats::project::read(&file, "autosave.mcraft").unwrap().pkg.graphs[0].name.clone()
    }

    #[test]
    fn loss_saves_all_dirty_packages_once_even_with_the_timer_off() {
        let root = tempfile::tempdir().unwrap();
        let mut app = MaterialCraftApp::headless(sample_session(), UiState::default());
        app.display_loss.destination = Some(root.path().to_owned());
        app.ui.prefs.autosave_minutes = 0;
        let clean = app.session.document_id;
        app.session.modified = false;
        let first = open_another(&mut app, "First");
        let original = root.path().join("original.mcraft");
        std::fs::write(&original, b"unchanged").unwrap();
        app.session.path = Some(original.to_string_lossy().into_owned());
        let second = open_another(&mut app, "Second");
        let ctx = egui::Context::default();
        let signal = app.display_loss.listener(ctx.clone());
        signal(DeviceLostReason::Destroyed, String::new());
        assert!(!app.recover_display_loss());
        signal(DeviceLostReason::Unknown, String::new());
        let mut raw = egui::RawInput::default();
        eframe::App::raw_input_hook(&mut app, &ctx, &mut raw);
        assert!(raw.viewport().close_requested());
        let output = ctx.run_logic(&raw, |ctx| eframe::App::logic(&mut app, ctx, &mut eframe::Frame::_new_kittest()));
        assert!(output.viewport_commands.values().all(|commands| !commands.contains(&egui::ViewportCommand::CancelClose)));
        assert_eq!(recovered(root.path(), first), "First");
        assert_eq!(recovered(root.path(), second), "Second");
        assert!(!root.path().join(format!("document-{clean}")).exists());
        assert_eq!(std::fs::read(original).unwrap(), b"unchanged");
        app.session.pkg.graphs[0].name = "Later".into();
        eframe::App::on_exit(&mut app);
        assert_eq!(recovered(root.path(), second), "Second");
    }

    #[test]
    fn losing_the_last_frame_still_recovers_other_packages_after_a_write_failure() {
        let root = tempfile::tempdir().unwrap();
        let mut app = MaterialCraftApp::headless(sample_session(), UiState::default());
        app.display_loss.destination = Some(root.path().to_owned());
        app.session.modified = true;
        std::fs::write(root.path().join(format!("document-{}", app.session.document_id)), b"occupied").unwrap();
        let second = open_another(&mut app, "Survivor");
        let (send, receive) = std::sync::mpsc::channel();
        app.display_loss.notify = Some(Box::new(move |message| send.send(message).unwrap()));
        app.display_loss.listener(egui::Context::default())(DeviceLostReason::Unknown, String::new());
        drop(app);
        assert_eq!(recovered(root.path(), second), "Survivor");
        let message = receive.try_recv().unwrap();
        assert!(message.contains(&root.path().display().to_string()));
        assert!(message.contains(&crate::i18n::trf("Recovery failed for {count} modified package(s).", &[("count", &1)])));
    }
}

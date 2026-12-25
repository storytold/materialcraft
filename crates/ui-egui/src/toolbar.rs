//! Shared toolbar controls and the status bar at the bottom of the window.

use craft_theme::{ControlSize, variant::Tone};
use craft_ui::bars::{Bar, BarKind, StatusMessage};
use craft_ui::buttons::{IconButton, ToggleButton};
use craft_ui::contract::{Bind, BodyCx, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Spinner, Text};
use craft_ui::primitives::IconSpec;
use craft_ui::style::GlyphRole;
use egui::Ui;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// The same centered medium glyph in a medium square, even in a compact bar.
/// Keep the host's hover, keyboard focus, selection and disabled behavior.
pub(crate) fn option_button<'a>(icon: impl Into<IconSpec<'a>>) -> IconButton<'a> {
    IconButton::new(icon).size(ControlSize::Md).glyphs(GlyphRole::Tool)
}

pub(crate) fn option_toggle<'a>(label: &'static str, value: &'a mut bool, icon: IconSpec<'a>) -> ToggleButton<'a> {
    ToggleButton::new(label, Bind::bound(value)).icon(icon).icon_only().size(ControlSize::Md).glyphs(GlyphRole::Tool)
}

/// The body of the shell's status slot: the engine state or the last status message, and the engine readout at the
/// end.
pub fn status_bar(app: &mut MaterialCraftApp, ui: &mut Ui, _cx: &mut BodyCx<'_>) {
    let busy = !app.cooker.suspended && app.cooker.busy();
    let exporting = crate::graph::view_export::progress(app);
    let message = if exporting.is_some() {
        StatusMessage::new(tr("Exporting graph view..."))
    } else if app.cooker.suspended {
        StatusMessage::new(tr("Engine suspended: choose Suspend engine in the Tools menu again (Shift+Escape) to resume")).tone(Tone::Warn)
    } else if busy && let Some(progress) = crate::cook::progress(app) {
        let [width, height] = progress.size;
        let gpu = progress.gpu_operations.load(std::sync::atomic::Ordering::Relaxed);
        StatusMessage::new(crate::i18n::trf(
            "Computing {width} × {height} · {done}/{total} nodes · {gpu} GPU operations",
            &[("width", &width), ("height", &height), ("done", &progress.count()), ("total", &progress.total), ("gpu", &gpu)],
        ))
    } else if busy {
        StatusMessage::new(tr("Computing..."))
    } else {
        StatusMessage::new(app.status.clone())
    };

    let readout = readout(app);
    Bar::new(tr("Status bar"), BarKind::Status)
        .trailing(move |ui, _| {
            if let Some(done) = exporting {
                craft_ui::display::Progress::new(done).label(tr("Exporting graph view")).show(ui);
            }
            Text::new(readout.clone()).shade(Shade::Faint).show(ui);
        })
        .show(ui, |ui, _| {
            if busy {
                Spinner::new().show(ui);
            }
            message.show(ui);
        });
}

/// Show the available CPU capacity and the route of the selected node's displayed result.
pub(crate) fn readout(app: &MaterialCraftApp) -> String {
    let cache = match app.session.cache.try_lock() {
        Ok(cache) => format!("{} MiB", cache.bytes() >> 20),
        Err(std::sync::TryLockError::WouldBlock) => tr("Updating").to_owned(),
        Err(std::sync::TryLockError::Poisoned(_)) => tr("Unavailable").to_owned(),
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let route = if let [id] = app.session.selection.as_slice() {
        let result = crate::view2d::displayed_node(app, *id);
        let backend = match result {
            Some(node) if node.error.is_some() => tr("Error"),
            Some(node) => match node.backend() {
                "gpu" => tr("GPU"),
                "cache" => tr("Cache"),
                _ => tr("CPU"),
            },
            None => tr("Awaiting result"),
        };
        format!("  |  {}: {backend}", tr("Selected node"))
    } else {
        String::new()
    };
    let graph_gpu = if app.cooker.busy() || app.session.dirty || app.session.cooked.nodes.is_empty() {
        String::new()
    } else {
        let gpu: usize = app.session.cooked.gpu_work.operations.values().sum();
        format!(" · {}", crate::i18n::trf("{count} GPU operations", &[("count", &gpu)]))
    };
    format!(
        "{}: {threads}  |  {}: {:.0} ms{graph_gpu}{route}  |  {}: {cache}  |  {} {}",
        tr("Available CPU threads"),
        tr("Last compute"),
        app.session.cooked.ms,
        tr("Cache"),
        tr("Version"),
        materialcraft_engine::VERSION,
    )
}

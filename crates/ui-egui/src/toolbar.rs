//! Shared toolbar controls and the status bar at the bottom of the window.

pub(crate) mod checkbox;
pub(crate) mod dropdown;

use craft_theme::{ControlSize, CustomVariant, Rgba, Variant, variant::Tone};
use craft_ui::bars::{Bar, BarKind, StatusMessage};
use craft_ui::buttons::{ActiveLook, IconButton, ToggleButton};
use craft_ui::contract::{Bind, BodyCx, Component as _, Looks, Meta, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Spinner, Text};
use craft_ui::primitives::IconSpec;
use craft_ui::style::{GlyphRole, SurfaceKind};
use egui::Ui;

use crate::MaterialCraftApp;
use crate::i18n::tr;

/// Use a single glyph treatment even for command buttons created by BarItems.
fn glyph_look(tokens: &craft_theme::Tokens) -> craft_theme::VariantLook {
    let mut look = Variant::GHOST.resolve(tokens);
    look.fill.hover = look.fill.rest;
    look.text.rest = crate::appearance::graphite::TEXT;
    look.text.hover = Rgba::WHITE;
    look.edge = None;
    look
}

/// Dock actions share the toolbar hover state and use the grip gray at rest.
pub(crate) const DOCK_BUTTON: Variant = Variant::Custom(CustomVariant::new::<<IconButton<'static> as Meta>::StyleKey>("materialcraft.dock-button", |tokens| {
    let mut look = glyph_look(tokens);
    look.text.rest = tokens.color.line.grip;
    look
}));

pub(crate) fn looks() -> Looks {
    let mut looks = Looks::new();
    checkbox::install(&mut looks);
    // An inactive dock tab delegates its close target to the shared panel tab.
    looks.style::<craft_ui::tabs::Tab<'_>>(|cx, key| {
        use craft_ui::tabs::{Tab, TabKind};
        if key.kind != TabKind::Panel || !crate::appearance::is_graphite_style(cx) {
            return Tab::style(cx, key);
        }
        let mut tokens = cx.tokens.tokens().as_ref().clone();
        tokens.size.icon.md = cx.control_of(ControlSize::Sm).height;
        let tokens = craft_ui::style::UiTokens::new(tokens.into(), cx.mode(), cx.contrast(), cx.density());
        let mut sized = *cx;
        sized.tokens = &tokens;
        Tab::style(&sized, key)
    });
    looks.style::<IconButton<'_>>(|cx, key| {
        if !crate::appearance::is_graphite_style(cx) || cx.variant != Variant::GHOST {
            return IconButton::style(cx, key);
        }
        let mut face = cx.with_variant(Variant::Custom(CustomVariant::new::<<IconButton<'static> as Meta>::StyleKey>("materialcraft.tool", glyph_look)));
        face.size = ControlSize::Sm;
        IconButton::style(&face, key)
    });
    looks.style::<ToggleButton<'_>>(|cx, mut key| {
        if !key.icon_only || !crate::appearance::is_graphite_style(cx) {
            return ToggleButton::style(cx, key);
        }

        // The built-in icon-only style forces the stock hover fill. Use a square tile for
        // the style only. The widget retains its icon-only contents, binding and semantics.
        key.icon_only = false;
        key.active_look = Some(ActiveLook::Solid);
        let mut tokens = cx.tokens.tokens().as_ref().clone();
        tokens.space.gap.inline = 0.0;
        tokens.color.accent.fill_hover = tokens.color.accent.fill;
        let tokens = craft_ui::style::UiTokens::new(tokens.into(), cx.mode(), cx.contrast(), cx.density());
        let mut face = cx.with_variant(Variant::Custom(CustomVariant::new::<<ToggleButton<'static> as Meta>::StyleKey>("materialcraft.toggle", glyph_look)));
        face.tokens = &tokens;
        face.size = ControlSize::Sm;
        ToggleButton::style(&face, key)
    });
    looks
}

/// Common tool row. Let Craft measure the padding with the button, including at larger densities.
pub(crate) fn tools<'a>(label: &'static str) -> Bar<'a> {
    Bar::new(tr(label), BarKind::Tool).control_size(ControlSize::Sm)
}

/// The first row under a panel title has its own surface.
pub(crate) fn section<'a>(label: &'static str) -> Bar<'a> {
    tools(label).surface(SurfaceKind::Background)
}

/// The same centered glyph and square for compact toolbar actions.
/// Keep the host's hover, keyboard focus, selection and disabled behavior.
pub(crate) fn option_button<'a>(icon: impl Into<IconSpec<'a>>) -> IconButton<'a> {
    IconButton::new(icon).size(ControlSize::Sm).glyphs(GlyphRole::Tool)
}

pub(crate) fn option_toggle<'a>(label: &'static str, value: &'a mut bool, icon: IconSpec<'a>) -> ToggleButton<'a> {
    ToggleButton::new(label, Bind::bound(value)).icon(icon).icon_only().size(ControlSize::Sm).glyphs(GlyphRole::Tool)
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

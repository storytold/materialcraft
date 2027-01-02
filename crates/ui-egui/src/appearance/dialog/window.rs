//! Dialogs keep Craft's move band, accessible heading, focus scope and close handling.
//! The title slot hosts the same caption controls as the main window.

use super::captions;
use craft_ui::contract::{BodyCx, Inner, ShowContainer as _};
use craft_ui::dialog::{Dialog, DialogOutput};
use craft_ui::runtime::env::Env;
use craft_ui::runtime::windows::WindowHost;
use craft_ui::shell::Caption;
use craft_ui::style::{StyleCx, rgba_color};
use egui::{Context, Id, Rect, Ui, ViewportId, pos2, vec2};

use crate::docking::title_controls;

mod placement;
use placement::Placement;

#[derive(Clone, Copy, Debug, Hash)]
pub(crate) enum Window {
    About,
    Alert,
    ColorEditor,
    Export,
    Expose,
    Home,
    MaterialName,
    NewFunction,
    NewGraph,
    Preferences,
    PsdExport,
    #[cfg(not(target_arch = "wasm32"))]
    Update,
    #[cfg(any(target_arch = "wasm32", test))]
    SavePackage,
}

impl Window {
    fn icon(self) -> &'static str {
        match self {
            Self::About => "mc-info",
            Self::Alert => "mc-warning",
            Self::ColorEditor => "mc-picker",
            Self::Export => "mc-save",
            Self::Expose => "mc-doc",
            Self::Home => "mc-folder",
            Self::MaterialName => "mc-cube",
            Self::NewFunction => "mc-function-graph",
            Self::NewGraph => "mc-graph",
            Self::Preferences => "mc-gear",
            Self::PsdExport => "layers",
            #[cfg(not(target_arch = "wasm32"))]
            Self::Update => "mc-info",
            #[cfg(any(target_arch = "wasm32", test))]
            Self::SavePackage => "mc-save",
        }
    }

    fn key(self) -> Id {
        Id::unique(("dialog placement", self))
    }

    pub(crate) fn show<R: Default>(self, ui: &mut Ui, dialog: Dialog<'_>, mut body: impl FnMut(&mut Ui, &mut BodyCx<'_>) -> R) -> Inner<DialogOutput, R> {
        let shown = self.configure(ui.ctx(), dialog).show(ui, |ui, cx| if self.title(ui, cx) { self.content(ui, |ui| body(ui, cx)) } else { R::default() });
        if shown.output.closed.is_some() {
            self.reset(ui.ctx());
        }
        shown
    }

    /// End transient placement when an owner dismisses its draft outside the dialog
    pub(crate) fn reset(self, ctx: &Context) {
        ctx.data_mut(|data| data.remove::<Placement>(self.key()));
    }

    /// A control request can dismiss a window between draws, bypassing its close handler.
    pub(crate) fn reset_closed(ctx: &Context, before: &crate::state::Windows, after: &crate::state::Windows) {
        for (window, was_open, open) in [
            (Self::Home, before.home, after.home),
            (Self::Preferences, before.preferences, after.preferences),
            (Self::About, before.about, after.about),
            (Self::Export, before.export, after.export),
            (Self::NewGraph, before.new_graph, after.new_graph),
            (Self::NewFunction, before.new_graph, after.new_graph),
        ] {
            if was_open && !open {
                window.reset(ctx);
            }
        }
    }

    pub(super) fn configure<'a>(self, ctx: &Context, dialog: Dialog<'a>) -> Dialog<'a> {
        let env = Env::of_root(ctx);
        let (left, right) = captions::width_for(ctx, &env);
        let room = left + right;
        let dialog = dialog.closable(false).title_room(room);
        Placement::get(ctx, self.key()).apply(ctx, &env, dialog)
    }

    /// The flat frame reserves a margin and a gap below the title. Lay the
    /// body out from the title edge, then report only the portion below the
    /// reserved space. This keeps short windows compact and avoids a phantom
    /// row in scrollable dialogs.
    pub(super) fn content<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        let env = Env::of(ui);
        if !super::is_graphite(&env) {
            return body(ui);
        }

        let inset = super::title_inset(&env);
        let room = ui.available_rect_before_wrap();
        let bounds = room.with_min_y(room.top() - inset);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("dialog body", self)).max_rect(bounds));
        let clip = ui.clip_rect();
        child.set_clip_rect(clip.with_min_y(clip.top() - inset));
        let result = body(&mut child);
        let used = child.min_rect();
        ui.advance_cursor_after_rect(used.with_min_y(room.top().min(used.bottom())));
        result
    }

    /// The slot stays fixed while the body scrolls. Its end is one control gap inside the title band.
    pub(super) fn title(self, ui: &mut Ui, cx: &mut BodyCx<'_>) -> bool {
        let env = Env::of(ui);
        let Some(slot) = Dialog::title_slot(cx, ui) else { return true };
        if ui.is_sizing_pass() || craft_ui::runtime::measure::active(ui.ctx()) {
            return true;
        }

        let host = WindowHost::of(ui.ctx());
        let viewport = host.current();
        let native = host.viewport_of(cx.resolved.id).filter(|id| *id == viewport && viewport != ViewportId::ROOT);
        let mode = Placement::get(ui.ctx(), self.key());

        let gap = StyleCx::of_env(ui.ctx(), &env).control().gap;
        let pad = env.tokens.space.pad.dialog;
        let bar = if env.direction.is_rtl() {
            Rect::from_x_y_ranges(slot.rect().left() - gap..=cx.rect.right() + pad, slot.rect().y_range())
        } else {
            Rect::from_x_y_ranges(cx.rect.left() - pad..=slot.rect().right() + gap, slot.rect().y_range())
        };
        let clicked = slot.hold(ui, |ui, _| {
            let mut row = ui.new_child(egui::UiBuilder::new().id_salt("window caption").max_rect(bar));
            row.set_clip_rect(bar.intersect(ui.ctx().content_rect()));
            self.paint(&mut row, &env, bar, cx.resolved.label);
            captions::show(&mut row, bar, native, mode != Placement::Normal)
        });
        match clicked {
            Some(Caption::Close) => cx.request_close(),
            Some(Caption::Maximize) => {
                let next = if mode != Placement::Normal { Placement::Normal } else { Placement::Maximized };
                next.set(ui.ctx(), self.key());
            }
            Some(Caption::Minimize) => Placement::Minimized.set(ui.ctx(), self.key()),
            _ => {}
        }

        native.is_some() || mode != Placement::Minimized
    }

    fn paint(self, ui: &mut Ui, env: &Env, bar: Rect, label: &str) {
        let (left, right) = captions::width(ui);
        let inset = crate::appearance::heading_inset(&env.tokens);
        let face = bar.with_min_x(bar.left() + left + inset).with_max_x(bar.right() - right - inset);
        let title = if crate::appearance::is_porcelain(env) { label.to_owned() } else { craft_i18n::to_display_upper(label) };
        let fill = rgba_color(Env::of_root(ui.ctx()).tokens.color.surface.chrome);
        ui.painter().rect_filled(bar, 0, fill);
        title_controls::paint_heading(env, ui.painter(), self.icon(), title, face, true);
    }
}

//! The main window's caption family, layout and desktop icon theme for secondary windows.
//! Each owner handles Close through its own cancellation or dock command.

use craft_ui::contract::{Props as _, Show as _};
use craft_ui::runtime::env::Env;
use craft_ui::runtime::windows::{WindowAction, WindowHost};
use craft_ui::shell::{Caption, CaptionButton, CaptionFamily, CaptionIcons, CaptionPlan, Captions, Frame};
use egui::{Context, Id, Rect, Ui, ViewportId};
use std::sync::Arc;

pub(crate) fn width(ui: &Ui) -> (f32, f32) {
    width_for(ui.ctx(), &Env::of(ui))
}

pub(super) fn width_for(ctx: &Context, env: &Env) -> (f32, f32) {
    let plan = CaptionPlan::new(&captions(&WindowHost::of(ctx)), env.direction.is_rtl());
    (plan.left_width(), plan.right_width())
}

/// A native child acts on its own viewport. The caller handles embedded placement and cancellation.
pub(crate) fn show(ui: &mut Ui, bar: Rect, native: Option<ViewportId>, expanded: bool) -> Option<Caption> {
    let host = WindowHost::of(ui.ctx());
    let restore = native.map_or(expanded, |viewport| host.maximized_now(viewport));

    let captions = captions(&host);
    let plan = CaptionPlan::new(&captions, Env::of(ui).direction.is_rtl());
    let icons = desktop_icons(ui.ctx(), &host);
    let mut clicked = None;
    for slot in plan.place(bar, bar.left(), bar.right()) {
        let mut button = CaptionButton::new(slot.caption, captions.family).maximized(restore).id_salt(slot.caption);
        if let Some(end) = slot.end {
            button = button.outermost(end);
        }
        if let Some(icons) = &icons {
            button = button.icons(Arc::clone(icons));
        }
        let response = button.show_at(ui, slot.rect);
        if response.clicked() {
            clicked = Some(slot.caption);
        }
    }
    match (native, clicked) {
        (Some(viewport), Some(Caption::Minimize)) => {
            host.act(viewport, WindowAction::Minimize);
        }
        (Some(viewport), Some(Caption::Maximize)) => {
            host.act(viewport, WindowAction::SetMaximized(!restore));
        }
        _ => return clicked,
    }
    None
}

fn captions(host: &WindowHost) -> Captions {
    match host.frame() {
        Frame::Integrated(captions) if !captions.is_empty() => captions,
        _ => Captions { family: CaptionFamily::Generic, layout: Default::default() },
    }
}

fn desktop_icons(ctx: &Context, host: &WindowHost) -> Option<Arc<CaptionIcons>> {
    let desktop = host.desktop()?;
    let key = Id::unique("dialog caption icons");
    let previous = ctx.data(|data| data.get_temp::<(craft_window::desktop::Desktop, Option<Arc<CaptionIcons>>)>(key));
    if let Some((seen, icons)) = &previous
        && *seen == desktop
    {
        return icons.clone();
    }

    let icons = CaptionIcons::for_desktop(&desktop, previous.and_then(|(_, icons)| icons).map(Arc::unwrap_or_clone)).map(Arc::new);
    ctx.data_mut(|data| data.insert_temp(key, (desktop, icons.clone())));
    icons
}

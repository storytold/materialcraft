//! Embedded dialogs have no OS window. Override only their current layer,
//! leaving Craft's remembered position and size intact for Restore.

use super::{Context, Dialog, Env, Id, Rect, pos2, vec2};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Placement {
    #[default]
    Normal,
    Maximized,
    Minimized,
}

impl Placement {
    pub(super) fn get(ctx: &Context, key: Id) -> Self {
        ctx.data(|data| data.get_temp(key)).unwrap_or_default()
    }

    pub(super) fn set(self, ctx: &Context, key: Id) {
        ctx.data_mut(|data| data.insert_temp(key, self));
        ctx.request_repaint();
    }

    pub(super) fn apply<'a>(self, ctx: &Context, env: &Env, dialog: Dialog<'a>) -> Dialog<'a> {
        let room = ctx.content_rect();
        let (dialog, rect) = match self {
            Self::Normal => return dialog,
            Self::Maximized => (dialog, room),
            Self::Minimized => {
                let height = env.tokens.size.bar.title;
                let size = vec2(env.tokens.size.dialog.wrap.min(room.width()), height);
                let rect = Rect::from_min_size(pos2(room.left(), room.bottom() - height), size);
                (dialog.buttons([]).footer(|_, _| {}).close_on_enter(false), rect)
            }
        };
        dialog.overlay(|layer| layer.placed(rect).min_size(rect.size()).resizable(false).movable(false))
    }
}

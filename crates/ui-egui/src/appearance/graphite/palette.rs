//! Only paint changes with brightness. Surfaces run from the field well to the pressed control.

use craft_theme::Rgba;

use super::accent_colors::AccentColors;
use crate::theme::{Accent, Brightness, rgb};

pub(crate) struct Palette {
    pub window: Rgba,
    pub canvas: Rgba,
    pub dock_title: Rgba,
    pub preview: Rgba,
    pub divider: Rgba,
    pub dock_glyph: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub pressed: Rgba,
    pub muted: Rgba,
    pub disabled: Rgba,
    pub text: Rgba,
    pub toolbar_glyph: Rgba,
    pub toolbar_disabled: Rgba,
    pub asset_hover: Rgba,
    pub accent: AccentColors,
}

impl Brightness {
    pub(crate) const fn palette(self) -> Palette {
        self.palette_for(Accent::Theme)
    }

    pub(crate) const fn palette_for(self, choice: Accent) -> Palette {
        const DARK_CANVAS: Rgba = rgb(0x1b1c20);
        const DARK_RAISED: Rgba = rgb(0x33353c);
        const DARK_MUTED: Rgba = rgb(0xa8a8ac);
        const MEDIUM_DARK_CANVAS: Rgba = rgb(0x2b2e35);
        const MEDIUM_DARK_RAISED: Rgba = rgb(0x434750);
        const MEDIUM_DARK_MUTED: Rgba = rgb(0xb7bbc4);
        const LIGHT_RAISED: Rgba = rgb(0xe6ebef);
        const LIGHT_MUTED: Rgba = rgb(0x505e6a);

        match self {
            Self::Dark => Palette {
                window: rgb(0x111215),
                canvas: DARK_CANVAS,
                dock_title: DARK_CANVAS,
                preview: DARK_CANVAS,
                divider: DARK_RAISED,
                dock_glyph: rgb(0x7e7e82),
                panel: rgb(0x222328),
                raised: DARK_RAISED,
                pressed: rgb(0x494b53),
                muted: DARK_MUTED,
                disabled: rgb(0x8b8e96),
                text: rgb(0xe8e8eb),
                toolbar_glyph: DARK_MUTED,
                toolbar_disabled: rgb(0x6f7178),
                asset_hover: DARK_RAISED,
                accent: AccentColors::dark(choice),
            },
            Self::MediumDark => Palette {
                window: rgb(0x1f2127),
                canvas: MEDIUM_DARK_CANVAS,
                dock_title: MEDIUM_DARK_CANVAS,
                preview: MEDIUM_DARK_CANVAS,
                divider: MEDIUM_DARK_RAISED,
                dock_glyph: rgb(0x8d9199),
                panel: rgb(0x33363e),
                raised: MEDIUM_DARK_RAISED,
                pressed: rgb(0x565b67),
                muted: MEDIUM_DARK_MUTED,
                disabled: rgb(0x9fa3ad),
                text: Rgba::WHITE,
                toolbar_glyph: MEDIUM_DARK_MUTED,
                toolbar_disabled: rgb(0x80848e),
                asset_hover: MEDIUM_DARK_RAISED,
                accent: AccentColors::medium_dark(choice),
            },
            Self::Light => Palette {
                window: Rgba::WHITE,
                canvas: rgb(0xe2e7eb),
                dock_title: Rgba::WHITE,
                preview: rgb(0xd0d0d0),
                divider: rgb(0xd0d6dd),
                dock_glyph: LIGHT_MUTED,
                panel: rgb(0xf6f8fa),
                raised: LIGHT_RAISED,
                pressed: rgb(0xd1d7db),
                muted: LIGHT_MUTED,
                disabled: rgb(0x43515e),
                text: rgb(0x1e2933),
                toolbar_glyph: rgb(0x485662),
                toolbar_disabled: rgb(0x878f97),
                asset_hover: LIGHT_RAISED,
                accent: AccentColors::light(choice),
            },
        }
    }

    /// All selected rows and buttons use a deep accent, including on pale panels.
    pub(super) fn on_accent(self) -> Rgba {
        match self.mode() {
            craft_theme::Mode::Dark => self.palette().text,
            craft_theme::Mode::Light => Self::Light.palette().window,
        }
    }
}

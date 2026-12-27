//! Only paint changes with brightness. Surfaces run from the field well to the pressed control.

use craft_theme::Rgba;

use crate::theme::Brightness;

const fn rgb(hex: u32) -> Rgba {
    Rgba::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub(crate) struct Palette {
    pub window: Rgba,
    pub canvas: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub pressed: Rgba,
    pub muted: Rgba,
    pub text: Rgba,
    pub accent: Rgba,
}

impl Brightness {
    pub(crate) const fn palette(self) -> Palette {
        match self {
            Self::Dark => Palette {
                window: rgb(0x111215),
                canvas: rgb(0x1b1c20),
                panel: rgb(0x222328),
                raised: rgb(0x33353c),
                pressed: rgb(0x494b53),
                muted: rgb(0xa8a8ac),
                text: rgb(0xe8e8eb),
                accent: rgb(0x416b98),
            },
            Self::MediumDark => Palette {
                window: rgb(0x1f2127),
                canvas: rgb(0x2b2e35),
                panel: rgb(0x33363e),
                raised: rgb(0x434750),
                pressed: rgb(0x565b67),
                muted: rgb(0xb7bbc4),
                text: rgb(0xf7f8fa),
                accent: rgb(0x46719e),
            },
            Self::MediumLight => Palette {
                window: rgb(0xcbd0d9),
                canvas: rgb(0xb5bbc6),
                panel: rgb(0xa6adba),
                raised: rgb(0x959da9),
                pressed: rgb(0x828c9b),
                muted: rgb(0x272f3b),
                text: rgb(0x10151d),
                accent: rgb(0x274a6e),
            },
            Self::Light => Palette {
                window: rgb(0xfafbfc),
                canvas: rgb(0xeff1f5),
                panel: rgb(0xe6e9ee),
                raised: rgb(0xd2d7df),
                pressed: rgb(0xb6bfcd),
                muted: rgb(0x525967),
                text: rgb(0x22262e),
                accent: rgb(0x345f8d),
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

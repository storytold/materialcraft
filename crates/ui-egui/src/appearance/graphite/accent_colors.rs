//! Explicit Graphite swatches. The default and Graphite blue share one entry in each theme.

use crate::theme::{Accent, rgb};
use craft_theme::Rgba;

pub(crate) struct AccentColors {
    pub fill: Rgba,
    pub hover: Rgba,
    pub tree_selection: Rgba,
}

impl AccentColors {
    const fn solid([fill, hover]: [u32; 2]) -> Self {
        Self { fill: rgb(fill), hover: rgb(hover), tree_selection: rgb(fill) }
    }

    pub(super) const fn dark(choice: Accent) -> Self {
        let colors = match choice {
            Accent::Theme | Accent::Graphite => [0x416b98, 0x375a80],
            Accent::Cyan => [0x31717f, 0x295f6b],
            Accent::Copper => [0x885d42, 0x724e37],
            Accent::Coral => [0x8b594f, 0x754b42],
            Accent::Blue => [0x526890, 0x455779],
            Accent::Violet => [0x6a618c, 0x595176],
            Accent::Green => [0x427259, 0x37604b],
            Accent::Amber => [0x7e6339, 0x6a5330],
            Accent::Pink => [0x885769, 0x724958],
        };
        Self::solid(colors)
    }

    pub(super) const fn medium_dark(choice: Accent) -> Self {
        let colors = match choice {
            Accent::Theme | Accent::Graphite => [0x46719e, 0x3b5f85],
            Accent::Cyan => [0x387886, 0x2f6571],
            Accent::Copper => [0x8e6348, 0x77533c],
            Accent::Coral => [0x915f55, 0x7a5047],
            Accent::Blue => [0x576e96, 0x495c7e],
            Accent::Violet => [0x706692, 0x5e567b],
            Accent::Green => [0x497a60, 0x3d6651],
            Accent::Amber => [0x84693e, 0x6f5834],
            Accent::Pink => [0x8e5d6f, 0x774e5d],
        };
        Self::solid(colors)
    }

    // Light uses dark ink on a pale selection with the full accent at the leading edge
    pub(super) const fn light(choice: Accent) -> Self {
        let [fill, hover, tint] = match choice {
            Accent::Theme | Accent::Graphite => [0x20608f, 0x205278, 0xd1e5f5],
            Accent::Cyan => [0x206774, 0x1b5761, 0xcae7eb],
            Accent::Copper => [0x7c5135, 0x68442d, 0xf2dfd2],
            Accent::Coral => [0x804d43, 0x6c4138, 0xf4ddda],
            Accent::Blue => [0x465d85, 0x3b4e70, 0xd7e2f5],
            Accent::Violet => [0x5e5581, 0x4f476c, 0xe3ddf5],
            Accent::Green => [0x35694e, 0x2d5842, 0xd2e9dd],
            Accent::Amber => [0x73572b, 0x614924, 0xf3e5c9],
            Accent::Pink => [0x7d4b5d, 0x693f4e, 0xf4dce5],
        };
        Self { fill: rgb(fill), hover: rgb(hover), tree_selection: rgb(tint) }
    }
}

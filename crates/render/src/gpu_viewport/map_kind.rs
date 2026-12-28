use super::{BASE_CUTOUT, OPACITY_CUTOUT, SCALAR_CHANNELS, map_texture};

/// A map slot keeps its storage format across frames, including when its texture is refilled.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MapKind {
    Color,
    Scalar,
    BaseAlpha,
    Opacity,
}

impl MapKind {
    pub(super) fn for_slot(slot: usize) -> Self {
        match slot {
            BASE_CUTOUT => Self::BaseAlpha,
            OPACITY_CUTOUT => Self::Opacity,
            _ if SCALAR_CHANNELS.contains(&slot) => Self::Scalar,
            _ => Self::Color,
        }
    }

    pub(super) fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Color => map_texture::MAP_FORMAT,
            Self::Scalar => wgpu::TextureFormat::R16Float,
            Self::BaseAlpha | Self::Opacity => wgpu::TextureFormat::R32Float,
        }
    }

    pub(super) const fn texel_bytes(self) -> u64 {
        match self {
            Self::Color => size_of::<[u16; 4]>() as u64,
            Self::Scalar => size_of::<u16>() as u64,
            Self::BaseAlpha | Self::Opacity => size_of::<f32>() as u64,
        }
    }
}

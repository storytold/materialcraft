use serde::{Deserialize, Serialize};

/// Texture channels supported by the material preview
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaterialChannel {
    BaseColor,
    Normal,
    Roughness,
    Metallic,
    Height,
    AmbientOcclusion,
    Emissive,
    Opacity,
    /// How much light scatters under the surface
    Scattering,
    /// The color of the light that scatters under the surface
    ScatteringColor,
    Specular,
    Glossiness,
    SpecularLevel,
    SpecularEdgeColor,
    AnisotropyLevel,
    AnisotropyAngle,
    #[serde(rename = "IOR")]
    Ior,
    ScatteringDistance,
    ScatteringDistanceScale,
    Transmissive,
    AbsorptionColor,
    AbsorptionDistance,
    CoatOpacity,
    CoatColor,
    CoatRoughness,
    CoatSpecularLevel,
    CoatNormal,
    #[serde(rename = "coatIOR")]
    CoatIor,
    SheenOpacity,
    SheenColor,
    SheenRoughness,
    CoatAnisotropy,
    SpecularColor,
    TransmissionColor,
    DiffuseRoughness,
    ThinFilm,
    ThinFilmThickness,
    #[serde(rename = "thinFilmIOR")]
    ThinFilmIor,
}

impl MaterialChannel {
    pub const ALL: [Self; 38] = [
        Self::BaseColor,
        Self::Normal,
        Self::Roughness,
        Self::Metallic,
        Self::Height,
        Self::AmbientOcclusion,
        Self::Emissive,
        Self::Opacity,
        Self::Scattering,
        Self::ScatteringColor,
        Self::Specular,
        Self::Glossiness,
        Self::SpecularLevel,
        Self::SpecularEdgeColor,
        Self::AnisotropyLevel,
        Self::AnisotropyAngle,
        Self::Ior,
        Self::ScatteringDistance,
        Self::ScatteringDistanceScale,
        Self::Transmissive,
        Self::AbsorptionColor,
        Self::AbsorptionDistance,
        Self::CoatOpacity,
        Self::CoatColor,
        Self::CoatRoughness,
        Self::CoatSpecularLevel,
        Self::CoatNormal,
        Self::CoatIor,
        Self::SheenOpacity,
        Self::SheenColor,
        Self::SheenRoughness,
        Self::CoatAnisotropy,
        Self::SpecularColor,
        Self::TransmissionColor,
        Self::DiffuseRoughness,
        Self::ThinFilm,
        Self::ThinFilmThickness,
        Self::ThinFilmIor,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::BaseColor => "baseColor",
            Self::Normal => "normal",
            Self::Roughness => "roughness",
            Self::Metallic => "metallic",
            Self::Height => "height",
            Self::AmbientOcclusion => "ambientOcclusion",
            Self::Emissive => "emissive",
            Self::Opacity => "opacity",
            Self::Scattering => "scattering",
            Self::ScatteringColor => "scatteringColor",
            Self::Specular => "specular",
            Self::Glossiness => "glossiness",
            Self::SpecularLevel => "specularLevel",
            Self::SpecularEdgeColor => "specularEdgeColor",
            Self::AnisotropyLevel => "anisotropyLevel",
            Self::AnisotropyAngle => "anisotropyAngle",
            Self::Ior => "IOR",
            Self::ScatteringDistance => "scatteringDistance",
            Self::ScatteringDistanceScale => "scatteringDistanceScale",
            Self::Transmissive => "transmissive",
            Self::AbsorptionColor => "absorptionColor",
            Self::AbsorptionDistance => "absorptionDistance",
            Self::CoatOpacity => "coatOpacity",
            Self::CoatColor => "coatColor",
            Self::CoatRoughness => "coatRoughness",
            Self::CoatSpecularLevel => "coatSpecularLevel",
            Self::CoatNormal => "coatNormal",
            Self::CoatIor => "coatIOR",
            Self::SheenOpacity => "sheenOpacity",
            Self::SheenColor => "sheenColor",
            Self::SheenRoughness => "sheenRoughness",
            Self::CoatAnisotropy => "coatAnisotropy",
            Self::SpecularColor => "specularColor",
            Self::TransmissionColor => "transmissionColor",
            Self::DiffuseRoughness => "diffuseRoughness",
            Self::ThinFilm => "thinFilm",
            Self::ThinFilmThickness => "thinFilmThickness",
            Self::ThinFilmIor => "thinFilmIOR",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BaseColor => "Base color",
            Self::Normal => "Normal",
            Self::Roughness => "Roughness",
            Self::Metallic => "Metallic",
            Self::Height => "Height",
            Self::AmbientOcclusion => "Ambient occlusion",
            Self::Emissive => "Emissive",
            Self::Opacity => "Opacity",
            Self::Scattering => "Scattering",
            Self::ScatteringColor => "Scattering color",
            Self::Specular => "Specular",
            Self::Glossiness => "Glossiness",
            Self::SpecularLevel => "Specular level",
            Self::SpecularEdgeColor => "Specular edge color",
            Self::AnisotropyLevel => "Anisotropy level",
            Self::AnisotropyAngle => "Anisotropy angle",
            Self::Ior => "Index of refraction",
            Self::ScatteringDistance => "Scattering distance",
            Self::ScatteringDistanceScale => "Scattering distance scale",
            Self::Transmissive => "Transmissive",
            Self::AbsorptionColor => "Absorption color",
            Self::AbsorptionDistance => "Absorption distance",
            Self::CoatOpacity => "Coat opacity",
            Self::CoatColor => "Coat color",
            Self::CoatRoughness => "Coat roughness",
            Self::CoatSpecularLevel => "Coat specular level",
            Self::CoatNormal => "Coat normal",
            Self::CoatIor => "Coat index of refraction",
            Self::SheenOpacity => "Sheen opacity",
            Self::SheenColor => "Sheen color",
            Self::SheenRoughness => "Sheen roughness",
            Self::CoatAnisotropy => "Coat anisotropy",
            Self::SpecularColor => "Specular color",
            Self::TransmissionColor => "Transmission color",
            Self::DiffuseRoughness => "Diffuse roughness",
            Self::ThinFilm => "Thin-film weight",
            Self::ThinFilmThickness => "Thin-film thickness",
            Self::ThinFilmIor => "Thin-film index of refraction",
        }
    }

    /// Color images and vector data need three samples. A gray image on one of these
    /// channels supplies that same value for all three components.
    pub fn is_scalar(self) -> bool {
        !matches!(
            self,
            Self::BaseColor
                | Self::Normal
                | Self::Emissive
                | Self::ScatteringColor
                | Self::Specular
                | Self::SpecularEdgeColor
                | Self::ScatteringDistanceScale
                | Self::AbsorptionColor
                | Self::CoatColor
                | Self::CoatNormal
                | Self::SheenColor
                | Self::SpecularColor
                | Self::TransmissionColor
        )
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim();
        if id.eq_ignore_ascii_case("diffuse") {
            return Some(Self::BaseColor);
        }
        Self::ALL.into_iter().find(|channel| channel.id().eq_ignore_ascii_case(id))
    }
}

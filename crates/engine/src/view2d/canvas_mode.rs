use serde::{Deserialize, Serialize};

/// Which background to show around the 2D image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanvasMode {
    #[default]
    Match3d,
    Theme,
    Color,
}

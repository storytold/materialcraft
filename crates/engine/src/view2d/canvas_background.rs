use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::{COMMAND, CanvasMode};
use crate::{Result, commands::bad};

/// The 2D canvas belongs to the workspace, independent of any package's image settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CanvasBackground {
    pub mode: CanvasMode,
    /// Linear RGB in 0..1, retained across modes. None until a separate color is chosen.
    pub color: Option<[f32; 3]>,
    /// Swatch opacity. The canvas itself is opaque.
    pub alpha: f32,
}

impl Default for CanvasBackground {
    fn default() -> Self {
        Self { mode: CanvasMode::default(), color: None, alpha: 1.0 }
    }
}

impl CanvasBackground {
    pub(super) fn updated(mut self, params: &Json) -> Result<Self> {
        let fields = params.as_object().ok_or_else(|| bad(COMMAND, "`canvas` must be an object"))?;
        for (key, value) in fields {
            match key.as_str() {
                "mode" => {
                    self.mode = value
                        .as_str()
                        .and_then(|_| CanvasMode::deserialize(value).ok())
                        .ok_or_else(|| bad(COMMAND, "`canvas.mode` is match3d, theme or color"))?;
                }
                "color" if value.is_null() => self.color = None,
                "color" => {
                    let Some([r, g, b]) = value.as_array().map(Vec::as_slice) else {
                        return Err(bad(COMMAND, "`canvas.color` is [r, g, b] in linear RGB, or null"));
                    };

                    self.color = Some([level(r)?, level(g)?, level(b)?]);
                }
                "alpha" => self.alpha = level(value)?,
                _ => return Err(bad(COMMAND, format!("unknown canvas setting `{key}`"))),
            }
        }
        Ok(self)
    }
}

fn level(value: &Json) -> Result<f32> {
    value
        .as_f64()
        .map(|number| number as f32)
        .filter(|number| number.is_finite())
        .map(|number| number.clamp(0.0, 1.0))
        .ok_or_else(|| bad(COMMAND, "canvas color and alpha require finite numbers in 0..1"))
}

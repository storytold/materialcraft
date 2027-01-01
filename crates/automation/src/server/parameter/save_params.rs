use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct SaveParams {
    /// Optional path relative to the write root, with a .mcraft (default) or .sbs extension
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// For .sbs only: the version this save declares in formatVersion and updaterVersion, such as 1.1.0.202601, so another
    /// application accepts the file. The contents are not converted
    #[serde(default, rename = "sbsVersion", skip_serializing_if = "Option::is_none")]
    pub sbs_version: Option<String>,
}

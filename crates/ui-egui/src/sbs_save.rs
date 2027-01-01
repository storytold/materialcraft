//! Save as and Save a copy as to an `.sbs` file: the options asked after the system's file dialog, which has no room
//! for controls of ours

mod version_choice;
pub(crate) use version_choice::VersionChoice;

#[cfg(not(target_arch = "wasm32"))]
mod options_dialog;
#[cfg(not(target_arch = "wasm32"))]
pub use options_dialog::SbsSaveDialog;

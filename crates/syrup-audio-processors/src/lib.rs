//! Plugin windows made of native components.

mod control;
#[cfg(any(windows, target_os = "ios", target_os = "macos", target_os = "linux"))]
mod editor;
mod link;
mod notes;
mod preset_bar;
mod value;

#[cfg(any(windows, target_os = "ios", target_os = "macos", target_os = "linux"))]
pub use editor::NativeEditor;
pub use link::EditorLink;
pub use preset_bar::PresetBar;
pub use value::ParamValue;

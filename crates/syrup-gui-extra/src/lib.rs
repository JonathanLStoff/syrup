//! Plugin windows made with web pages, such as React apps, and connected to Rust.
//!
//! Pages reach the plugin through `window.syrup`, which `assets/bridge.js` defines.

mod assets;
mod bridge;
#[cfg(windows)]
mod controls;
mod editor;
mod page;
mod presets;
mod telemetry;

pub use bridge::WebEvents;
pub use editor::WebEditor;
#[cfg(all(windows, debug_assertions))]
pub use editor::debug_arguments;
pub use page::{PageFiles, WebPage};
pub use wry::http;

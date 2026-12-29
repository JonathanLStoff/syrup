#![forbid(unsafe_code)]

pub mod diagnostics;
pub mod files;
pub mod ranges;
pub mod text;
pub mod threads;

#[cfg(feature = "archive")]
pub mod archive;
#[cfg(feature = "http")]
pub mod http;
#[cfg(feature = "data")]
pub mod json;
#[cfg(feature = "data")]
pub mod xml;

pub use syrup_rt as rt;
pub use tracing;

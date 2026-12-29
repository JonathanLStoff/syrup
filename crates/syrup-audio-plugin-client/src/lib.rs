//! Exports SYRUP plugins with [`export_plugin!`] and [`export_plugins!`].

#[cfg(syrup_aax)]
pub mod aax;
#[cfg(feature = "app")]
pub mod app;
#[cfg(feature = "format-clap")]
pub mod clap;
#[cfg(feature = "format-lv2")]
pub mod lv2;
#[cfg(feature = "player")]
mod player;
#[cfg(feature = "standalone")]
pub mod standalone;
#[cfg(feature = "format-vst3")]
pub mod vst3;

#[cfg(any(
    syrup_aax,
    feature = "format-clap",
    feature = "format-lv2",
    feature = "format-vst3",
    feature = "player"
))]
mod editor;
#[cfg(any(
    syrup_aax,
    feature = "format-clap",
    feature = "format-lv2",
    feature = "format-vst3",
    feature = "player"
))]
mod notes;
#[cfg(any(
    syrup_aax,
    feature = "format-clap",
    feature = "format-lv2",
    feature = "format-vst3",
    feature = "player"
))]
mod ports;
#[cfg(any(
    syrup_aax,
    feature = "format-clap",
    feature = "format-lv2",
    feature = "format-vst3",
    feature = "player"
))]
mod render;

/// Receives text for `cargo syrup`, piece by piece.
#[doc(hidden)]
pub type WriteText =
    unsafe extern "C" fn(target: *mut std::ffi::c_void, text: *const u8, length: usize);

#[cfg(feature = "player")]
pub use player::{PlayerProblem, ProcessorPlayer};
#[doc(hidden)]
pub use syrup_rt::GuardedAllocator;

/// Exports one plugin type in every enabled format.
#[macro_export]
macro_rules! export_plugin {
    ($plugin:ty) => {
        $crate::export_plugins!($plugin);
    };
}

/// Exports several plugin types from one binary in every enabled format.
///
/// Debug builds install [`syrup_rt::GuardedAllocator`], which reports memory use on the audio
/// thread.
#[macro_export]
macro_rules! export_plugins {
    ($($plugin:ty),+ $(,)?) => {
        #[cfg(debug_assertions)]
        #[global_allocator]
        static SYRUP_ALLOCATOR: $crate::GuardedAllocator = $crate::GuardedAllocator::system();

        $crate::export_aax!($($plugin),+);
        $crate::export_clap!($($plugin),+);
        $crate::export_lv2!($($plugin),+);
        $crate::export_vst3!($($plugin),+);
    };
}

#[cfg(not(syrup_aax))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_aax {
    ($($plugin:ty),+) => {};
}

#[cfg(not(feature = "format-clap"))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_clap {
    ($($plugin:ty),+) => {};
}

#[cfg(not(feature = "format-lv2"))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_lv2 {
    ($($plugin:ty),+) => {};
}

#[cfg(not(feature = "format-vst3"))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_vst3 {
    ($($plugin:ty),+) => {};
}

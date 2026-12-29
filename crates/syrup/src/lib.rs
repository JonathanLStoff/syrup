#![forbid(unsafe_code)]

#[cfg(feature = "audio-basics")]
pub use syrup_audio_basics as audio_basics;
#[cfg(feature = "formats")]
pub use syrup_audio_formats as audio_formats;
#[cfg(feature = "core")]
pub use syrup_core as core;
#[cfg(feature = "dsp")]
pub use syrup_dsp as dsp;

#[cfg(feature = "analytics")]
pub use syrup_analytics as analytics;
#[cfg(feature = "animation")]
pub use syrup_animation as animation;
#[cfg(feature = "devices")]
pub use syrup_audio_devices as audio_devices;
#[cfg(feature = "plugin-client")]
pub use syrup_audio_plugin_client as plugin_client;
#[cfg(feature = "standalone")]
pub use syrup_audio_plugin_client::standalone;
#[cfg(feature = "plugin-client")]
pub use syrup_audio_plugin_client::{export_plugin, export_plugins};
#[cfg(feature = "gui")]
pub use syrup_audio_processors as audio_processors;
#[cfg(feature = "processors")]
pub use syrup_audio_processors_headless as processors;
#[cfg(feature = "playback")]
pub use syrup_audio_utils as audio_utils;
#[cfg(feature = "box2d")]
pub use syrup_box2d as box2d;
#[cfg(feature = "cryptography")]
pub use syrup_cryptography as cryptography;
#[cfg(feature = "data-structures")]
pub use syrup_data_structures as data_structures;
#[cfg(feature = "events")]
pub use syrup_events as events;
#[cfg(feature = "graphics")]
pub use syrup_graphics as graphics;
#[cfg(feature = "gui")]
pub use syrup_gui_basics as gui;
#[cfg(feature = "webview")]
pub use syrup_gui_extra as gui_extra;
#[cfg(feature = "javascript")]
pub use syrup_javascript as javascript;
#[cfg(feature = "midi-ci")]
pub use syrup_midi_ci as midi_ci;
#[cfg(feature = "osc")]
pub use syrup_osc as osc;
#[cfg(feature = "product-unlocking")]
pub use syrup_product_unlocking as product_unlocking;

pub const FRAMEWORK_NAME: &str = "SYRUP";

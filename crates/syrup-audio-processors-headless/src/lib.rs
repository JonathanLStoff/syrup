#![forbid(unsafe_code)]

mod editor;
mod graph;
pub mod host_presets;
#[cfg(any(
    feature = "hosting-clap",
    feature = "hosting-lv2",
    feature = "hosting-vst3"
))]
pub mod hosting;
mod offline;
mod param_tree;
mod params;
mod plugin;
mod presets;
#[cfg(any(
    feature = "hosting-clap",
    feature = "hosting-lv2",
    feature = "hosting-vst3"
))]
pub mod scanning;
mod state;
mod typed;

pub use editor::{Editor, EditorBounds, EditorHost, EditorWindow, RawWindowHandle};
pub use graph::{Graph, GraphError, GraphProcessor, NodeId};
pub use offline::{
    Analysis, OfflineAudioProcessor, OfflineError, OfflineSetup, OfflineSource, render_offline,
};
pub use param_tree::ParamTree;
pub use params::{
    Modulation, ParamEdit, ParamError, ParamHandle, ParamKind, ParamSpec, ParamStore,
    RESERVED_HOST_IDS, stable_param_id,
};
pub use plugin::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, AudioProcessor, BusLayout, DoubleProcessor, Plugin,
    PluginDescriptor, PluginError, PluginKind, ProcessBlock, ProcessSetup, Tail, Transport,
    Workers,
};
pub use presets::{
    PRESET_EXTENSION, Preset, PresetEntry, PresetError, PresetFilter, PresetInfo, PresetManager,
    Slot,
};
pub use state::{StateError, load_state, save_state};
#[cfg(feature = "derive")]
pub use syrup_macros::{ParamChoice, Params};
pub use typed::{
    FixedParam, Param, ParamChoice, ParamField, ParamType, Params, RangedParam, SmoothedParam,
};

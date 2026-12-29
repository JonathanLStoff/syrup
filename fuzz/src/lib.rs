//! What the fuzz targets and the example files share.

use syrup_audio_processors_headless::{
    AuIds, AudioProcessor, ParamSpec, ParamStore, Plugin, PluginDescriptor, PluginError,
    ProcessBlock, ProcessSetup,
};

pub const PLUGIN_ID: &str = "com.syrup.fuzz";

/// A plugin with one parameter of each kind, whose state and presets the targets read.
pub struct FuzzPlugin;

pub struct Silence;

impl AudioProcessor for Silence {
    fn prepare(&mut self, _setup: &ProcessSetup) -> Result<(), PluginError> {
        Ok(())
    }

    fn process(&mut self, _block: &mut ProcessBlock<'_>) {}

    fn reset(&mut self) {}
}

impl Plugin for FuzzPlugin {
    type Processor = Silence;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyFz"));

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor::effect(PLUGIN_ID, "SYRUP Fuzz", "SYRUP")
    }

    fn params() -> Vec<ParamSpec> {
        vec![
            ParamSpec::float("gain", "Gain", -60.0..=12.0, 0.0),
            ParamSpec::int("voices", "Voices", 1..=16, 8),
            ParamSpec::bool("soft", "Soft", false),
            ParamSpec::choice("shape", "Shape", &["Sine", "Square", "Saw"], 0),
            ParamSpec::bypass("bypass"),
        ]
    }

    fn new(_params: &ParamStore) -> Self {
        Self
    }

    fn processor(&mut self, _params: &ParamStore) -> Self::Processor {
        Silence
    }
}

pub fn plugin() -> (FuzzPlugin, ParamStore) {
    let params = ParamStore::new(FuzzPlugin::params()).expect("the parameters are valid");
    (FuzzPlugin::new(&params), params)
}

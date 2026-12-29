//! A waveshaper with a curve you draw, a bit crusher and a sample-rate reducer.
//!
//! It shows how a plugin keeps data besides its parameters: the curve lives in a tree with undo in
//! the window, in the saved state and in presets, and as a table for the audio thread.

mod curve;
mod engine;
mod window;

use syrup::audio_basics::ChannelSet;
use syrup::audio_processors::NativeEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, Param, ParamSpec, ParamStore,
    Params, Plugin, PluginDescriptor, PluginError, PresetManager,
};

use curve::Curve;
pub use engine::CrusherProcessor;
use window::Window;

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.waveshaper_crusher";
const NAME: &str = "SYRUP Waveshaper Crusher";
const VENDOR: &str = "SYRUP";

/// The factory presets and those of the user. They hold the curve too.
fn all_presets(curve: &Curve, changed: impl Fn() + 'static) -> Option<PresetManager> {
    let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
    let (saved, loaded) = (curve.clone(), curve.clone());
    Some(presets.factory(presets::FILES).data(
        move || saved.to_json(),
        move |value| {
            loaded.load_json(value);
            changed();
        },
    ))
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "drive", range = -12.0..=36.0, default = 0.0, unit = "dB", decimals = 1)]
    drive: Param<f64>,
    #[param(id = "fold", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    fold: Param<f64>,
    #[param(id = "bits", range = 1..=24, default = 24)]
    bits: Param<i32>,
    #[param(id = "dither", default = false)]
    dither: Param<bool>,
    #[param(id = "reduce", name = "Reduce rate", default = false)]
    reduce: Param<bool>,
    #[param(id = "rate", range = 200.0..=48000.0, default = 12000.0, centre = 6000.0, unit = "Hz", decimals = 0)]
    rate: Param<f64>,
    #[param(id = "filter", name = "Filter first", default = false)]
    filter: Param<bool>,
    #[param(id = "output", range = -24.0..=12.0, default = 0.0, unit = "dB", decimals = 1)]
    output: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    mix: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

pub struct WaveshaperCrusher {
    curve: Curve,
}

impl Plugin for WaveshaperCrusher {
    type Processor = CrusherProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyWC"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyWC", b"SyW1")
            .other_layouts(&[AaxLayoutIds::new(b"SyW2")])
            .category(AaxCategory::Harmonic),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        Self {
            curve: Curve::default(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        CrusherProcessor::new(Controls::attach(params), &self.curve)
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let curve = self.curve.clone();
        let editor = NativeEditor::new(820, 460, move |link| Window::new(link, curve.clone()));
        let editor = editor.background(window::BACKGROUND);
        Some(Box::new(
            editor.resizable((760, 400), (1500, 1000)).phone((320, 300)),
        ))
    }

    fn presets(&self) -> Option<PresetManager> {
        all_presets(&self.curve, || {})
    }

    fn save_extra(&self) -> Vec<u8> {
        self.curve.to_bytes()
    }

    fn load_extra(&mut self, data: &[u8]) -> Result<(), PluginError> {
        self.curve.load_bytes(data)
    }
}

syrup::export_plugin!(WaveshaperCrusher);

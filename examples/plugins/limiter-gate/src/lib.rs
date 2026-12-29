//! A noise gate in front of a true-peak limiter.
//!
//! The limiter looks ahead, so the plugin reports latency. The live switch turns that off, which
//! shows how a setting changes the latency while the plugin is loaded.

mod engine;
mod window;

use syrup::audio_basics::ChannelSet;
use syrup::audio_processors::NativeEditor;
use syrup::dsp::analysis::{PeakReader, peak_meter};
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, Param, ParamSpec, ParamStore,
    Params, Plugin, PluginDescriptor, PresetManager,
};

pub use engine::LimiterProcessor;
use engine::Meters;
use window::Window;

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.limiter_gate";
const NAME: &str = "SYRUP Limiter Gate";
const VENDOR: &str = "SYRUP";

/// The factory presets and those of the user.
fn all_presets() -> Option<PresetManager> {
    let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
    Some(presets.factory(presets::FILES))
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "gate", name = "On", default = false)]
    gate: Param<bool>,
    #[param(id = "threshold", range = -80.0..=0.0, default = -45.0, unit = "dB", decimals = 1)]
    threshold: Param<f64>,
    #[param(id = "hysteresis", range = 0.0..=24.0, default = 6.0, unit = "dB", decimals = 1)]
    hysteresis: Param<f64>,
    #[param(id = "range", range = 0.0..=80.0, default = 60.0, unit = "dB", decimals = 0)]
    range: Param<f64>,
    #[param(id = "attack", range = 0.05..=50.0, default = 0.5, centre = 3.0, unit = "ms", decimals = 2)]
    attack: Param<f64>,
    #[param(id = "hold", range = 0.0..=500.0, default = 40.0, centre = 80.0, unit = "ms", decimals = 0)]
    hold: Param<f64>,
    #[param(id = "gate_release", name = "Release", range = 5.0..=2000.0, default = 120.0, centre = 150.0, unit = "ms", decimals = 0)]
    gate_release: Param<f64>,
    #[param(id = "drive", range = 0.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    drive: Param<f64>,
    #[param(id = "ceiling", range = -24.0..=0.0, default = -1.0, unit = "dB", decimals = 1)]
    ceiling: Param<f64>,
    #[param(id = "release", range = 1.0..=1000.0, default = 80.0, centre = 80.0, unit = "ms", decimals = 0)]
    release: Param<f64>,
    #[param(id = "live", name = "No latency", default = false, restarts)]
    live: Param<bool>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

/// What the window reads.
#[derive(Clone)]
pub(crate) struct Readers {
    input: PeakReader,
    output: PeakReader,
    reduction: PeakReader,
}

pub struct LimiterGate {
    meters: Meters,
    readers: Readers,
}

impl Plugin for LimiterGate {
    type Processor = LimiterProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyLG"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyLG", b"SyL1")
            .other_layouts(&[AaxLayoutIds::new(b"SyL2")])
            .category(AaxCategory::Dynamics),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            gain_reduction: true,
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        let [input, output, reduction] = [2, 2, 2].map(peak_meter);
        Self {
            meters: Meters {
                input: input.0,
                output: output.0,
                reduction: reduction.0,
            },
            readers: Readers {
                input: input.1,
                output: output.1,
                reduction: reduction.1,
            },
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        LimiterProcessor::new(Controls::attach(params), self.meters.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let readers = self.readers.clone();
        let editor = NativeEditor::new(800, 440, move |link| Window::new(link, readers.clone()));
        let editor = editor.background(window::BACKGROUND);
        Some(Box::new(
            editor.resizable((760, 400), (1500, 900)).phone((320, 300)),
        ))
    }

    fn presets(&self) -> Option<PresetManager> {
        all_presets()
    }
}

syrup::export_plugin!(LimiterGate);

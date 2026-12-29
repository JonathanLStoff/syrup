//! A phaser with a choice of stages and sweeps. The window computes the frequency response from
//! the same settings as the sound, so the notches on the screen are the ones you hear.

mod engine;
mod window;

use syrup::audio_basics::ChannelSet;
use syrup::audio_processors::NativeEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, Param, ParamChoice, ParamSpec,
    ParamStore, Params, Plugin, PluginDescriptor, PresetManager,
};

pub use engine::PhaserProcessor;
use engine::Places;
use window::Window;

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.phaser";
const NAME: &str = "SYRUP Phaser";
const VENDOR: &str = "SYRUP";

/// The factory presets and those of the user.
fn all_presets() -> Option<PresetManager> {
    let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
    Some(presets.factory(presets::FILES))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Stages {
    #[name = "4"]
    Four,
    #[name = "6"]
    Six,
    #[name = "8"]
    Eight,
    #[name = "12"]
    Twelve,
}

impl Stages {
    fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
            Self::Twelve => 12,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Shape {
    Sine,
    Triangle,
    #[name = "Sample & Hold"]
    SampleAndHold,
}

#[derive(Clone, Params)]
pub struct Controls {
    #[param(id = "stages", default = Stages::Six)]
    stages: Param<Stages>,
    #[param(id = "shape", default = Shape::Sine)]
    shape: Param<Shape>,
    #[param(id = "rate", range = 0.02..=10.0, default = 0.4, centre = 0.7, unit = "Hz", decimals = 2)]
    rate: Param<f64>,
    #[param(id = "centre", name = "Center", range = 80.0..=8000.0, default = 900.0, centre = 800.0, unit = "Hz", decimals = 0)]
    centre: Param<f64>,
    #[param(id = "range", range = 0.0..=4.0, default = 1.5, unit = "oct", decimals = 2)]
    range: Param<f64>,
    #[param(id = "stereo", range = 0.0..=180.0, default = 90.0, unit = "°", decimals = 0)]
    stereo: Param<f64>,
    #[param(id = "feedback", range = -95.0..=95.0, default = 40.0, unit = "%", decimals = 0)]
    feedback: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 50.0, unit = "%", decimals = 0)]
    mix: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

pub struct PhaserPlugin {
    places: Places,
}

impl Plugin for PhaserPlugin {
    type Processor = PhaserProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyPh"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyPh", b"SyP1")
            .other_layouts(&[AaxLayoutIds::new(b"SyP2")])
            .category(AaxCategory::Modulation),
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
            places: Places::default(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        PhaserProcessor::new(Controls::attach(params), self.places.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let places = self.places.clone();
        let editor = NativeEditor::new(720, 420, move |link| Window::new(link, places.clone()));
        let editor = editor.background(window::BACKGROUND);
        Some(Box::new(
            editor.resizable((640, 360), (1400, 900)).phone((320, 300)),
        ))
    }

    fn presets(&self) -> Option<PresetManager> {
        all_presets()
    }
}

syrup::export_plugin!(PhaserPlugin);

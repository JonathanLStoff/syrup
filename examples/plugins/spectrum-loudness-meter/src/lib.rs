//! A spectrum analyzer and loudness meter with basic stereo tools.
//!
//! The loudness is measured on the audio thread, so it keeps counting while the window is closed.
//! The sound passes through unchanged, bit for bit, as long as no tool is in use.

mod engine;
mod window;

use syrup::audio_basics::ChannelSet;
use syrup::audio_processors::NativeEditor;
use syrup::processors::{
    AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, Param, ParamChoice, ParamSpec, ParamStore,
    Params, Plugin, PluginDescriptor, PluginKind,
};

pub use engine::{LoudnessProcessor, Reading, Readings};
use window::Window;

const ID: &str = "com.syrup.example.spectrum_loudness_meter";
const NAME: &str = "SYRUP Loudness Meter";
const VENDOR: &str = "SYRUP";

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Listen {
    Stereo,
    #[name = "Mono (mid)"]
    Mono,
    Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Target {
    #[name = "-14 LUFS"]
    Streaming,
    #[name = "-16 LUFS"]
    Podcast,
    #[name = "-23 LUFS"]
    Broadcast,
}

impl Target {
    fn loudness(self) -> f64 {
        match self {
            Self::Streaming => -14.0,
            Self::Podcast => -16.0,
            Self::Broadcast => -23.0,
        }
    }
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "gain", range = -24.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    gain: Param<f64>,
    #[param(id = "listen", default = Listen::Stereo)]
    listen: Param<Listen>,
    #[param(id = "swap", name = "Swap", default = false)]
    swap: Param<bool>,
    #[param(id = "invert_left", name = "Invert L", default = false)]
    invert_left: Param<bool>,
    #[param(id = "invert_right", name = "Invert R", default = false)]
    invert_right: Param<bool>,
    #[param(id = "target", default = Target::Streaming)]
    target: Param<Target>,
    #[param(id = "hold", default = false)]
    hold: Param<bool>,
    #[param(id = "reset_on_start", name = "Reset on start", default = true)]
    reset_on_start: Param<bool>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

pub struct LoudnessPlugin {
    readings: Readings,
}

impl LoudnessPlugin {
    /// What the meters show.
    pub fn readings(&self) -> &Readings {
        &self.readings
    }
}

impl Plugin for LoudnessPlugin {
    type Processor = LoudnessProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyLM"));
    const AAX: Option<AaxIds> =
        Some(AaxIds::new(b"Syrp", b"SyLM", b"SyM1").other_layouts(&[AaxLayoutIds::new(b"SyM2")]));

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            kind: PluginKind::Analyzer,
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
            readings: Readings::default(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        LoudnessProcessor::new(Controls::attach(params), self.readings.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let readings = self.readings.clone();
        let editor = NativeEditor::new(980, 540, move |link| Window::new(link, readings.clone()));
        let editor = editor.background(window::BACKGROUND);
        Some(Box::new(
            editor.resizable((960, 480), (2000, 1300)).phone((320, 300)),
        ))
    }
}

syrup::export_plugin!(LoudnessPlugin);

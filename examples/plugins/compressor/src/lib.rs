//! A stereo compressor.
//!
//! The clean style measures the input and reacts exactly as the controls say. The optical style
//! measures its own output, has a softer knee, and lets go in two stages.

mod engine;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;

use syrup::audio_basics::ChannelSet;
use syrup::dsp::analysis::{PeakReader, peak_meter};
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, Param, ParamChoice, ParamSpec,
    ParamStore, Params, Plugin, PluginDescriptor, PresetManager,
};

pub use engine::CompressorProcessor;
use engine::{Activity, Meters};

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.compressor";
const NAME: &str = "SYRUP Compressor";
const VENDOR: &str = "SYRUP";

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Style {
    Clean,
    Optical,
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "style", default = Style::Clean)]
    style: Param<Style>,
    #[param(id = "threshold", range = -60.0..=0.0, default = -18.0, unit = "dB", decimals = 1)]
    threshold: Param<f64>,
    #[param(id = "ratio", range = 1.0..=20.0, default = 4.0, centre = 4.0, unit = ": 1", decimals = 1)]
    ratio: Param<f64>,
    #[param(id = "knee", range = 0.0..=24.0, default = 6.0, unit = "dB", decimals = 1)]
    knee: Param<f64>,
    #[param(id = "attack", range = 0.1..=100.0, default = 10.0, centre = 10.0, unit = "ms", decimals = 1)]
    attack: Param<f64>,
    #[param(id = "release", range = 10.0..=1000.0, default = 120.0, centre = 120.0, unit = "ms", decimals = 0)]
    release: Param<f64>,
    #[param(id = "makeup", range = -12.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    makeup: Param<f64>,
    #[param(id = "auto_makeup", name = "Auto makeup", default = false)]
    auto_makeup: Param<bool>,
    #[param(id = "mix", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    mix: Param<f64>,
    #[param(id = "key_low_cut", name = "Key low cut", group = "Sidechain", range = 20.0..=500.0, default = 20.0, centre = 100.0, unit = "Hz", decimals = 0)]
    key_low_cut: Param<f64>,
    #[param(
        id = "external_key",
        name = "External key",
        group = "Sidechain",
        default = false
    )]
    external_key: Param<bool>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

pub struct Compressor {
    meters: Meters,
    input: PeakReader,
    output: PeakReader,
}

impl Plugin for Compressor {
    type Processor = CompressorProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyCo"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyCo", b"SyC1")
            .other_layouts(&[AaxLayoutIds::new(b"SyC2")])
            .category(AaxCategory::Dynamics),
    );

    fn descriptor() -> PluginDescriptor {
        let layout = |channels| BusLayout {
            sidechain: channels,
            ..BusLayout::effect(channels)
        };
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            layout: layout(ChannelSet::Stereo),
            other_layouts: vec![layout(ChannelSet::Mono)],
            gain_reduction: true,
            control_interval: NonZeroUsize::new(32),
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        let (input, input_reader) = peak_meter(2);
        let (output, output_reader) = peak_meter(2);
        Self {
            meters: Meters {
                input,
                output,
                activity: Activity::default(),
            },
            input: input_reader,
            output: output_reader,
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        CompressorProcessor::new(Controls::attach(params), self.meters.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let (mut input, mut output) = (self.input.clone(), self.output.clone());
        let activity = self.meters.activity.clone();
        let reduction = activity.clone();
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(760, 400)
            .resizable((560, 360), (1400, 900))
            .phone((300, 240))
            .telemetry("input", move |levels| input.read(levels))
            .telemetry("output", move |levels| output.read(levels))
            .telemetry("activity", move |values| values.extend(activity.read()))
            .telemetry("reduction", move |values| values.push(-reduction.read()[1]));
        let editor = match self.presets() {
            Some(presets) => editor.presets(Rc::new(RefCell::new(presets))),
            None => editor,
        };
        Some(Box::new(editor))
    }

    fn presets(&self) -> Option<PresetManager> {
        let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
        Some(presets.factory(presets::FILES))
    }
}

syrup::export_plugin!(Compressor);

//! A vocoder: the voice at the input shapes a synth, so the synth seems to talk.
//!
//! Two equal sets of filters split the voice and the synth into bands. The level of each voice
//! band sets the level of the same synth band. The synth plays the notes of the keys or those that
//! the voice sings, and adds harmonies that stay in the scale.

mod bank;
mod controls;
mod effects;
mod engine;
mod harmony;
mod voice;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;

use syrup::audio_basics::ChannelSet;
use syrup::dsp::analysis::{PeakReader, peak_meter};
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, ParamSpec, ParamStore, Params,
    Plugin, PluginDescriptor, PresetManager,
};

pub use controls::{Band, Controls, Count, Harmony, Mode, Play, Row, Rows, Source, Wave};
pub use engine::VocoderProcessor;
use engine::{Activity, Meters, VOICES};
pub use harmony::{Interval, Key, Scale};

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.vocoder";
const NAME: &str = "Sweet Talk";
const VENDOR: &str = "SYRUP";

pub struct Vocoder {
    meters: Meters,
    input: PeakReader,
    output: PeakReader,
}

impl Plugin for Vocoder {
    type Processor = VocoderProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyVo"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyVo", b"SyV1")
            .other_layouts(&[AaxLayoutIds::new(b"SyV2")])
            .category(AaxCategory::Effect),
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
            midi_input: true,
            voices: VOICES,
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
                activity: Activity::new(),
            },
            input: input_reader,
            output: output_reader,
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        VocoderProcessor::new(Controls::attach(params), self.meters.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let (mut input, mut output) = (self.input.clone(), self.output.clone());
        let (bands, notes) = (self.meters.activity.clone(), self.meters.activity.clone());
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(860, 560)
            .resizable((760, 500), (1600, 1050))
            .phone((300, 240))
            .telemetry("input", move |levels| input.read(levels))
            .telemetry("output", move |levels| output.read(levels))
            .telemetry("bands", move |levels| bands.read_bands(levels))
            .telemetry("notes", move |list| notes.read_notes(list));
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

syrup::export_plugin!(Vocoder);

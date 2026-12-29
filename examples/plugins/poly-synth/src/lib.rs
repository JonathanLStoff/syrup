//! A synth that follows every way to shape single notes: MPE, MIDI 2.0 and CLAP modulation.

mod controls;
mod effects;
mod engine;
mod voice;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::Arc;

use syrup::dsp::analysis::TapWriter;
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxIds, Editor, ParamSpec, ParamStore, Params, Plugin, PluginDescriptor, PresetManager,
};

pub use controls::{Controls, Echo, Envelope, Filter, Wave};
pub use engine::PolySynthProcessor;
use engine::{Display, VOICES};

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.poly_synth";
const NAME: &str = "SYRUP Poly Synth";
const VENDOR: &str = "SYRUP";

pub struct PolySynth {
    display: Arc<Display>,
    writer: Option<TapWriter>,
}

impl Plugin for PolySynth {
    type Processor = PolySynthProcessor;

    const AAX: Option<AaxIds> = Some(AaxIds::new(b"Syrp", b"SyPS", b"SyP1"));

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            control_interval: NonZeroUsize::new(32),
            voices: VOICES,
            ..PluginDescriptor::instrument(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        let (display, writer) = Display::new();
        Self {
            display: Arc::new(display),
            writer: Some(writer),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        PolySynthProcessor::new(Controls::attach(params), self.writer.take())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let scope = Arc::clone(&self.display);
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(1000, 640)
            .resizable((960, 600), (1700, 1100))
            .telemetry("scope", move |values| scope.scope(values));
        let editor = match PresetManager::new(VENDOR, NAME, ID) {
            Ok(presets) => editor.presets(Rc::new(RefCell::new(presets.factory(presets::FILES)))),
            Err(_) => editor,
        };
        Some(Box::new(editor))
    }
}

syrup::export_plugin!(PolySynth);

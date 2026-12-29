//! A chorus and a flanger, which are the same delays with other settings.
//!
//! With tempo sync, the sweep follows the song position, so every playback sounds the same.

mod controls;
mod engine;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::Arc;

use syrup::audio_basics::ChannelSet;
use syrup::dsp::analysis::TapWriter;
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, ParamSpec, ParamStore, Params,
    Plugin, PluginDescriptor, PresetManager,
};

pub use controls::{Controls, Length, Mode, Voices};
pub use engine::ChorusFlangerProcessor;
use engine::Display;

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.chorus_flanger";
const NAME: &str = "SYRUP Chorus Flanger";
const VENDOR: &str = "SYRUP";

pub struct ChorusFlanger {
    display: Arc<Display>,
    writers: Option<[TapWriter; 2]>,
}

impl Plugin for ChorusFlanger {
    type Processor = ChorusFlangerProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyCF"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyCF", b"SyF1")
            .other_layouts(&[AaxLayoutIds::new(b"SyF2")])
            .category(AaxCategory::Modulation),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            control_interval: NonZeroUsize::new(32),
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        let (display, writers) = Display::new();
        Self {
            display: Arc::new(display),
            writers: Some(writers),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        let controls = Controls::attach(params);
        ChorusFlangerProcessor::new(controls, Arc::clone(&self.display), self.writers.take())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let [phase, left, right] = [(); 3].map(|()| Arc::clone(&self.display));
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(780, 440)
            .resizable((680, 400), (1400, 900))
            .phone((300, 240))
            .telemetry("phase", move |values| values.push(phase.phase()))
            .telemetry("left", move |values| left.scope(0, values))
            .telemetry("right", move |values| right.scope(1, values));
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

syrup::export_plugin!(ChorusFlanger);

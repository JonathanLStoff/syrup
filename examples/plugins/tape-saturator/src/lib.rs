//! A saturator with three curves.
//!
//! The curve runs at a higher sample rate, so the overtones it adds do not fold back into the
//! audible range. The oversampling parameter shows how a setting changes the latency.

mod controls;
mod engine;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;

use syrup::audio_basics::ChannelSet;
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, ParamSpec, ParamStore, Params,
    Plugin, PluginDescriptor, PresetManager,
};

pub use controls::{Controls, Curve, Quality};
use engine::Needles;
pub use engine::SaturatorProcessor;

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.tape_saturator";
const NAME: &str = "SYRUP Tape Saturator";
const VENDOR: &str = "SYRUP";

pub struct TapeSaturator {
    needles: Needles,
}

impl Plugin for TapeSaturator {
    type Processor = SaturatorProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyTS"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyTS", b"SyT1")
            .other_layouts(&[AaxLayoutIds::new(b"SyT2")])
            .category(AaxCategory::Harmonic),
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
        Self {
            needles: Needles::default(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        SaturatorProcessor::new(Controls::attach(params), self.needles.clone())
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let (vu, input) = (self.needles.clone(), self.needles.clone());
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(700, 360)
            .resizable((560, 320), (1300, 800))
            .phone((300, 240))
            .telemetry("vu", move |values| values.extend(vu.vu()))
            .telemetry("peak", move |values| values.push(input.take_peak()));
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

syrup::export_plugin!(TapeSaturator);

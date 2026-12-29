//! A resonant filter in two designs, moved by an LFO, the level of the input and MIDI notes.
//!
//! At full resonance both designs whistle on their own, and saturation keeps the sound bounded.

mod controls;
mod engine;

use std::num::NonZeroUsize;

use syrup::audio_basics::ChannelSet;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, ParamSpec, ParamStore, Params, Plugin,
    PluginDescriptor,
};

pub use controls::{Controls, Length, Mode, Model, Quality, Shape};
pub use engine::FilterProcessor;

const ID: &str = "com.syrup.example.multimode_filter";
const NAME: &str = "SYRUP Multimode Filter";
const VENDOR: &str = "SYRUP";

pub struct MultimodeFilter;

impl Plugin for MultimodeFilter {
    type Processor = FilterProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyMF"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyMF", b"SyI1")
            .other_layouts(&[AaxLayoutIds::new(b"SyI2")])
            .category(AaxCategory::Equalizer),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            midi_input: true,
            control_interval: NonZeroUsize::new(32),
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
        Self
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        FilterProcessor::new(Controls::attach(params))
    }
}

syrup::export_plugin!(MultimodeFilter);

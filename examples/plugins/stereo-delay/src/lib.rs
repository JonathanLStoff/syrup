//! A delay with two lines, for stereo echoes or echoes that jump from side to side.
//!
//! The echoes pass through filters and tape saturation on every trip, so they wear down as on tape
//! and stay bounded with a feedback above 100%.

mod controls;
mod engine;

use std::num::NonZeroUsize;

use syrup::audio_basics::ChannelSet;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, ParamSpec, ParamStore, Params, Plugin,
    PluginDescriptor,
};

pub use controls::{Change, Controls, Division, Feel, Routing};
pub use engine::DelayProcessor;

const ID: &str = "com.syrup.example.stereo_delay";
const NAME: &str = "SYRUP Stereo Delay";
const VENDOR: &str = "SYRUP";

pub struct StereoDelay;

impl Plugin for StereoDelay {
    type Processor = DelayProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SySD"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SySD", b"SyD1")
            .other_layouts(&[AaxLayoutIds::new(b"SyD2")])
            .category(AaxCategory::Delay),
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
        Self
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        DelayProcessor::new(Controls::attach(params))
    }
}

syrup::export_plugin!(StereoDelay);

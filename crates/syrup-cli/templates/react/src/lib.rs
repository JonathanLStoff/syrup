use syrup::dsp::analysis::{PeakReader, PeakWriter, peak_meter};
use syrup::dsp::math::decibels_to_gain;
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AudioProcessor, Editor, ParamHandle, ParamSpec, ParamStore, Plugin, PluginDescriptor,
    PluginError, ProcessBlock, ProcessSetup,
};

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

pub struct {{type}} {
    meter: PeakWriter,
    levels: PeakReader,
}

impl Plugin for {{type}} {
    type Processor = {{type}}Processor;

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor::effect("{{id}}", "{{name}}", "{{vendor}}")
            .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        vec![
            ParamSpec::float("gain", "Gain", -60.0..=12.0, 0.0).unit("dB"),
            ParamSpec::bypass("bypass"),
        ]
    }

    fn new(_params: &ParamStore) -> Self {
        let (meter, levels) = peak_meter(2);
        Self { meter, levels }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        {{type}}Processor {
            gain: params.handle("gain"),
            bypass: params.handle("bypass"),
            meter: self.meter.clone(),
        }
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let mut output = self.levels.clone();
        let editor = WebEditor::new("{{vendor}}", "{{name}}", ui::FILES)
            .size(420, 260)
            .dev_server("http://localhost:5173")
            .telemetry("output", move |levels| output.read(levels));
        Some(Box::new(editor))
    }
}

pub struct {{type}}Processor {
    gain: ParamHandle,
    bypass: ParamHandle,
    meter: PeakWriter,
}

impl AudioProcessor for {{type}}Processor {
    fn prepare(&mut self, _setup: &ProcessSetup) -> Result<(), PluginError> {
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        if !self.bypass.is_on() {
            block.audio.apply_gain(decibels_to_gain(self.gain.get()) as f32);
        }
        for channel in 0..block.audio.channel_count() {
            self.meter.push(channel, block.audio.channel(channel));
        }
    }

    fn reset(&mut self) {}
}

syrup::export_plugin!({{type}});

{{window}}
use syrup::dsp::analysis::{PeakReader, PeakWriter, peak_meter};
{{/window}}
use syrup::dsp::math::decibels_to_gain;
{{window}}
use syrup::gui_extra::WebEditor;
{{/window}}
use syrup::processors::{
    AuIds, AudioProcessor, {{editor}}Param, ParamSpec, ParamStore, Params, Plugin, PluginDescriptor,
    PluginError, ProcessBlock, ProcessSetup, SmoothedParam,
};
{{window}}

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}
{{/window}}

/// What the user and the automation of a DAW can change.
#[derive(Params)]
pub struct Controls {
    #[param(id = "gain", range = -60.0..=12.0, default = 0.0, unit = "dB")]
    gain: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    bypass: Param<bool>,
}

/// The sound. This runs on the audio thread.
pub struct {{type}}Processor {
    controls: Controls,
    gain: SmoothedParam,
    gains: Vec<f64>,
{{window}}
    meter: PeakWriter,
{{/window}}
}

impl AudioProcessor for {{type}}Processor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.gain.prepare(setup.sample_rate);
        self.gains = vec![0.0; setup.max_frames];
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let gains = &mut self.gains[..block.audio.frames()];
        self.gain.fill(gains);
        for channel in 0..block.audio.channel_count() {
            let samples = block.audio.channel_mut(channel);
            if !self.controls.bypass.get() {
                for (sample, gain) in samples.iter_mut().zip(&*gains) {
                    *sample *= decibels_to_gain(*gain) as f32;
                }
            }
{{window}}
            self.meter.push(channel, samples);
{{/window}}
        }
    }

    fn reset(&mut self) {
        self.gain.reset();
    }
}

/// What the DAW sees.
{{window}}
pub struct {{type}} {
    meter: PeakWriter,
    levels: PeakReader,
}
{{/window}}
{{plain}}
pub struct {{type}};
{{/plain}}

impl Plugin for {{type}} {
    type Processor = {{type}}Processor;

    /// Never change these after a release: projects find the plugin by them.
    const AU: Option<AuIds> = Some(AuIds::new(b"{{au-vendor}}", b"{{au-plugin}}"));

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor::effect("{{id}}", "{{name}}", "{{vendor}}")
            .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(_params: &ParamStore) -> Self {
{{window}}
        let (meter, levels) = peak_meter(2);
        Self { meter, levels }
{{/window}}
{{plain}}
        Self
{{/plain}}
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        let controls = Controls::attach(params);
        {{type}}Processor {
            gain: controls.gain.smoothed(5.0),
            gains: Vec::new(),
{{window}}
            meter: self.meter.clone(),
{{/window}}
            controls,
        }
    }
{{window}}

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let mut output = self.levels.clone();
        let editor = WebEditor::new("{{vendor}}", "{{name}}", ui::FILES)
            .size(420, 260)
            .phone((300, 200))
            .dev_server("http://localhost:5173")
            .telemetry("output", move |levels| output.read(levels));
        Some(Box::new(editor))
    }
{{/window}}
}

syrup::export_plugin!({{type}});

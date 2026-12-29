use syrup::audio_basics::ChannelsMut;
{{window}}
use syrup::dsp::analysis::{PeakReader, PeakWriter, peak_meter};
{{/window}}
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::synth::{Note, Synth, Voice};
use syrup::dsp::{Adsr, AdsrSettings, DspError, Oscillator, SmoothedValue, Waveform};
{{window}}
use syrup::gui_extra::WebEditor;
{{/window}}
use syrup::processors::{
    AuIds, AudioProcessor, {{editor}}Param, ParamChoice, ParamSpec, ParamStore, Params, Plugin,
    PluginDescriptor, PluginError, ProcessBlock, ProcessSetup, SmoothedParam, Tail,
};
{{window}}

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}
{{/window}}

/// How many notes can sound at once.
const VOICES: usize = 16;

#[derive(Clone, Copy, PartialEq, ParamChoice)]
enum Shape {
    Saw,
    Square,
    Triangle,
    Sine,
}

impl From<Shape> for Waveform {
    fn from(shape: Shape) -> Self {
        match shape {
            Shape::Saw => Self::Saw,
            Shape::Square => Self::Square,
            Shape::Triangle => Self::Triangle,
            Shape::Sine => Self::Sine,
        }
    }
}

/// What the user and the automation of a DAW can change.
#[derive(Params)]
pub struct Controls {
    #[param(id = "shape", default = Shape::Saw)]
    shape: Param<Shape>,
    #[param(id = "attack", range = 0.001..=5.0, default = 0.005, centre = 0.2, unit = "s", decimals = 3)]
    attack: Param<f64>,
    #[param(id = "decay", range = 0.005..=8.0, default = 0.4, centre = 0.5, unit = "s", decimals = 3)]
    decay: Param<f64>,
    #[param(id = "sustain", range = 0.0..=100.0, default = 70.0, unit = "%", decimals = 0)]
    sustain: Param<f64>,
    #[param(id = "release", range = 0.005..=8.0, default = 0.3, centre = 0.5, unit = "s", decimals = 3)]
    release: Param<f64>,
    #[param(id = "volume", range = -60.0..=0.0, default = -12.0, unit = "dB")]
    volume: Param<f64>,
}

impl Controls {
    fn envelope(&self) -> AdsrSettings {
        AdsrSettings {
            attack: self.attack.get(),
            decay: self.decay.get(),
            sustain: self.sustain.get() / 100.0,
            release: self.release.get(),
        }
    }
}

/// The sound of one note.
struct Tone {
    oscillator: Oscillator,
    envelope: Adsr,
    gain: SmoothedValue,
}

impl Tone {
    fn new(sample_rate: f64) -> Result<Self, DspError> {
        Ok(Self {
            oscillator: Oscillator::new(Waveform::Saw, sample_rate)?,
            envelope: Adsr::new(sample_rate, AdsrSettings::default()),
            gain: SmoothedValue::new(0.0),
        })
    }
}

impl Voice for Tone {
    fn prepare(&mut self, sample_rate: f64, _max_frames: usize) {
        self.gain.prepare(sample_rate, 0.005);
    }

    fn start(&mut self, note: &Note) {
        let is_silent = !self.is_active();
        self.change(note);
        if is_silent {
            self.oscillator.set_phase(0.0);
            self.gain.finish();
        }
        self.envelope.note_on();
    }

    /// Pitch bend, pressure and the like move while the note sounds.
    fn change(&mut self, note: &Note) {
        self.oscillator.set_frequency(note.frequency());
        let gain = note.velocity * note.gain * note.expression;
        self.gain.set_target(f64::from(gain));
    }

    fn release(&mut self) {
        self.envelope.note_off();
    }

    fn reset(&mut self) {
        self.envelope.reset();
    }

    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>) {
        for frame in 0..audio.frames() {
            let sound = self.oscillator.tick() * self.envelope.tick() * self.gain.tick();
            for channel in 0..audio.channel_count() {
                audio.channel_mut(channel)[frame] += sound as f32;
            }
        }
    }

    fn is_active(&self) -> bool {
        self.envelope.is_active()
    }

    fn level(&self) -> f32 {
        (self.envelope.level() * self.gain.value()) as f32
    }
}

/// Turns notes into sound. This runs on the audio thread.
pub struct {{type}}Processor {
    controls: Controls,
    synth: Synth<Tone>,
    volume: SmoothedParam,
    volumes: Vec<f64>,
    sample_rate: f64,
{{window}}
    meter: PeakWriter,
{{/window}}
}

impl AudioProcessor for {{type}}Processor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        let tones: Result<Vec<_>, _> = (0..VOICES).map(|_| Tone::new(setup.sample_rate)).collect();
        self.synth = Synth::new(tones?);
        self.synth.prepare(setup.sample_rate, setup.max_frames);
        self.volume.prepare(setup.sample_rate);
        self.volumes = vec![0.0; setup.max_frames];
        self.sample_rate = setup.sample_rate;
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let shape = self.controls.shape.get().into();
        let envelope = self.controls.envelope();
        for tone in self.synth.voices_mut() {
            tone.oscillator.set_waveform(shape);
            tone.envelope.set(envelope);
        }
        block.audio.clear();
        self.synth.process(block.audio, block.midi_in);

        let volumes = &mut self.volumes[..block.audio.frames()];
        self.volume.fill(volumes);
        for channel in 0..block.audio.channel_count() {
            let samples = block.audio.channel_mut(channel);
            for (sample, volume) in samples.iter_mut().zip(&*volumes) {
                *sample *= decibels_to_gain(*volume) as f32;
            }
{{window}}
            self.meter.push(channel, samples);
{{/window}}
        }
    }

    fn reset(&mut self) {
        self.synth.reset();
        self.volume.reset();
    }

    fn tail(&self) -> Tail {
        Tail::Frames((self.controls.release.get() * self.sample_rate) as u32)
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
        PluginDescriptor::instrument("{{id}}", "{{name}}", "{{vendor}}")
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
            synth: Synth::new([]),
            volume: controls.volume.smoothed(5.0),
            volumes: Vec::new(),
            sample_rate: 48_000.0,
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
            .size(640, 360)
            .phone((320, 300))
            .dev_server("http://localhost:5173")
            .telemetry("output", move |levels| output.read(levels));
        Some(Box::new(editor))
    }
{{/window}}
}

syrup::export_plugin!({{type}});

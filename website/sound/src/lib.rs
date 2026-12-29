//! A small synth into the tape saturator from `examples/plugins/tape-saturator`, behind plain
//! functions that an AudioWorklet can call.

#[path = "../../../examples/plugins/tape-saturator/src/controls.rs"]
mod controls;
#[path = "../../../examples/plugins/tape-saturator/src/engine.rs"]
#[allow(dead_code)]
mod engine;

use std::cell::RefCell;

use controls::{Controls, Curve, Quality};
use engine::{Needles, SaturatorProcessor};
use syrup::audio_basics::{AudioBuffer, ChannelSet, Channels, ChannelsMut, midi::EventBuffer};
use syrup::dsp::{Adsr, AdsrSettings, LadderFilter, Oscillator, ProcessSpec, Processor, Waveform};
use syrup::processors::{
    AudioProcessor, BusLayout, ParamStore, Params, PluginError, ProcessBlock, ProcessSetup,
    Transport,
};

const FRAMES: usize = 128;
const VOICES: usize = 8;
const SETTINGS: [&str; 5] = ["curve", "drive", "bias", "tone", "mix"];

struct Voice {
    note: u32,
    oscillators: [Oscillator; 2],
    envelope: Adsr,
    velocity: f64,
}

struct Demo {
    voices: Vec<Voice>,
    next: usize,
    filter: LadderFilter,
    params: ParamStore,
    saturator: SaturatorProcessor,
    audio: AudioBuffer<f32>,
    events: [EventBuffer; 3],
    clean: [f32; FRAMES],
}

impl Demo {
    fn new(sample_rate: f64) -> Result<Self, PluginError> {
        let envelope = AdsrSettings {
            attack: 0.006,
            decay: 0.5,
            sustain: 0.35,
            release: 0.35,
        };
        let voice = |_| {
            Ok(Voice {
                note: 0,
                oscillators: [
                    Oscillator::new(Waveform::Saw, sample_rate)?,
                    Oscillator::new(Waveform::Triangle, sample_rate)?,
                ],
                envelope: Adsr::new(sample_rate, envelope),
                velocity: 0.0,
            })
        };
        let mut filter = LadderFilter::new(1_500.0, 0.15, 1.0)?;
        Processor::<f64>::prepare(&mut filter, ProcessSpec::new(sample_rate, FRAMES, 1)?)?;
        let params = ParamStore::new(Controls::specs())?;
        let mut saturator = SaturatorProcessor::new(Controls::attach(&params), Needles::default());
        saturator.prepare(&ProcessSetup {
            sample_rate,
            max_frames: FRAMES,
            layout: BusLayout::effect(ChannelSet::Mono),
        })?;
        Ok(Self {
            voices: (0..VOICES).map(voice).collect::<Result<_, PluginError>>()?,
            next: 0,
            filter,
            params,
            saturator,
            audio: AudioBuffer::new(1, FRAMES),
            events: std::array::from_fn(|_| EventBuffer::with_capacity(0)),
            clean: [0.0; FRAMES],
        })
    }

    fn play(&mut self, note: u32, velocity: f64) {
        if velocity <= 0.0 {
            for voice in self.voices.iter_mut().filter(|voice| voice.note == note) {
                voice.envelope.note_off();
            }
            return;
        }
        let voice = &mut self.voices[self.next];
        self.next = (self.next + 1) % VOICES;
        let frequency = 440.0 * ((f64::from(note) - 69.0) / 12.0).exp2();
        voice.note = note;
        voice.velocity = velocity;
        voice.oscillators[0].set_frequency(frequency);
        voice.oscillators[1].set_frequency(frequency * 1.003);
        voice.envelope.note_on();
    }

    fn process(&mut self) {
        for frame in 0..FRAMES {
            let mut sum = 0.0;
            for voice in self
                .voices
                .iter_mut()
                .filter(|voice| voice.envelope.is_active())
            {
                let [saw, triangle] = &mut voice.oscillators;
                let tone = 0.45 * saw.tick() + 0.55 * triangle.tick();
                sum += tone * voice.envelope.tick() * voice.velocity;
            }
            self.clean[frame] = self.filter.tick(0, 0.22 * sum) as f32;
        }
        self.audio.channel_mut(0).copy_from_slice(&self.clean);
        let [midi_in, midi_out, ended_notes] = &mut self.events;
        self.saturator.process(&mut ProcessBlock {
            audio: &mut self.audio,
            sidechain: None,
            midi_in,
            modulations: &[],
            midi_out,
            ended_notes,
            transport: Transport::default(),
            workers: None,
        });
    }
}

thread_local! {
    static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
}

fn with<R>(missing: R, use_demo: impl FnOnce(&mut Demo) -> R) -> R {
    DEMO.with_borrow_mut(|demo| demo.as_mut().map_or(missing, use_demo))
}

/// Returns 1 when the demo is ready to play.
#[unsafe(no_mangle)]
pub extern "C" fn start(sample_rate: f64) -> u32 {
    DEMO.with_borrow_mut(|demo| {
        *demo = Demo::new(sample_rate).ok();
        u32::from(demo.is_some())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn set(curve: f64, drive: f64, bias: f64, tone: f64, mix: f64) {
    with((), |demo| {
        for (id, value) in SETTINGS.into_iter().zip([curve, drive, bias, tone, mix]) {
            if let Some(index) = demo.params.index_of(id) {
                demo.params.set(index, value);
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn note(note: u32, velocity: f64) {
    with((), |demo| {
        demo.play(note.min(127), velocity.clamp(0.0, 1.0))
    });
}

/// Makes the next 128 samples and returns where they are.
#[unsafe(no_mangle)]
pub extern "C" fn process() -> *const f32 {
    with(std::ptr::null(), |demo| {
        demo.process();
        demo.audio.channel(0).as_ptr()
    })
}

/// The same 128 samples before the saturator.
#[unsafe(no_mangle)]
pub extern "C" fn clean() -> *const f32 {
    with(std::ptr::null(), |demo| demo.clean.as_ptr())
}

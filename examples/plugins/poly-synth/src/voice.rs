use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use syrup::audio_basics::ChannelsMut;
use syrup::dsp::synth::{Note, Voice};
use syrup::dsp::{
    Adsr, AdsrSettings, FilterMode, Oscillator, ProcessSpec, Processor, StateVariableFilter,
    Waveform,
};
use syrup::processors::ParamHandle;

use crate::Controls;

/// How often the pitch and the filter follow their sources, in samples.
const STEP: usize = 8;
/// How fast the filter follows a new cutoff, in seconds.
const GLIDE: f64 = 0.004;

/// What every voice needs to know in one block.
#[derive(Clone, Copy)]
pub(crate) struct Settings {
    waves: [Waveform; 2],
    /// Of the second oscillator, in semitones.
    interval: f64,
    /// The levels of both oscillators, the sub oscillator and the noise.
    levels: [f64; 4],
    filter: FilterMode,
    q: f64,
    tracking: f64,
    envelope: f64,
    touch: f64,
    amp: AdsrSettings,
    modulation: AdsrSettings,
    /// Of both LFOs: the place in the cycle, the cycles in one sample and the depth.
    lfos: [(f64, f64, f64); 2],
}

impl Settings {
    pub(crate) fn new(controls: &Controls, lfos: [(f64, f64); 2]) -> Self {
        let [vibrato, wah] = lfos;
        let balance = controls.balance.get() / 100.0;
        Self {
            waves: [controls.wave_1.get().into(), controls.wave_2.get().into()],
            interval: f64::from(controls.interval.get()) + controls.detune.get() / 100.0,
            levels: [
                1.0 - balance,
                balance,
                controls.sub.get() / 100.0,
                controls.noise.get() / 100.0,
            ],
            filter: controls.filter.get().into(),
            q: FRAC_1_SQRT_2 * (controls.resonance.get() / 100.0 * 5.0).exp2(),
            tracking: controls.tracking.get() / 100.0,
            envelope: controls.filter_envelope.get(),
            touch: controls.touch.get(),
            amp: controls.amp.settings(),
            modulation: controls.modulation.settings(),
            lfos: [
                (vibrato.0, vibrato.1, controls.vibrato.get() / 100.0),
                (wah.0, wah.1, controls.wah.get()),
            ],
        }
    }
}

/// The parts that need a sample rate.
struct Parts {
    amp: Adsr,
    modulation: Adsr,
    oscillators: [Oscillator; 2],
    sub: Oscillator,
    filter: StateVariableFilter,
}

pub(crate) struct SynthVoice {
    pitch: ParamHandle,
    cutoff: ParamHandle,
    settings: Settings,
    parts: Option<Parts>,
    sample_rate: f64,
    note: Note,
    /// The offsets of the host for this note, for the pitch and the cutoff.
    offsets: [f64; 2],
    /// The cutoff as it is now, in octaves above 1 Hz.
    place: f64,
    gains: [f32; 2],
    level: f64,
    /// Where the filter envelope is.
    envelope: f64,
    noise: u32,
    sound: Vec<f32>,
}

impl SynthVoice {
    pub(crate) fn new(controls: &Controls, index: u32) -> Self {
        Self {
            pitch: controls.pitch.handle().clone(),
            cutoff: controls.cutoff.handle().clone(),
            settings: Settings::new(controls, [(0.0, 0.0); 2]),
            parts: None,
            sample_rate: 48_000.0,
            note: Note::default(),
            offsets: [0.0; 2],
            place: 10.0,
            gains: [0.0; 2],
            level: 0.0,
            envelope: 0.0,
            noise: 0x9e37_79b9 ^ (index.wrapping_mul(0x6c07_8965) | 1),
            sound: Vec::new(),
        }
    }

    pub(crate) fn set(&mut self, settings: Settings) {
        self.settings = settings;
        if let Some(parts) = &mut self.parts {
            parts.amp.set(settings.amp);
            parts.modulation.set(settings.modulation);
            for (oscillator, wave) in parts.oscillators.iter_mut().zip(settings.waves) {
                oscillator.set_waveform(wave);
            }
        }
    }

    /// Where the filter should go, in octaves above 1 Hz.
    fn target(&self, envelope: f64, wah: f64) -> f64 {
        let settings = &self.settings;
        let key = (f64::from(self.note.number) - 60.0 + self.note.bend) / 12.0;
        // The middle of the slide leaves the sound as it is.
        let touch = f64::from(self.note.pressure) + f64::from(self.note.timbre) * 2.0 - 1.0;
        self.cutoff.get_with(self.offsets[1]).log2()
            + key * settings.tracking
            + envelope * settings.envelope * f64::from(self.note.velocity * 0.5 + 0.5)
            + touch * settings.touch
            + wah
    }

    /// The gain of both channels.
    fn target_gains(&self) -> [f32; 2] {
        let note = &self.note;
        let level = note.velocity * (0.4 + 0.6 * note.velocity) * note.gain * note.expression;
        let (right, left) = (f64::from(note.pan) * FRAC_PI_2).sin_cos();
        [left, right].map(|side| side as f32 * level * std::f32::consts::SQRT_2)
    }
}

fn build(sample_rate: f64) -> Option<Parts> {
    let oscillator = |wave| Oscillator::new(wave, sample_rate);
    let mut filter = StateVariableFilter::new(FilterMode::LowPass, 1000.0, FRAC_1_SQRT_2).ok()?;
    let spec = ProcessSpec::new(sample_rate, 1, 1).ok()?;
    Processor::<f64>::prepare(&mut filter, spec).ok()?;
    Some(Parts {
        amp: Adsr::new(sample_rate, AdsrSettings::default()),
        modulation: Adsr::new(sample_rate, AdsrSettings::default()),
        oscillators: [
            oscillator(Waveform::Saw).ok()?,
            oscillator(Waveform::Saw).ok()?,
        ],
        sub: oscillator(Waveform::Sine).ok()?,
        filter,
    })
}

impl Voice for SynthVoice {
    fn prepare(&mut self, sample_rate: f64, max_frames: usize) {
        self.sample_rate = sample_rate;
        self.parts = build(sample_rate);
        self.sound = vec![0.0; max_frames];
        self.level = 0.0;
        self.set(self.settings);
    }

    fn start(&mut self, note: &Note) {
        self.note = *note;
        self.offsets = [0.0; 2];
        let is_new = !self.is_active();
        let [_, (place, _, depth)] = self.settings.lfos;
        let target = self.target(0.0, (TAU * place).sin() * depth);
        let gains = self.target_gains();
        let Some(parts) = &mut self.parts else { return };
        if is_new {
            for oscillator in &mut parts.oscillators {
                oscillator.set_phase(0.0);
            }
            parts.sub.set_phase(0.0);
            Processor::<f64>::reset(&mut parts.filter);
            self.place = target;
            self.gains = gains;
        }
        parts.amp.note_on();
        parts.modulation.note_on();
    }

    fn change(&mut self, note: &Note) {
        self.note = *note;
    }

    fn modulate(&mut self, parameter: usize, amount: f64) {
        for (handle, offset) in [&self.pitch, &self.cutoff]
            .into_iter()
            .zip(&mut self.offsets)
        {
            if handle.index() == parameter {
                *offset = amount;
            }
        }
    }

    fn release(&mut self) {
        if let Some(parts) = &mut self.parts {
            parts.amp.note_off();
            parts.modulation.note_off();
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
        self.envelope = 0.0;
        if let Some(parts) = &mut self.parts {
            parts.amp.reset();
            parts.modulation.reset();
            Processor::<f64>::reset(&mut parts.filter);
        }
    }

    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>) {
        let settings = self.settings;
        let frames = audio.frames().min(self.sound.len());
        let follow = 1.0 - (-(STEP as f64) / (GLIDE * self.sample_rate)).exp();
        let limit = self.sample_rate * 0.45;
        let [mut vibrato, mut wah] = settings.lfos;
        let mut gains = self.gains;
        let target_gains = self.target_gains();
        for start in (0..frames).step_by(STEP) {
            let count = STEP.min(frames - start);
            let swing = |lfo: &mut (f64, f64, f64)| {
                let value = (TAU * lfo.0).sin();
                lfo.0 = (lfo.0 + lfo.1 * count as f64).fract();
                value
            };
            let bend = swing(&mut vibrato) * (vibrato.2 + f64::from(self.note.vibrato));
            let target = self.target(self.envelope, swing(&mut wah) * wah.2);
            self.place += (target - self.place) * follow;
            let semitones = self.pitch.get_with(self.offsets[0]) + bend;
            let frequency = self.note.frequency() * (semitones / 12.0).exp2();
            let Some(parts) = &mut self.parts else { return };
            parts.oscillators[0].set_frequency(frequency);
            parts.oscillators[1].set_frequency(frequency * (settings.interval / 12.0).exp2());
            parts.sub.set_frequency(frequency / 2.0);
            // Both values are always above zero.
            let _ = parts
                .filter
                .set_frequency(self.place.exp2().clamp(16.0, limit));
            let _ = parts.filter.set_q(settings.q);
            for sample in &mut self.sound[start..start + count] {
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let noise = f64::from(self.noise) / f64::from(u32::MAX) * 2.0 - 1.0;
                let sources = [
                    parts.oscillators[0].tick(),
                    parts.oscillators[1].tick(),
                    parts.sub.tick(),
                    noise,
                ];
                let sum: f64 = sources
                    .iter()
                    .zip(settings.levels)
                    .map(|(source, level)| source * level)
                    .sum();
                let heard = parts.filter.tick(0, sum);
                let heard = match settings.filter {
                    FilterMode::HighPass => heard.high,
                    FilterMode::BandPass => heard.band / settings.q,
                    _ => heard.low,
                };
                self.envelope = parts.modulation.tick();
                // The square makes a straight fade sound even.
                self.level = parts.amp.tick().powi(2);
                *sample = (heard * self.level) as f32;
            }
        }
        // A note in the middle of the block splits it, and the next part continues from here.
        self.settings.lfos = [vibrato, wah];
        for (channel, (gain, target)) in gains.iter_mut().zip(target_gains).enumerate() {
            if channel < audio.channel_count() {
                let output = audio.channel_mut(channel);
                let step = (target - *gain) / frames.max(1) as f32;
                for (output, sound) in output.iter_mut().zip(&self.sound) {
                    *gain += step;
                    *output += sound * *gain;
                }
                *gain = target;
            }
        }
        self.gains = gains;
    }

    fn is_active(&self) -> bool {
        self.parts
            .as_ref()
            .is_some_and(|parts| parts.amp.is_active())
    }

    fn level(&self) -> f32 {
        self.level as f32
    }
}

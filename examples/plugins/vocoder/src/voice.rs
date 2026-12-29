use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup::audio_basics::ChannelsMut;
use syrup::dsp::synth::{Note, Voice};
use syrup::dsp::{Adsr, AdsrSettings, Oscillator, Waveform};

use crate::Controls;
use crate::controls::{HARMONIES, Wave};
use crate::harmony::{Interval, Tuning};

/// How much of each oscillator the other side also gets.
const CROSSING: f64 = 0.35;
/// The pitch and the parts move once in this many samples.
const STEP: usize = 16;
/// How long a part takes to come and go, in seconds.
const FADE: f64 = 0.01;
/// A sung pitch always glides a little, as it is measured in steps.
const LEAST_GLIDE: f64 = 0.008;
/// The lead and its harmonies.
const PARTS: usize = HARMONIES + 1;

#[derive(Clone, Copy)]
pub(crate) struct Settings {
    wave: Option<Waveform>,
    width: f64,
    /// In semitones.
    octave: f64,
    detune: f64,
    sub: f64,
    breath: f64,
    vibrato: f64,
    vibrato_rate: f64,
    tuning: Tuning,
    tune: f64,
    glide: f64,
    lead: f64,
    harmonies: [Option<(Interval, [f64; 2])>; HARMONIES],
    envelope: AdsrSettings,
}

impl Settings {
    pub(crate) fn new(controls: &Controls) -> Self {
        let mut harmonies = [None; HARMONIES];
        for (slot, harmony) in harmonies.iter_mut().zip(controls.harmonies.iter()) {
            *slot = harmony.part();
        }
        let is_noise = controls.wave.get() == Wave::Noise;
        Self {
            wave: controls.wave.get().shape(),
            width: controls.width.get() / 100.0,
            octave: f64::from(controls.octave.get()) * 12.0,
            detune: controls.detune.get() / 100.0,
            sub: controls.sub.get() / 100.0,
            breath: if is_noise {
                1.5
            } else {
                (controls.breath.get() / 100.0).powi(2) * 1.5
            },
            vibrato: controls.vibrato.get() / 100.0,
            vibrato_rate: controls.vibrato_rate.get(),
            tuning: Tuning {
                key: controls.key.get(),
                scale: controls.scale.get(),
            },
            tune: controls.tune.get() / 100.0,
            glide: controls.glide.get() / 1000.0,
            lead: controls.lead_gain(),
            harmonies,
            envelope: AdsrSettings {
                attack: controls.attack.get() / 1000.0,
                decay: 0.01,
                sustain: 1.0,
                release: controls.release.get() / 1000.0,
            },
        }
    }
}

/// The pitch where the last note began to glide, shared by all voices.
#[derive(Clone)]
pub(crate) struct LastPitch(Arc<AtomicU32>);

impl LastPitch {
    pub(crate) fn new() -> Self {
        Self(Arc::new(AtomicU32::new(f32::NAN.to_bits())))
    }

    fn replace(&self, pitch: f64) -> Option<f64> {
        let last = self.0.swap((pitch as f32).to_bits(), Ordering::Relaxed);
        Some(f64::from(f32::from_bits(last))).filter(|pitch| pitch.is_finite())
    }

    pub(crate) fn forget(&self) {
        self.0.store(f32::NAN.to_bits(), Ordering::Relaxed);
    }
}

/// Rounds off a step of height 2 at phase 0.
fn blep(phase: f64, step: f64) -> f64 {
    if phase < step {
        let place = phase / step;
        2.0 * place - place * place - 1.0
    } else if phase > 1.0 - step {
        let place = (phase - 1.0) / step;
        place * place + 2.0 * place + 1.0
    } else {
        0.0
    }
}

/// A square wave that is up for `width` of its cycle, without its constant part.
fn pulse(phase: f64, step: f64, width: f64) -> f64 {
    let level = if phase < width { 1.0 } else { -1.0 };
    let fallen = (phase - width).rem_euclid(1.0);
    level + blep(phase, step) - blep(fallen, step) - (2.0 * width - 1.0)
}

struct Part {
    oscillators: [Oscillator; 2],
    /// How far one sample moves each oscillator, in cycles.
    steps: [f64; 2],
    /// In semitones, as MIDI counts them.
    pitch: f64,
    gains: [f64; 2],
    changes: [f64; 2],
}

struct Sound {
    envelope: Adsr,
    parts: [Part; PARTS],
    sub: Oscillator,
    sub_level: f64,
}

pub(crate) struct SynthVoice {
    settings: Settings,
    sample_rate: f64,
    sound: Option<Sound>,
    note: Note,
    /// The pitch that the singer has now. `None` for a voice that a key plays.
    sung: Option<f64>,
    is_held: bool,
    /// The note of the scale that the harmonies count from.
    center: Option<i32>,
    last: LastPitch,
    /// Where a new note starts, compared with its own pitch. `None` while it sounds.
    start: Option<f64>,
    until_step: usize,
    vibrato: f64,
    noise: u32,
    gain: f64,
    level: f64,
}

impl SynthVoice {
    pub(crate) fn new(settings: Settings, index: u32, last: LastPitch) -> Self {
        Self {
            settings,
            sample_rate: 48_000.0,
            sound: None,
            note: Note::default(),
            sung: None,
            is_held: false,
            center: None,
            last,
            start: None,
            until_step: 0,
            vibrato: 0.0,
            noise: 0x9e37_79b9 ^ (index.wrapping_mul(0x6c07_8965) | 1),
            gain: 0.0,
            level: 0.0,
        }
    }

    pub(crate) fn set(&mut self, settings: Settings) {
        self.settings = settings;
        if let Some(sound) = &mut self.sound {
            sound.envelope.set(settings.envelope);
            for oscillator in sound
                .parts
                .iter_mut()
                .flat_map(|part| &mut part.oscillators)
            {
                oscillator.set_waveform(settings.wave.unwrap_or(Waveform::Sine));
            }
        }
    }

    /// Sings with the pitch of a voice, in semitones, while `is_on`.
    pub(crate) fn sing(&mut self, pitch: Option<f64>, is_on: bool) {
        self.sung = pitch.or(self.sung);
        if is_on && !self.is_held && self.sung.is_some() {
            let mut note = Note::default();
            note.velocity = 1.0;
            note.gain = 1.0;
            note.expression = 1.0;
            self.start(&note);
        } else if !is_on && self.is_held {
            self.release();
        }
    }

    /// Calls `add` with each note that sounds.
    pub(crate) fn notes(&self, mut add: impl FnMut(f64)) {
        if !self.is_held {
            return;
        }
        for part in self.sound.iter().flat_map(|sound| &sound.parts) {
            if part.gains.iter().any(|gain| *gain > 1e-3) {
                add(part.pitch + self.settings.octave);
            }
        }
    }

    fn target_gain(&self) -> f64 {
        // The voice sets the loudness, so soft keys are only a little quieter.
        let velocity = 0.5 + 0.5 * self.note.velocity;
        f64::from(velocity * self.note.gain * self.note.expression)
    }

    /// Moves the pitch and the gain of every part.
    fn step(&mut self) {
        let Some(sound) = &mut self.sound else { return };
        let settings = &self.settings;
        let base = self.sung.unwrap_or_else(|| f64::from(self.note.number));
        let center = settings
            .tuning
            .follow(base, self.center.filter(|_| self.sung.is_some()));
        self.center = Some(center);
        let tuned = base + (f64::from(center) - base) * settings.tune + self.note.bend;

        let elapsed = STEP as f64 / self.sample_rate;
        let glide = if self.sung.is_some() {
            settings.glide.max(LEAST_GLIDE)
        } else {
            settings.glide
        };
        let follow = if glide > 0.0 {
            1.0 - (-3.0 * elapsed / glide).exp()
        } else {
            1.0
        };
        let fade = 1.0 - (-3.0 * elapsed / FADE).exp();
        self.vibrato = (self.vibrato + settings.vibrato_rate * elapsed).fract();
        let depth = settings.vibrato + f64::from(self.note.vibrato) * 0.5;
        let vibrato = depth * (self.vibrato * TAU).sin();

        let mut targets = [None; PARTS];
        targets[0] = Some((0, [settings.lead; 2]));
        for (target, harmony) in targets[1..].iter_mut().zip(settings.harmonies) {
            *target =
                harmony.map(|(interval, gains)| (settings.tuning.harmony(center, interval), gains));
        }
        let power: f64 = targets
            .iter()
            .flatten()
            .map(|(_, gains)| gains[0].max(gains[1]).powi(2))
            .sum();
        let share = 1.0 / power.sqrt().max(1.0);

        let start = self.start.take();
        for (part, target) in sound.parts.iter_mut().zip(targets) {
            if let Some((offset, _)) = target {
                let pitch = tuned + f64::from(offset);
                if let Some(start) = start {
                    part.pitch = pitch + start;
                } else if part.gains == [0.0; 2] {
                    part.pitch = pitch;
                }
                part.pitch += (pitch - part.pitch) * follow;
            }
            let gains = target.map_or([0.0; 2], |(_, gains)| gains.map(|gain| gain * share));
            for (side, target) in gains.into_iter().enumerate() {
                if start.is_some() || (part.gains[side] - target).abs() < 1e-5 {
                    part.gains[side] = target;
                }
                part.changes[side] = (target - part.gains[side]) * fade / STEP as f64;
            }
            if part.gains == [0.0; 2] && part.changes == [0.0; 2] {
                continue;
            }
            let pitch = part.pitch + settings.octave + vibrato;
            for (index, side) in [-1.0, 1.0].into_iter().enumerate() {
                let pitch = pitch + side * settings.detune;
                let frequency = 440.0 * ((pitch - 69.0) / 12.0).exp2();
                part.oscillators[index].set_frequency(frequency);
                part.steps[index] = (frequency / self.sample_rate).min(0.5);
            }
        }
        let pitch = sound.parts[0].pitch + settings.octave + vibrato - 12.0;
        sound
            .sub
            .set_frequency(440.0 * ((pitch - 69.0) / 12.0).exp2());
        sound.sub_level +=
            (settings.sub - sound.sub_level) * if start.is_some() { 1.0 } else { fade };
    }
}

impl Voice for SynthVoice {
    fn prepare(&mut self, sample_rate: f64, _max_frames: usize) {
        self.sample_rate = sample_rate;
        let wave = self.settings.wave.unwrap_or(Waveform::Sine);
        let make = |wave| Oscillator::new(wave, sample_rate).ok();
        self.sound = make(wave)
            .zip(make(Waveform::Square))
            .map(|(oscillator, sub)| Sound {
                envelope: Adsr::new(sample_rate, self.settings.envelope),
                parts: std::array::from_fn(|_| Part {
                    oscillators: [oscillator.clone(), oscillator.clone()],
                    steps: [0.0; 2],
                    pitch: 0.0,
                    gains: [0.0; 2],
                    changes: [0.0; 2],
                }),
                sub,
                sub_level: 0.0,
            });
        self.level = 0.0;
    }

    fn start(&mut self, note: &Note) {
        self.note = *note;
        self.is_held = true;
        let gain = self.target_gain();
        let base = self.sung.unwrap_or_else(|| f64::from(note.number));
        let last = self.last.replace(base);
        let Some(sound) = &mut self.sound else { return };
        if !sound.envelope.is_active() {
            self.gain = gain;
            self.center = None;
            let is_gliding = self.settings.glide > 0.0;
            self.start = Some(last.filter(|_| is_gliding).map_or(0.0, |last| last - base));
            for (index, part) in sound.parts.iter_mut().enumerate() {
                let phase = index as f64 * 0.19;
                part.oscillators[0].set_phase(phase);
                part.oscillators[1].set_phase(phase + 0.37);
                part.changes = [0.0; 2];
            }
            sound.sub.set_phase(0.0);
        }
        self.until_step = 0;
        sound.envelope.note_on();
    }

    fn change(&mut self, note: &Note) {
        self.note = *note;
    }

    fn release(&mut self) {
        self.is_held = false;
        if let Some(sound) = &mut self.sound {
            sound.envelope.note_off();
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
        self.is_held = false;
        self.sung = None;
        self.vibrato = 0.0;
        self.last.forget();
        if let Some(sound) = &mut self.sound {
            sound.envelope.reset();
        }
    }

    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>) {
        let frames = audio.frames();
        let step = (self.target_gain() - self.gain) / frames.max(1) as f64;
        let is_stereo = audio.channel_count() > 1;
        for frame in 0..frames {
            if self.until_step == 0 {
                self.step();
                self.until_step = STEP;
            }
            self.until_step -= 1;
            let settings = &self.settings;
            let Some(sound) = &mut self.sound else { return };
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            let noise = f64::from(self.noise) / f64::from(u32::MAX) * 2.0 - 1.0;
            let base = noise * settings.breath + sound.sub.tick() * sound.sub_level;
            let mut sides = [base; 2];
            for part in &mut sound.parts {
                if part.gains == [0.0; 2] && part.changes == [0.0; 2] {
                    continue;
                }
                for side in 0..2 {
                    part.gains[side] += part.changes[side];
                }
                let [first, second] = &mut part.oscillators;
                let pair = match settings.wave {
                    Some(Waveform::Square) => [
                        first.tick_with(|phase| pulse(phase, part.steps[0], settings.width)),
                        second.tick_with(|phase| pulse(phase, part.steps[1], settings.width)),
                    ],
                    Some(_) => [first.tick(), second.tick()],
                    None => [0.0; 2],
                };
                if is_stereo {
                    sides[0] += (pair[0] + pair[1] * CROSSING) * part.gains[0];
                    sides[1] += (pair[1] + pair[0] * CROSSING) * part.gains[1];
                } else {
                    let gain = part.gains[0].max(part.gains[1]);
                    sides[0] += (pair[0] + pair[1]) * (1.0 + CROSSING) / 2.0 * gain;
                }
            }
            self.gain += step;
            self.level = sound.envelope.tick();
            let gain = self.gain * self.level;
            for (channel, side) in sides.iter().enumerate().take(audio.channel_count()) {
                audio.channel_mut(channel)[frame] += (side * gain) as f32;
            }
        }
    }

    fn is_active(&self) -> bool {
        self.sound
            .as_ref()
            .is_some_and(|sound| sound.envelope.is_active())
    }

    fn level(&self) -> f32 {
        self.level as f32
    }
}

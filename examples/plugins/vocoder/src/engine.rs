use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup::dsp::analysis::PeakWriter;
use syrup::dsp::math::{decibels_to_gain, gain_to_decibels};
use syrup::dsp::synth::{Synth, Voice};
use syrup::dsp::{Gate, GateSettings, PitchTracker, ProcessSpec, Processor, SmoothedValue};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail};

use crate::Controls;
use crate::bank::{Bank, Layout, Motion};
use crate::controls::{BANDS, Play, Source};
use crate::effects::{Color, Sibilance};
use crate::voice::{LastPitch, Settings, SynthVoice};

pub(crate) const VOICES: u32 = 8;
const SMOOTHING: f64 = 0.02;
/// How long the sound fades out and in around a change of the bands.
const FADE: f64 = 0.01;
const SILENCE: f64 = -72.0;
/// At this threshold the gate is off, in dB.
const GATE_OFF: f64 = -72.0;
/// The pitches that a voice may sing, in Hz.
const SUNG: [f64; 2] = [60.0, 1100.0];
/// The most notes that the window hears of.
const SHOWN: usize = 16;
/// A voice is quieter than the synth.
const OWN_VOICE: f32 = 3.0;

/// Numbers for the window.
struct Shared<const N: usize> {
    count: AtomicU32,
    values: [AtomicU32; N],
}

impl<const N: usize> Shared<N> {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            count: AtomicU32::new(0),
            values: std::array::from_fn(|_| AtomicU32::new(0)),
        })
    }

    fn write(&self, values: impl Iterator<Item = f32>) {
        let mut count = 0;
        for (slot, value) in self.values.iter().zip(values) {
            slot.store(value.to_bits(), Ordering::Relaxed);
            count += 1;
        }
        self.count.store(count, Ordering::Relaxed);
    }

    fn read(&self, values: &mut Vec<f32>) {
        let count = self.count.load(Ordering::Relaxed) as usize;
        let slots = self.values.iter().take(count);
        values.extend(slots.map(|slot| f32::from_bits(slot.load(Ordering::Relaxed))));
    }
}

/// What the synth and the voice do now.
#[derive(Clone)]
pub(crate) struct Activity {
    bands: Arc<Shared<BANDS>>,
    /// The sung note first, or 0 without one, and then those of the synth.
    notes: Arc<Shared<SHOWN>>,
}

impl Activity {
    pub(crate) fn new() -> Self {
        Self {
            bands: Shared::new(),
            notes: Shared::new(),
        }
    }

    /// The level of each band in dB. Bands that are not in use are missing.
    pub(crate) fn read_bands(&self, levels: &mut Vec<f32>) {
        self.bands.read(levels);
    }

    pub(crate) fn read_notes(&self, notes: &mut Vec<f32>) {
        self.notes.read(notes);
    }
}

#[derive(Clone)]
pub(crate) struct Meters {
    pub input: PeakWriter,
    pub output: PeakWriter,
    pub activity: Activity,
}

struct Parts {
    bank: Bank,
    color: Color,
    sibilance: Sibilance,
    tracker: PitchTracker,
    voice: Vec<f32>,
    synth: AudioBuffer<f32>,
    wet: AudioBuffer<f32>,
}

pub struct VocoderProcessor {
    controls: Controls,
    meters: Meters,
    synth: Synth<SynthVoice>,
    /// Sings the notes of the voice.
    singer: SynthVoice,
    gate: Gate,
    parts: Option<Parts>,
    sample_rate: f64,
    /// How much of the sidechain and of the voice itself replaces the synth.
    others: [SmoothedValue; 2],
    gain: SmoothedValue,
    level: SmoothedValue,
    mix: SmoothedValue,
    fade: SmoothedValue,
}

fn voices(controls: &Controls) -> (Synth<SynthVoice>, SynthVoice) {
    let settings = Settings::new(controls);
    let last = LastPitch::new();
    let voice = |index| SynthVoice::new(settings, index, last.clone());
    let singer = SynthVoice::new(settings, VOICES, LastPitch::new());
    (Synth::new((0..VOICES).map(voice)), singer)
}

/// In semitones, as MIDI counts them.
fn semitones(frequency: f64) -> f64 {
    69.0 + 12.0 * (frequency / 440.0).log2()
}

fn gate_settings(threshold: f64) -> GateSettings {
    GateSettings {
        threshold,
        range: if threshold <= GATE_OFF { 0.0 } else { -80.0 },
        attack: 0.002,
        hold: 0.06,
        release: 0.05,
        ..GateSettings::default()
    }
}

impl VocoderProcessor {
    pub(crate) fn new(controls: Controls, meters: Meters) -> Self {
        let (synth, singer) = voices(&controls);
        Self {
            synth,
            singer,
            gate: Gate::new(gate_settings(controls.gate.get())),
            controls,
            meters,
            parts: None,
            sample_rate: 48_000.0,
            others: [SmoothedValue::new(0.0), SmoothedValue::new(0.0)],
            gain: SmoothedValue::new(1.0),
            level: SmoothedValue::new(1.0),
            mix: SmoothedValue::new(1.0),
            fade: SmoothedValue::new(1.0),
        }
    }

    fn set_targets(&mut self) {
        let source = self.controls.source.get();
        for (value, kind) in self
            .others
            .iter_mut()
            .zip([Source::Sidechain, Source::Voice])
        {
            value.set_target(f64::from(u8::from(source == kind)));
        }
        self.gain
            .set_target(decibels_to_gain(self.controls.gain.get()));
        self.level
            .set_target(decibels_to_gain(self.controls.level.get()));
        self.mix.set_target(if self.controls.bypass.get() {
            0.0
        } else {
            self.controls.mix.get() / 100.0
        });
        if let Some(parts) = &mut self.parts {
            parts.sibilance.set(self.controls.sibilance.get() / 100.0);
            parts.color.set(
                self.controls.drive.get() / 100.0,
                self.controls.ensemble.get() / 100.0,
            );
        }
        self.gate.set(gate_settings(self.controls.gate.get()));
    }

    /// Moves the bands to where the controls want them, with a fade when their number changes.
    fn move_bands(&mut self, frames: usize) {
        let Some(parts) = &mut self.parts else { return };
        let wanted = Layout::new(&self.controls);
        let mut layout = parts.bank.layout();
        let must_change = wanted.is_other_set(layout);
        self.fade.set_target(f64::from(u8::from(!must_change)));
        if must_change && self.fade.value() <= 1e-3 {
            parts.bank.set_layout(wanted);
            self.fade.set_target(1.0);
        } else if wanted != layout {
            let share = 1.0 - (-(frames as f64) / (SMOOTHING * self.sample_rate)).exp();
            layout.approach(wanted, share);
            if layout != parts.bank.layout() {
                parts.bank.set_layout(layout);
            }
        }
    }
}

impl AudioProcessor for VocoderProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        (self.synth, self.singer) = voices(&self.controls);
        self.synth.prepare(setup.sample_rate, setup.max_frames);
        Voice::prepare(&mut self.singer, setup.sample_rate, setup.max_frames);
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, 1)?;
        Processor::<f64>::prepare(&mut self.gate, spec)?;
        self.parts = Some(Parts {
            bank: Bank::new(
                setup.sample_rate,
                setup.max_frames,
                channels,
                Layout::new(&self.controls),
                Motion::new(&self.controls),
            )?,
            color: Color::new(setup.sample_rate),
            sibilance: Sibilance::new(setup.sample_rate)?,
            tracker: PitchTracker::new(setup.sample_rate, SUNG[0], SUNG[1])?,
            voice: vec![0.0; setup.max_frames],
            synth: AudioBuffer::new(channels, setup.max_frames),
            wet: AudioBuffer::new(channels, setup.max_frames),
        });
        let [sidechain, own] = &mut self.others;
        for value in [
            sidechain,
            own,
            &mut self.gain,
            &mut self.level,
            &mut self.mix,
        ] {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        self.fade.prepare(setup.sample_rate, FADE);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.synth.reset();
        Voice::reset(&mut self.singer);
        Processor::<f64>::reset(&mut self.gate);
        self.set_targets();
        if let Some(parts) = &mut self.parts {
            parts.bank.set_layout(Layout::new(&self.controls));
            parts.bank.reset();
            let motion = Motion::new(&self.controls);
            parts.bank.jump_to(motion, self.controls.routes());
            parts.color.reset();
            parts.sibilance.reset();
            parts.tracker.reset();
        }
        let [sidechain, own] = &mut self.others;
        for value in [
            sidechain,
            own,
            &mut self.gain,
            &mut self.level,
            &mut self.mix,
        ] {
            value.finish();
        }
        self.fade.jump_to(1.0);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let channels = block.audio.channel_count();
        let frames = block.audio.frames();
        self.set_targets();
        self.move_bands(frames);
        let Some(parts) = &mut self.parts else { return };
        for channel in 0..channels {
            let sound = block.audio.channel(channel);
            self.meters.input.push(channel, sound);
        }

        // `prepare` made room for the largest block, so these do not allocate.
        let _ = parts.synth.set_frames(frames);
        let _ = parts.wet.set_frames(frames);
        let voice = &mut parts.voice[..frames];
        for (frame, sample) in voice.iter_mut().enumerate() {
            let sum: f32 = (0..channels)
                .map(|channel| block.audio.channel(channel)[frame])
                .sum();
            let sound = f64::from(sum) / channels.max(1) as f64 * self.gain.tick();
            *sample = (sound * self.gate.tick(sound.abs())) as f32;
            parts.tracker.push(*sample);
        }

        parts.synth.clear();
        let settings = Settings::new(&self.controls);
        for voice in self.synth.voices_mut() {
            voice.set(settings);
        }
        self.singer.set(settings);
        let play = self.controls.play.get();
        let has_keys = self.synth.notes().next().is_some();
        let is_singing = match play {
            Play::Auto => !has_keys,
            Play::Voice | Play::Both => true,
            Play::Keys => false,
        } && self.controls.source.get() == Source::Synth;
        let sung = parts.tracker.pitch().map(semitones);
        self.singer.sing(sung, is_singing);
        self.synth.play(
            &mut parts.synth,
            block.midi_in,
            block.modulations,
            block.ended_notes,
        );
        if play == Play::Voice {
            parts.synth.clear();
        }
        if Voice::is_active(&self.singer) {
            Voice::render(&mut self.singer, &mut parts.synth);
        }
        parts.color.process(&mut parts.synth);
        let key = block.sidechain.filter(|key| key.channel_count() > 0);
        for (frame, own) in voice.iter().enumerate() {
            let [sidechain, voice] = self.others.each_mut().map(|value| value.tick() as f32);
            for channel in 0..channels {
                let other = key.map_or(0.0, |key| {
                    key.channel(channel.min(key.channel_count() - 1))[frame]
                });
                let sample = &mut parts.synth.channel_mut(channel)[frame];
                *sample = *sample * (1.0 - sidechain - voice).max(0.0)
                    + other * sidechain
                    + own * voice * OWN_VOICE;
            }
        }

        parts.bank.process(
            voice,
            &parts.synth,
            &mut parts.wet,
            Motion::new(&self.controls),
            self.controls.routes(),
        );
        for (frame, spoken) in voice.iter().enumerate() {
            let mix = self.mix.tick();
            let wet = (self.level.tick() * self.fade.tick() * mix) as f32;
            let dry = (1.0 - mix) as f32;
            let carrier = (0..channels)
                .map(|channel| parts.synth.channel(channel)[frame].abs())
                .fold(0.0, f32::max);
            let hiss = parts.sibilance.tick(f64::from(*spoken), f64::from(carrier)) as f32;
            for channel in 0..channels {
                let sample = &mut block.audio.channel_mut(channel)[frame];
                *sample = *sample * dry + (parts.wet.channel(channel)[frame] + hiss) * wet;
            }
        }
        for channel in 0..channels {
            let sound = block.audio.channel(channel);
            self.meters.output.push(channel, sound);
        }

        let decibels = |level: &f32| gain_to_decibels(f64::from(*level)).max(SILENCE) as f32;
        let bands = parts.bank.levels().iter().map(decibels);
        self.meters.activity.bands.write(bands);
        let mut notes = [0.0; SHOWN];
        notes[0] = sung.unwrap_or(0.0) as f32;
        let mut count = 1;
        for voice in self.synth.voices().chain([&self.singer]) {
            voice.notes(|note| {
                if let Some(slot) = notes.get_mut(count) {
                    *slot = note as f32;
                    count += 1;
                }
            });
        }
        let notes = notes.into_iter().take(count);
        self.meters.activity.notes.write(notes);
    }

    fn tail(&self) -> Tail {
        if self.controls.freeze.get() {
            return Tail::Infinite;
        }
        // The slowest band falls by 60 dB in about seven of its release times.
        let release = 0.04_f64.max(0.014 * self.controls.fall.get() / 100.0);
        Tail::Frames(((release * 7.0 + 0.2) * self.sample_rate) as u32)
    }
}

use std::sync::{Mutex, PoisonError};

use syrup::dsp::analysis::{TapReader, TapWriter, tap};
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::synth::{MpeZones, Synth};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail};

use crate::Controls;
use crate::effects::Effects;
use crate::voice::{Settings, SynthVoice};

pub(crate) const VOICES: u32 = 16;
const SCOPE: usize = 2048;
/// Leaves room for chords, because 16 voices add up.
const HEADROOM: f64 = 0.35;

/// The sound that the window shows.
pub(crate) struct Display(Mutex<TapReader>);

impl Display {
    pub(crate) fn new() -> (Self, TapWriter) {
        let (writer, reader) = tap(SCOPE);
        (Self(Mutex::new(reader)), writer)
    }

    pub(crate) fn scope(&self, values: &mut Vec<f32>) {
        let mut tap = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        values.extend_from_slice(tap.read());
    }
}

pub struct PolySynthProcessor {
    controls: Controls,
    synth: Synth<SynthVoice>,
    effects: Option<Effects>,
    sample_rate: f64,
    /// Where both LFOs are, from 0 to 1.
    phases: [f64; 2],
    tap: Option<TapWriter>,
}

fn voices(controls: &Controls) -> Synth<SynthVoice> {
    let zones = MpeZones {
        lower: if controls.mpe.get() { 15 } else { 0 },
        upper: 0,
    };
    Synth::new((0..VOICES).map(|index| SynthVoice::new(controls, index))).mpe(zones)
}

impl PolySynthProcessor {
    pub(crate) fn new(controls: Controls, tap: Option<TapWriter>) -> Self {
        Self {
            synth: voices(&controls),
            controls,
            effects: None,
            sample_rate: 48_000.0,
            phases: [0.0; 2],
            tap,
        }
    }

    fn set_effects(&mut self, tempo: Option<f64>) {
        let controls = &self.controls;
        let tempo = tempo.filter(|tempo| *tempo > 0.0).unwrap_or(120.0);
        if let Some(effects) = &mut self.effects {
            effects.set(
                controls.chorus.get() / 100.0,
                controls.echo.get().beats() * 60.0 / tempo,
                controls.echo_repeats.get() / 100.0,
                controls.echo_mix.get() / 100.0,
                decibels_to_gain(controls.volume.get()) * HEADROOM,
            );
        }
    }
}

impl AudioProcessor for PolySynthProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        self.synth = voices(&self.controls);
        self.synth.prepare(setup.sample_rate, setup.max_frames);
        let channels = setup.layout.output.channels();
        self.effects = Some(Effects::new(setup.sample_rate, channels));
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.synth.reset();
        self.phases = [0.0; 2];
        self.set_effects(None);
        if let Some(effects) = &mut self.effects {
            effects.reset();
        }
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.set_effects(block.transport.tempo);
        let steps = [&self.controls.vibrato_rate, &self.controls.wah_rate]
            .map(|rate| rate.get() / self.sample_rate);
        let lfos = [0, 1].map(|index| (self.phases[index], steps[index]));
        let settings = Settings::new(&self.controls, lfos);
        for voice in self.synth.voices_mut() {
            voice.set(settings);
        }
        block.audio.clear();
        self.synth.play(
            block.audio,
            block.midi_in,
            block.modulations,
            block.ended_notes,
        );
        let frames = block.audio.frames();
        for (phase, step) in self.phases.iter_mut().zip(steps) {
            *phase = (*phase + step * frames as f64).fract();
        }
        if let Some(effects) = &mut self.effects {
            for frame in 0..frames {
                let values = effects.tick();
                for channel in 0..block.audio.channel_count() {
                    let sample = &mut block.audio.channel_mut(channel)[frame];
                    *sample = effects.apply(channel, *sample, values);
                }
            }
        }
        if let Some(tap) = &mut self.tap {
            if block.audio.channel_count() > 0 {
                tap.push(block.audio.channel(0));
            }
        }
    }

    fn tail(&self) -> Tail {
        let repeats = (self.controls.echo_repeats.get() / 100.0).max(0.01);
        // The number of echoes until the sound has fallen by 60 dB.
        let echoes = (-3.0 / repeats.log10()).ceil() + 1.0;
        let seconds = self.controls.amp.settings().release + echoes * 4.0;
        Tail::Frames((seconds * self.sample_rate) as u32)
    }
}

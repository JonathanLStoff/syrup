use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use syrup::audio_basics::Interpolation;
use syrup::dsp::analysis::{TapReader, TapWriter, tap};
use syrup::dsp::{
    DelayLine, FilterMode, ProcessSpec, Processor, SmoothedValue, StateVariableFilter,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail, Transport};

use crate::{Controls, Mode};

/// The longest delay in seconds, with the deepest sweep and the offset of the zero point.
const LONGEST: f64 = 0.070;
/// How far the dry signal is held back so that the sweep can pass it.
const ZERO_POINT: f64 = 0.005;
const SMOOTHING: f64 = 0.03;
/// How long the effect fades out and in around a jump.
const FADE: f64 = 0.01;
/// How far the sweep may be from the song position, in cycles, before it jumps there.
const DRIFT: f64 = 0.002;
const SCOPE: usize = 2048;

/// What the window shows of the sound.
pub(crate) struct Display {
    phase: AtomicU32,
    taps: [Mutex<TapReader>; 2],
}

impl Display {
    pub(crate) fn new() -> (Self, [TapWriter; 2]) {
        let [(left, left_reader), (right, right_reader)] = [tap(SCOPE), tap(SCOPE)];
        let display = Self {
            phase: AtomicU32::new(0),
            taps: [left_reader, right_reader].map(Mutex::new),
        };
        (display, [left, right])
    }

    /// The place in the sweep from 0 to 1.
    pub(crate) fn phase(&self) -> f32 {
        f32::from_bits(self.phase.load(Ordering::Relaxed))
    }

    pub(crate) fn scope(&self, channel: usize, values: &mut Vec<f32>) {
        let mut tap = self.taps[channel]
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        values.extend_from_slice(tap.read());
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Structure {
    mode: Mode,
    voices: usize,
}

struct Lane {
    dry: DelayLine<f64>,
    line: DelayLine<f64>,
    last: f64,
}

pub struct ChorusFlangerProcessor {
    controls: Controls,
    display: Arc<Display>,
    taps: Option<[TapWriter; 2]>,
    sample_rate: f64,
    lanes: Vec<Lane>,
    /// Keeps low notes out of the effect: one filter for each wet and then for each dry channel.
    cut: Option<StateVariableFilter>,
    structure: Structure,
    offset: f64,
    /// The delay in octaves, the depth, the stereo offset, the feedback and the mix.
    smooth: [SmoothedValue; 5],
    fade: SmoothedValue,
    phase: f64,
    /// Nothing has played since the last reset, so the sweep can start anywhere.
    is_fresh: bool,
}

impl ChorusFlangerProcessor {
    pub(crate) fn new(
        controls: Controls,
        display: Arc<Display>,
        taps: Option<[TapWriter; 2]>,
    ) -> Self {
        Self {
            structure: structure(&controls),
            controls,
            display,
            taps,
            sample_rate: 48_000.0,
            lanes: Vec::new(),
            cut: None,
            offset: 0.0,
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
            fade: SmoothedValue::new(1.0),
            phase: 0.0,
            is_fresh: true,
        }
    }

    fn set_targets(&mut self) {
        let controls = &self.controls;
        let is_bypassed = controls.bypass.get();
        let targets = [
            (controls.delay.get() / 1000.0 * self.sample_rate).log2(),
            controls.depth.get() / 100.0,
            controls.stereo.get() / 360.0,
            controls.feedback.get() / 100.0,
            if is_bypassed {
                0.0
            } else {
                controls.mix.get() / 100.0
            },
        ];
        for (value, target) in self.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
        if let Some(cut) = &mut self.cut {
            let frequency = controls.low_cut.get().min(self.sample_rate * 0.45);
            // The frequency is always above zero and below half the sample rate.
            let _ = cut.set_frequency(frequency);
        }
    }

    /// The cycles in one sample, and where the song wants the sweep to be now.
    fn sweep(&self, transport: &Transport) -> (f64, Option<f64>) {
        if !self.controls.sync.get() {
            return (self.controls.rate.get() / self.sample_rate, None);
        }
        let beats = self.controls.length.get().beats();
        let step = transport.tempo.unwrap_or(120.0) / 60.0 / beats / self.sample_rate;
        let song = transport
            .beats
            .filter(|_| transport.playing == Some(true))
            .map(|place| (place / beats).rem_euclid(1.0));
        (step, song)
    }
}

fn structure(controls: &Controls) -> Structure {
    Structure {
        mode: controls.mode.get(),
        voices: controls.voices.get().count(),
    }
}

impl AudioProcessor for ChorusFlangerProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let longest = (LONGEST * setup.sample_rate).ceil() as usize;
        self.lanes = (0..channels)
            .map(|_| Lane {
                dry: DelayLine::new(longest, Interpolation::ZeroOrderHold),
                line: DelayLine::new(longest, Interpolation::Lagrange),
                last: 0.0,
            })
            .collect();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels * 2)?;
        let mut cut = StateVariableFilter::new(
            FilterMode::HighPass,
            self.controls.low_cut.get(),
            std::f64::consts::FRAC_1_SQRT_2,
        )?;
        Processor::<f64>::prepare(&mut cut, spec)?;
        self.cut = Some(cut);
        self.offset = if self.controls.through_zero.get() {
            (ZERO_POINT * setup.sample_rate).round()
        } else {
            0.0
        };
        for value in &mut self.smooth {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        self.fade.prepare(setup.sample_rate, FADE);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.structure = structure(&self.controls);
        self.set_targets();
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        self.fade.jump_to(1.0);
        for lane in &mut self.lanes {
            lane.dry.reset();
            lane.line.reset();
            lane.last = 0.0;
        }
        if let Some(cut) = &mut self.cut {
            Processor::<f64>::reset(cut);
        }
        self.phase = 0.0;
        self.is_fresh = true;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.set_targets();
        let wanted = structure(&self.controls);
        let (step, song) = self.sweep(&block.transport);
        let mut jump = None;
        if let Some(song) = song {
            let distance = (song - self.phase + 0.5).rem_euclid(1.0) - 0.5;
            if self.is_fresh || distance.abs() < DRIFT {
                self.phase = song;
            } else {
                jump = Some(distance);
            }
        }
        self.is_fresh = false;
        if jump.is_some() || wanted != self.structure {
            self.fade.set_target(0.0);
        } else {
            self.fade.set_target(1.0);
        }
        let Some(cut) = &mut self.cut else { return };
        let channels = block.audio.channel_count().min(self.lanes.len());
        for frame in 0..block.audio.frames() {
            let fade = self.fade.tick();
            if fade <= 0.0 {
                self.structure = wanted;
                self.phase += jump.take().unwrap_or(0.0);
                self.fade.set_target(1.0);
            }
            let [delay, depth, stereo, feedback, mix] =
                self.smooth.each_mut().map(SmoothedValue::tick);
            let mix = mix * fade;
            let delay = delay.exp2();
            // At the zero point the sweep goes as far to one side as to the other.
            let (centre, swing) = if self.offset > 0.0 && self.structure.mode == Mode::Flanger {
                (self.offset, delay.min(self.offset) * depth)
            } else {
                (self.offset + delay, delay * depth * 0.95)
            };
            let voices = match self.structure.mode {
                Mode::Chorus => self.structure.voices.div_ceil(channels.max(1)),
                Mode::Flanger => 1,
            };
            let share = 1.0 / voices as f64;
            let level = (voices as f64).sqrt() * (1.0 - feedback * feedback).sqrt();
            for (channel, lane) in self.lanes.iter_mut().enumerate().take(channels) {
                let sample = &mut block.audio.channel_mut(channel)[frame];
                let input = f64::from(*sample);
                lane.dry.push(input);
                lane.line.push(input + lane.last * feedback);
                let start = self.phase + stereo * share * channel as f64;
                let mut wet = 0.0;
                for voice in 0..voices {
                    let place = (TAU * (start + voice as f64 * share)).sin();
                    wet += lane.line.read(centre + swing * place);
                }
                lane.last = cut.tick(channel, wet * share).high;
                let dry = lane.dry.read(self.offset);
                let high = cut.tick(channels + channel, dry).high;
                *sample = (dry + (lane.last * level - high) * mix) as f32;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
        self.display
            .phase
            .store((self.phase as f32).to_bits(), Ordering::Relaxed);
        if let Some(taps) = &mut self.taps {
            for (index, tap) in taps.iter_mut().enumerate() {
                tap.push(block.audio.channel(index.min(channels.saturating_sub(1))));
            }
        }
    }

    fn latency(&self) -> u32 {
        self.offset as u32
    }

    fn tail(&self) -> Tail {
        // The strongest feedback needs 135 trips to fall by 60 dB.
        Tail::Frames((self.sample_rate * LONGEST * 135.0) as u32)
    }
}

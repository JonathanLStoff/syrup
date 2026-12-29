use syrup::core::rt::TripleBufferReader;
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::{FilterMode, ProcessSpec, Processor, SmoothedValue, StateVariableFilter};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::Controls;
use crate::curve::{Curve, Table, look_up};

const SMOOTHING: f64 = 0.02;
/// How long a new curve takes to replace the old one.
const FADE: f64 = 0.01;
/// How much of the range is left before the signal folds back, with the most foldback.
const NARROWEST: f64 = 0.05;
/// The two halves of a fourth-order Butterworth filter.
const Q: [f64; 2] = [0.541_196_1, 1.306_563];

#[derive(Clone, Copy, Default)]
struct Lane {
    held: f64,
    random: u64,
}

impl Lane {
    /// Noise with a triangular distribution from -1 to 1.
    fn noise(&mut self) -> f64 {
        let mut next = || {
            self.random ^= self.random << 13;
            self.random ^= self.random >> 7;
            self.random ^= self.random << 17;
            (self.random >> 11) as f64 / (1u64 << 53) as f64
        };
        next() - next()
    }
}

pub struct CrusherProcessor {
    controls: Controls,
    curve: Curve,
    changes: TripleBufferReader<Table>,
    old: Table,
    new: Table,
    /// How much of the new curve is in use, from 0 to 1.
    blend: f64,
    /// Drive, fold, rate reduction, filter, output and mix.
    smooth: [SmoothedValue; 6],
    filters: [StateVariableFilter; 2],
    lanes: Vec<Lane>,
    phase: f64,
    sample_rate: f64,
}

fn fold_back(input: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return input;
    }
    let edge = 1.0 - amount * (1.0 - NARROWEST);
    let place = (input + edge).rem_euclid(4.0 * edge);
    let folded = if place < 2.0 * edge {
        place - edge
    } else {
        3.0 * edge - place
    };
    folded / edge
}

impl CrusherProcessor {
    pub(crate) fn new(controls: Controls, curve: &Curve) -> Self {
        let mut changes = curve.reader();
        let now = changes.read().clone();
        Self {
            controls,
            curve: curve.clone(),
            changes,
            old: now.clone(),
            new: now,
            blend: 1.0,
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
            filters: Q.map(|q| {
                StateVariableFilter::new(FilterMode::LowPass, 1000.0, q)
                    .expect("these are valid settings")
            }),
            lanes: Vec::new(),
            phase: 1.0,
            sample_rate: 48_000.0,
        }
    }

    fn follow(&mut self) {
        let on = |is_on: bool| f64::from(u8::from(is_on));
        let controls = &self.controls;
        let targets = [
            decibels_to_gain(controls.drive.get()),
            controls.fold.get() / 100.0,
            on(controls.reduce.get()),
            on(controls.filter.get()),
            decibels_to_gain(controls.output.get()),
            controls.mix.get() / 100.0 * on(!controls.bypass.get()),
        ];
        for (value, target) in self.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
        let cutoff = (controls.rate.get() * 0.4).min(self.sample_rate * 0.45);
        for filter in &mut self.filters {
            let _ = filter.set_frequency(cutoff);
        }
        if self.changes.update() {
            for (old, new) in self.old.iter_mut().zip(&self.new) {
                *old += (new - *old) * self.blend as f32;
            }
            self.new.copy_from_slice(self.changes.read());
            self.blend = 0.0;
        }
    }
}

impl AudioProcessor for CrusherProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        for filter in &mut self.filters {
            Processor::<f64>::prepare(filter, spec)?;
        }
        for value in &mut self.smooth {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        self.lanes = vec![Lane::default(); channels];
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.follow();
        self.blend = 1.0;
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        for filter in &mut self.filters {
            Processor::<f64>::reset(filter);
        }
        for (index, lane) in self.lanes.iter_mut().enumerate() {
            *lane = Lane {
                held: 0.0,
                random: 0x9E37_79B9_7F4A_7C15 ^ (index as u64 + 1),
            };
        }
        self.phase = 1.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.follow();
        let step = 1.0 / (FADE * self.sample_rate);
        let size = f64::from(self.controls.bits.get() - 1).exp2();
        let noise = f64::from(u8::from(self.controls.dither.get()));
        let advance = (self.controls.rate.get() / self.sample_rate).min(1.0);
        let mut loudest = 0.0f64;
        for frame in 0..block.audio.frames() {
            let [drive, fold, reduce, filter, output, mix] =
                self.smooth.each_mut().map(SmoothedValue::tick);
            self.blend = (self.blend + step).min(1.0);
            self.phase += advance;
            let is_due = self.phase >= 1.0;
            if is_due {
                self.phase -= 1.0;
            }
            for (channel, lane) in self.lanes.iter_mut().enumerate() {
                let sample = &mut block.audio.channel_mut(channel)[frame];
                let dry = f64::from(*sample);
                let input = fold_back(dry * drive, fold).clamp(-1.0, 1.0);
                if input.abs() > loudest.abs() {
                    loudest = input;
                }
                let old = look_up(&self.old, input);
                let shaped = old + (look_up(&self.new, input) - old) * self.blend;
                let [first, second] = &mut self.filters;
                let smooth = first.tick(channel, shaped).low;
                let smooth = second.tick(channel, smooth).low;
                if is_due {
                    lane.held = shaped + (smooth - shaped) * filter;
                }
                let reduced = shaped + (lane.held - shaped) * reduce;
                let crushed = (reduced * size + lane.noise() * noise).round() / size;
                let crushed = crushed.clamp(-1.0, 1.0);
                *sample = (dry + (crushed * output - dry) * mix) as f32;
            }
        }
        self.curve.set_input(loudest as f32);
    }
}

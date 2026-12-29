use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut, Interpolation};
use syrup::dsp::math::{decibels_to_gain, fast_tanh, gain_to_decibels};
use syrup::dsp::{
    Ballistics, Biquad, BiquadCoefficients, DelayLine, DspError, Oversampled, OversamplingFilter,
    ProcessContext, ProcessSpec, Processor, SmoothedValue,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::{Controls, Curve, Quality};

const SMOOTHING: f64 = 0.02;
const TILT_CENTRE: f64 = 900.0;
const TILT_Q: f64 = 0.4;
const DC_CUTOFF: f64 = 5.0;
/// Automatic gain keeps a sine wave of this level as loud as it was.
const REFERENCE: f64 = -12.0;
const ZERO_VU: f64 = -18.0;
const VU_SECONDS: f64 = 0.065;
const QUIETEST_VU: f64 = -40.0;
/// Full bias moves the curve by this much.
const MOST_BIAS: f64 = 0.6;

/// The averages of both channels in VU, and the highest input since the window last asked.
#[derive(Clone, Default)]
pub(crate) struct Needles(Arc<[AtomicU32; 3]>);

impl Needles {
    pub(crate) fn vu(&self) -> [f32; 2] {
        [0, 1].map(|slot| f32::from_bits(self.0[slot].load(Ordering::Relaxed)))
    }

    pub(crate) fn take_peak(&self) -> f32 {
        f32::from_bits(self.0[2].swap(0, Ordering::Relaxed))
    }

    fn write(&self, slot: usize, value: f32) {
        self.0[slot].store(value.to_bits(), Ordering::Relaxed);
    }

    fn push_peak(&self, peak: f32) {
        self.0[2].fetch_max(peak.to_bits(), Ordering::Relaxed);
    }
}

/// Every curve has a slope of 1 at zero.
fn shape(curve: Curve, value: f64) -> f64 {
    match curve {
        Curve::Tape => fast_tanh(value),
        Curve::Triode if value > 0.0 => 1.0 - (-value).exp(),
        Curve::Triode => ((0.6 * value).exp() - 1.0) / 0.6,
        Curve::Pentode => value / (1.0 + value.powi(4)).sqrt().sqrt(),
    }
}

fn automatic_gain(curve: Curve, drive: f64, bias: f64) -> f64 {
    const STEPS: usize = 32;
    let level = decibels_to_gain(REFERENCE);
    let outputs: [f64; STEPS] = std::array::from_fn(|step| {
        let input = level * (TAU * (step as f64 + 0.5) / STEPS as f64).sin();
        shape(curve, input * drive + bias)
    });
    let mean = outputs.iter().sum::<f64>() / STEPS as f64;
    let power = outputs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / STEPS as f64;
    level / (2.0 * power).sqrt()
}

/// The part that runs at the higher sample rate.
struct Shaper {
    curve: Curve,
    drive: SmoothedValue,
    bias: SmoothedValue,
}

impl Processor<f64> for Shaper {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.drive.prepare(spec.sample_rate, SMOOTHING);
        self.bias.prepare(spec.sample_rate, SMOOTHING);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, f64>) {
        let block = context.block();
        for frame in 0..block.frames() {
            let (drive, bias) = (self.drive.tick(), self.bias.tick());
            let rest = shape(self.curve, bias);
            for channel in 0..block.channel_count() {
                let sample = &mut block.channel_mut(channel)[frame];
                *sample = shape(self.curve, *sample * drive + bias) - rest;
            }
        }
    }

    fn reset(&mut self) {}
}

/// Removes the constant offset that an uneven curve adds.
#[derive(Clone, Copy, Default)]
struct DcBlocker {
    input: f64,
    output: f64,
}

impl DcBlocker {
    fn tick(&mut self, input: f64, keep: f64) -> f64 {
        self.output = input - self.input + keep * self.output;
        self.input = input;
        self.output
    }
}

pub struct SaturatorProcessor {
    controls: Controls,
    needles: Needles,
    sample_rate: f64,
    tilt: [Biquad; 2],
    tone: f64,
    shaper: Oversampled<f64, Shaper>,
    wet: AudioBuffer<f64>,
    dry: Vec<DelayLine<f32>>,
    blockers: Vec<DcBlocker>,
    keep: f64,
    gain: SmoothedValue,
    mix: SmoothedValue,
    needle: [Ballistics; 2],
}

fn shaper(factor: usize) -> Result<Oversampled<f64, Shaper>, DspError> {
    let shaper = Shaper {
        curve: Curve::Tape,
        drive: SmoothedValue::new(1.0),
        bias: SmoothedValue::new(0.0),
    };
    Oversampled::new(factor, OversamplingFilter::LinearPhase, shaper)
}

fn tilt(sample_rate: f64, tone: f64) -> [BiquadCoefficients; 2] {
    let at = |tone: f64| {
        let shelf = BiquadCoefficients::high_shelf(sample_rate, TILT_CENTRE, TILT_Q, tone);
        let gain = decibels_to_gain(-tone / 2.0);
        shelf.map_or(BiquadCoefficients::IDENTITY, |shelf| BiquadCoefficients {
            b0: shelf.b0 * gain,
            b1: shelf.b1 * gain,
            b2: shelf.b2 * gain,
            ..shelf
        })
    };
    [at(tone), at(-tone)]
}

impl SaturatorProcessor {
    pub(crate) fn new(controls: Controls, needles: Needles) -> Self {
        Self {
            controls,
            needles,
            sample_rate: 48_000.0,
            tilt: [0, 1].map(|_| Biquad::new(BiquadCoefficients::IDENTITY)),
            tone: 0.0,
            shaper: shaper(1).expect("1 is a valid factor"),
            wet: AudioBuffer::default(),
            dry: Vec::new(),
            blockers: Vec::new(),
            keep: 0.0,
            gain: SmoothedValue::new(1.0),
            mix: SmoothedValue::new(1.0),
            needle: Default::default(),
        }
    }

    fn update(&mut self) {
        let drive = decibels_to_gain(self.controls.drive.get());
        let bias = self.controls.bias.get() / 100.0 * MOST_BIAS;
        let curve = self.controls.curve.get();
        self.shaper.inner.curve = curve;
        self.shaper.inner.drive.set_target(drive);
        self.shaper.inner.bias.set_target(bias);
        let automatic = if self.controls.auto_gain.get() {
            automatic_gain(curve, drive, bias)
        } else {
            1.0
        };
        self.gain
            .set_target(automatic * decibels_to_gain(self.controls.output.get()));
        let is_on = !self.controls.bypass.get();
        self.mix
            .set_target(f64::from(u8::from(is_on)) * self.controls.mix.get() / 100.0);
        let tone = self.controls.tone.get();
        if tone != self.tone {
            self.tone = tone;
            for (filter, new) in self.tilt.iter_mut().zip(tilt(self.sample_rate, tone)) {
                filter.set_coefficients(new);
            }
        }
    }
}

impl AudioProcessor for SaturatorProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        self.shaper = shaper(match self.controls.oversampling.get() {
            Quality::One => 1,
            Quality::Two => 2,
            Quality::Four => 4,
            Quality::Eight => 8,
        })?;
        self.shaper.prepare(spec)?;
        self.tone = self.controls.tone.get();
        self.tilt = tilt(setup.sample_rate, self.tone).map(Biquad::new);
        for filter in &mut self.tilt {
            Processor::<f64>::prepare(filter, spec)?;
        }
        self.wet = AudioBuffer::new(channels, setup.max_frames);
        self.dry =
            vec![DelayLine::new(self.shaper.latency(), Interpolation::ZeroOrderHold); channels];
        self.blockers = vec![DcBlocker::default(); channels];
        self.keep = (-TAU * DC_CUTOFF / setup.sample_rate).exp();
        self.gain.prepare(setup.sample_rate, SMOOTHING);
        self.mix.prepare(setup.sample_rate, SMOOTHING);
        self.needle
            .iter_mut()
            .for_each(|needle| needle.set(setup.sample_rate, VU_SECONDS, VU_SECONDS));
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.shaper.reset();
        self.tilt.iter_mut().for_each(Processor::<f64>::reset);
        self.dry.iter_mut().for_each(DelayLine::reset);
        self.needle.iter_mut().for_each(|needle| needle.reset(0.0));
        self.update();
        let shaper = &mut self.shaper.inner;
        for value in [
            &mut shaper.drive,
            &mut shaper.bias,
            &mut self.gain,
            &mut self.mix,
        ] {
            value.finish();
        }
        self.blockers.fill(DcBlocker::default());
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.update();
        let frames = block.audio.frames();
        let channels = block.audio.channel_count().min(self.dry.len());
        if self.wet.set_frames(frames).is_err() {
            return;
        }
        for channel in 0..channels {
            let input = block.audio.channel(channel);
            let peak = input.iter().fold(0.0, |peak: f32, x| peak.max(x.abs()));
            self.needles.push_peak(peak);
            for (wet, &dry) in self.wet.channel_mut(channel).iter_mut().zip(input) {
                *wet = f64::from(dry);
            }
        }
        let [before, after] = &mut self.tilt;
        before.process(&mut ProcessContext::replacing(&mut self.wet));
        self.shaper
            .process(&mut ProcessContext::replacing(&mut self.wet));
        for (channel, blocker) in self.blockers.iter_mut().enumerate() {
            for sample in self.wet.channel_mut(channel) {
                *sample = blocker.tick(*sample, self.keep);
            }
        }
        after.process(&mut ProcessContext::replacing(&mut self.wet));
        let latency = self.shaper.latency() as f64;
        for frame in 0..frames {
            let (gain, mix) = (self.gain.tick(), self.mix.tick());
            for channel in 0..channels {
                let sample = &mut block.audio.channel_mut(channel)[frame];
                self.dry[channel].push(*sample);
                let dry = self.dry[channel].read(latency);
                *sample = if mix == 0.0 {
                    dry
                } else {
                    let wet = self.wet.channel(channel)[frame] * gain;
                    (f64::from(dry) * (1.0 - mix) + wet * mix) as f32
                };
                if let Some(needle) = self.needle.get_mut(channel) {
                    needle.tick(f64::from(sample.abs()));
                }
            }
        }
        for (slot, needle) in self.needle.iter().enumerate() {
            let source = if slot < channels {
                needle
            } else {
                &self.needle[0]
            };
            // A VU needle shows the mean of the absolute value, marked so that a sine wave reads
            // its peak level.
            let level = gain_to_decibels(source.level() * TAU / 4.0) - ZERO_VU;
            self.needles.write(slot, level.max(QUIETEST_VU) as f32);
        }
    }

    fn latency(&self) -> u32 {
        self.shaper.latency() as u32
    }
}

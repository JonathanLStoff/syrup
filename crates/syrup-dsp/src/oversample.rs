use core::f64::consts::PI;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, Sample, SubBlock, vector};

use crate::math::snap_to_zero;
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OversamplingFilter {
    /// Keeps the phase intact, at the cost of latency.
    #[default]
    LinearPhase,
    /// Adds almost no latency but shifts the phase near the top of the range.
    LowLatency,
}

const FIR_TAPS: usize = 95;
const FIR_SIDE: usize = FIR_TAPS.div_ceil(2);

/// The odd-indexed taps of a half-band low-pass. The even ones are zero except the centre.
fn half_band() -> Vec<f64> {
    let centre = (FIR_TAPS / 2) as f64;
    let beta = 9.0;
    let bessel = |x: f64| {
        let (mut term, mut total) = (1.0, 1.0);
        for step in 1..40 {
            term *= (x / (2.0 * f64::from(step))).powi(2);
            total += term;
        }
        total
    };
    let mut taps: Vec<f64> = (0..FIR_TAPS)
        .step_by(2)
        .map(|index| {
            let offset = index as f64 - centre;
            let window =
                bessel(beta * (1.0 - (offset / (centre + 1.0)).powi(2)).sqrt()) / bessel(beta);
            (PI * offset / 2.0).sin() / (PI * offset) * window
        })
        .collect();
    let total: f64 = taps.iter().sum();
    for tap in &mut taps {
        *tap *= 0.5 / total;
    }
    taps
}

#[derive(Clone, Debug)]
struct History<S> {
    samples: Vec<S>,
    length: usize,
    position: usize,
}

impl<S: Sample> History<S> {
    fn new(length: usize) -> Self {
        Self {
            samples: vec![S::ZERO; length * 2],
            length,
            position: 0,
        }
    }

    #[inline]
    fn push(&mut self, sample: S) -> &[S] {
        self.samples[self.position] = sample;
        self.samples[self.position + self.length] = sample;
        self.position = (self.position + 1) % self.length;
        &self.samples[self.position..self.position + self.length]
    }

    fn reset(&mut self) {
        self.samples.fill(S::ZERO);
        self.position = 0;
    }
}

const SECTIONS: usize = 5;
const TRANSITION: f64 = 0.04;

/// Elliptic half-band all-pass coefficients, for the even and odd branches.
fn all_pass_pair() -> [[f64; SECTIONS]; 2] {
    let k = ((1.0 - 2.0 * TRANSITION) * PI / 4.0).tan().powi(2);
    let root = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let q = e + 2.0 * e.powi(5) + 15.0 * e.powi(9) + 150.0 * e.powi(13);
    let order = (SECTIONS * 4 + 1) as f64;
    let mut branches = [[0.0; SECTIONS]; 2];
    for index in 0..SECTIONS * 2 {
        let place = (index + 1) as f64 * PI / order;
        let (mut top, mut bottom) = (0.0, 0.5);
        for term in 0..12i32 {
            let sign = if term % 2 == 0 { 1.0 } else { -1.0 };
            top += sign * q.powi(term * (term + 1)) * (f64::from(2 * term + 1) * place).sin();
            if term > 0 {
                bottom += sign * q.powi(term * term) * (f64::from(2 * term) * place).cos();
            }
        }
        let w = (q.powf(0.25) * top / bottom).powi(2);
        let x = ((1.0 - w * k) * (1.0 - w / k)).sqrt() / (1.0 + w);
        branches[index % 2][index / 2] = (1.0 - x) / (1.0 + x);
    }
    branches
}

#[derive(Clone, Copy, Debug, Default)]
struct AllPassChain {
    state: [[f64; 2]; SECTIONS],
}

impl AllPassChain {
    #[inline]
    fn tick(&mut self, coefficients: &[f64; SECTIONS], input: f64) -> f64 {
        let mut signal = input;
        for (state, coefficient) in self.state.iter_mut().zip(coefficients) {
            let output = coefficient * (signal - state[1]) + state[0];
            *state = [snap_to_zero(signal), snap_to_zero(output)];
            signal = output;
        }
        signal
    }
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
enum Stage<S> {
    Fir {
        taps: Vec<S>,
        up: History<S>,
        up_centre: History<S>,
        down: History<S>,
        down_centre: History<S>,
    },
    Iir {
        coefficients: [[f64; SECTIONS]; 2],
        up: [AllPassChain; 2],
        down: [AllPassChain; 2],
        held: f64,
    },
}

impl<S: Sample> Stage<S> {
    fn new(filter: OversamplingFilter) -> Self {
        match filter {
            OversamplingFilter::LinearPhase => Self::Fir {
                taps: half_band().into_iter().map(S::from_f64).collect(),
                up: History::new(FIR_SIDE),
                up_centre: History::new(FIR_SIDE / 2),
                down: History::new(FIR_SIDE),
                down_centre: History::new(FIR_SIDE / 2 + 1),
            },
            OversamplingFilter::LowLatency => Self::Iir {
                coefficients: all_pass_pair(),
                up: [AllPassChain::default(); 2],
                down: [AllPassChain::default(); 2],
                held: 0.0,
            },
        }
    }

    fn up(&mut self, input: &[S], output: &mut [S]) {
        match self {
            Self::Fir {
                taps,
                up,
                up_centre,
                ..
            } => {
                for (&sample, pair) in input.iter().zip(output.chunks_exact_mut(2)) {
                    let filtered = vector::dot(up.push(sample), taps);
                    pair[0] = filtered + filtered;
                    pair[1] = up_centre.push(sample)[0];
                }
            }
            Self::Iir {
                coefficients, up, ..
            } => {
                for (&sample, pair) in input.iter().zip(output.chunks_exact_mut(2)) {
                    let sample = sample.to_f64();
                    pair[0] = S::from_f64(up[0].tick(&coefficients[0], sample));
                    pair[1] = S::from_f64(up[1].tick(&coefficients[1], sample));
                }
            }
        }
    }

    fn down(&mut self, input: &[S], output: &mut [S]) {
        match self {
            Self::Fir {
                taps,
                down,
                down_centre,
                ..
            } => {
                for (pair, sample) in input.chunks_exact(2).zip(output) {
                    let centre = down_centre.push(pair[1])[0];
                    *sample = vector::dot(down.push(pair[0]), taps) + centre * S::from_f64(0.5);
                }
            }
            Self::Iir {
                coefficients,
                down,
                held,
                ..
            } => {
                for (pair, sample) in input.chunks_exact(2).zip(output) {
                    let direct = down[0].tick(&coefficients[0], pair[0].to_f64());
                    let delayed = down[1].tick(&coefficients[1], *held);
                    *held = pair[1].to_f64();
                    *sample = S::from_f64(0.5 * (direct + delayed));
                }
            }
        }
    }

    fn reset(&mut self) {
        match self {
            Self::Fir {
                up,
                up_centre,
                down,
                down_centre,
                ..
            } => {
                for history in [up, up_centre, down, down_centre] {
                    history.reset();
                }
            }
            Self::Iir { up, down, held, .. } => {
                *up = [AllPassChain::default(); 2];
                *down = [AllPassChain::default(); 2];
                *held = 0.0;
            }
        }
    }
}

/// Runs another processor at 2, 4, 8 or 16 times the sample rate.
#[derive(Clone, Debug)]
pub struct Oversampled<S: Sample, P> {
    pub inner: P,
    doublings: usize,
    filter: OversamplingFilter,
    stages: Vec<Vec<Stage<S>>>,
    buffers: Vec<AudioBuffer<S>>,
    alignment: Vec<History<S>>,
    latency: usize,
}

impl<S: Sample, P: Processor<S>> Oversampled<S, P> {
    /// `factor` must be 1, 2, 4, 8 or 16.
    pub fn new(factor: usize, filter: OversamplingFilter, inner: P) -> Result<Self, DspError> {
        if !matches!(factor, 1 | 2 | 4 | 8 | 16) {
            return Err(DspError::Parameter {
                name: "factor",
                value: factor as f64,
            });
        }
        Ok(Self {
            inner,
            doublings: factor.trailing_zeros() as usize,
            filter,
            stages: Vec::new(),
            buffers: Vec::new(),
            alignment: Vec::new(),
            latency: 0,
        })
    }

    pub fn factor(&self) -> usize {
        1 << self.doublings
    }

    /// The delay of the filters, in samples at the highest rate.
    fn filter_delay(&self) -> usize {
        match self.filter {
            OversamplingFilter::LinearPhase => (FIR_TAPS - 1) * (self.factor() - 1),
            OversamplingFilter::LowLatency => 0,
        }
    }
}

impl<S: Sample, P: Processor<S>> Processor<S> for Oversampled<S, P> {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.stages = (0..self.doublings)
            .map(|_| {
                (0..spec.channels)
                    .map(|_| Stage::new(self.filter))
                    .collect()
            })
            .collect();
        self.buffers = (0..self.doublings)
            .map(|stage| AudioBuffer::new(spec.channels, spec.max_frames << (stage + 1)))
            .collect();
        self.inner.prepare(ProcessSpec {
            sample_rate: spec.sample_rate * self.factor() as f64,
            max_frames: spec.max_frames << self.doublings,
            channels: spec.channels,
        })?;
        let delay = self.filter_delay() + self.inner.latency();
        self.latency = delay.div_ceil(self.factor());
        let padding = self.latency * self.factor() - delay;
        self.alignment = (0..spec.channels)
            .map(|_| History::new(padding + 1))
            .collect();
        Ok(())
    }

    /// # Panics
    ///
    /// Panics if the block is longer than the prepared maximum.
    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        if self.doublings == 0 {
            self.inner.process(context);
            return;
        }
        let block = context.block();
        let frames = block.frames();
        let channels = block.channel_count().min(self.stages[0].len());
        for stage in 0..self.doublings {
            let length = frames << stage;
            let (lower, upper) = self.buffers.split_at_mut(stage);
            let filters = self.stages[stage].iter_mut().enumerate();
            for (channel, filter) in filters.take(channels) {
                let input = match lower.last() {
                    Some(buffer) => buffer.channel(channel),
                    None => block.channel(channel),
                };
                let output = &mut upper[0].channel_mut(channel)[..length * 2];
                filter.up(&input[..length], output);
            }
        }
        let top = &mut self.buffers[self.doublings - 1];
        if let Ok(mut high) = SubBlock::new(top, 0..frames << self.doublings) {
            self.inner
                .process(&mut ProcessContext::replacing(&mut high));
        }
        for (channel, line) in self.alignment.iter_mut().enumerate().take(channels) {
            if line.length > 1 {
                for sample in &mut top.channel_mut(channel)[..frames << self.doublings] {
                    *sample = line.push(*sample)[0];
                }
            }
        }
        for stage in (0..self.doublings).rev() {
            let length = frames << stage;
            let (lower, upper) = self.buffers.split_at_mut(stage);
            let filters = self.stages[stage].iter_mut().enumerate();
            for (channel, filter) in filters.take(channels) {
                let input = &upper[0].channel(channel)[..length * 2];
                let output = match lower.last_mut() {
                    Some(buffer) => buffer.channel_mut(channel),
                    None => block.channel_mut(channel),
                };
                filter.down(input, &mut output[..length]);
            }
        }
    }

    fn reset(&mut self) {
        self.stages.iter_mut().flatten().for_each(Stage::reset);
        self.alignment.iter_mut().for_each(History::reset);
        self.inner.reset();
    }

    fn latency(&self) -> usize {
        self.latency
    }
}

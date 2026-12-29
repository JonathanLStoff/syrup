use std::collections::VecDeque;
use std::f64::consts::PI;

use syrup_audio_basics::{ChannelSet, Speaker};

use crate::biquad::{BiquadCoefficients, tick};
use crate::{DspError, math::snap_to_zero};

/// How many tenths of a second make up a block of each measurement.
const MOMENTARY: usize = 4;
const SHORT_TERM: usize = 30;
/// Quieter blocks do not count for the whole.
const GATE: f64 = -70.0;
const LOUDEST: f64 = 30.0;
const BINS_PER_UNIT: f64 = 10.0;
const BINS: usize = ((LOUDEST - GATE) * BINS_PER_UNIT) as usize;

/// Measures loudness as ITU-R BS.1770 and EBU R 128 describe it.
///
/// It allocates only when it is made. Its memory does not grow with the length of the audio.
#[derive(Clone, Debug)]
pub struct LoudnessMeter {
    channels: Vec<Channel>,
    /// The two parts of the weighting for how people hear.
    filters: [BiquadCoefficients; 2],
    oversampling: Interpolator<TAPS>,
    step_frames: usize,
    filled: usize,
    /// The energy of the last three seconds in steps of a tenth.
    steps: VecDeque<f64>,
    /// Since the last block of the loudness range.
    steps_since_range: usize,
    whole: Histogram,
    range: Histogram,
    loudest_momentary: f64,
    loudest_short_term: f64,
}

#[derive(Clone, Debug)]
struct Channel {
    weight: f64,
    state: [[f64; 2]; 2],
    energy: f64,
    history: [f32; TAPS],
    true_peak: f32,
}

fn decibels(energy: f64) -> f64 {
    -0.691 + 10.0 * energy.log10()
}

impl LoudnessMeter {
    pub fn new(sample_rate: f64, channels: ChannelSet) -> Result<Self, DspError> {
        if !(sample_rate.is_finite() && (8000.0..=1_536_000.0).contains(&sample_rate)) {
            return Err(DspError::SampleRate(sample_rate));
        }
        let speakers: Vec<_> = match channels.speakers() {
            Some(set) => set.iter().map(Some).collect(),
            None => vec![None; channels.channels()],
        };
        let channels = speakers.into_iter().map(|speaker| Channel {
            weight: speaker.map_or(1.0, weight),
            state: [[0.0; 2]; 2],
            energy: 0.0,
            history: [0.0; TAPS],
            true_peak: 0.0,
        });
        Ok(Self {
            channels: channels.collect(),
            filters: [shelf(sample_rate), high_pass(sample_rate)],
            oversampling: Interpolator::new(sample_rate),
            step_frames: (sample_rate / 10.0).round() as usize,
            filled: 0,
            steps: VecDeque::with_capacity(SHORT_TERM),
            steps_since_range: 0,
            whole: Histogram::new(),
            range: Histogram::new(),
            loudest_momentary: f64::NEG_INFINITY,
            loudest_short_term: f64::NEG_INFINITY,
        })
    }

    /// Forgets everything that was measured.
    pub fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.state = [[0.0; 2]; 2];
            channel.energy = 0.0;
            channel.history = [0.0; TAPS];
            channel.true_peak = 0.0;
        }
        self.filled = 0;
        self.steps.clear();
        self.steps_since_range = 0;
        self.whole.clear();
        self.range.clear();
        self.loudest_momentary = f64::NEG_INFINITY;
        self.loudest_short_term = f64::NEG_INFINITY;
    }

    /// Adds samples in the order in which the channels take turns. An incomplete last frame is
    /// ignored.
    pub fn push_interleaved(&mut self, samples: &[f32]) {
        let count = self.channels.len().max(1);
        for frame in samples.chunks_exact(count) {
            for (channel, sample) in self.channels.iter_mut().zip(frame) {
                let sample = if sample.is_finite() { *sample } else { 0.0 };
                channel.history.rotate_right(1);
                channel.history[0] = sample;
                let peak = self.oversampling.peak(&channel.history);
                channel.true_peak = channel.true_peak.max(peak);
                let mut value = f64::from(sample);
                for (filter, state) in self.filters.iter().zip(&mut channel.state) {
                    value = tick(filter, state, value);
                }
                channel.energy += value * value;
            }
            self.filled += 1;
            if self.filled == self.step_frames {
                self.finish_step();
            }
        }
    }

    fn finish_step(&mut self) {
        let mut energy = 0.0;
        for channel in &mut self.channels {
            energy += channel.weight * channel.energy;
            channel.energy = 0.0;
            channel.state = channel.state.map(|state| state.map(snap_to_zero));
        }
        self.filled = 0;
        if self.steps.len() == SHORT_TERM {
            self.steps.pop_front();
        }
        self.steps.push_back(energy / self.step_frames as f64);
        if let Some(energy) = self.block(MOMENTARY) {
            self.whole.add(energy);
            self.loudest_momentary = self.loudest_momentary.max(decibels(energy));
        }
        if let Some(energy) = self.block(SHORT_TERM) {
            self.loudest_short_term = self.loudest_short_term.max(decibels(energy));
            if self.steps_since_range == 0 {
                self.range.add(energy);
            }
            self.steps_since_range = (self.steps_since_range + 1) % 10;
        }
    }

    /// The mean energy of the last steps, once there are enough.
    fn block(&self, steps: usize) -> Option<f64> {
        let skipped = self.steps.len().checked_sub(steps)?;
        let sum: f64 = self.steps.iter().skip(skipped).sum();
        Some(sum / steps as f64)
    }

    /// The loudness of the last 0.4 seconds in LUFS. Silence is negative infinity.
    pub fn momentary(&self) -> f64 {
        self.block(MOMENTARY).map_or(f64::NEG_INFINITY, decibels)
    }

    /// The loudness of the last 3 seconds in LUFS.
    pub fn short_term(&self) -> f64 {
        self.block(SHORT_TERM).map_or(f64::NEG_INFINITY, decibels)
    }

    /// The highest momentary loudness so far.
    pub fn loudest_momentary(&self) -> f64 {
        self.loudest_momentary
    }

    /// The highest short-term loudness so far.
    pub fn loudest_short_term(&self) -> f64 {
        self.loudest_short_term
    }

    /// The loudness of everything so far in LUFS, without the quiet parts.
    pub fn integrated(&self) -> f64 {
        self.whole.above(-10.0).map_or(f64::NEG_INFINITY, decibels)
    }

    /// The loudness range in LU, which is the distance between the quiet and the loud parts.
    pub fn loudness_range(&self) -> f64 {
        self.range.spread(-20.0, 0.1, 0.95)
    }

    /// The highest level between the samples of a channel in decibels, as a converter plays it.
    pub fn true_peak(&self, channel: usize) -> f64 {
        let peak = self.channels.get(channel);
        let peak = peak.map_or(0.0, |channel| channel.true_peak);
        20.0 * f64::from(peak).log10()
    }
}

/// How much a speaker counts. Those at the sides and behind seem louder.
fn weight(speaker: Speaker) -> f64 {
    match speaker {
        Speaker::Lfe | Speaker::Lfe2 => 0.0,
        Speaker::LeftSurround | Speaker::RightSurround | Speaker::LeftSide | Speaker::RightSide => {
            1.41
        }
        _ => 1.0,
    }
}

fn shelf(sample_rate: f64) -> BiquadCoefficients {
    let k = (PI * 1_681.974_450_955_533 / sample_rate).tan();
    let q = 0.707_175_236_955_419_6;
    let high = 10f64.powf(3.999_843_853_973_347 / 20.0);
    let band = high.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    BiquadCoefficients {
        b0: (high + band * k / q + k * k) / a0,
        b1: 2.0 * (k * k - high) / a0,
        b2: (high - band * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

fn high_pass(sample_rate: f64) -> BiquadCoefficients {
    let k = (PI * 38.135_470_876_024_44 / sample_rate).tan();
    let q = 0.500_327_037_323_877_3;
    let a0 = 1.0 + k / q + k * k;
    BiquadCoefficients {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

/// Counts blocks by their loudness, and keeps their exact energy.
#[derive(Clone, Debug)]
struct Histogram {
    bins: Vec<(u64, f64)>,
}

impl Histogram {
    fn new() -> Self {
        Self {
            bins: vec![(0, 0.0); BINS],
        }
    }

    fn clear(&mut self) {
        self.bins.fill((0, 0.0));
    }

    fn bin(loudness: f64) -> usize {
        (((loudness - GATE) * BINS_PER_UNIT).max(0.0) as usize).min(BINS - 1)
    }

    fn add(&mut self, energy: f64) {
        let loudness = decibels(energy);
        if loudness > GATE {
            let (count, sum) = &mut self.bins[Self::bin(loudness)];
            *count += 1;
            *sum += energy;
        }
    }

    fn mean(bins: &[(u64, f64)]) -> Option<f64> {
        let count: u64 = bins.iter().map(|(count, _)| count).sum();
        let sum: f64 = bins.iter().map(|(_, sum)| sum).sum();
        (count > 0).then_some(sum / count as f64)
    }

    /// The bins that are louder than the mean plus `gate`.
    fn gated(&self, gate: f64) -> Option<&[(u64, f64)]> {
        let gate = decibels(Self::mean(&self.bins)?) + gate;
        Some(&self.bins[Self::bin(gate)..])
    }

    fn above(&self, gate: f64) -> Option<f64> {
        Self::mean(self.gated(gate)?)
    }

    fn spread(&self, gate: f64, low: f64, high: f64) -> f64 {
        let Some(bins) = self.gated(gate) else {
            return 0.0;
        };
        let count: u64 = bins.iter().map(|(count, _)| count).sum();
        let place = |part: f64| {
            let wanted = (count.saturating_sub(1) as f64 * part).round() as u64;
            let mut seen = 0;
            let bin = bins.iter().position(|(count, _)| {
                seen += count;
                seen > wanted
            });
            bin.unwrap_or(0) as f64 / BINS_PER_UNIT
        };
        place(high) - place(low)
    }
}

/// The length that the standard uses.
const TAPS: usize = 12;

/// Finds the level between samples.
#[derive(Clone, Debug)]
pub(crate) struct Interpolator<const TAPS: usize> {
    phases: Vec<[f32; TAPS]>,
}

impl<const TAPS: usize> Interpolator<TAPS> {
    /// The history that it needs starts with the latest sample. The peak lies about half of the
    /// history back.
    pub(crate) fn new(sample_rate: f64) -> Self {
        let factor = if sample_rate < 80_000.0 {
            4
        } else if sample_rate < 160_000.0 {
            2
        } else {
            1
        };
        let phase = |phase: usize| {
            let shift = phase as f64 / factor as f64;
            let taps: [f64; TAPS] = std::array::from_fn(|tap| {
                let place = tap as f64 - (TAPS / 2) as f64 + shift;
                let window = 0.5 + 0.5 * (PI * place / (TAPS / 2) as f64).cos();
                if place == 0.0 {
                    1.0
                } else {
                    window * (PI * place).sin() / (PI * place)
                }
            });
            let sum: f64 = taps.iter().sum();
            taps.map(|tap| (tap / sum) as f32)
        };
        Self {
            phases: (1..factor).map(phase).collect(),
        }
    }

    pub(crate) fn peak(&self, history: &[f32; TAPS]) -> f32 {
        let between = self.phases.iter().map(|phase| {
            let pairs = phase.iter().zip(history);
            pairs.map(|(tap, sample)| tap * sample).sum::<f32>().abs()
        });
        between.fold(history[0].abs(), f32::max)
    }
}

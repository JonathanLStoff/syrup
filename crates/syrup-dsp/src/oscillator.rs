use core::f64::consts::{PI, TAU};

use syrup_audio_basics::{ChannelsMut, Sample};

use crate::math::{limit, snap_to_zero};
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Waveform {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
}

/// Rounds off a step of height 2 at phase 0.
fn blep(phase: f64, step: f64) -> f64 {
    if phase < step {
        let t = phase / step;
        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

/// Rounds off a corner at phase 0.
fn blamp(phase: f64, step: f64) -> f64 {
    let curve = |t: f64| t * t * t / 3.0;
    if phase < step {
        curve(1.0 - phase / step)
    } else if phase > 1.0 - step {
        curve(1.0 - (1.0 - phase) / step)
    } else {
        0.0
    }
}

/// An oscillator with reduced aliasing for its built-in shapes.
#[derive(Clone, Debug)]
pub struct Oscillator {
    waveform: Waveform,
    sample_rate: f64,
    frequency: f64,
    phase: f64,
}

impl Oscillator {
    pub fn new(waveform: Waveform, sample_rate: f64) -> Result<Self, DspError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(DspError::SampleRate(sample_rate));
        }
        Ok(Self {
            waveform,
            sample_rate,
            frequency: 440.0,
            phase: 0.0,
        })
    }

    pub fn set_waveform(&mut self, waveform: Waveform) {
        self.waveform = waveform;
    }

    /// Frequencies outside 0 to half the sample rate are moved to the nearest limit.
    pub fn set_frequency(&mut self, frequency: f64) {
        self.frequency = frequency.max(0.0).min(self.sample_rate / 2.0);
    }

    /// Sets the position in the cycle, where 1 is a full cycle.
    pub fn set_phase(&mut self, phase: f64) {
        self.phase = if phase.is_finite() {
            phase.rem_euclid(1.0)
        } else {
            0.0
        };
    }

    fn advance(&mut self) -> (f64, f64) {
        let phase = self.phase;
        let step = self.frequency / self.sample_rate;
        self.phase = (phase + step).fract();
        (phase, step)
    }

    /// The next sample, between about -1 and 1.
    #[inline]
    pub fn tick(&mut self) -> f64 {
        let (phase, step) = self.advance();
        let opposite = (phase + 0.5).fract();
        match self.waveform {
            Waveform::Sine => (TAU * phase).sin(),
            Waveform::Saw => {
                let shifted = opposite;
                2.0 * shifted - 1.0 - blep(shifted, step)
            }
            Waveform::Square => {
                let level = if phase < 0.5 { 1.0 } else { -1.0 };
                level + blep(phase, step) - blep(opposite, step)
            }
            Waveform::Triangle => {
                let place = (phase + 0.25).fract();
                let level = 1.0 - 4.0 * (place - 0.5).abs();
                let half = (place + 0.5).fract();
                level + 4.0 * step * (blamp(place, step) - blamp(half, step))
            }
        }
    }

    /// The next sample of a custom shape, given as a function of the phase from 0 to 1.
    #[inline]
    pub fn tick_with(&mut self, shape: impl Fn(f64) -> f64) -> f64 {
        shape(self.advance().0)
    }
}

/// One cycle stored at several bandwidths, so it can play at any pitch without aliasing.
#[derive(Clone, Debug)]
pub struct Wavetable {
    levels: Vec<Vec<f64>>,
}

impl Wavetable {
    const SIZE: usize = 2048;

    /// Builds a table from harmonics, each a sine and cosine amplitude starting at the
    /// fundamental. At most 1024 harmonics are used.
    pub fn from_harmonics(harmonics: &[(f64, f64)]) -> Self {
        let sines: Vec<f64> = (0..Self::SIZE)
            .map(|index| (TAU * index as f64 / Self::SIZE as f64).sin())
            .collect();
        let quarter = Self::SIZE / 4;
        let mut limit = (Self::SIZE / 2).min(harmonics.len());
        let mut levels = Vec::new();
        loop {
            let mut cycle = vec![0.0; Self::SIZE + 1];
            for (number, &(sine, cosine)) in (1..).zip(&harmonics[..limit]) {
                for (index, value) in cycle[..Self::SIZE].iter_mut().enumerate() {
                    let place = index * number % Self::SIZE;
                    *value += sine * sines[place] + cosine * sines[(place + quarter) % Self::SIZE];
                }
            }
            cycle[Self::SIZE] = cycle[0];
            levels.push(cycle);
            if limit <= 1 {
                return Self { levels };
            }
            limit /= 2;
        }
    }

    /// Builds a table from one recorded cycle.
    pub fn from_cycle(cycle: &[f64]) -> Result<Self, DspError> {
        if cycle.len() < 4 {
            return Err(DspError::Parameter {
                name: "cycle",
                value: cycle.len() as f64,
            });
        }
        let length = cycle.len();
        let count = (length / 2).min(Self::SIZE / 2);
        let harmonics: Vec<(f64, f64)> = (1..=count)
            .map(|number| {
                let scale = if number * 2 == length { 1.0 } else { 2.0 } / length as f64;
                let (mut sine, mut cosine) = (0.0, 0.0);
                for (index, value) in cycle.iter().enumerate() {
                    let (sin, cos) =
                        (TAU * (index * number % length) as f64 / length as f64).sin_cos();
                    sine += value * sin;
                    cosine += value * cos;
                }
                (sine * scale, cosine * scale)
            })
            .collect();
        Ok(Self::from_harmonics(&harmonics))
    }

    /// Reads the cycle at `phase` from 0 to 1, for a pitch of `step` cycles per sample.
    #[inline]
    pub fn get(&self, phase: f64, step: f64) -> f64 {
        let mut level = 0;
        let mut harmonics = (Self::SIZE / 2) as f64;
        while level + 1 < self.levels.len() && harmonics * step > 0.5 {
            level += 1;
            harmonics /= 2.0;
        }
        let cycle = &self.levels[level];
        let place = phase.clamp(0.0, 1.0) * Self::SIZE as f64;
        let index = (place as usize).min(Self::SIZE - 1);
        cycle[index] + (cycle[index + 1] - cycle[index]) * (place - index as f64)
    }
}

/// Applies a function to every sample.
#[derive(Clone, Debug)]
pub struct Waveshaper<F>(pub F);

impl<S: Sample, F: Fn(f64) -> f64 + Send> Processor<S> for Waveshaper<F> {
    fn prepare(&mut self, _spec: ProcessSpec) -> Result<(), DspError> {
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for channel in 0..block.channel_count() {
            for sample in block.channel_mut(channel) {
                *sample = S::from_f64((self.0)(sample.to_f64()));
            }
        }
    }

    fn reset(&mut self) {}
}

/// How the notches of a [`Phaser`] move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sweep {
    #[default]
    Sine,
    Triangle,
    /// Jumps to another random place in each cycle.
    SampleAndHold,
}

impl Sweep {
    /// The place from -1 to 1 after a number of cycles.
    fn at(self, cycles: f64) -> f64 {
        match self {
            Self::Sine => (TAU * cycles).sin(),
            Self::Triangle => {
                let phase = (cycles + 0.25).rem_euclid(1.0);
                1.0 - 4.0 * (phase - 0.5).abs()
            }
            Self::SampleAndHold => {
                let mut bits = (cycles.floor() as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                ((bits ^ (bits >> 31)) >> 11) as f64 / (1u64 << 52) as f64 - 1.0
            }
        }
    }
}

/// The settings of a [`Phaser`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserSettings {
    /// The number of all-pass stages, from 1 to 12.
    pub stages: usize,
    pub rate: f64,
    /// The sweep range in octaves either side of the centre.
    pub depth: f64,
    pub centre: f64,
    /// From -0.95 to 0.95.
    pub feedback: f64,
    pub mix: f64,
    /// The sweep offset between neighbouring channels, where 1 is a full cycle.
    pub spread: f64,
    pub sweep: Sweep,
}

impl PhaserSettings {
    /// The gain in dB at `frequency` while the all-pass filters are at `place`, which comes from
    /// [`Phaser::frequency`].
    pub fn gain_at(&self, frequency: f64, place: f64, sample_rate: f64) -> f64 {
        let multiply =
            |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let divide = |a: (f64, f64), b: (f64, f64)| {
            let size = b.0 * b.0 + b.1 * b.1;
            let (real, imaginary) = multiply(a, (b.0, -b.1));
            (real / size, imaginary / size)
        };
        let angle = TAU * frequency.min(sample_rate / 2.0) / sample_rate;
        let delay = (angle.cos(), -angle.sin());
        let c = coefficient(place, sample_rate);
        let stage = divide((c + delay.0, delay.1), (1.0 + c * delay.0, c * delay.1));
        let chain = (0..self.stages).fold((1.0, 0.0), |chain, _| multiply(chain, stage));
        let back = multiply(chain, delay);
        let back = (1.0 - self.feedback * back.0, -self.feedback * back.1);
        let wet = divide(chain, back);
        let real = 1.0 - self.mix + self.mix * wet.0;
        let imaginary = self.mix * wet.1;
        10.0 * (real * real + imaginary * imaginary).max(1e-20).log10()
    }
}

fn coefficient(place: f64, sample_rate: f64) -> f64 {
    let t = (PI * place / sample_rate).tan();
    (t - 1.0) / (t + 1.0)
}

impl Default for PhaserSettings {
    fn default() -> Self {
        Self {
            stages: 6,
            rate: 0.5,
            depth: 1.0,
            centre: 1000.0,
            feedback: 0.3,
            mix: 0.5,
            spread: 0.25,
            sweep: Sweep::Sine,
        }
    }
}

const MAX_STAGES: usize = 12;

/// How long a jump of [`Sweep::SampleAndHold`] takes in seconds, so that it does not click.
const GLIDE: f64 = 0.005;

/// A chain of all-pass filters that sweeps up and down.
#[derive(Clone, Debug, Default)]
pub struct Phaser {
    settings: PhaserSettings,
    sample_rate: f64,
    cycles: f64,
    glide: f64,
    lanes: Vec<Lane>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    stages: [f64; MAX_STAGES],
    last: f64,
    held: f64,
    place: f64,
}

impl Phaser {
    pub fn new(settings: PhaserSettings) -> Self {
        let mut phaser = Self::default();
        phaser.set(settings);
        phaser
    }

    /// Settings outside their range are moved to the nearest limit.
    pub fn set(&mut self, settings: PhaserSettings) {
        self.settings = PhaserSettings {
            stages: settings.stages.clamp(1, MAX_STAGES),
            rate: settings.rate.max(0.0),
            depth: settings.depth.max(0.0),
            centre: settings.centre.max(1.0),
            feedback: limit(settings.feedback, -0.95, 0.95),
            mix: limit(settings.mix, 0.0, 1.0),
            spread: settings.spread,
            sweep: settings.sweep,
        };
    }

    /// Where the all-pass filters of a channel are now, in hertz.
    pub fn frequency(&self, channel: usize) -> f64 {
        let lane = self.lanes.get(channel);
        lane.map_or(self.settings.centre, |lane| lane.place)
    }

    /// Changes one frame of a block. The settings may change between frames.
    pub fn tick<S: Sample>(&mut self, block: &mut dyn ChannelsMut<S>, frame: usize) {
        let settings = self.settings;
        let channels = block.channel_count();
        for (channel, lane) in self.lanes.iter_mut().enumerate().take(channels) {
            let cycles = self.cycles + settings.spread * channel as f64;
            let mut sweep = settings.sweep.at(cycles);
            if settings.sweep == Sweep::SampleAndHold {
                sweep = lane.held + (sweep - lane.held) * self.glide;
            }
            lane.held = sweep;
            lane.place = (settings.centre * (sweep * settings.depth).exp2())
                .clamp(10.0, self.sample_rate * 0.49);
            let coefficient = coefficient(lane.place, self.sample_rate);
            let sample = &mut block.channel_mut(channel)[frame];
            let dry = sample.to_f64();
            let mut wet = dry + lane.last * settings.feedback;
            for memory in &mut lane.stages[..settings.stages] {
                let output = coefficient * wet + *memory;
                *memory = snap_to_zero(wet - coefficient * output);
                wet = output;
            }
            lane.last = wet;
            *sample = S::from_f64(dry + (wet - dry) * settings.mix);
        }
        self.cycles += settings.rate / self.sample_rate;
    }
}

impl<S: Sample> Processor<S> for Phaser {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.glide = 1.0 - (-1.0 / (GLIDE * spec.sample_rate)).exp();
        self.lanes = vec![Lane::default(); spec.channels];
        Processor::<S>::reset(self);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for frame in 0..block.frames() {
            self.tick(block, frame);
        }
    }

    fn reset(&mut self) {
        let settings = self.settings;
        for (channel, lane) in self.lanes.iter_mut().enumerate() {
            let held = settings.sweep.at(settings.spread * channel as f64);
            *lane = Lane {
                held,
                place: settings.centre * (held * settings.depth).exp2(),
                ..Lane::default()
            };
        }
        self.cycles = 0.0;
    }
}

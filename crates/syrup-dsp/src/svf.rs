use core::f64::consts::PI;

use syrup_audio_basics::Sample;

use crate::math::{fast_tanh, snap_to_zero};
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

fn check(name: &'static str, value: f64, valid: bool) -> Result<f64, DspError> {
    if valid && value.is_finite() {
        Ok(value)
    } else {
        Err(DspError::Parameter { name, value })
    }
}

fn warp(frequency: f64, sample_rate: f64) -> f64 {
    (PI * (frequency / sample_rate).min(0.499)).tan()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    #[default]
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

/// The outputs of a state-variable filter for one sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfOutputs {
    pub low: f64,
    pub band: f64,
    pub high: f64,
}

/// A 12 dB per octave zero-delay filter that stays stable under fast modulation.
#[derive(Clone, Debug)]
pub struct StateVariableFilter {
    mode: FilterMode,
    frequency: f64,
    q: f64,
    sample_rate: f64,
    g: f64,
    state: Vec<[f64; 2]>,
}

impl StateVariableFilter {
    pub fn new(mode: FilterMode, frequency: f64, q: f64) -> Result<Self, DspError> {
        Ok(Self {
            mode,
            frequency: check("frequency", frequency, frequency > 0.0)?,
            q: check("q", q, q > 0.0)?,
            sample_rate: 0.0,
            g: 0.0,
            state: Vec::new(),
        })
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        self.mode = mode;
    }

    pub fn set_frequency(&mut self, frequency: f64) -> Result<(), DspError> {
        self.frequency = check("frequency", frequency, frequency > 0.0)?;
        if self.sample_rate > 0.0 {
            self.g = warp(self.frequency, self.sample_rate);
        }
        Ok(())
    }

    pub fn set_q(&mut self, q: f64) -> Result<(), DspError> {
        self.q = check("q", q, q > 0.0)?;
        Ok(())
    }

    /// Filters one sample of a prepared channel. Every output is available at once.
    #[inline]
    pub fn tick(&mut self, channel: usize, input: f64) -> SvfOutputs {
        let g = self.g;
        let damping = 1.0 / self.q;
        let state = &mut self.state[channel];
        let high = (input - (damping + g) * state[0] - state[1]) / (1.0 + damping * g + g * g);
        let band_step = g * high;
        let band = band_step + state[0];
        let low_step = g * band;
        let low = low_step + state[1];
        *state = [snap_to_zero(band + band_step), snap_to_zero(low + low_step)];
        SvfOutputs { low, band, high }
    }
}

impl<S: Sample> Processor<S> for StateVariableFilter {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.g = warp(self.frequency, self.sample_rate);
        self.state.clear();
        self.state.resize(spec.channels, [0.0; 2]);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        let damping = 1.0 / self.q;
        for channel in 0..block.channel_count().min(self.state.len()) {
            for sample in block.channel_mut(channel) {
                let out = self.tick(channel, sample.to_f64());
                *sample = S::from_f64(match self.mode {
                    FilterMode::LowPass => out.low,
                    FilterMode::HighPass => out.high,
                    FilterMode::BandPass => out.band * damping,
                    FilterMode::Notch => out.low + out.high,
                });
            }
        }
    }

    fn reset(&mut self) {
        self.state.fill([0.0; 2]);
    }
}

/// A 24 dB per octave filter modeled on a transistor ladder, with saturation in every stage.
///
/// It self-oscillates as resonance nears 1, and its output stays bounded.
#[derive(Clone, Debug)]
pub struct LadderFilter {
    frequency: f64,
    resonance: f64,
    drive: f64,
    sample_rate: f64,
    gain: f64,
    state: Vec<[f64; 4]>,
}

impl LadderFilter {
    const SOLVER_STEPS: usize = 3;
    const MAX_FEEDBACK: f64 = 4.2;

    /// `resonance` runs from 0 to 1 and `drive` is a linear gain.
    pub fn new(frequency: f64, resonance: f64, drive: f64) -> Result<Self, DspError> {
        Ok(Self {
            frequency: check("frequency", frequency, frequency > 0.0)?,
            resonance: check("resonance", resonance, (0.0..=1.0).contains(&resonance))?,
            drive: check("drive", drive, drive > 0.0)?,
            sample_rate: 0.0,
            gain: 0.0,
            state: Vec::new(),
        })
    }

    fn update(&mut self) {
        let g = warp(self.frequency, self.sample_rate);
        self.gain = g / (1.0 + g);
    }

    pub fn set_frequency(&mut self, frequency: f64) -> Result<(), DspError> {
        self.frequency = check("frequency", frequency, frequency > 0.0)?;
        if self.sample_rate > 0.0 {
            self.update();
        }
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), DspError> {
        self.resonance = check("resonance", resonance, (0.0..=1.0).contains(&resonance))?;
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), DspError> {
        self.drive = check("drive", drive, drive > 0.0)?;
        Ok(())
    }

    /// Low-pass filters one sample of a prepared channel.
    #[inline]
    pub fn tick(&mut self, channel: usize, input: f64) -> f64 {
        self.solve(channel, input).1[3] / self.drive
    }

    /// Filters one sample of a prepared channel with a mix of the four stages, like the
    /// multimode filters of analog synthesizers. Low-pass and high-pass fall by 24 dB per octave
    /// and band-pass by 12 dB on each side.
    #[inline]
    pub fn tick_mode(&mut self, channel: usize, input: f64, mode: FilterMode) -> f64 {
        let (start, [one, two, three, four]) = self.solve(channel, input);
        let mix = match mode {
            FilterMode::LowPass => four,
            FilterMode::HighPass => start - 4.0 * (one + three) + 6.0 * two + four,
            FilterMode::BandPass => 4.0 * (two - 2.0 * three + four),
            FilterMode::Notch => start - 2.0 * (one - two),
        };
        mix / self.drive
    }

    /// The saturated input of the first stage, and the output of every stage.
    #[inline]
    fn solve(&mut self, channel: usize, input: f64) -> (f64, [f64; 4]) {
        let g = self.gain;
        let feedback = self.resonance * Self::MAX_FEEDBACK;
        let state = &mut self.state[channel];
        let input = input * self.drive;
        let held = 1.0 - g;
        let memory = held * (state[3] + g * (state[2] + g * (state[1] + g * state[0])));
        let mut output = (g.powi(4) * input + memory) / (1.0 + feedback * g.powi(4));
        let mut stages = [0.0; 4];
        let mut start = 0.0;
        for _ in 0..Self::SOLVER_STEPS {
            start = fast_tanh(input - feedback * output);
            let mut signal = start;
            for (stage, &memory) in stages.iter_mut().zip(state.iter()) {
                *stage = g * signal + held * memory;
                signal = fast_tanh(*stage);
            }
            output = 0.5 * (output + stages[3]);
        }
        for (memory, stage) in state.iter_mut().zip(stages) {
            *memory = snap_to_zero((2.0 * stage - *memory).clamp(-4.0, 4.0));
        }
        (start, stages)
    }
}

impl<S: Sample> Processor<S> for LadderFilter {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.update();
        self.state.clear();
        self.state.resize(spec.channels, [0.0; 4]);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for channel in 0..block.channel_count().min(self.state.len()) {
            for sample in block.channel_mut(channel) {
                *sample = S::from_f64(self.tick(channel, sample.to_f64()));
            }
        }
    }

    fn reset(&mut self) {
        self.state.fill([0.0; 4]);
    }
}

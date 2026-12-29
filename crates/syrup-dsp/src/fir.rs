use core::f64::consts::{PI, TAU};

use syrup_audio_basics::{Sample, vector};

use crate::{DspError, ProcessContext, ProcessSpec, Processor};

/// Designs a linear-phase low-pass with a Blackman window and unity gain at 0 Hz.
pub fn design_low_pass(
    sample_rate: f64,
    frequency: f64,
    taps: usize,
) -> Result<Vec<f64>, DspError> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(DspError::SampleRate(sample_rate));
    }
    if !frequency.is_finite() || frequency <= 0.0 || frequency >= sample_rate / 2.0 {
        return Err(DspError::Parameter {
            name: "frequency",
            value: frequency,
        });
    }
    if taps < 3 || taps % 2 == 0 {
        return Err(DspError::Parameter {
            name: "taps",
            value: taps as f64,
        });
    }
    let centre = (taps - 1) as f64 / 2.0;
    let cutoff = TAU * frequency / sample_rate;
    let mut coefficients: Vec<f64> = (0..taps)
        .map(|index| {
            let offset = index as f64 - centre;
            let ideal = if offset == 0.0 {
                cutoff / PI
            } else {
                (cutoff * offset).sin() / (PI * offset)
            };
            let phase = TAU * index as f64 / (taps - 1) as f64;
            ideal * (0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos())
        })
        .collect();
    let total: f64 = coefficients.iter().sum();
    for coefficient in &mut coefficients {
        *coefficient /= total;
    }
    Ok(coefficients)
}

fn is_symmetric(coefficients: &[f64]) -> bool {
    let largest = coefficients
        .iter()
        .fold(0.0f64, |peak, value| peak.max(value.abs()));
    coefficients
        .iter()
        .zip(coefficients.iter().rev())
        .all(|(left, right)| (left - right).abs() <= largest * 1.0e-9)
}

/// A direct finite impulse response filter.
#[derive(Clone, Debug)]
pub struct Fir<S: Sample> {
    reversed: Vec<S>,
    history: Vec<S>,
    channels: usize,
    position: usize,
    symmetric: bool,
}

impl<S: Sample> Fir<S> {
    pub fn new(coefficients: &[f64]) -> Result<Self, DspError> {
        if coefficients.is_empty() {
            return Err(DspError::Parameter {
                name: "coefficients",
                value: 0.0,
            });
        }
        if let Some(&value) = coefficients.iter().find(|value| !value.is_finite()) {
            return Err(DspError::Parameter {
                name: "coefficients",
                value,
            });
        }
        Ok(Self {
            reversed: coefficients
                .iter()
                .rev()
                .map(|&value| S::from_f64(value))
                .collect(),
            history: Vec::new(),
            channels: 0,
            position: 0,
            symmetric: is_symmetric(coefficients),
        })
    }
}

impl<S: Sample> Processor<S> for Fir<S> {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.channels = spec.channels;
        self.position = 0;
        self.history.clear();
        self.history
            .resize(self.reversed.len() * 2 * spec.channels, S::ZERO);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        let taps = self.reversed.len();
        let channels = block.channel_count().min(self.channels);
        for (index, history) in self
            .history
            .chunks_exact_mut(taps * 2)
            .enumerate()
            .take(channels)
        {
            let mut position = self.position;
            for sample in block.channel_mut(index) {
                history[position] = *sample;
                history[position + taps] = *sample;
                position = (position + 1) % taps;
                *sample = vector::dot(&history[position..position + taps], &self.reversed);
            }
        }
        self.position = (self.position + block.frames()) % taps;
    }

    fn reset(&mut self) {
        self.history.fill(S::ZERO);
        self.position = 0;
    }

    fn latency(&self) -> usize {
        if self.symmetric {
            (self.reversed.len() - 1) / 2
        } else {
            0
        }
    }
}

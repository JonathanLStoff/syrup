use syrup_audio_basics::{Channels, ChannelsMut, Interpolation, Sample, catmull_rom, lagrange};

use crate::math::limit;

/// A delay line for one channel, with fractional read positions.
#[derive(Clone, Debug)]
pub struct DelayLine<S: Sample> {
    memory: Vec<S>,
    mask: usize,
    position: usize,
    interpolation: Interpolation,
}

impl<S: Sample> DelayLine<S> {
    /// Windowed sinc is not offered here and reads as Lagrange.
    pub fn new(max_delay: usize, interpolation: Interpolation) -> Self {
        let size = (max_delay + 4).next_power_of_two();
        Self {
            memory: vec![S::ZERO; size],
            mask: size - 1,
            position: 0,
            interpolation,
        }
    }

    pub fn max_delay(&self) -> usize {
        self.memory.len() - 4
    }

    #[inline]
    pub fn push(&mut self, sample: S) {
        self.position = (self.position + 1) & self.mask;
        self.memory[self.position] = sample;
    }

    #[inline]
    fn at(&self, delay: usize) -> S {
        self.memory[self.position.wrapping_sub(delay) & self.mask]
    }

    /// Reads `delay` samples back, where 0 is the newest sample.
    /// Delays outside the line are moved to the nearest limit.
    #[inline]
    pub fn read(&self, delay: f64) -> S {
        let delay = delay.max(0.0).min(self.max_delay() as f64);
        let whole = delay as usize;
        let fraction = delay - whole as f64;
        match self.interpolation {
            Interpolation::ZeroOrderHold => self.at(whole),
            _ if whole == 0 || self.interpolation == Interpolation::Linear => {
                self.at(whole) + (self.at(whole + 1) - self.at(whole)) * S::from_f64(fraction)
            }
            kind => {
                let points = [
                    self.at(whole - 1),
                    self.at(whole),
                    self.at(whole + 1),
                    self.at(whole + 2),
                ];
                if kind == Interpolation::CatmullRom {
                    catmull_rom(points, fraction)
                } else {
                    lagrange(points, fraction)
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.memory.fill(S::ZERO);
    }
}

/// Blends a processed signal with the original, delaying the original to match.
#[derive(Clone, Debug)]
pub struct DryWetMixer<S: Sample> {
    lines: Vec<DelayLine<S>>,
    dry: Vec<Vec<S>>,
    latency: usize,
    mix: f64,
    /// The mix at the end of the last block.
    applied: Option<f64>,
}

impl<S: Sample> DryWetMixer<S> {
    pub fn new(channels: usize, max_frames: usize, max_latency: usize) -> Self {
        Self {
            lines: vec![DelayLine::new(max_latency, Interpolation::ZeroOrderHold); channels],
            dry: vec![vec![S::ZERO; max_frames]; channels],
            latency: 0,
            mix: 1.0,
            applied: None,
        }
    }

    /// Sets the wet share from 0 to 1. The next block moves there smoothly.
    pub fn set_mix(&mut self, mix: f64) {
        self.mix = limit(mix, 0.0, 1.0);
    }

    /// Sets the delay of the processed signal, up to the maximum given to [`DryWetMixer::new`].
    pub fn set_latency(&mut self, frames: usize) {
        self.latency = frames;
    }

    /// Remembers the signal before processing.
    pub fn push_dry(&mut self, block: &dyn Channels<S>) {
        for (index, (line, dry)) in self.lines.iter_mut().zip(&mut self.dry).enumerate() {
            if index >= block.channel_count() {
                break;
            }
            for (&input, stored) in block.channel(index).iter().zip(dry) {
                line.push(input);
                *stored = line.read(self.latency as f64);
            }
        }
    }

    /// Blends the remembered signal into the processed one.
    pub fn mix_wet(&mut self, block: &mut dyn ChannelsMut<S>) {
        let start = self.applied.replace(self.mix).unwrap_or(self.mix);
        let step = (self.mix - start) / block.frames().max(1) as f64;
        for (index, dry) in self.dry.iter().enumerate().take(block.channel_count()) {
            let samples = block.channel_mut(index).iter_mut().zip(dry);
            for (frame, (sample, &dry)) in samples.enumerate() {
                let mix = S::from_f64(start + step * (frame + 1) as f64);
                *sample = dry + (*sample - dry) * mix;
            }
        }
    }

    pub fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::reset);
        self.applied = None;
    }
}

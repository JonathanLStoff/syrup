//! A chorus and an echo behind the voices.

use std::f64::consts::TAU;

use syrup::audio_basics::Interpolation;
use syrup::dsp::{DelayLine, SmoothedValue};

/// The chorus delay in seconds: its middle and how far it moves.
const CHORUS: (f64, f64) = (0.012, 0.004);
const CHORUS_RATE: f64 = 0.55;
const LONGEST_ECHO: f64 = 4.0;

struct Side {
    chorus: DelayLine<f32>,
    echo: DelayLine<f32>,
    low: f32,
}

pub(crate) struct Effects {
    sample_rate: f64,
    sides: Vec<Side>,
    phase: f64,
    /// The amount of chorus, the echo time in samples, its repeats, its level and the volume.
    smooth: [SmoothedValue; 5],
}

impl Effects {
    pub(crate) fn new(sample_rate: f64, channels: usize) -> Self {
        let samples = |seconds: f64| (seconds * sample_rate).ceil() as usize;
        let mut smooth = std::array::from_fn(|_| SmoothedValue::new(0.0));
        for (index, value) in smooth.iter_mut().enumerate() {
            // A moving echo time bends the pitch, as tape does, so it moves slowly.
            value.prepare(sample_rate, if index == 1 { 0.3 } else { 0.03 });
        }
        Self {
            sample_rate,
            sides: (0..channels)
                .map(|_| Side {
                    chorus: DelayLine::new(samples(CHORUS.0 + CHORUS.1), Interpolation::Lagrange),
                    echo: DelayLine::new(samples(LONGEST_ECHO), Interpolation::Lagrange),
                    low: 0.0,
                })
                .collect(),
            phase: 0.0,
            smooth,
        }
    }

    pub(crate) fn reset(&mut self) {
        for side in &mut self.sides {
            side.chorus.reset();
            side.echo.reset();
            side.low = 0.0;
        }
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        self.phase = 0.0;
    }

    /// `seconds` is the echo time, and all others go from 0 to 1.
    pub(crate) fn set(&mut self, chorus: f64, seconds: f64, repeats: f64, echo: f64, volume: f64) {
        let time = seconds.min(LONGEST_ECHO) * self.sample_rate;
        for (value, target) in self
            .smooth
            .iter_mut()
            .zip([chorus, time, repeats, echo, volume])
        {
            value.set_target(target);
        }
    }

    /// Call this once for each frame, and then [`Effects::apply`] for each channel.
    pub(crate) fn tick(&mut self) -> [f64; 5] {
        self.phase = (self.phase + CHORUS_RATE / self.sample_rate).fract();
        self.smooth.each_mut().map(SmoothedValue::tick)
    }

    pub(crate) fn apply(&mut self, channel: usize, input: f32, values: [f64; 5]) -> f32 {
        let [chorus, time, repeats, echo, volume] = values;
        let Some(side) = self.sides.get_mut(channel) else {
            return input;
        };
        side.chorus.push(input);
        let place = (TAU * (self.phase + channel as f64 * 0.25)).sin();
        let moved = side
            .chorus
            .read((CHORUS.0 + CHORUS.1 * place) * self.sample_rate);
        let sound = input + (moved - input * 0.3) * chorus as f32;
        let late = side.echo.read(time - 1.0);
        // Each repeat is a little darker.
        side.low += (late - side.low) * 0.45;
        side.echo.push(sound + side.low * repeats as f32);
        (sound + late * echo as f32) * volume as f32
    }
}

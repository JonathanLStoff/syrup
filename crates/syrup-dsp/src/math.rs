use syrup_audio_basics::Sample;

use crate::DspError;

/// Replaces values too small to hear with zero, so decaying filters settle.
#[inline(always)]
pub fn snap_to_zero(value: f64) -> f64 {
    if cfg!(feature = "snap-to-zero") && value.abs() < 1.0e-15 {
        0.0
    } else {
        value
    }
}

/// Moves a value into a range. NaN becomes `low`, so bad input cannot spread.
#[inline]
pub fn limit(value: f64, low: f64, high: f64) -> f64 {
    if value > low { value.min(high) } else { low }
}

pub fn decibels_to_gain(decibels: f64) -> f64 {
    10.0f64.powf(decibels / 20.0)
}

/// Returns negative infinity for a gain of zero.
pub fn gain_to_decibels(gain: f64) -> f64 {
    20.0 * gain.abs().log10()
}

/// A tanh approximation that stays within -1 and 1 for every input.
#[inline]
pub fn fast_tanh(value: f64) -> f64 {
    let x = value.clamp(-4.97, 4.97);
    let square = x * x;
    let numerator = x * (135_135.0 + square * (17_325.0 + square * (378.0 + square)));
    let denominator = 135_135.0 + square * (62_370.0 + square * (3_150.0 + square * 28.0));
    (numerator / denominator).clamp(-1.0, 1.0)
}

/// A function sampled at even steps and read back with linear interpolation.
#[derive(Clone, Debug)]
pub struct LookupTable<S: Sample> {
    values: Vec<S>,
    start: f64,
    scale: f64,
}

impl<S: Sample> LookupTable<S> {
    pub fn new(
        start: f64,
        end: f64,
        points: usize,
        function: impl Fn(f64) -> f64,
    ) -> Result<Self, DspError> {
        if points < 2 {
            return Err(DspError::Parameter {
                name: "points",
                value: points as f64,
            });
        }
        if !start.is_finite() || !end.is_finite() || end <= start {
            return Err(DspError::Parameter {
                name: "end",
                value: end,
            });
        }
        let step = (end - start) / (points - 1) as f64;
        Ok(Self {
            values: (0..points)
                .map(|index| S::from_f64(function(start + step * index as f64)))
                .collect(),
            start,
            scale: 1.0 / step,
        })
    }

    /// Reads the table, holding the first and last values outside its range.
    #[inline]
    pub fn get(&self, position: S) -> S {
        let last = self.values.len() - 1;
        let place = ((position.to_f64() - self.start) * self.scale)
            .max(0.0)
            .min(last as f64);
        let index = (place as usize).min(last - 1);
        let (low, high) = (self.values[index], self.values[index + 1]);
        low + (high - low) * S::from_f64(place - index as f64)
    }
}

use core::f64::consts::{FRAC_1_SQRT_2, TAU};

use syrup_audio_basics::Sample;

use crate::math::snap_to_zero;
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

/// Second-order filter coefficients, normalized so `a0` is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

struct Angle {
    cos: f64,
    alpha: f64,
}

fn angle(sample_rate: f64, frequency: f64, q: f64) -> Result<Angle, DspError> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(DspError::SampleRate(sample_rate));
    }
    if !frequency.is_finite() || frequency <= 0.0 || frequency >= sample_rate / 2.0 {
        return Err(DspError::Parameter {
            name: "frequency",
            value: frequency,
        });
    }
    if !q.is_finite() || q <= 0.0 {
        return Err(DspError::Parameter {
            name: "q",
            value: q,
        });
    }
    let (sin, cos) = (TAU * frequency / sample_rate).sin_cos();
    Ok(Angle {
        cos,
        alpha: sin / (2.0 * q),
    })
}

fn amplitude(gain_db: f64) -> Result<f64, DspError> {
    if !gain_db.is_finite() {
        return Err(DspError::Parameter {
            name: "gain_db",
            value: gain_db,
        });
    }
    Ok(10.0f64.powf(gain_db / 40.0))
}

impl BiquadCoefficients {
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };
    /// The `q` that gives the flattest pass band.
    pub const BUTTERWORTH_Q: f64 = FRAC_1_SQRT_2;

    fn normalized(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
        }
    }

    pub fn low_pass(sample_rate: f64, frequency: f64, q: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        let edge = (1.0 - cos) / 2.0;
        Ok(Self::normalized(
            [edge, 1.0 - cos, edge],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ))
    }

    pub fn high_pass(sample_rate: f64, frequency: f64, q: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        let edge = (1.0 + cos) / 2.0;
        Ok(Self::normalized(
            [edge, -(1.0 + cos), edge],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ))
    }

    /// A band-pass with 0 dB gain at its centre.
    pub fn band_pass(sample_rate: f64, frequency: f64, q: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        Ok(Self::normalized(
            [alpha, 0.0, -alpha],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ))
    }

    pub fn notch(sample_rate: f64, frequency: f64, q: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        Ok(Self::normalized(
            [1.0, -2.0 * cos, 1.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ))
    }

    pub fn all_pass(sample_rate: f64, frequency: f64, q: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        Ok(Self::normalized(
            [1.0 - alpha, -2.0 * cos, 1.0 + alpha],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        ))
    }

    pub fn bell(sample_rate: f64, frequency: f64, q: f64, gain_db: f64) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        let gain = amplitude(gain_db)?;
        Ok(Self::normalized(
            [1.0 + alpha * gain, -2.0 * cos, 1.0 - alpha * gain],
            [1.0 + alpha / gain, -2.0 * cos, 1.0 - alpha / gain],
        ))
    }

    pub fn low_shelf(
        sample_rate: f64,
        frequency: f64,
        q: f64,
        gain_db: f64,
    ) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        let gain = amplitude(gain_db)?;
        let (up, down, slope) = (gain + 1.0, gain - 1.0, 2.0 * gain.sqrt() * alpha);
        Ok(Self::normalized(
            [
                gain * (up - down * cos + slope),
                2.0 * gain * (down - up * cos),
                gain * (up - down * cos - slope),
            ],
            [
                up + down * cos + slope,
                -2.0 * (down + up * cos),
                up + down * cos - slope,
            ],
        ))
    }

    pub fn high_shelf(
        sample_rate: f64,
        frequency: f64,
        q: f64,
        gain_db: f64,
    ) -> Result<Self, DspError> {
        let Angle { cos, alpha } = angle(sample_rate, frequency, q)?;
        let gain = amplitude(gain_db)?;
        let (up, down, slope) = (gain + 1.0, gain - 1.0, 2.0 * gain.sqrt() * alpha);
        Ok(Self::normalized(
            [
                gain * (up + down * cos + slope),
                -2.0 * gain * (down + up * cos),
                gain * (up + down * cos - slope),
            ],
            [
                up - down * cos + slope,
                2.0 * (down - up * cos),
                up - down * cos - slope,
            ],
        ))
    }

    /// The linear gain at a frequency.
    pub fn magnitude(&self, sample_rate: f64, frequency: f64) -> f64 {
        let (sin1, cos1) = (TAU * frequency / sample_rate).sin_cos();
        let (sin2, cos2) = (2.0 * TAU * frequency / sample_rate).sin_cos();
        let top =
            (self.b0 + self.b1 * cos1 + self.b2 * cos2).hypot(self.b1 * sin1 + self.b2 * sin2);
        let bottom = (1.0 + self.a1 * cos1 + self.a2 * cos2).hypot(self.a1 * sin1 + self.a2 * sin2);
        top / bottom
    }

    fn towards(self, target: Self, amount: f64) -> Self {
        let mix = |from: f64, to: f64| from + (to - from) * amount;
        Self {
            b0: mix(self.b0, target.b0),
            b1: mix(self.b1, target.b1),
            b2: mix(self.b2, target.b2),
            a1: mix(self.a1, target.a1),
            a2: mix(self.a2, target.a2),
        }
    }
}

/// A second-order filter in transposed direct form II with `f64` state.
///
/// New coefficients fade in over 5 ms, so they can change while audio runs.
#[derive(Clone, Debug)]
pub struct Biquad {
    start: BiquadCoefficients,
    target: BiquadCoefficients,
    position: usize,
    fade_frames: usize,
    state: Vec<[f64; 2]>,
}

impl Biquad {
    const FADE_SECONDS: f64 = 0.005;

    pub fn new(coefficients: BiquadCoefficients) -> Self {
        Self {
            start: coefficients,
            target: coefficients,
            position: 0,
            fade_frames: 0,
            state: Vec::new(),
        }
    }

    fn current(&self) -> BiquadCoefficients {
        if self.position >= self.fade_frames {
            self.target
        } else {
            self.start
                .towards(self.target, self.position as f64 / self.fade_frames as f64)
        }
    }

    pub fn set_coefficients(&mut self, coefficients: BiquadCoefficients) {
        if coefficients != self.target {
            self.start = self.current();
            self.target = coefficients;
            self.position = 0;
        }
    }
}

#[inline(always)]
pub(crate) fn tick(coefficients: &BiquadCoefficients, state: &mut [f64; 2], input: f64) -> f64 {
    let output = coefficients.b0 * input + state[0];
    state[0] = coefficients.b1 * input - coefficients.a1 * output + state[1];
    state[1] = coefficients.b2 * input - coefficients.a2 * output;
    output
}

impl<S: Sample> Processor<S> for Biquad {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.state.clear();
        self.state.resize(spec.channels, [0.0; 2]);
        self.fade_frames = (spec.sample_rate * Self::FADE_SECONDS) as usize;
        self.start = self.target;
        self.position = self.fade_frames;
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        let frames = block.frames();
        let fading = self.fade_frames.saturating_sub(self.position).min(frames);
        let (start, target, position) = (self.start, self.target, self.position);
        let fade_length = self.fade_frames as f64;
        let channels = block.channel_count().min(self.state.len());
        for (index, state) in self.state.iter_mut().enumerate().take(channels) {
            let (ramped, steady) = block.channel_mut(index).split_at_mut(fading);
            for (offset, sample) in ramped.iter_mut().enumerate() {
                let coefficients = start.towards(target, (position + offset) as f64 / fade_length);
                *sample = S::from_f64(tick(&coefficients, state, sample.to_f64()));
            }
            for sample in steady {
                *sample = S::from_f64(tick(&target, state, sample.to_f64()));
            }
            *state = state.map(snap_to_zero);
        }
        self.position += fading;
    }

    fn reset(&mut self) {
        self.state.fill([0.0; 2]);
        self.position = self.fade_frames;
    }
}

use core::f64::consts::PI;

use crate::Sample;

/// How to find values between samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    /// Holds the last sample, which adds the grit of old samplers.
    ZeroOrderHold,
    #[default]
    Linear,
    Lagrange,
    CatmullRom,
    /// The cleanest and slowest choice.
    WindowedSinc,
}

const SINC_TAPS: usize = 32;
const SINC_PHASES: usize = 512;
const HISTORY: usize = SINC_TAPS;

impl Interpolation {
    /// The delay this method adds, in input samples.
    pub fn latency(self) -> usize {
        match self {
            Self::ZeroOrderHold | Self::Linear => 1,
            Self::Lagrange | Self::CatmullRom => 2,
            Self::WindowedSinc => SINC_TAPS / 2,
        }
    }
}

/// Four-point, third-order Lagrange interpolation between `points[1]` and `points[2]`.
#[inline]
pub fn lagrange<S: Sample>(points: [S; 4], fraction: f64) -> S {
    let t = fraction;
    let weights = [
        -t * (t - 1.0) * (t - 2.0) / 6.0,
        (t + 1.0) * (t - 1.0) * (t - 2.0) / 2.0,
        -(t + 1.0) * t * (t - 2.0) / 2.0,
        (t + 1.0) * t * (t - 1.0) / 6.0,
    ];
    weighted(points, weights)
}

/// Four-point Catmull-Rom interpolation between `points[1]` and `points[2]`.
#[inline]
pub fn catmull_rom<S: Sample>(points: [S; 4], fraction: f64) -> S {
    let t = fraction;
    let (t2, t3) = (t * t, t * t * t);
    let weights = [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ];
    weighted(points, weights)
}

#[inline]
fn weighted<S: Sample>(points: [S; 4], weights: [f64; 4]) -> S {
    let mut total = 0.0;
    for (point, weight) in points.into_iter().zip(weights) {
        total += point.to_f64() * weight;
    }
    S::from_f64(total)
}

fn sinc_table() -> Vec<f64> {
    let half = (SINC_TAPS / 2) as f64;
    let mut table = Vec::with_capacity((SINC_PHASES + 1) * SINC_TAPS);
    for phase in 0..=SINC_PHASES {
        let fraction = phase as f64 / SINC_PHASES as f64;
        let start = table.len();
        for tap in 0..SINC_TAPS {
            let distance = tap as f64 - (half - 1.0) - fraction;
            let sinc = if distance.abs() < 1.0e-12 {
                1.0
            } else {
                (PI * distance).sin() / (PI * distance)
            };
            let place = (distance / half).clamp(-1.0, 1.0);
            let window = 0.42 + 0.5 * (PI * place).cos() + 0.08 * (2.0 * PI * place).cos();
            table.push(sinc * window);
        }
        let total: f64 = table[start..].iter().sum();
        for value in &mut table[start..] {
            *value /= total;
        }
    }
    table
}

/// Changes the speed of a stream of samples, keeping its state between blocks.
///
/// It does not filter, so playing faster than the original speed can alias.
#[derive(Clone, Debug)]
pub struct Resampler<S: Sample> {
    kind: Interpolation,
    history: [S; HISTORY],
    position: f64,
    table: Vec<f64>,
}

/// How much one call to [`Resampler::process`] used and made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resampled {
    pub consumed: usize,
    pub produced: usize,
}

impl<S: Sample> Resampler<S> {
    pub fn new(kind: Interpolation) -> Self {
        Self {
            kind,
            history: [S::ZERO; HISTORY],
            position: 1.0,
            table: if kind == Interpolation::WindowedSinc {
                sinc_table()
            } else {
                Vec::new()
            },
        }
    }

    pub fn reset(&mut self) {
        self.history = [S::ZERO; HISTORY];
        self.position = 1.0;
    }

    fn value(&self) -> S {
        let last = HISTORY - 1;
        let at = |back: usize| self.history[last - back];
        let fraction = self.position;
        match self.kind {
            Interpolation::ZeroOrderHold => at(1),
            Interpolation::Linear => at(1) + (at(0) - at(1)) * S::from_f64(fraction),
            Interpolation::Lagrange => lagrange([at(3), at(2), at(1), at(0)], fraction),
            Interpolation::CatmullRom => catmull_rom([at(3), at(2), at(1), at(0)], fraction),
            Interpolation::WindowedSinc => {
                let place = fraction * SINC_PHASES as f64;
                let phase = (place as usize).min(SINC_PHASES - 1);
                let blend = place - phase as f64;
                let low = &self.table[phase * SINC_TAPS..][..SINC_TAPS];
                let high = &self.table[(phase + 1) * SINC_TAPS..][..SINC_TAPS];
                let mut total = 0.0;
                for index in 0..SINC_TAPS {
                    let weight = low[index] + (high[index] - low[index]) * blend;
                    total += self.history[index].to_f64() * weight;
                }
                S::from_f64(total)
            }
        }
    }

    /// Reads `ratio` input samples for each output sample until either side runs out.
    ///
    /// Input that was not consumed must be passed again at the start of the next call.
    /// A `ratio` that is not above zero produces nothing.
    pub fn process(&mut self, ratio: f64, input: &[S], output: &mut [S]) -> Resampled {
        let mut done = Resampled {
            consumed: 0,
            produced: 0,
        };
        if !ratio.is_finite() || ratio <= 0.0 {
            return done;
        }
        for sample in output {
            while self.position >= 1.0 {
                let Some(&next) = input.get(done.consumed) else {
                    return done;
                };
                self.history.copy_within(1.., 0);
                self.history[HISTORY - 1] = next;
                done.consumed += 1;
                self.position -= 1.0;
            }
            *sample = self.value();
            done.produced += 1;
            self.position += ratio;
        }
        done
    }
}

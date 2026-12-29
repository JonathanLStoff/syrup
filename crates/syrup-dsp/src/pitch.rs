use crate::DspError;
use crate::fft::{ComplexNumber, RealFft};

/// How often the pitch is measured, in seconds.
const INTERVAL: f64 = 0.005;
/// The first peak this close to the best one is the period. A later one is an octave below.
const FIRST_PEAK: f32 = 0.9;
/// How alike two periods of a sound with a pitch are, from 0 to 1.
const LEAST_CLARITY: f32 = 0.75;
/// The mean power below which nothing is heard, about -66 dB.
const SILENCE: f64 = 2.5e-7;

/// Follows the pitch of one voice or one instrument that plays single notes.
///
/// It compares the sound with itself one period later, by McLeod's method. The result belongs to
/// the middle of the last [`PitchTracker::window`] samples. Only [`PitchTracker::new`] allocates.
pub struct PitchTracker {
    sample_rate: f64,
    fft: RealFft,
    history: Vec<f32>,
    position: usize,
    interval: usize,
    until_next: usize,
    lags: std::ops::Range<usize>,
    time: Vec<f32>,
    spectrum: Vec<ComplexNumber<f32>>,
    likeness: Vec<f32>,
    recent: [f64; 3],
    pitch: Option<f64>,
}

impl std::fmt::Debug for PitchTracker {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PitchTracker")
            .field("window", &self.history.len())
            .field("pitch", &self.pitch)
            .finish_non_exhaustive()
    }
}

impl PitchTracker {
    /// Looks for pitches from `lowest` to `highest`, in hertz. A higher lowest pitch reacts faster.
    pub fn new(sample_rate: f64, lowest: f64, highest: f64) -> Result<Self, DspError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(DspError::SampleRate(sample_rate));
        }
        if !(10.0..sample_rate / 8.0).contains(&lowest) {
            return Err(DspError::Parameter {
                name: "lowest",
                value: lowest,
            });
        }
        if !highest.is_finite() || highest <= lowest {
            return Err(DspError::Parameter {
                name: "highest",
                value: highest,
            });
        }
        let longest = (sample_rate / lowest).ceil() as usize + 2;
        let shortest = (sample_rate / highest).floor().max(2.0) as usize;
        let window = longest * 2;
        let fft = RealFft::new((window + longest).next_power_of_two())?;
        let interval = ((sample_rate * INTERVAL) as usize).max(1);
        Ok(Self {
            sample_rate,
            history: vec![0.0; window],
            position: 0,
            interval,
            until_next: interval,
            lags: shortest..longest,
            time: vec![0.0; fft.size()],
            spectrum: vec![ComplexNumber::default(); fft.bins()],
            fft,
            likeness: vec![0.0; longest + 1],
            recent: [0.0; 3],
            pitch: None,
        })
    }

    /// The number of samples that one measurement looks at.
    pub fn window(&self) -> usize {
        self.history.len()
    }

    /// The pitch in hertz, or `None` while the sound has none, as in silence, breath and "s".
    pub fn pitch(&self) -> Option<f64> {
        self.pitch
    }

    pub fn reset(&mut self) {
        self.history.fill(0.0);
        self.position = 0;
        self.until_next = self.interval;
        self.pitch = None;
    }

    /// Takes the next sample. Returns whether the pitch was measured again.
    #[inline]
    pub fn push(&mut self, sample: f32) -> bool {
        self.history[self.position] = if sample.is_finite() { sample } else { 0.0 };
        self.position = (self.position + 1) % self.history.len();
        self.until_next -= 1;
        if self.until_next > 0 {
            return false;
        }
        self.until_next = self.interval;
        self.update();
        true
    }

    fn update(&mut self) {
        let Some(found) = self.measure() else {
            self.pitch = None;
            return;
        };
        if self.pitch.is_none() {
            self.recent = [found; 3];
        }
        self.recent.rotate_left(1);
        self.recent[2] = found;
        let [first, second, third] = self.recent;
        let median = first.min(second).max(first.max(second).min(third));
        self.pitch = Some(median);
    }

    fn measure(&mut self) -> Option<f64> {
        let length = self.history.len();
        let (newer, older) = self.history.split_at(self.position);
        self.time.fill(0.0);
        self.time[..older.len()].copy_from_slice(older);
        self.time[older.len()..length].copy_from_slice(newer);
        let power = |sample: &f32| f64::from(*sample) * f64::from(*sample);
        let energy: f64 = self.time[..length].iter().map(power).sum();
        if energy < SILENCE * length as f64 {
            return None;
        }

        self.fft.forward(&mut self.time, &mut self.spectrum);
        for bin in &mut self.spectrum {
            *bin = ComplexNumber::new(bin.norm_sqr(), 0.0);
        }
        self.fft.inverse(&mut self.spectrum, &mut self.time);

        let at = |place: usize| self.history[(self.position + place) % length];
        let mut both = energy * 2.0;
        self.likeness[0] = 1.0;
        for lag in 1..self.likeness.len() {
            both -= power(&at(lag - 1)) + power(&at(length - lag));
            self.likeness[lag] = if both > 0.0 {
                (f64::from(self.time[lag]) * 2.0 / both) as f32
            } else {
                0.0
            };
        }
        let lag = self.period()?;
        let [left, middle, right] = [lag - 1, lag, lag + 1].map(|lag| self.likeness[lag]);
        let bend = left - 2.0 * middle + right;
        let offset = if bend < 0.0 {
            f64::from(0.5 * (left - right) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        Some(self.sample_rate / (lag as f64 + offset))
    }

    /// The first strong peak after the likeness first falls below zero.
    fn period(&self) -> Option<usize> {
        let likeness = &self.likeness;
        let first_low = likeness.iter().position(|value| *value <= 0.0)?;
        let lags = self.lags.start.max(first_low + 1)..self.lags.end;
        let is_peak =
            |lag: &usize| likeness[*lag] > likeness[lag - 1] && likeness[*lag] >= likeness[lag + 1];
        let peaks = || lags.clone().filter(is_peak);
        let best = peaks().map(|lag| likeness[lag]).fold(0.0, f32::max);
        if best < LEAST_CLARITY {
            return None;
        }
        peaks().find(|lag| likeness[*lag] >= best * FIRST_PEAK)
    }
}

use std::f64::consts::PI;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};

use crate::fft::{ComplexNumber, RealFft};
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

type Bin = ComplexNumber<f32>;

/// The FFT is this much longer than the window, which places moved tones more exactly.
const PADDING: usize = 2;
const OVERLAP: usize = 8;
const WINDOW_SECONDS: f64 = 0.085;
/// How far to each side a spectral peak must be the loudest bin.
const PEAK_REACH: usize = 2;
/// A tone that grows by this much energy in one hop is an attack and starts with its own phase.
const ATTACK: f32 = 2.8;
/// Energy per bin below which a bin has no useful phase.
const SILENCE: f32 = 1e-12;
const RATIOS: std::ops::RangeInclusive<f64> = 0.25..=4.0;

struct Lane {
    history: Vec<f32>,
    /// The spectrum at the current place and one hop before it.
    now: Vec<Bin>,
    before: Vec<Bin>,
    made: Vec<Bin>,
    made_before: Vec<Bin>,
    sum: Vec<f32>,
}

/// Changes the length and the pitch of sound independently, for any number of notes at once.
///
/// It is a phase vocoder that moves each spectral peak with the bins around it, turns all channels
/// by the same angle to keep the stereo image, and starts attacks with their own phase. Memory is
/// reserved by [`Stretcher::new`] only.
pub struct Stretcher {
    window: Vec<f32>,
    hop: usize,
    fft: RealFft,
    time: Vec<f32>,
    lanes: Vec<Lane>,
    energy: Vec<f32>,
    energy_before: Vec<f32>,
    peaks: Vec<usize>,
    pitch: f64,
    max_input: usize,
    /// The number of samples since the last hop, and the place in the sums that comes next.
    since_hop: usize,
    /// How much input came in since the last hop, or `None` before the first one.
    moved: Option<usize>,
}

impl std::fmt::Debug for Stretcher {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Stretcher")
            .field("channels", &self.lanes.len())
            .field("window", &self.window.len())
            .field("pitch", &self.pitch)
            .finish_non_exhaustive()
    }
}

/// Copies `frames` samples of a channel from `start`. A channel that is missing gives silence.
fn load(from: &dyn Channels<f32>, channel: usize, start: usize, to: &mut [f32]) {
    if channel < from.channel_count() {
        to.copy_from_slice(&from.channel(channel)[start..start + to.len()]);
    } else {
        to.fill(0.0);
    }
}

impl Stretcher {
    /// `spec.max_frames` is only a hint for how much input comes at once.
    pub fn new(spec: ProcessSpec) -> Result<Self, DspError> {
        Self::with_window(spec, WINDOW_SECONDS)
    }

    /// A shorter window has less delay and sharper attacks. A longer one keeps low notes and dense
    /// chords cleaner. The length is rounded to a power of two in samples.
    pub fn with_window(spec: ProcessSpec, seconds: f64) -> Result<Self, DspError> {
        if !(0.005..=1.0).contains(&seconds) {
            return Err(DspError::Parameter {
                name: "window",
                value: seconds,
            });
        }
        let wanted = (spec.sample_rate * seconds).log2().round();
        let length = 2_usize.pow(wanted.clamp(6.0, 20.0) as u32);
        let fft = RealFft::new(length * PADDING)?;
        let hop = length / OVERLAP;
        let max_input = spec.max_frames.max(hop);
        let bins = fft.bins();
        let lane = || Lane {
            history: vec![0.0; length + hop + max_input],
            now: vec![Bin::default(); bins],
            before: vec![Bin::default(); bins],
            made: vec![Bin::default(); bins],
            made_before: vec![Bin::default(); bins],
            sum: vec![0.0; length],
        };
        let window = (0..length)
            .map(|index| 0.5 - 0.5 * (2.0 * PI * index as f64 / length as f64).cos())
            .map(|value| value as f32)
            .collect();
        Ok(Self {
            window,
            hop,
            time: vec![0.0; fft.size()],
            fft,
            lanes: (0..spec.channels).map(|_| lane()).collect(),
            energy: vec![0.0; bins],
            energy_before: vec![0.0; bins],
            peaks: Vec::with_capacity(bins),
            pitch: 1.0,
            max_input,
            since_hop: 0,
            moved: None,
        })
    }

    /// Multiplies every frequency by `ratio`, between a quarter and four. 2 is an octave up.
    pub fn set_pitch(&mut self, ratio: f64) {
        if ratio.is_finite() {
            self.pitch = ratio.clamp(*RATIOS.start(), *RATIOS.end());
        }
    }

    pub fn set_semitones(&mut self, semitones: f64) {
        self.set_pitch((semitones / 12.0).exp2());
    }

    /// The delay in samples when as much comes out as goes in. Half of it is a delay of the input
    /// and half one of the output, whatever the change of length.
    pub fn latency(&self) -> usize {
        self.window.len()
    }

    pub fn reset(&mut self) {
        for lane in &mut self.lanes {
            lane.history.fill(0.0);
            lane.sum.fill(0.0);
            lane.now.fill(Bin::default());
            lane.made.fill(Bin::default());
        }
        self.since_hop = 0;
        self.moved = None;
    }

    /// Takes all of `input` and fills all of `output`. The length changes by the ratio of their
    /// frames, which may differ in each call. No input holds the sound still.
    pub fn process(&mut self, input: &dyn Channels<f32>, output: &mut dyn ChannelsMut<f32>) {
        let (inputs, outputs) = (input.frames(), output.frames());
        let pieces = inputs.div_ceil(self.max_input).max(1);
        let place =
            |count: usize, piece: usize| (count as u128 * piece as u128 / pieces as u128) as usize;
        for piece in 0..pieces {
            let taken = place(inputs, piece)..place(inputs, piece + 1);
            for (channel, lane) in self.lanes.iter_mut().enumerate() {
                let kept = lane.history.len() - taken.len();
                lane.history.copy_within(taken.len().., 0);
                load(input, channel, taken.start, &mut lane.history[kept..]);
            }
            let made = place(outputs, piece)..place(outputs, piece + 1);
            self.fill(taken.len(), output, made.start, made.len());
        }
    }

    fn process_in_place(&mut self, block: &mut dyn ChannelsMut<f32>) {
        let mut start = 0;
        while start < block.frames() {
            let count = (block.frames() - start).min(self.max_input);
            for (channel, lane) in self.lanes.iter_mut().enumerate() {
                let kept = lane.history.len() - count;
                lane.history.copy_within(count.., 0);
                if channel < block.channel_count() {
                    lane.history[kept..]
                        .copy_from_slice(&block.channel(channel)[start..start + count]);
                } else {
                    lane.history[kept..].fill(0.0);
                }
            }
            self.fill(count, block, start, count);
            start += count;
        }
    }

    /// Makes `count` samples from `start` on, while the last `taken` samples of the history pass.
    fn fill(
        &mut self,
        taken: usize,
        output: &mut dyn ChannelsMut<f32>,
        start: usize,
        count: usize,
    ) {
        let passed_at =
            |done: usize| (taken as u128 * done as u128 / count.max(1) as u128) as usize;
        let mut passed = 0;
        let mut done = 0;
        while done < count {
            if self.since_hop == 0 {
                let now = passed_at(done);
                self.moved = self.moved.map(|moved| moved + now - passed);
                passed = now;
                self.advance(taken - now);
                self.moved = Some(0);
            }
            let run = (self.hop - self.since_hop).min(count - done);
            for (channel, lane) in self.lanes.iter().enumerate() {
                if channel < output.channel_count() {
                    let target = &mut output.channel_mut(channel)[start + done..][..run];
                    target.copy_from_slice(&lane.sum[self.since_hop..][..run]);
                }
            }
            done += run;
            self.since_hop = (self.since_hop + run) % self.hop;
        }
        self.moved = self.moved.map(|moved| moved + taken - passed);
    }

    /// Reads a window that ends `ahead` samples before the end of the history.
    fn analyze(&mut self, channel: usize, ahead: usize, is_before: bool) {
        let length = self.window.len();
        let half = length / 2;
        let lane = &mut self.lanes[channel];
        let end = lane.history.len() - ahead;
        let source = &lane.history[end - length..end];
        let size = self.time.len();
        self.time[half..size - half].fill(0.0);
        for index in 0..half {
            self.time[size - half + index] = source[index] * self.window[index];
            self.time[index] = source[half + index] * self.window[half + index];
        }
        let spectrum = if is_before {
            &mut lane.before
        } else {
            &mut lane.now
        };
        self.fft.forward(&mut self.time, spectrum);
    }

    /// Adds the next window to the sums.
    fn advance(&mut self, ahead: usize) {
        let has_before = self.moved == Some(self.hop);
        for channel in 0..self.lanes.len() {
            let lane = &mut self.lanes[channel];
            if has_before {
                std::mem::swap(&mut lane.now, &mut lane.before);
            } else {
                self.analyze(channel, ahead + self.hop, true);
            }
            self.analyze(channel, ahead, false);
            let lane = &mut self.lanes[channel];
            std::mem::swap(&mut lane.made, &mut lane.made_before);
            lane.made.fill(Bin::default());
        }
        self.measure();
        self.find_peaks();
        self.move_peaks();
        self.synthesize();
    }

    fn measure(&mut self) {
        self.energy.fill(0.0);
        self.energy_before.fill(0.0);
        for lane in &self.lanes {
            for (sum, bin) in self.energy.iter_mut().zip(&lane.now) {
                *sum += bin.norm_sqr();
            }
            for (sum, bin) in self.energy_before.iter_mut().zip(&lane.before) {
                *sum += bin.norm_sqr();
            }
        }
    }

    fn find_peaks(&mut self) {
        self.peaks.clear();
        let energy = &self.energy;
        for (bin, &here) in energy.iter().enumerate() {
            let left = &energy[bin.saturating_sub(PEAK_REACH)..bin];
            let right = &energy[bin + 1..(bin + 1 + PEAK_REACH).min(energy.len())];
            let is_peak = here > SILENCE
                && left.iter().all(|other| *other < here)
                && right.iter().all(|other| *other <= here);
            if is_peak {
                self.peaks.push(bin);
            }
        }
    }

    /// Moves each peak with the bins around it to its new frequency and phase.
    fn move_peaks(&mut self) {
        let bins = self.energy.len();
        let per_hop = 2.0 * PI * self.hop as f64 / self.fft.size() as f64;
        let mut start = 0;
        for (index, &peak) in self.peaks.iter().enumerate() {
            let end = self.peaks.get(index + 1).map_or(bins, |&next| {
                let between = &self.energy[peak..next];
                let lowest = between
                    .iter()
                    .enumerate()
                    .min_by(|left, right| left.1.total_cmp(right.1));
                peak + lowest.map_or(0, |(offset, _)| offset).max(1)
            });
            let region = start..end;
            start = end;
            let loudness = |lane: &&Lane| lane.now[peak].norm_sqr();
            let Some(lane) = self
                .lanes
                .iter()
                .max_by(|left, right| loudness(left).total_cmp(&loudness(right)))
            else {
                return;
            };
            let phase = f64::from(lane.now[peak].arg());
            let expected = peak as f64 * per_hop;
            let change = phase - f64::from(lane.before[peak].arg()) - expected;
            let change = expected + change - (change / (2.0 * PI)).round() * 2.0 * PI;
            let frequency = change / per_hop;
            let shift = (frequency * (self.pitch - 1.0)).round() as isize;
            let Some(target) = peak.checked_add_signed(shift).filter(|bin| *bin < bins) else {
                continue;
            };
            let is_attack = self.energy[peak] > ATTACK * self.energy_before[peak];
            let last = lane.made_before[target];
            let turn = if is_attack || last.norm_sqr() < SILENCE {
                0.0
            } else {
                f64::from(last.arg()) + change * self.pitch - phase
            };
            let turn = Bin::from_polar(1.0, turn as f32);
            for lane in &mut self.lanes {
                for bin in region.clone() {
                    if let Some(to) = bin.checked_add_signed(shift).filter(|to| *to < bins) {
                        lane.made[to] += lane.now[bin] * turn;
                    }
                }
            }
        }
    }

    fn synthesize(&mut self) {
        let length = self.window.len();
        let half = length / 2;
        let size = self.time.len();
        let gain = 8.0 / (3.0 * OVERLAP as f32);
        for lane in &mut self.lanes {
            lane.sum.copy_within(self.hop.., 0);
            lane.sum[length - self.hop..].fill(0.0);
            lane.before.copy_from_slice(&lane.made);
            self.fft.inverse(&mut lane.before, &mut self.time);
            for index in 0..half {
                let (first, second) = lane.sum.split_at_mut(half);
                first[index] += self.time[size - half + index] * self.window[index] * gain;
                second[index] += self.time[index] * self.window[half + index] * gain;
            }
        }
    }
}

/// Changes the pitch while the length stays the same.
impl Processor<f32> for Stretcher {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        let pitch = self.pitch;
        let seconds = self.window.len() as f64 / spec.sample_rate;
        *self = Self::with_window(spec, seconds.clamp(0.005, 1.0))?;
        self.pitch = pitch;
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, f32>) {
        self.process_in_place(context.block());
    }

    fn reset(&mut self) {
        Stretcher::reset(self);
    }

    fn latency(&self) -> usize {
        Stretcher::latency(self)
    }
}

/// How [`stretch`] changes a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchSettings {
    /// How fast the result plays, between a quarter and four. 1.5 is faster and 0.75 is slower.
    pub speed: f64,
    /// What every frequency is multiplied by, between a quarter and four.
    pub pitch: f64,
    /// The window in seconds, as in [`Stretcher::with_window`]. Twice the default is cleaner for
    /// low chords that become slower.
    pub window: f64,
}

impl Default for StretchSettings {
    fn default() -> Self {
        Self {
            speed: 1.0,
            pitch: 1.0,
            window: WINDOW_SECONDS,
        }
    }
}

/// Changes the speed and the pitch of a whole sound at once. The result has no delay.
pub fn stretch(
    sound: &AudioBuffer<f32>,
    sample_rate: f64,
    settings: StretchSettings,
) -> Result<AudioBuffer<f32>, DspError> {
    const BLOCK: usize = 1024;
    let StretchSettings {
        speed,
        pitch,
        window,
    } = settings;
    for (name, value) in [("speed", speed), ("pitch", pitch)] {
        if !RATIOS.contains(&value) {
            return Err(DspError::Parameter { name, value });
        }
    }
    let channels = sound.channel_count();
    let largest = (BLOCK as f64 * speed).ceil() as usize + 1;
    let mut stretcher =
        Stretcher::with_window(ProcessSpec::new(sample_rate, largest, channels)?, window)?;
    stretcher.set_pitch(pitch);
    let half = stretcher.latency() as f64 / 2.0;
    let frames = (sound.frames() as f64 / speed).round() as usize;
    let mut result = AudioBuffer::new(channels, frames);
    let mut skipped = stretcher.latency();
    let first = half - half * speed;
    let feed = |from: i64, to: i64| {
        let mut part = AudioBuffer::new(channels, (to - from).max(0) as usize);
        for channel in 0..channels {
            let source = sound.channel(channel);
            for (index, sample) in part.channel_mut(channel).iter_mut().enumerate() {
                let place = usize::try_from(from + index as i64).ok();
                *sample = place
                    .and_then(|place| source.get(place))
                    .copied()
                    .unwrap_or(0.0);
            }
        }
        part
    };
    let mut taken = first.round() as i64;
    stretcher.process(&feed(0, taken), &mut AudioBuffer::new(channels, 0));
    let (mut made, mut written) = (0_usize, 0);
    while written < frames {
        let mut block = AudioBuffer::new(channels, BLOCK);
        made += BLOCK;
        let next = (first + made as f64 * speed).round() as i64;
        stretcher.process(&feed(taken, next), &mut block);
        taken = next;
        let from = skipped.min(BLOCK);
        skipped -= from;
        let count = (BLOCK - from).min(frames - written);
        for channel in 0..channels {
            result.channel_mut(channel)[written..written + count]
                .copy_from_slice(&block.channel(channel)[from..from + count]);
        }
        written += count;
    }
    Ok(result)
}

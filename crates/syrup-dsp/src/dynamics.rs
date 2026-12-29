use std::collections::VecDeque;

use syrup_audio_basics::{Channels, ChannelsMut, Sample};

use crate::loudness::Interpolator;
use crate::math::{decibels_to_gain, gain_to_decibels};
use crate::{Ballistics, DspError, ProcessContext, ProcessSpec, Processor};

const FLOOR_DB: f64 = -160.0;

fn level_db(gain: f64) -> f64 {
    gain_to_decibels(gain).max(FLOOR_DB)
}

fn loudest_at<S: Sample, C: Channels<S> + ?Sized>(audio: &C, frame: usize) -> f64 {
    (0..audio.channel_count()).fold(0.0, |peak: f64, index| {
        peak.max(audio.channel(index)[frame].to_f64().abs())
    })
}

/// Times are in seconds and levels in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompressorSettings {
    pub threshold: f64,
    pub ratio: f64,
    pub knee: f64,
    pub attack: f64,
    pub release: f64,
    pub makeup: f64,
    /// How far channels share one gain, from 0 to 1.
    pub link: f64,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            threshold: -18.0,
            ratio: 4.0,
            knee: 6.0,
            attack: 0.01,
            release: 0.1,
            makeup: 0.0,
            link: 1.0,
        }
    }
}

impl CompressorSettings {
    /// The gain change in dB for a steady input level.
    pub fn gain_at(&self, level: f64) -> f64 {
        let slope = 1.0 / self.ratio.max(1.0) - 1.0;
        let over = level - self.threshold;
        let knee = self.knee.max(0.0);
        if over <= -knee / 2.0 {
            0.0
        } else if over < knee / 2.0 {
            slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
        } else {
            slope * over
        }
    }
}

/// A feed-forward compressor.
#[derive(Clone, Debug, Default)]
pub struct Compressor {
    settings: CompressorSettings,
    sample_rate: f64,
    followers: Vec<Ballistics>,
    reduction: f64,
}

impl Compressor {
    pub fn new(settings: CompressorSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub fn set(&mut self, settings: CompressorSettings) {
        self.settings = settings;
        for follower in &mut self.followers {
            follower.set(self.sample_rate, settings.attack, settings.release);
        }
    }

    /// The largest gain reduction in the last block, in dB from 0 up.
    pub fn gain_reduction(&self) -> f64 {
        self.reduction
    }

    /// Compresses `audio` according to the level of `key`, or of `audio` itself.
    pub fn process_with_key<S: Sample>(
        &mut self,
        audio: &mut dyn ChannelsMut<S>,
        key: Option<&dyn Channels<S>>,
    ) {
        self.reduction = 0.0;
        let key = key.filter(|key| key.channel_count() > 0);
        let frames = key.map_or(audio.frames(), |key| key.frames().min(audio.frames()));
        let channels = audio.channel_count().min(self.followers.len());
        for frame in 0..frames {
            let loudest = match key {
                Some(key) => loudest_at(key, frame),
                None => loudest_at(&*audio, frame),
            };
            for channel in 0..channels {
                let own = match key {
                    Some(key) => key.channel(channel.min(key.channel_count() - 1))[frame],
                    None => audio.channel(channel)[frame],
                };
                let own = own.to_f64().abs();
                let level = own + (loudest - own) * self.settings.link;
                let wanted = -self.settings.gain_at(level_db(level));
                let reduction = self.followers[channel].tick(wanted);
                self.reduction = self.reduction.max(reduction);
                let gain = decibels_to_gain(self.settings.makeup - reduction);
                audio.channel_mut(channel)[frame] *= S::from_f64(gain);
            }
        }
    }
}

impl<S: Sample> Processor<S> for Compressor {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.followers.clear();
        self.followers.resize(spec.channels, Ballistics::default());
        self.set(self.settings);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        self.process_with_key(context.block(), None);
    }

    fn reset(&mut self) {
        self.followers
            .iter_mut()
            .for_each(|follower| follower.reset(0.0));
        self.reduction = 0.0;
    }
}

/// Times are in seconds and levels in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSettings {
    pub threshold: f64,
    /// How far below the threshold the level must fall before the gate closes.
    pub hysteresis: f64,
    /// The gain while closed.
    pub range: f64,
    pub attack: f64,
    pub hold: f64,
    pub release: f64,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self {
            threshold: -40.0,
            hysteresis: 6.0,
            range: -80.0,
            attack: 0.001,
            hold: 0.05,
            release: 0.1,
        }
    }
}

/// A noise gate that opens and closes all channels together.
#[derive(Clone, Debug, Default)]
pub struct Gate {
    settings: GateSettings,
    sample_rate: f64,
    gain: Ballistics,
    /// The levels where it opens and closes, and the gain while closed.
    levels: [f64; 3],
    hold: usize,
    open: bool,
    held: usize,
}

impl Gate {
    pub fn new(settings: GateSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub fn set(&mut self, settings: GateSettings) {
        self.settings = settings;
        self.gain
            .set(self.sample_rate, settings.attack, settings.release);
        self.levels = [
            settings.threshold,
            settings.threshold - settings.hysteresis.max(0.0),
            settings.range.min(0.0),
        ]
        .map(decibels_to_gain);
        self.hold = (settings.hold.max(0.0) * self.sample_rate) as usize;
    }

    /// Takes the next level and returns the gain for it.
    pub fn tick(&mut self, level: f64) -> f64 {
        let [open_at, close_at, closed_gain] = self.levels;
        if level >= if self.open { close_at } else { open_at } {
            self.open = true;
            self.held = self.hold;
        } else if self.held > 0 {
            self.held -= 1;
        } else {
            self.open = false;
        }
        self.gain.tick(if self.open { 1.0 } else { closed_gain })
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
}

impl<S: Sample> Processor<S> for Gate {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.set(self.settings);
        Processor::<S>::reset(self);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for frame in 0..block.frames() {
            let mut level = 0.0f64;
            for channel in 0..block.channel_count() {
                level = level.max(block.channel(channel)[frame].to_f64().abs());
            }
            let gain = self.tick(level);
            for channel in 0..block.channel_count() {
                block.channel_mut(channel)[frame] *= S::from_f64(gain);
            }
        }
    }

    fn reset(&mut self) {
        self.open = false;
        self.held = 0;
        self.gain.reset(self.levels[2]);
    }
}

/// Times are in seconds and levels in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpanderSettings {
    pub threshold: f64,
    /// How many dB the output falls for each dB the input falls below the threshold.
    pub ratio: f64,
    /// The lowest gain the expander applies.
    pub range: f64,
    pub attack: f64,
    pub release: f64,
}

impl Default for ExpanderSettings {
    fn default() -> Self {
        Self {
            threshold: -40.0,
            ratio: 2.0,
            range: -40.0,
            attack: 0.005,
            release: 0.1,
        }
    }
}

impl ExpanderSettings {
    /// The gain change in dB for a steady input level.
    pub fn gain_at(&self, level: f64) -> f64 {
        let below = (level - self.threshold).min(0.0);
        (below * (self.ratio.max(1.0) - 1.0)).max(self.range.min(0.0))
    }
}

/// A downward expander that turns quiet sound down further, on all channels together.
#[derive(Clone, Debug, Default)]
pub struct Expander {
    settings: ExpanderSettings,
    sample_rate: f64,
    gain: Ballistics,
}

impl Expander {
    pub fn new(settings: ExpanderSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub fn set(&mut self, settings: ExpanderSettings) {
        self.settings = settings;
        self.gain
            .set(self.sample_rate, settings.attack, settings.release);
    }
}

impl<S: Sample> Processor<S> for Expander {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        self.set(self.settings);
        self.gain.reset(0.0);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for frame in 0..block.frames() {
            let wanted = self.settings.gain_at(level_db(loudest_at(&*block, frame)));
            let gain = decibels_to_gain(self.gain.tick(wanted));
            for channel in 0..block.channel_count() {
                block.channel_mut(channel)[frame] *= S::from_f64(gain);
            }
        }
    }

    fn reset(&mut self) {
        self.gain.reset(0.0);
    }
}

/// A limiter whose sample values never pass the ceiling. With [`Limiter::true_peak`], the level
/// between the samples stays below it too.
///
/// It looks ahead, so it delays the audio by [`Processor::latency`].
#[derive(Clone, Debug)]
pub struct Limiter {
    ceiling: f64,
    lookahead: f64,
    release: f64,
    sample_rate: f64,
    release_rate: f64,
    window: usize,
    minimums: VecDeque<(usize, f64)>,
    clock: usize,
    envelope: f64,
    averages: Vec<f64>,
    total: f64,
    delayed: Vec<f64>,
    channels: usize,
    position: usize,
    between: Option<Between>,
    gain: f64,
}

/// More than a meter uses, because the limiter also has to see the highest frequencies.
const TAPS: usize = 48;

/// Finds peaks between the samples.
#[derive(Clone, Debug)]
struct Between {
    interpolator: Interpolator<TAPS>,
    history: Vec<[f32; TAPS]>,
}

impl Limiter {
    /// The ceiling is in dB, and the times are in seconds.
    pub fn new(ceiling: f64, lookahead: f64, release: f64) -> Result<Self, DspError> {
        for (name, value) in [("lookahead", lookahead), ("release", release)] {
            if !value.is_finite() || value < 0.0 {
                return Err(DspError::Parameter { name, value });
            }
        }
        Ok(Self {
            ceiling: decibels_to_gain(ceiling),
            lookahead,
            release,
            sample_rate: 48_000.0,
            release_rate: 1.0,
            window: 1,
            minimums: VecDeque::new(),
            clock: 0,
            envelope: 1.0,
            averages: Vec::new(),
            total: 0.0,
            delayed: Vec::new(),
            channels: 0,
            position: 0,
            between: None,
            gain: 1.0,
        })
    }

    /// Measures at four times the sample rate, as a converter plays the signal. This adds 24
    /// samples of delay.
    pub fn true_peak(mut self) -> Self {
        self.between = Some(Between {
            interpolator: Interpolator::new(48_000.0),
            history: Vec::new(),
        });
        self
    }

    /// The time in seconds until the gain is back.
    pub fn set_release(&mut self, release: f64) {
        self.release = release.max(0.0);
        self.release_rate = if self.release > 0.0 {
            1.0 - (-1.0 / (self.release * self.sample_rate)).exp()
        } else {
            1.0
        };
    }

    /// The gain of the last sample, from 0 to 1.
    pub fn gain(&self) -> f64 {
        self.gain
    }

    /// How much later the signal comes than its measurement.
    fn delay(&self) -> usize {
        self.window + if self.between.is_some() { TAPS / 2 } else { 0 }
    }

    pub fn set_ceiling(&mut self, ceiling: f64) {
        self.ceiling = decibels_to_gain(ceiling);
    }

    fn clear(&mut self) {
        self.minimums.clear();
        self.clock = 0;
        self.envelope = 1.0;
        self.averages.fill(1.0);
        self.total = self.window as f64;
        self.delayed.fill(0.0);
        self.position = 0;
        self.gain = 1.0;
        if let Some(between) = &mut self.between {
            between.history.fill([0.0; TAPS]);
        }
    }

    /// Replaces one frame of a block with the limited one from [`Processor::latency`] earlier.
    pub fn tick<S: Sample>(&mut self, block: &mut dyn ChannelsMut<S>, frame: usize) {
        let channels = block.channel_count().min(self.channels);
        let delay = self.delay();
        let mut peak = 0.0f64;
        for channel in 0..channels {
            let sample = block.channel(channel)[frame].to_f64();
            peak = peak.max(sample.abs());
            if let Some(Between {
                interpolator,
                history,
            }) = &mut self.between
            {
                history[channel].rotate_right(1);
                history[channel][0] = sample as f32;
                peak = peak.max(interpolator.peak(&history[channel]).into());
            }
            self.delayed[self.position * self.channels + channel] = sample;
        }
        let gain = self.next_gain(peak);
        self.gain = gain;
        self.position = (self.position + 1) % delay;
        for channel in 0..channels {
            let sample = self.delayed[self.position * self.channels + channel] * gain;
            block.channel_mut(channel)[frame] =
                S::from_f64(sample.max(-self.ceiling).min(self.ceiling));
        }
    }

    fn next_gain(&mut self, peak: f64) -> f64 {
        let wanted = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        while self
            .minimums
            .back()
            .is_some_and(|&(_, gain)| gain >= wanted)
        {
            self.minimums.pop_back();
        }
        self.minimums.push_back((self.clock, wanted));
        let hold = self.window - usize::from(self.between.is_none());
        if self
            .minimums
            .front()
            .is_some_and(|&(time, _)| self.clock.wrapping_sub(time) > hold)
        {
            self.minimums.pop_front();
        }
        self.clock = self.clock.wrapping_add(1);
        let lowest = self.minimums.front().map_or(1.0, |&(_, gain)| gain);
        self.envelope = lowest.min(self.envelope + (1.0 - self.envelope) * self.release_rate);
        let place = self.clock % self.window;
        self.total += self.envelope - self.averages[place];
        self.averages[place] = self.envelope;
        self.total / self.window as f64
    }
}

impl<S: Sample> Processor<S> for Limiter {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.window = ((self.lookahead * spec.sample_rate) as usize).max(1);
        self.sample_rate = spec.sample_rate;
        self.set_release(self.release);
        self.channels = spec.channels;
        self.minimums = VecDeque::with_capacity(self.window + 2);
        if let Some(between) = &mut self.between {
            between.interpolator = Interpolator::new(spec.sample_rate);
            between.history = vec![[0.0; TAPS]; spec.channels];
        }
        self.averages = vec![1.0; self.window];
        self.delayed = vec![0.0; self.delay() * spec.channels];
        self.clear();
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        for frame in 0..block.frames() {
            self.tick(block, frame);
        }
    }

    fn reset(&mut self) {
        self.clear();
    }

    fn latency(&self) -> usize {
        self.delay() - 1
    }
}

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup::dsp::{Ballistics, DspError, FilterMode, ProcessSpec, Processor, StateVariableFilter};

use crate::Controls;
use crate::controls::{BANDS, Count, Mode, Route};

/// Two filters in a row are narrower than one, so each gets this share of the sharpness.
const PAIR: f64 = 0.644;
/// No band follows the voice faster than its own waves, or it would copy them.
const WAVES: f64 = 1.5;
/// The band level that no depth changes. Louder ones grow with the depth and others shrink.
const MIDDLE: f64 = 0.08;
/// The level that `enhance` brings each band of the synth to, before the tilt.
const EVEN: f64 = 0.2;
/// The most that `enhance` lifts a band.
const MOST_LIFT: f64 = 10.0;

struct Shape {
    bands: usize,
    /// Above 1, the bands leave gaps. Below 1, they overlap.
    sharpness: f64,
    attack: f64,
    release: f64,
    /// Turns the level of a voice band into a gain that keeps the sound as loud as the voice.
    loudness: f64,
}

impl Mode {
    fn shape(self) -> Shape {
        let (bands, sharpness, attack, release, loudness) = match self {
            Self::Smooth => (BANDS, 1.6, 0.002, 0.014, 10.6),
            Self::Vintage => (16, 1.4, 0.002, 0.014, 7.6),
            Self::Hard => (10, 2.2, 0.001, 0.008, 6.3),
        };
        Shape {
            bands,
            sharpness,
            attack,
            release,
            loudness,
        }
    }
}

/// Where the bands are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub mode: Mode,
    pub count: Count,
    /// The middle of the lowest and of the highest band, in octaves above 1 Hz.
    pub low: f64,
    pub high: f64,
    /// How far the bands of the synth are above those of the voice, in octaves.
    pub shift: f64,
}

impl Layout {
    pub(crate) fn new(controls: &Controls) -> Self {
        Self {
            mode: controls.mode.get(),
            count: controls.count.get(),
            low: controls.low.get().log2(),
            high: controls.high.get().log2(),
            shift: controls.shift.get() / 12.0,
        }
    }

    /// Whether the change needs a fade, because the bands do not match those of `other`.
    pub(crate) fn is_other_set(self, other: Self) -> bool {
        (self.mode, self.count) != (other.mode, other.count)
    }

    /// Goes a share of the way to `target`.
    pub(crate) fn approach(&mut self, target: Self, share: f64) {
        let places = [
            (&mut self.low, target.low),
            (&mut self.high, target.high),
            (&mut self.shift, target.shift),
        ];
        for (place, target) in places {
            *place += (target - *place) * share;
            if (target - *place).abs() < 1e-4 {
                *place = target;
            }
        }
    }

    pub(crate) fn bands(self) -> usize {
        self.count.number().unwrap_or(self.mode.shape().bands)
    }

    fn spacing(self) -> f64 {
        (self.high - self.low) / (self.bands() - 1) as f64
    }

    /// The middle of a band in Hz.
    fn frequency(self, band: usize) -> f64 {
        (self.low + self.spacing() * band as f64).exp2()
    }

    fn sharpness(self) -> f64 {
        let step = (self.spacing() / 2.0).exp2();
        self.mode.shape().sharpness * PAIR / (step - 1.0 / step)
    }

    fn loudness(self) -> f64 {
        let shape = self.mode.shape();
        shape.loudness * (self.bands() as f64 / shape.bands as f64).sqrt()
    }
}

struct Pair([StateVariableFilter; 2]);

impl Pair {
    fn new(sample_rate: f64, channels: usize) -> Result<Self, DspError> {
        let filter = || {
            let mut filter = StateVariableFilter::new(FilterMode::BandPass, 1000.0, 1.0)?;
            let spec = ProcessSpec::new(sample_rate, 1, channels)?;
            Processor::<f64>::prepare(&mut filter, spec)?;
            Ok::<_, DspError>(filter)
        };
        Ok(Self([filter()?, filter()?]))
    }

    fn set(&mut self, frequency: f64, q: f64) {
        for filter in &mut self.0 {
            // Both values are always in range.
            let _ = filter.set_q(q);
            let _ = filter.set_frequency(frequency);
        }
    }

    fn reset(&mut self) {
        for filter in &mut self.0 {
            Processor::<f64>::reset(filter);
        }
    }

    fn tick(&mut self, channel: usize, sample: f64, scale: f64) -> f64 {
        let first = self.0[0].tick(channel, sample).band * scale;
        self.0[1].tick(channel, first).band * scale
    }
}

struct Lane {
    voice: Pair,
    synth: Pair,
    follower: Ballistics,
    carrier: Ballistics,
    gains: [f64; 2],
    /// Speech and synths both get weaker towards the top, so high bands need a lift.
    tilt: f64,
    /// Fades the highest bands out when a shift moves them out of the audible range.
    presence: f64,
}

/// How the bands follow the voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Motion {
    pub rise: f64,
    pub fall: f64,
    pub depth: f64,
    pub enhance: f64,
    pub is_frozen: bool,
}

impl Motion {
    pub(crate) fn new(controls: &Controls) -> Self {
        Self {
            rise: controls.rise.get() / 100.0,
            fall: controls.fall.get() / 100.0,
            depth: controls.depth.get() / 100.0,
            enhance: controls.enhance.get() / 100.0,
            is_frozen: controls.freeze.get(),
        }
    }
}

/// The bands of the voice and those of the synth.
pub(crate) struct Bank {
    layout: Layout,
    motion: Motion,
    sample_rate: f64,
    lanes: Vec<Lane>,
    /// The level of every voice band at every sample, one band after the other.
    moves: Vec<f64>,
    levels: [f32; BANDS],
}

impl Bank {
    pub(crate) fn new(
        sample_rate: f64,
        max_frames: usize,
        channels: usize,
        layout: Layout,
        motion: Motion,
    ) -> Result<Self, DspError> {
        let lanes = (0..BANDS).map(|_| {
            let mut carrier = Ballistics::default();
            carrier.set(sample_rate, 0.005, 0.05);
            Ok(Lane {
                voice: Pair::new(sample_rate, 1)?,
                synth: Pair::new(sample_rate, channels.max(1))?,
                follower: Ballistics::default(),
                carrier,
                gains: [0.0; 2],
                tilt: 1.0,
                presence: 1.0,
            })
        });
        let mut bank = Self {
            layout,
            motion,
            sample_rate,
            lanes: lanes.collect::<Result<_, DspError>>()?,
            moves: vec![0.0; BANDS * max_frames],
            levels: [0.0; BANDS],
        };
        bank.set_layout(layout);
        Ok(bank)
    }

    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    /// The level that each voice band had at the end of the last block.
    pub(crate) fn levels(&self) -> &[f32] {
        &self.levels[..self.layout.bands()]
    }

    /// Moves the bands. Another number of bands starts from silence.
    pub(crate) fn set_layout(&mut self, layout: Layout) {
        let is_other_set = layout.is_other_set(self.layout);
        self.layout = layout;
        let q = layout.sharpness();
        let limit = self.sample_rate * 0.45;
        for (band, lane) in self.lanes.iter_mut().enumerate().take(layout.bands()) {
            let frequency = layout.frequency(band);
            lane.tilt = (frequency / 1000.0).sqrt();
            lane.voice.set(frequency.min(limit), q);
            let shifted = frequency * layout.shift.exp2();
            lane.presence = ((limit / shifted - 1.0) * 10.0).clamp(0.0, 1.0);
            lane.synth.set(shifted.min(limit), q);
        }
        if is_other_set {
            self.reset();
        }
        self.set_speed();
    }

    fn set_speed(&mut self) {
        let shape = self.layout.mode.shape();
        for (band, lane) in self.lanes.iter_mut().enumerate().take(self.layout.bands()) {
            let wave = WAVES / self.layout.frequency(band);
            lane.follower.set(
                self.sample_rate,
                shape.attack * self.motion.rise,
                (shape.release * self.motion.fall).max(wave),
            );
        }
    }

    /// Takes all settings at once, without a glide.
    pub(crate) fn jump_to(&mut self, motion: Motion, routes: impl Iterator<Item = Route>) {
        self.motion = motion;
        self.set_speed();
        for (lane, route) in self.lanes.iter_mut().zip(routes) {
            lane.gains = route.gains;
        }
    }

    pub(crate) fn reset(&mut self) {
        for lane in &mut self.lanes {
            lane.voice.reset();
            lane.synth.reset();
            lane.follower.reset(0.0);
            lane.carrier.reset(0.0);
        }
        self.levels = [0.0; BANDS];
    }

    /// Follows the voice and writes down the level of every band.
    fn listen(&mut self, voice: &[f32], depths: [f64; 2]) {
        let frames = voice.len();
        let scale = 1.0 / self.layout.sharpness();
        let step = (depths[1] - depths[0]) / frames.max(1) as f64;
        let is_plain = depths == [1.0; 2];
        let lanes = self
            .lanes
            .iter_mut()
            .zip(self.moves.chunks_mut(frames.max(1)));
        for (band, (lane, moves)) in lanes.enumerate().take(self.layout.bands()) {
            let mut depth = depths[0];
            for (sample, level) in voice.iter().zip(&mut *moves) {
                let heard = lane.voice.tick(0, f64::from(*sample), scale);
                *level = if self.motion.is_frozen {
                    lane.follower.level()
                } else {
                    lane.follower.tick(heard.abs())
                } * lane.tilt;
                if !is_plain {
                    depth += step;
                    *level = MIDDLE * (*level / MIDDLE).powf(depth.max(0.0));
                }
            }
            self.levels[band] = (lane.follower.level() * lane.tilt) as f32;
        }
    }

    /// Fills `output` with the synth as the voice speaks it. Every setting glides to its value.
    pub(crate) fn process(
        &mut self,
        voice: &[f32],
        synth: &AudioBuffer<f32>,
        output: &mut AudioBuffer<f32>,
        motion: Motion,
        routes: impl Iterator<Item = Route>,
    ) {
        output.clear();
        let before = self.motion;
        self.motion = motion;
        if (before.rise, before.fall) != (motion.rise, motion.fall) {
            self.set_speed();
        }
        self.listen(voice, [before.depth, motion.depth]);

        let channels = synth.channel_count().min(2);
        let frames = voice.len();
        let share = 1.0 / frames.max(1) as f64;
        // The filter's own band output is as loud as its sharpness.
        let scale = 1.0 / self.layout.sharpness();
        let count = self.layout.bands();
        let loudness = self.layout.loudness();
        for (lane, route) in self.lanes.iter_mut().zip(routes).take(count) {
            let from = route.from.min(count - 1);
            let moves = &self.moves[from * frames..(from + 1) * frames];
            let target = if channels == 1 {
                [route.gains[0].max(route.gains[1]); 2]
            } else {
                route.gains
            };
            let steps = [0, 1].map(|side| (target[side] - lane.gains[side]) * share);
            let mut enhance = before.enhance;
            let enhance_step = (motion.enhance - before.enhance) * share;
            let even = EVEN / lane.tilt;
            for (frame, level) in moves.iter().enumerate() {
                let mut sounds = [0.0; 2];
                for (channel, sound) in sounds.iter_mut().enumerate().take(channels) {
                    let sample = f64::from(synth.channel(channel)[frame]);
                    *sound = lane.synth.tick(channel, sample, scale);
                }
                let loudest = sounds[0].abs().max(sounds[1].abs());
                let carrier = lane.carrier.tick(loudest);
                enhance += enhance_step;
                let lift = 1.0 + (even / (carrier + even / MOST_LIFT) - 1.0) * enhance;
                let gain = level * loudness * lane.presence * lift;
                for channel in 0..channels {
                    lane.gains[channel] += steps[channel];
                    output.channel_mut(channel)[frame] +=
                        (sounds[channel] * gain * lane.gains[channel]) as f32;
                }
            }
            lane.gains = target;
        }
    }
}

use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use syrup::audio_basics::Interpolation;
use syrup::dsp::math::{decibels_to_gain, fast_tanh, gain_to_decibels, limit};
use syrup::dsp::{
    Ballistics, DelayLine, FilterMode, ProcessSpec, Processor, SmoothedValue, StateVariableFilter,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail, Transport};

use crate::{Change, Controls, Routing};

/// The longest delay in seconds, which holds a dotted whole note down to 45 BPM.
const LONGEST: f64 = 8.0;
const SMOOTHING: f64 = 0.03;
/// How long the read head needs for 63% of a new delay time.
const HEAD_SECONDS: f64 = 0.15;
/// The most the read head moves in one sample, so the pitch stays between a quarter and 1.75
/// times the original.
const HEAD_SPEED: f64 = 0.75;
const CROSSFADE: f64 = 0.04;
/// The rate in Hz and the depth in seconds at full wobble.
const WOW: (f64, f64) = (0.7, 0.0025);
const FLUTTER: (f64, f64) = (6.3, 0.00012);
/// The gain into the saturation at 0% and 100%.
const DRIVE: (f64, f64) = (0.5, 4.0);
const DUCK_ATTACK: f64 = 0.005;
const DUCK_RELEASE: f64 = 0.12;
/// Ducking starts at the first level and is complete at the second, in dB.
const DUCK_RANGE: (f64, f64) = (-45.0, -20.0);

/// The place where a line is read. It moves like a tape head or crossfades to the new place.
#[derive(Clone)]
struct Head {
    delay: f64,
    next: f64,
    fade: SmoothedValue,
}

impl Head {
    fn new(sample_rate: f64) -> Self {
        let mut fade = SmoothedValue::new(0.0);
        fade.prepare(sample_rate, CROSSFADE);
        Self {
            delay: 1.0,
            next: 1.0,
            fade,
        }
    }

    fn jump_to(&mut self, delay: f64) {
        self.delay = delay;
        self.next = delay;
        self.fade.jump_to(0.0);
    }

    fn read(&mut self, line: &DelayLine<f64>, target: f64, wobble: f64, step: f64) -> f64 {
        let share = self.fade.tick();
        if share >= 1.0 {
            self.jump_to(self.next);
        } else if self.next != self.delay {
            let [old, new] = [self.delay, self.next].map(|delay| line.read(delay + wobble));
            return old + (new - old) * share;
        }
        if step > 0.0 {
            let distance = (target - self.delay) * step;
            self.delay += limit(distance, -HEAD_SPEED, HEAD_SPEED);
            self.next = self.delay;
        } else if (target - self.delay).abs() > 0.5 {
            self.next = target;
            self.fade.set_target(1.0);
        }
        line.read(self.delay + wobble)
    }
}

struct Lane {
    line: DelayLine<f64>,
    head: Head,
}

struct Filters {
    low_cut: StateVariableFilter,
    high_cut: StateVariableFilter,
}

pub struct DelayProcessor {
    controls: Controls,
    sample_rate: f64,
    lanes: Vec<Lane>,
    filters: Option<Filters>,
    /// The feedback, the drive, the wobble, the share of ping-pong and the mix.
    smooth: [SmoothedValue; 5],
    level: Ballistics,
    wow: f64,
    flutter: f64,
}

impl DelayProcessor {
    pub(crate) fn new(controls: Controls) -> Self {
        Self {
            controls,
            sample_rate: 48_000.0,
            lanes: Vec::new(),
            filters: None,
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
            level: Ballistics::default(),
            wow: 0.0,
            flutter: 0.0,
        }
    }

    fn set_targets(&mut self) {
        let controls = &self.controls;
        let is_on = !controls.bypass.get();
        let saturation = controls.saturation.get() / 100.0;
        let targets = [
            controls.feedback.get() / 100.0,
            DRIVE.0 * (DRIVE.1 / DRIVE.0).powf(saturation),
            controls.wobble.get() / 100.0,
            f64::from(u8::from(controls.routing.get() == Routing::PingPong)),
            f64::from(u8::from(is_on)) * controls.mix.get() / 100.0,
        ];
        for (value, target) in self.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
        if let Some(filters) = &mut self.filters {
            let highest = self.sample_rate * 0.45;
            // Both frequencies are always above zero and below half the sample rate.
            let _ = filters
                .low_cut
                .set_frequency(controls.low_cut.get().min(highest));
            let _ = filters
                .high_cut
                .set_frequency(controls.high_cut.get().min(highest));
        }
    }

    /// The place in each line that plays now, counted from the sample before this one.
    fn delays(&self, transport: &Transport) -> [f64; 2] {
        let controls = &self.controls;
        let seconds = if controls.sync.get() {
            let tempo = transport.tempo.filter(|&tempo| tempo > 0.0);
            let beats = controls.division.get().beats() * controls.feel.get().factor();
            beats * 60.0 / tempo.unwrap_or(120.0)
        } else {
            controls.time.get() / 1000.0
        };
        [1.0, 1.0 + controls.offset.get() / 100.0]
            .map(|factor| limit(seconds * factor, 0.001, LONGEST) * self.sample_rate - 1.0)
    }
}

impl AudioProcessor for DelayProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let longest = ((LONGEST + 2.0 * (WOW.1 + FLUTTER.1)) * setup.sample_rate).ceil() as usize;
        self.lanes = (0..channels)
            .map(|_| Lane {
                line: DelayLine::new(longest, Interpolation::Lagrange),
                head: Head::new(setup.sample_rate),
            })
            .collect();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        let filter = |mode, frequency| -> Result<_, PluginError> {
            let mut filter = StateVariableFilter::new(mode, frequency, FRAC_1_SQRT_2)?;
            Processor::<f64>::prepare(&mut filter, spec)?;
            Ok(filter)
        };
        self.filters = Some(Filters {
            low_cut: filter(FilterMode::HighPass, 80.0)?,
            high_cut: filter(FilterMode::LowPass, 500.0)?,
        });
        for value in &mut self.smooth {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        self.level.set(setup.sample_rate, DUCK_ATTACK, DUCK_RELEASE);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.set_targets();
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        for lane in &mut self.lanes {
            lane.line.reset();
            lane.head.jump_to(0.0);
        }
        if let Some(filters) = &mut self.filters {
            Processor::<f64>::reset(&mut filters.low_cut);
            Processor::<f64>::reset(&mut filters.high_cut);
        }
        self.level.reset(0.0);
        self.wow = 0.0;
        self.flutter = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.set_targets();
        let delays = self.delays(&block.transport);
        let ducking = self.controls.ducking.get();
        let step = match self.controls.change.get() {
            Change::Tape => 1.0 / (HEAD_SECONDS * self.sample_rate),
            Change::Clean => 0.0,
        };
        let Some(filters) = &mut self.filters else {
            return;
        };
        let channels = block.audio.channel_count().min(self.lanes.len()).min(2);
        for (lane, delay) in self.lanes.iter_mut().zip(delays) {
            // Nothing has played yet, so there is no old time to leave.
            if lane.head.delay == 0.0 {
                lane.head.jump_to(delay);
            }
        }
        for frame in 0..block.audio.frames() {
            let [feedback, drive, wobble, pong, mix] =
                self.smooth.each_mut().map(SmoothedValue::tick);
            let pong = if channels == 2 { pong } else { 0.0 };
            let sway = |phase: f64, depth: f64| (1.0 + (TAU * phase).sin()) * depth;
            let wobble =
                wobble * self.sample_rate * (sway(self.wow, WOW.1) + sway(self.flutter, FLUTTER.1));
            self.wow = (self.wow + WOW.0 / self.sample_rate).fract();
            self.flutter = (self.flutter + FLUTTER.0 / self.sample_rate).fract();

            let mut dry = [0.0; 2];
            let mut echo = [0.0; 2];
            for (channel, lane) in self.lanes.iter_mut().enumerate().take(channels) {
                let input = f64::from(block.audio.channel(channel)[frame]);
                dry[channel] = if input.is_finite() { input } else { 0.0 };
                let played = lane.head.read(&lane.line, delays[channel], wobble, step);
                let played = filters.low_cut.tick(channel, played).high;
                let played = filters.high_cut.tick(channel, played).low;
                echo[channel] = fast_tanh(played * drive) / drive;
            }

            let middle = (dry[0] + dry[1]) * 0.5;
            let starts = [middle, 0.0];
            for (channel, lane) in self.lanes.iter_mut().enumerate().take(channels) {
                let straight = dry[channel] + echo[channel] * feedback;
                let crossed = starts[channel] + echo[1 - channel] * feedback;
                lane.line.push(straight + (crossed - straight) * pong);
            }

            let peak = dry[0].abs().max(dry[1].abs());
            let level = gain_to_decibels(self.level.tick(peak));
            let share = (level - DUCK_RANGE.0) / (DUCK_RANGE.1 - DUCK_RANGE.0);
            // Strong saturation makes the echoes quieter, and the square root wins back half of it.
            let wet = decibels_to_gain(-ducking * limit(share, 0.0, 1.0)) * drive.max(1.0).sqrt();
            for channel in 0..channels {
                let output = dry[channel] + (echo[channel] * wet - dry[channel]) * mix;
                block.audio.channel_mut(channel)[frame] = output as f32;
            }
        }
    }

    fn tail(&self) -> Tail {
        // Feedback can rise to 110% at any time, and the echoes then never end.
        Tail::Infinite
    }
}

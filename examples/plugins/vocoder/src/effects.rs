use std::f64::consts::TAU;

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut, Interpolation};
use syrup::dsp::{
    Ballistics, DelayLine, DspError, FilterMode, ProcessSpec, Processor, SmoothedValue,
    StateVariableFilter,
};

const SMOOTHING: f64 = 0.02;
/// The middle, the slow sweep and the fast sweep of the copies, in seconds.
const DELAYS: [f64; 3] = [0.012, 0.0035, 0.0004];
const RATES: [f64; 2] = [0.6, 6.1];
const COPIES: usize = 3;

/// Drives the synth and doubles it with three moving copies.
pub(crate) struct Color {
    sample_rate: f64,
    lines: [DelayLine<f32>; 2],
    phases: [f64; 2],
    drive: SmoothedValue,
    ensemble: SmoothedValue,
}

impl Color {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let longest = DELAYS.iter().sum::<f64>() * sample_rate;
        let line = || DelayLine::new(longest.ceil() as usize + 2, Interpolation::CatmullRom);
        let smooth = || {
            let mut value = SmoothedValue::new(0.0);
            value.prepare(sample_rate, SMOOTHING);
            value
        };
        Self {
            sample_rate,
            lines: [line(), line()],
            phases: [0.0; 2],
            drive: smooth(),
            ensemble: smooth(),
        }
    }

    pub(crate) fn set(&mut self, drive: f64, ensemble: f64) {
        self.drive.set_target(drive);
        self.ensemble.set_target(ensemble);
    }

    pub(crate) fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::reset);
        self.phases = [0.0; 2];
        self.drive.finish();
        self.ensemble.finish();
    }

    pub(crate) fn process(&mut self, audio: &mut AudioBuffer<f32>) {
        let channels = audio.channel_count().min(2);
        for frame in 0..audio.frames() {
            let (drive, ensemble) = (self.drive.tick(), self.ensemble.tick());
            for (phase, rate) in self.phases.iter_mut().zip(RATES) {
                *phase = (*phase + rate / self.sample_rate).fract();
            }
            for channel in 0..channels {
                let sample = &mut audio.channel_mut(channel)[frame];
                let mut sound = f64::from(*sample);
                if drive > 0.0 {
                    let push = 1.0 + drive * 15.0;
                    sound += ((sound * push).tanh() - sound) * drive.sqrt();
                }
                let line = &mut self.lines[channel];
                line.push(sound as f32);
                if ensemble > 0.0 {
                    let mut copies = 0.0;
                    for copy in 0..COPIES {
                        let place = copy as f64 / COPIES as f64 + channel as f64 * 0.25;
                        let [slow, fast] = self.phases.map(|phase| ((phase + place) * TAU).sin());
                        let delay = DELAYS[0] + DELAYS[1] * slow + DELAYS[2] * fast;
                        copies += f64::from(line.read(delay * self.sample_rate));
                    }
                    sound += (copies / (COPIES as f64).sqrt() - sound) * ensemble * 0.7;
                }
                *sample = sound as f32;
            }
        }
    }
}

/// Finds the "s" and "t" of the voice, which are high noise.
pub(crate) struct Sibilance {
    filter: StateVariableFilter,
    high: Ballistics,
    whole: Ballistics,
    carrier: Ballistics,
    amount: SmoothedValue,
}

impl Sibilance {
    pub(crate) fn new(sample_rate: f64) -> Result<Self, DspError> {
        let corner = 4500.0_f64.min(sample_rate * 0.4);
        let mut filter = StateVariableFilter::new(FilterMode::HighPass, corner, 0.707)?;
        Processor::<f64>::prepare(&mut filter, ProcessSpec::new(sample_rate, 1, 1)?)?;
        let follower = |attack, release| {
            let mut follower = Ballistics::default();
            follower.set(sample_rate, attack, release);
            follower
        };
        let mut amount = SmoothedValue::new(0.0);
        amount.prepare(sample_rate, SMOOTHING);
        Ok(Self {
            filter,
            high: follower(0.002, 0.015),
            whole: follower(0.002, 0.015),
            carrier: follower(0.005, 0.03),
            amount,
        })
    }

    pub(crate) fn set(&mut self, amount: f64) {
        self.amount.set_target(amount);
    }

    pub(crate) fn reset(&mut self) {
        Processor::<f64>::reset(&mut self.filter);
        for follower in [&mut self.high, &mut self.whole, &mut self.carrier] {
            follower.reset(0.0);
        }
        self.amount.finish();
    }

    /// The part of `voice` to pass. Nothing passes while the synth is silent.
    #[inline]
    pub(crate) fn tick(&mut self, voice: f64, synth: f64) -> f64 {
        let high = self.filter.tick(0, voice).high;
        let level = self.high.tick(high.abs());
        let whole = self.whole.tick(voice.abs());
        let carrier = self.carrier.tick(f64::from(u8::from(synth.abs() > 1e-5)));
        let share = ((level / (whole + 1e-6) - 0.35) * 4.0).clamp(0.0, 1.0);
        high * share * carrier * self.amount.tick()
    }
}

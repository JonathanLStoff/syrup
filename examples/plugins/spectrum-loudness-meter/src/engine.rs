use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use syrup::dsp::analysis::{TapReader, TapWriter, tap};
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::{LoudnessMeter, SmoothedValue};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::{Controls, Listen};

/// Samples of both channels in turns, enough for the longest part of the spectrum.
pub(crate) const HISTORY: usize = 16384 * 2;
const SMOOTHING: f64 = 0.02;
/// How often the numbers are worked out, in seconds.
const REFRESH: f64 = 0.05;
/// The time over which the correlation is averaged.
const CORRELATION: f64 = 0.3;
const CHUNK: usize = 64;

/// One number that the meters show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Momentary,
    ShortTerm,
    Integrated,
    Range,
    TruePeak,
    LoudestMomentary,
    LoudestShortTerm,
    /// From -1 for channels that cancel each other to 1 for mono.
    Correlation,
}

impl Reading {
    const COUNT: usize = 8;
}

/// The numbers of the meters, from the audio thread to the window.
#[derive(Clone)]
pub struct Readings(Arc<Shared>);

struct Shared {
    values: [AtomicU32; Reading::COUNT],
    sample_rate: AtomicU32,
    is_reset_asked: AtomicBool,
    tap: Mutex<TapReader>,
}

impl Default for Readings {
    fn default() -> Self {
        let quiet = f32::NEG_INFINITY.to_bits();
        let readings = Self(Arc::new(Shared {
            values: std::array::from_fn(|_| AtomicU32::new(quiet)),
            sample_rate: AtomicU32::new(0),
            is_reset_asked: AtomicBool::new(false),
            tap: Mutex::new(tap(HISTORY).1),
        }));
        readings.write(Reading::Range, 0.0);
        readings.write(Reading::Correlation, 0.0);
        readings
    }
}

impl Readings {
    pub fn get(&self, reading: Reading) -> f64 {
        f32::from_bits(self.0.values[reading as usize].load(Ordering::Relaxed)).into()
    }

    fn write(&self, reading: Reading, value: f64) {
        self.0.values[reading as usize].store((value as f32).to_bits(), Ordering::Relaxed);
    }

    /// Starts to measure again from the next block on.
    pub fn reset(&self) {
        self.0.is_reset_asked.store(true, Ordering::Release);
    }

    pub(crate) fn sample_rate(&self) -> f32 {
        f32::from_bits(self.0.sample_rate.load(Ordering::Relaxed))
    }

    /// The latest samples of both channels in turns. Not for the audio thread.
    pub(crate) fn samples(&self, use_samples: impl FnOnce(&[f32])) {
        let mut tap = self.0.tap.lock().unwrap_or_else(PoisonError::into_inner);
        use_samples(tap.read());
    }

    fn connect(&self) -> TapWriter {
        let (writer, reader) = tap(HISTORY);
        *self.0.tap.lock().unwrap_or_else(PoisonError::into_inner) = reader;
        writer
    }
}

pub struct LoudnessProcessor {
    controls: Controls,
    readings: Readings,
    tap: TapWriter,
    /// Missing at sample rates that are too low for the standard.
    meter: Option<LoudnessMeter>,
    /// How much of the left and right input goes to the left output, and then to the right.
    mix: [SmoothedValue; 4],
    is_mono: bool,
    was_playing: bool,
    until_refresh: usize,
    sample_rate: f64,
    /// Left times right, left squared and right squared, averaged.
    products: [f64; 3],
}

const UNCHANGED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

impl LoudnessProcessor {
    pub(crate) fn new(controls: Controls, readings: Readings) -> Self {
        Self {
            tap: readings.connect(),
            controls,
            readings,
            meter: None,
            mix: UNCHANGED.map(SmoothedValue::new),
            is_mono: false,
            was_playing: false,
            until_refresh: 0,
            sample_rate: 48_000.0,
            products: [0.0; 3],
        }
    }

    fn wanted_mix(&self) -> [f64; 4] {
        let controls = &self.controls;
        if controls.bypass.get() {
            return UNCHANGED;
        }
        let gain = decibels_to_gain(controls.gain.get());
        let sign = |is_inverted: bool| if is_inverted { -gain } else { gain };
        let (left, right) = (
            sign(controls.invert_left.get()),
            sign(controls.invert_right.get()),
        );
        if self.is_mono {
            return [left, 0.0, 0.0, right];
        }
        let rows = if controls.swap.get() {
            [[0.0, right], [left, 0.0]]
        } else {
            [[left, 0.0], [0.0, right]]
        };
        let half = |sign: f64| {
            let [a, b] = [0, 1].map(|input| (rows[0][input] + sign * rows[1][input]) / 2.0);
            [a, b, a, b]
        };
        match controls.listen.get() {
            Listen::Stereo => [rows[0][0], rows[0][1], rows[1][0], rows[1][1]],
            Listen::Mono => half(1.0),
            Listen::Side => half(-1.0),
        }
    }

    fn apply_tools(&mut self, block: &mut ProcessBlock<'_>) {
        let wanted = self.wanted_mix();
        for (value, target) in self.mix.iter_mut().zip(wanted) {
            value.set_target(target);
        }
        if wanted == UNCHANGED && !self.mix.iter().any(SmoothedValue::is_moving) {
            return;
        }
        for frame in 0..block.audio.frames() {
            let [a, b, c, d] = self.mix.each_mut().map(SmoothedValue::tick);
            let left = f64::from(block.audio.channel(0)[frame]);
            if self.is_mono {
                block.audio.channel_mut(0)[frame] = (left * a) as f32;
                continue;
            }
            let right = f64::from(block.audio.channel(1)[frame]);
            block.audio.channel_mut(0)[frame] = (left * a + right * b) as f32;
            block.audio.channel_mut(1)[frame] = (left * c + right * d) as f32;
        }
    }

    fn clear(&mut self) {
        if let Some(meter) = &mut self.meter {
            meter.reset();
        }
        self.publish();
    }

    fn publish(&self) {
        let Some(meter) = &self.meter else {
            return;
        };
        let peak = meter.true_peak(0).max(meter.true_peak(1));
        let values = [
            (Reading::Momentary, meter.momentary()),
            (Reading::ShortTerm, meter.short_term()),
            (Reading::Integrated, meter.integrated()),
            (Reading::Range, meter.loudness_range()),
            (Reading::TruePeak, peak),
            (Reading::LoudestMomentary, meter.loudest_momentary()),
            (Reading::LoudestShortTerm, meter.loudest_short_term()),
        ];
        for (reading, value) in values {
            self.readings.write(reading, value);
        }
    }

    fn measure(&mut self, block: &ProcessBlock<'_>) {
        let last = block.audio.channel_count() - 1;
        let is_held = self.controls.hold.get();
        let keep = (-1.0 / (CORRELATION * self.sample_rate)).exp();
        let mut pairs = [0.0f32; CHUNK * 2];
        let mut start = 0;
        while start < block.audio.frames() {
            let count = (block.audio.frames() - start).min(CHUNK);
            for (index, pair) in pairs.as_chunks_mut::<2>().0[..count].iter_mut().enumerate() {
                pair[0] = block.audio.channel(0)[start + index];
                pair[1] = block.audio.channel(last)[start + index];
                let (left, right) = (f64::from(pair[0]), f64::from(pair[1]));
                let now = [left * right, left * left, right * right];
                for (sum, now) in self.products.iter_mut().zip(now) {
                    *sum = now + (*sum - now) * keep;
                }
            }
            self.tap.push(&pairs[..count * 2]);
            if let Some(meter) = self.meter.as_mut().filter(|_| !is_held) {
                if self.is_mono {
                    let samples = &block.audio.channel(0)[start..start + count];
                    meter.push_interleaved(samples);
                } else {
                    meter.push_interleaved(&pairs[..count * 2]);
                }
            }
            start += count;
        }
        let [product, left, right] = self.products;
        let power = (left * right).sqrt();
        let correlation = if power > 1e-12 { product / power } else { 0.0 };
        self.readings.write(Reading::Correlation, correlation);
    }
}

impl AudioProcessor for LoudnessProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        self.is_mono = setup.layout.output.channels() == 1;
        self.meter = LoudnessMeter::new(setup.sample_rate, setup.layout.output).ok();
        for value in &mut self.mix {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        let rate = (setup.sample_rate as f32).to_bits();
        self.readings.0.sample_rate.store(rate, Ordering::Relaxed);
        self.reset();
        self.clear();
        Ok(())
    }

    fn reset(&mut self) {
        let wanted = self.wanted_mix();
        for (value, target) in self.mix.iter_mut().zip(wanted) {
            value.jump_to(target);
        }
        self.products = [0.0; 3];
        self.until_refresh = 0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let is_playing = block.transport.playing.unwrap_or(false);
        let has_started = is_playing && !self.was_playing;
        self.was_playing = is_playing;
        let is_asked = self
            .readings
            .0
            .is_reset_asked
            .swap(false, Ordering::Acquire);
        if is_asked || has_started && self.controls.reset_on_start.get() {
            self.clear();
        }
        self.apply_tools(block);
        self.measure(block);
        let frames = block.audio.frames();
        self.until_refresh = self.until_refresh.saturating_sub(frames);
        if self.until_refresh == 0 {
            self.until_refresh = (REFRESH * self.sample_rate) as usize;
            self.publish();
        }
    }
}

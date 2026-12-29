use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup::audio_basics::Channels;
use syrup::dsp::analysis::PeakWriter;
use syrup::dsp::math::{decibels_to_gain, gain_to_decibels};
use syrup::dsp::{Ballistics, CompressorSettings, FilterMode, SmoothedValue, StateVariableFilter};
use syrup::processors::{AudioProcessor, Param, PluginError, ProcessBlock, ProcessSetup};

use crate::{Controls, Style};

const SMOOTHING: f64 = 0.02;
const SILENCE: f64 = -120.0;
/// The slow part of an optical release takes this many times longer than the fast part.
const SLOW_RELEASE: f64 = 6.0;
const FAST_SHARE: f64 = 0.6;
const OPTICAL_KNEE: f64 = 12.0;

/// What the window shows: the level that is measured and the reduction, both in dB.
#[derive(Clone, Default)]
pub(crate) struct Activity(Arc<[AtomicU32; 2]>);

impl Activity {
    fn write(&self, level: f64, reduction: f64) {
        for (slot, value) in self.0.iter().zip([level, reduction]) {
            slot.store((value as f32).to_bits(), Ordering::Relaxed);
        }
    }

    pub(crate) fn read(&self) -> [f32; 2] {
        [0, 1].map(|slot| f32::from_bits(self.0[slot].load(Ordering::Relaxed)))
    }
}

#[derive(Clone)]
pub(crate) struct Meters {
    pub input: PeakWriter,
    pub output: PeakWriter,
    pub activity: Activity,
}

pub struct CompressorProcessor {
    controls: Controls,
    meters: Meters,
    sample_rate: f64,
    key_filter: StateVariableFilter,
    fast: Ballistics,
    slow: Ballistics,
    makeup: SmoothedValue,
    mix: SmoothedValue,
    reduction: f64,
    /// The largest reduction in the last block.
    strongest: f64,
}

impl CompressorProcessor {
    pub(crate) fn new(controls: Controls, meters: Meters) -> Self {
        Self {
            controls,
            meters,
            sample_rate: 48_000.0,
            key_filter: StateVariableFilter::new(FilterMode::HighPass, 20.0, 0.707)
                .expect("20 Hz is a valid frequency"),
            fast: Ballistics::default(),
            slow: Ballistics::default(),
            makeup: SmoothedValue::new(1.0),
            mix: SmoothedValue::new(1.0),
            reduction: 0.0,
            strongest: 0.0,
        }
    }

    fn settings(&self) -> CompressorSettings {
        let seconds = |param: &Param<f64>| param.get() / 1000.0;
        let ratio = self.controls.ratio.get();
        let settings = CompressorSettings {
            threshold: self.controls.threshold.get(),
            ratio,
            knee: self.controls.knee.get(),
            attack: seconds(&self.controls.attack),
            release: seconds(&self.controls.release),
            ..CompressorSettings::default()
        };
        match self.controls.style.get() {
            Style::Clean => settings,
            // The loop between output and gain is only stable if the attack is not much shorter
            // than `ratio` samples.
            Style::Optical => CompressorSettings {
                knee: settings.knee + OPTICAL_KNEE,
                attack: settings.attack.max(2.0 * ratio / self.sample_rate),
                ..settings
            },
        }
    }

    fn makeup_gain(&self, settings: &CompressorSettings) -> f64 {
        let automatic = if self.controls.auto_makeup.get() {
            -settings.gain_at(0.0) / 2.0
        } else {
            0.0
        };
        decibels_to_gain(self.controls.makeup.get() + automatic)
    }
}

/// The gain change for a level measured after the gain, which gives the same `ratio` in the end.
fn feedback_reduction(settings: &CompressorSettings, level: f64) -> f64 {
    let over = level - settings.threshold;
    let half = settings.knee / 2.0;
    let bent = if over <= -half {
        0.0
    } else if over < half {
        (over + half).powi(2) / (4.0 * half)
    } else {
        over
    };
    bent * (settings.ratio - 1.0)
}

impl AudioProcessor for CompressorProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup
            .layout
            .input
            .channels()
            .max(setup.layout.sidechain.channels());
        self.key_filter = StateVariableFilter::new(FilterMode::HighPass, 20.0, 0.707)?;
        syrup::dsp::Processor::<f64>::prepare(
            &mut self.key_filter,
            syrup::dsp::ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?,
        )?;
        self.makeup.prepare(setup.sample_rate, SMOOTHING);
        self.mix.prepare(setup.sample_rate, SMOOTHING);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        syrup::dsp::Processor::<f64>::reset(&mut self.key_filter);
        self.fast.reset(0.0);
        self.slow.reset(0.0);
        self.makeup.jump_to(self.makeup_gain(&self.settings()));
        self.mix.jump_to(self.controls.mix.get() / 100.0);
        self.reduction = 0.0;
        self.strongest = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let channels = block.audio.channel_count();
        for channel in 0..channels {
            self.meters
                .input
                .push(channel, block.audio.channel(channel));
        }
        let settings = self.settings();
        let is_optical = self.controls.style.get() == Style::Optical;
        let is_bypassed = self.controls.bypass.get();
        let key = block.sidechain.filter(|_| self.controls.external_key.get());
        let low_cut = self.controls.key_low_cut.get().min(self.sample_rate * 0.45);
        let _ = self.key_filter.set_frequency(low_cut);
        self.fast
            .set(self.sample_rate, settings.attack, settings.release);
        self.slow.set(
            self.sample_rate,
            settings.attack,
            settings.release * SLOW_RELEASE,
        );
        self.makeup.set_target(self.makeup_gain(&settings));
        self.mix.set_target(self.controls.mix.get() / 100.0);
        let (mut loudest, mut strongest) = (0.0f64, 0.0f64);
        for frame in 0..block.audio.frames() {
            let channels = key.map_or(block.audio.channel_count(), Channels::channel_count);
            let level = (0..channels).fold(0.0, |level: f64, channel| {
                let source =
                    key.map_or_else(|| block.audio.channel(channel), |key| key.channel(channel));
                let sample = f64::from(source[frame]);
                level.max(self.key_filter.tick(channel, sample).high.abs())
            });
            let reduction = if is_optical {
                // An external key never passes through the gain, so the loop is closed here.
                let after = level * decibels_to_gain(-self.reduction);
                let wanted = feedback_reduction(&settings, gain_to_decibels(after).max(SILENCE));
                let slow = self.slow.tick(wanted);
                self.fast.tick(wanted) * FAST_SHARE + slow * (1.0 - FAST_SHARE)
            } else {
                self.fast
                    .tick(-settings.gain_at(gain_to_decibels(level).max(SILENCE)))
            };
            self.reduction = reduction;
            loudest = loudest.max(level);
            strongest = strongest.max(reduction);
            let mix = self.mix.tick();
            let wet = decibels_to_gain(-reduction) * self.makeup.tick() * mix + 1.0 - mix;
            if !is_bypassed {
                for channel in 0..channels {
                    block.audio.channel_mut(channel)[frame] *= wet as f32;
                }
            }
        }
        for channel in 0..channels {
            self.meters
                .output
                .push(channel, block.audio.channel(channel));
        }
        self.strongest = if is_bypassed { 0.0 } else { strongest };
        self.meters
            .activity
            .write(gain_to_decibels(loudest).max(SILENCE), self.strongest);
    }

    fn gain_reduction(&self) -> f64 {
        self.strongest
    }
}

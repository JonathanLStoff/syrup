use std::f64::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup::dsp::analysis::{TapReader, TapWriter, tap};
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::{
    Biquad, BiquadCoefficients, ProcessContext, ProcessSpec, Processor, SmoothedValue,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::controls::{BANDS, Band, Controls, Kind, Placement, Slope};

const SMOOTHING: f64 = 0.02;
/// How long a band fades out and in when its filter becomes another one.
const FADE: f64 = 0.01;
/// How long a band stays solo after the window stops asking for it, in seconds.
const SOLO_HOLD: f64 = 0.5;
/// A 48 dB filter needs this many second-order sections.
const SECTIONS: usize = 4;
pub(crate) const SPECTRUM_SIZE: usize = 4096;

/// What the window and the audio thread tell each other.
pub(crate) struct Link {
    sample_rate: AtomicU32,
    /// The number of the band to hear alone, or 0.
    solo: AtomicU32,
    /// Counts up while the window is open.
    pulse: AtomicU32,
    taps: [Mutex<TapReader>; 2],
}

impl Default for Link {
    fn default() -> Self {
        Self {
            sample_rate: AtomicU32::new(48_000.0_f32.to_bits()),
            solo: AtomicU32::new(0),
            pulse: AtomicU32::new(0),
            taps: [(); 2].map(|()| Mutex::new(tap(SPECTRUM_SIZE).1)),
        }
    }
}

impl Link {
    pub(crate) fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }

    pub(crate) fn set_solo(&self, band: u32) {
        self.solo.store(band, Ordering::Relaxed);
    }

    pub(crate) fn beat(&self) {
        self.pulse.fetch_add(1, Ordering::Relaxed);
    }

    /// The latest samples before (0) or after (1) the filters. Not for the audio thread.
    pub(crate) fn samples(&self, tap: usize, use_samples: impl FnOnce(&[f32])) {
        let mut tap = self.taps[tap]
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        use_samples(tap.read());
    }

    fn connect(&self) -> [TapWriter; 2] {
        [0, 1].map(|index| {
            let (writer, reader) = tap(SPECTRUM_SIZE);
            *self.taps[index]
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = reader;
            writer
        })
    }
}

/// Everything that decides the sound of a band.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) on: bool,
    pub(crate) placement: Placement,
    kind: Kind,
    slope: Slope,
    frequency: f64,
    gain: f64,
    q: f64,
}

impl Settings {
    pub(crate) fn read(band: &Band) -> Self {
        Self {
            on: band.on.get(),
            placement: band.placement.get(),
            kind: band.kind.get(),
            slope: band.slope.get(),
            frequency: band.frequency.get(),
            gain: band.gain.get(),
            q: band.q.get(),
        }
    }

    /// The filter as second-order sections. Those that it does not need change nothing.
    pub(crate) fn sections(&self, sample_rate: f64) -> [BiquadCoefficients; SECTIONS] {
        let mut sections = [BiquadCoefficients::IDENTITY; SECTIONS];
        let frequency = self.frequency.min(sample_rate * 0.49);
        let (gain, q) = (self.gain, self.q);
        let single = match self.kind {
            Kind::Bell => BiquadCoefficients::bell(sample_rate, frequency, q, gain),
            Kind::LowShelf => BiquadCoefficients::low_shelf(sample_rate, frequency, q, gain),
            Kind::HighShelf => BiquadCoefficients::high_shelf(sample_rate, frequency, q, gain),
            Kind::Notch => BiquadCoefficients::notch(sample_rate, frequency, q),
            Kind::LowCut | Kind::HighCut => {
                cut(&mut sections, self.kind, self.slope, frequency, sample_rate);
                return sections;
            }
        };
        sections[0] = single.unwrap_or(BiquadCoefficients::IDENTITY);
        sections
    }

    /// Lets through what the band works on.
    fn solo(&self, sample_rate: f64) -> BiquadCoefficients {
        let frequency = self.frequency.min(sample_rate * 0.49);
        let flat = BiquadCoefficients::BUTTERWORTH_Q;
        let filter = match self.kind {
            Kind::Bell | Kind::Notch => {
                BiquadCoefficients::band_pass(sample_rate, frequency, self.q)
            }
            Kind::LowShelf | Kind::LowCut => {
                BiquadCoefficients::low_pass(sample_rate, frequency, flat)
            }
            Kind::HighShelf | Kind::HighCut => {
                BiquadCoefficients::high_pass(sample_rate, frequency, flat)
            }
        };
        filter.unwrap_or(BiquadCoefficients::IDENTITY)
    }

    /// Changes between these two need a fade, because the old filter cannot turn into the new one.
    fn is_same_filter(&self, other: &Self) -> bool {
        (self.kind, self.slope, self.placement) == (other.kind, other.slope, other.placement)
    }
}

/// A Butterworth filter, which stays flat up to the cut.
fn cut(
    sections: &mut [BiquadCoefficients; SECTIONS],
    kind: Kind,
    slope: Slope,
    frequency: f64,
    sample_rate: f64,
) {
    let order = slope.order();
    for (index, section) in sections.iter_mut().enumerate().take(order / 2) {
        let angle = PI * (2 * index + 1) as f64 / (2 * order) as f64;
        let q = 0.5 / angle.sin();
        let filter = if kind == Kind::LowCut {
            BiquadCoefficients::high_pass(sample_rate, frequency, q)
        } else {
            BiquadCoefficients::low_pass(sample_rate, frequency, q)
        };
        *section = filter.unwrap_or(BiquadCoefficients::IDENTITY);
    }
    if order % 2 == 1 {
        let warped = (PI * frequency / sample_rate).tan();
        let (b0, b1) = if kind == Kind::LowCut {
            (1.0 / (1.0 + warped), -1.0 / (1.0 + warped))
        } else {
            (warped / (1.0 + warped), warped / (1.0 + warped))
        };
        sections[order / 2] = BiquadCoefficients {
            b0,
            b1,
            b2: 0.0,
            a1: (warped - 1.0) / (warped + 1.0),
            a2: 0.0,
        };
    }
}

/// One channel of sound, as the filters take it.
type Lane = AudioBuffer<f64>;

struct BandFilter {
    now: Settings,
    lanes: [[Biquad; SECTIONS]; 2],
    /// How much of the filtered sound replaces the sound before the band.
    share: SmoothedValue,
}

impl BandFilter {
    fn new(settings: Settings) -> Self {
        Self {
            now: settings,
            lanes: std::array::from_fn(|_| {
                std::array::from_fn(|_| Biquad::new(BiquadCoefficients::IDENTITY))
            }),
            share: SmoothedValue::new(0.0),
        }
    }

    fn sections(&mut self) -> impl Iterator<Item = &mut Biquad> {
        self.lanes.iter_mut().flatten()
    }

    fn load(&mut self, sample_rate: f64) {
        let sections = self.now.sections(sample_rate);
        for lane in &mut self.lanes {
            for (filter, coefficients) in lane.iter_mut().zip(sections) {
                filter.set_coefficients(coefficients);
            }
        }
    }

    /// Starts with these settings, without a fade.
    fn restart(&mut self, settings: Settings, sample_rate: f64) {
        self.now = settings;
        self.load(sample_rate);
        self.sections().for_each(Processor::<f64>::reset);
    }

    fn process(
        &mut self,
        wanted: Settings,
        sample_rate: f64,
        sound: &mut [Lane; 2],
        before: &mut Lane,
        channels: usize,
    ) {
        let is_silent = !self.share.is_moving() && self.share.clone().tick() == 0.0;
        if is_silent {
            if !wanted.on {
                return;
            }
            self.restart(wanted, sample_rate);
        }
        let is_same = self.now.is_same_filter(&wanted);
        if is_same && self.now != wanted {
            self.now = wanted;
            self.load(sample_rate);
        }
        self.share
            .set_target(f64::from(u8::from(wanted.on && is_same)));
        let lanes = match self.now.placement {
            Placement::Stereo => 0..channels,
            Placement::Mid => 0..1,
            Placement::Side => 1..channels,
        };
        let is_encoded = channels == 2 && self.now.placement != Placement::Stereo;
        if is_encoded {
            encode(sound);
        }
        let start = self.share.clone();
        for lane in lanes {
            let sound = &mut sound[lane];
            if self.share.is_moving() {
                before.channel_mut(0).copy_from_slice(sound.channel(0));
            }
            for filter in &mut self.lanes[lane] {
                filter.process(&mut ProcessContext::replacing(sound));
            }
            if self.share.is_moving() {
                let mut share = start.clone();
                for (sample, &before) in sound.channel_mut(0).iter_mut().zip(before.channel(0)) {
                    *sample = before + (*sample - before) * share.tick();
                }
            }
        }
        (0..sound[0].frames()).for_each(|_| {
            self.share.tick();
        });
        if is_encoded {
            decode(sound);
        }
    }
}

/// Turns left and right into middle and side.
fn encode([left, right]: &mut [Lane; 2]) {
    for (left, right) in left.channel_mut(0).iter_mut().zip(right.channel_mut(0)) {
        (*left, *right) = ((*left + *right) / 2.0, (*left - *right) / 2.0);
    }
}

fn decode([middle, side]: &mut [Lane; 2]) {
    for (middle, side) in middle.channel_mut(0).iter_mut().zip(side.channel_mut(0)) {
        (*middle, *side) = (*middle + *side, *middle - *side);
    }
}

pub struct EqProcessor {
    controls: Controls,
    link: Arc<Link>,
    taps: [TapWriter; 2],
    sample_rate: f64,
    bands: [BandFilter; BANDS],
    sound: [Lane; 2],
    before: Lane,
    /// The average of the channels, for the spectra.
    average: Vec<f32>,
    solo: Biquad,
    solo_sound: AudioBuffer<f64>,
    solo_share: SmoothedValue,
    pulse: u32,
    since_pulse: usize,
    gain: SmoothedValue,
    wet: SmoothedValue,
}

impl EqProcessor {
    pub(crate) fn new(controls: Controls, link: Arc<Link>) -> Self {
        Self {
            bands: controls
                .bands()
                .map(|band| BandFilter::new(Settings::read(band))),
            controls,
            taps: link.connect(),
            link,
            sample_rate: 48_000.0,
            sound: [(); 2].map(|()| AudioBuffer::new(1, 0)),
            before: AudioBuffer::new(1, 0),
            average: Vec::new(),
            solo: Biquad::new(BiquadCoefficients::IDENTITY),
            solo_sound: AudioBuffer::new(2, 0),
            solo_share: SmoothedValue::new(0.0),
            pulse: 0,
            since_pulse: usize::MAX,
            gain: SmoothedValue::new(1.0),
            wet: SmoothedValue::new(1.0),
        }
    }

    fn set_targets(&mut self) {
        let controls = &self.controls;
        self.gain
            .set_target(decibels_to_gain(controls.output.get()));
        self.wet
            .set_target(f64::from(u8::from(!controls.bypass.get())));
    }

    /// The band to hear alone, while the window is open.
    fn solo_band(&mut self, frames: usize) -> Option<usize> {
        let pulse = self.link.pulse.load(Ordering::Relaxed);
        self.since_pulse = if pulse == self.pulse {
            self.since_pulse.saturating_add(frames)
        } else {
            0
        };
        self.pulse = pulse;
        let is_open = (self.since_pulse as f64) < SOLO_HOLD * self.sample_rate;
        let band = self.link.solo.load(Ordering::Relaxed) as usize;
        (is_open && (1..=BANDS).contains(&band)).then(|| band - 1)
    }

    fn write_tap(&mut self, tap: usize, block: &dyn Channels<f32>) {
        let channels = block.channel_count().clamp(1, 2);
        self.average.clear();
        self.average.extend_from_slice(block.channel(0));
        for channel in 1..channels {
            for (sum, &sample) in self.average.iter_mut().zip(block.channel(channel)) {
                *sum = (*sum + sample) / 2.0;
            }
        }
        self.taps[tap].push(&self.average);
    }
}

impl AudioProcessor for EqProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        self.link
            .sample_rate
            .store((setup.sample_rate as f32).to_bits(), Ordering::Relaxed);
        let lane = ProcessSpec::new(setup.sample_rate, setup.max_frames, 1)?;
        for band in &mut self.bands {
            for filter in band.sections() {
                Processor::<f64>::prepare(filter, lane)?;
            }
            band.share.prepare(setup.sample_rate, FADE);
        }
        let both = ProcessSpec::new(setup.sample_rate, setup.max_frames, 2)?;
        Processor::<f64>::prepare(&mut self.solo, both)?;
        self.sound = [(); 2].map(|()| AudioBuffer::new(1, setup.max_frames));
        self.before = AudioBuffer::new(1, setup.max_frames);
        self.solo_sound = AudioBuffer::new(2, setup.max_frames);
        self.average = Vec::with_capacity(setup.max_frames);
        self.solo_share.prepare(setup.sample_rate, SMOOTHING);
        self.gain.prepare(setup.sample_rate, SMOOTHING);
        self.wet.prepare(setup.sample_rate, SMOOTHING);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        let wanted = self.controls.bands().map(Settings::read);
        for (band, settings) in self.bands.iter_mut().zip(wanted) {
            band.restart(settings, self.sample_rate);
            band.share.jump_to(f64::from(u8::from(settings.on)));
        }
        self.set_targets();
        self.gain.finish();
        self.wet.finish();
        self.solo_share.jump_to(0.0);
        Processor::<f64>::reset(&mut self.solo);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.set_targets();
        let frames = block.audio.frames();
        let channels = block.audio.channel_count().min(2);
        self.write_tap(0, &*block.audio);
        let buffers = self.sound.iter_mut().chain([&mut self.before]);
        for buffer in buffers.chain([&mut self.solo_sound]) {
            if buffer.set_frames(frames).is_err() {
                return;
            }
        }
        for (channel, lane) in self.sound.iter_mut().enumerate().take(channels) {
            let input = block.audio.channel(channel);
            for (target, &sample) in lane.channel_mut(0).iter_mut().zip(input) {
                *target = f64::from(sample);
            }
            let solo = self.solo_sound.channel_mut(channel);
            solo.copy_from_slice(lane.channel(0));
        }

        let wanted = self.controls.bands().map(Settings::read);
        for (band, settings) in self.bands.iter_mut().zip(wanted) {
            let (sound, before) = (&mut self.sound, &mut self.before);
            band.process(settings, self.sample_rate, sound, before, channels);
        }

        let solo = self.solo_band(frames);
        if let Some(band) = solo {
            self.solo
                .set_coefficients(wanted[band].solo(self.sample_rate));
        }
        self.solo_share
            .set_target(f64::from(u8::from(solo.is_some())));
        self.solo
            .process(&mut ProcessContext::replacing(&mut self.solo_sound));
        for frame in 0..frames {
            let gain = self.gain.tick();
            let (solo, wet) = (self.solo_share.tick(), self.wet.tick());
            for channel in 0..channels {
                let filtered = self.sound[channel].channel(0)[frame] * gain;
                let alone = self.solo_sound.channel(channel)[frame];
                let sample = &mut block.audio.channel_mut(channel)[frame];
                let dry = f64::from(*sample);
                let sound = filtered + (alone - filtered) * solo;
                if wet > 0.0 {
                    *sample = (dry * (1.0 - wet) + sound * wet) as f32;
                }
            }
        }
        self.write_tap(1, &*block.audio);
    }
}

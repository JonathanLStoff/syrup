//! Measures audio on the audio thread and hands the result to an interface without locking.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use realfft::num_complex::Complex;
use syrup_audio_basics::Channels;
use syrup_rt::{Consumer, Producer, spsc};

use crate::DspError;
use crate::fft::RealFft;

/// The level shown for silence.
pub const FLOOR_DECIBELS: f32 = -120.0;

fn decibels(gain: f32) -> f32 {
    (20.0 * gain.log10()).max(FLOOR_DECIBELS)
}

/// The average level of samples in decibels. A full-scale sine reads -3.
pub fn rms(samples: &[f32]) -> f32 {
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    decibels((sum / samples.len().max(1) as f32).sqrt())
}

/// Creates both ends of a peak meter with one level for each channel.
pub fn peak_meter(channels: usize) -> (PeakWriter, PeakReader) {
    let peaks: Arc<[AtomicU32]> = (0..channels).map(|_| AtomicU32::new(0)).collect();
    let reader = PeakReader {
        held: vec![(FLOOR_DECIBELS, 0); channels],
        peaks: Arc::clone(&peaks),
    };
    (PeakWriter(peaks), reader)
}

/// The audio thread's end of a [`peak_meter`]. Clones write to the same meter.
#[derive(Clone, Debug)]
pub struct PeakWriter(Arc<[AtomicU32]>);

impl PeakWriter {
    /// Adds samples of one channel. A channel the meter does not have is ignored.
    pub fn push(&mut self, channel: usize, samples: &[f32]) {
        if let Some(peak) = self.0.get(channel) {
            let loudest = samples
                .iter()
                .fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
            peak.fetch_max(loudest.to_bits() + 1, Ordering::Relaxed);
        }
    }
}

/// The interface's end of a [`peak_meter`]. Each new window can use a clone. Two clones that read at
/// the same time share the peaks between them.
#[derive(Clone, Debug)]
pub struct PeakReader {
    /// Zero until the audio thread writes, and one above the bits of the peak afterwards.
    peaks: Arc<[AtomicU32]>,
    held: Vec<(f32, u32)>,
}

/// Screens refresh more often than audio blocks arrive, so a level stays for this many reads.
const HELD_READS: u32 = 30;

impl PeakReader {
    /// Appends the loudest level of each channel in decibels since the last call.
    ///
    /// Without new audio, it repeats the last level for a moment before it shows silence.
    pub fn read(&mut self, levels: &mut Vec<f32>) {
        for (peak, (level, reads)) in self.peaks.iter().zip(&mut self.held) {
            match peak.swap(0, Ordering::Relaxed) {
                0 if *reads < HELD_READS => *reads += 1,
                0 => *level = FLOOR_DECIBELS,
                bits => (*level, *reads) = (decibels(f32::from_bits(bits - 1)), 0),
            }
            levels.push(*level);
        }
    }
}

/// Creates both ends of a tap that keeps the last `length` samples of a signal.
pub fn tap(length: usize) -> (TapWriter, TapReader) {
    let (producer, consumer) = spsc((length * 2).max(16384));
    let reader = TapReader {
        consumer,
        history: vec![0.0; length],
        chunk: vec![0.0; length.max(1)],
    };
    (TapWriter(producer), reader)
}

/// The audio thread's end of a [`tap`].
#[derive(Debug)]
pub struct TapWriter(Producer<f32>);

impl TapWriter {
    /// Adds samples. While nobody reads them, new blocks are dropped.
    pub fn push(&mut self, samples: &[f32]) {
        self.0.push_all(samples);
    }
}

/// The interface's end of a [`tap`].
#[derive(Debug)]
pub struct TapReader {
    consumer: Consumer<f32>,
    history: Vec<f32>,
    chunk: Vec<f32>,
}

impl TapReader {
    /// The latest samples, oldest first.
    pub fn read(&mut self) -> &[f32] {
        loop {
            let count = self.consumer.pop_into(&mut self.chunk);
            if count == 0 {
                return &self.history;
            }
            self.history.rotate_left(count);
            let start = self.history.len() - count;
            self.history[start..].copy_from_slice(&self.chunk[..count]);
        }
    }
}

/// Creates both ends of a stream that carries every sample to the interface, with room for
/// `frames` that are not read yet.
///
/// It suits measurements of the whole signal, such as [`crate::LoudnessMeter`]. A [`tap`] suits
/// displays that only need the latest samples.
pub fn stream(channels: usize, frames: usize) -> (StreamWriter, StreamReader) {
    let (producer, consumer) = spsc((channels * frames).max(1));
    let writer = StreamWriter {
        producer,
        channels,
        dropped: Arc::default(),
    };
    let reader = StreamReader {
        consumer,
        dropped: Arc::clone(&writer.dropped),
    };
    (writer, reader)
}

/// The audio thread's end of a [`stream`].
#[derive(Debug)]
pub struct StreamWriter {
    producer: Producer<f32>,
    channels: usize,
    dropped: Arc<AtomicU32>,
}

impl StreamWriter {
    /// Adds a block. If the reader is too slow, the block is dropped as a whole.
    ///
    /// A missing channel counts as silent.
    pub fn push(&mut self, block: &dyn Channels<f32>) {
        let frames = block.frames();
        if self.producer.free() < frames * self.channels {
            self.dropped.fetch_add(frames as u32, Ordering::Relaxed);
            return;
        }
        for frame in 0..frames {
            for channel in 0..self.channels {
                let sample = if channel < block.channel_count() {
                    block.channel(channel)[frame]
                } else {
                    0.0
                };
                let _ = self.producer.push(sample);
            }
        }
    }
}

/// The interface's end of a [`stream`].
#[derive(Debug)]
pub struct StreamReader {
    consumer: Consumer<f32>,
    dropped: Arc<AtomicU32>,
}

impl StreamReader {
    /// Hands over all new samples. The channels take turns.
    pub fn read(&mut self, mut use_samples: impl FnMut(&[f32])) {
        let mut chunk = Vec::with_capacity(self.consumer.len());
        while let Some(sample) = self.consumer.pop() {
            chunk.push(sample);
        }
        if !chunk.is_empty() {
            use_samples(&chunk);
        }
    }

    /// How many frames were lost since the last call, because nobody read them in time.
    pub fn take_dropped(&mut self) -> u32 {
        self.dropped.swap(0, Ordering::Relaxed)
    }
}

/// Turns samples into levels at evenly spaced pitches, for a spectrum display.
#[derive(Debug)]
pub struct Spectrum {
    fft: RealFft,
    window: Vec<f32>,
    signal: Vec<f32>,
    bins: Vec<Complex<f32>>,
    points: usize,
    range: (f32, f32),
}

impl Spectrum {
    /// Measures `points` pitches from `low` to `high` hertz with `size` samples at a time.
    pub fn new(size: usize, points: usize, low: f32, high: f32) -> Result<Self, DspError> {
        if size < 2 || points < 2 || !(low > 0.0 && low < high && high.is_finite()) {
            return Err(DspError::Parameter {
                name: "spectrum range or size",
                value: f64::from(low),
            });
        }
        let fft = RealFft::new(size)?;
        let window: Vec<f32> = (0..size)
            .map(|index| 0.5 - 0.5 * (TAU * index as f32 / size as f32).cos())
            .collect();
        Ok(Self {
            bins: vec![Complex::default(); fft.bins()],
            signal: vec![0.0; size],
            fft,
            window,
            points,
            range: (low, high),
        })
    }

    /// The samples needed at a time, which is the length to give [`tap`].
    pub fn size(&self) -> usize {
        self.window.len()
    }

    /// Appends the level of each point in decibels. A full-scale sine reads 0.
    ///
    /// # Panics
    ///
    /// Panics if `samples` is not [`Spectrum::size`] long.
    pub fn measure(&mut self, samples: &[f32], sample_rate: f32, levels: &mut Vec<f32>) {
        assert_eq!(samples.len(), self.window.len());
        for ((target, sample), window) in self.signal.iter_mut().zip(samples).zip(&self.window) {
            *target = sample * window;
        }
        self.fft.forward(&mut self.signal, &mut self.bins);
        let scale = 4.0 / self.window.len() as f32;
        let last = self.bins.len() - 1;
        let per_hertz = self.window.len() as f32 / sample_rate;
        let (low, high) = self.range;
        let step = (high / low).powf(1.0 / (self.points - 1) as f32);
        for point in 0..self.points {
            let frequency = low * step.powi(point as i32);
            let from = (frequency / step.sqrt() * per_hertz).round() as usize;
            let to = (frequency * step.sqrt() * per_hertz).round() as usize;
            let level = if from > last {
                0.0
            } else {
                self.bins[from..=to.clamp(from, last)]
                    .iter()
                    .fold(0.0f32, |loudest, bin| loudest.max(bin.norm()))
            };
            levels.push(decibels(level * scale));
        }
    }
}

/// Like [`Spectrum`], but it looks at long stretches of low pitches and short stretches of high
/// ones. Low notes stay apart, and high sounds move quickly.
#[derive(Debug)]
pub struct MultiSpectrum {
    parts: [Spectrum; 3],
    levels: Vec<f32>,
}

impl MultiSpectrum {
    const SIZES: [usize; 3] = [16384, 4096, 1024];
    /// Where one part hands over to the next, in hertz.
    const BORDERS: [f32; 2] = [250.0, 2000.0];

    /// Measures `points` pitches from `low` to `high` hertz.
    pub fn new(points: usize, low: f32, high: f32) -> Result<Self, DspError> {
        let part = |size| Spectrum::new(size, points, low, high);
        let [long, middle, short] = Self::SIZES;
        Ok(Self {
            parts: [part(long)?, part(middle)?, part(short)?],
            levels: Vec::with_capacity(points * Self::SIZES.len()),
        })
    }

    /// The samples needed at a time, which is the length to give [`tap`].
    pub const fn size(&self) -> usize {
        Self::SIZES[0]
    }

    /// Appends the level of each point in decibels. A full-scale sine reads 0.
    ///
    /// # Panics
    ///
    /// Panics if `samples` is not [`MultiSpectrum::size`] long.
    pub fn measure(&mut self, samples: &[f32], sample_rate: f32, levels: &mut Vec<f32>) {
        assert_eq!(samples.len(), self.size());
        self.levels.clear();
        for part in &mut self.parts {
            let latest = &samples[samples.len() - part.size()..];
            part.measure(latest, sample_rate, &mut self.levels);
        }
        let points = self.parts[0].points;
        let (low, high) = self.parts[0].range;
        for point in 0..points {
            let frequency = low * (high / low).powf(point as f32 / (points - 1) as f32);
            let level = |part: usize| self.levels[part * points + point];
            let borders = Self::BORDERS.iter().enumerate();
            levels.push(borders.fold(level(0), |sum, (index, border)| {
                let share = (0.5 + (frequency / border).log2()).clamp(0.0, 1.0);
                sum + (level(index + 1) - sum) * share
            }));
        }
    }
}

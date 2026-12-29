use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, Interpolation, Resampler, vector};
use syrup_rt::SharedQueue;

use crate::fft::{ComplexNumber, RealFft};
use crate::{DspError, ProcessContext, ProcessSpec, Processor};

type Bin = ComplexNumber<f32>;

/// Work handed to a background thread.
pub type Job = Box<dyn FnOnce() + Send>;

/// How an impulse response is prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImpulseOptions {
    /// Removes near-silence at the end.
    pub trim: bool,
    /// Scales the response so its loudest channel has unit energy.
    pub normalize: bool,
}

impl Default for ImpulseOptions {
    fn default() -> Self {
        Self {
            trim: true,
            normalize: true,
        }
    }
}

const HEAD: usize = 64;
const PARTITIONS_PER_SIZE: usize = 4;
const MAX_PARTITION: usize = 4096;
const FADE_SECONDS: f64 = 0.05;

/// Equal-sized FFT partitions whose output lags the input by `size`.
struct Segment {
    size: usize,
    fft: RealFft,
    response: Vec<Vec<Bin>>,
    past: Vec<Vec<Bin>>,
    newest: usize,
    input: Vec<f32>,
    filled: usize,
    summed: usize,
    sum: Vec<Bin>,
    time: Vec<f32>,
    ready: Vec<f32>,
    line: Vec<f32>,
    line_position: usize,
}

impl Segment {
    fn new(response: &[f32], size: usize, delay: usize) -> Result<Self, DspError> {
        let mut fft = RealFft::new(size * 2)?;
        let mut time = vec![0.0; size * 2];
        let response: Vec<Vec<Bin>> = response
            .chunks(size)
            .map(|part| {
                time.fill(0.0);
                time[..part.len()].copy_from_slice(part);
                let mut spectrum = vec![Bin::default(); size + 1];
                fft.forward(&mut time, &mut spectrum);
                spectrum
            })
            .collect();
        Ok(Self {
            size,
            past: vec![vec![Bin::default(); size + 1]; response.len()],
            response,
            fft,
            newest: 0,
            input: vec![0.0; size * 2],
            filled: 0,
            summed: 1,
            sum: vec![Bin::default(); size + 1],
            time,
            ready: vec![0.0; size],
            line: vec![0.0; delay + 1],
            line_position: 0,
        })
    }

    #[inline]
    fn tick(&mut self, sample: f32) -> f32 {
        self.line[self.line_position] = self.ready[self.filled];
        self.line_position += 1;
        if self.line_position == self.line.len() {
            self.line_position = 0;
        }
        let output = self.line[self.line_position];
        self.input[self.size + self.filled] = sample;
        self.filled += 1;
        let due = 1 + (self.response.len() - 1) * self.filled / self.size;
        while self.summed < due {
            let index = self.summed;
            self.add_product(index, index - 1);
            self.summed += 1;
        }
        if self.filled == self.size {
            self.finish_block();
        }
        output
    }

    fn add_product(&mut self, partition: usize, age: usize) {
        let signal = &self.past[(self.newest + age) % self.past.len()];
        for ((total, a), b) in self
            .sum
            .iter_mut()
            .zip(signal)
            .zip(&self.response[partition])
        {
            *total += a * b;
        }
    }

    fn finish_block(&mut self) {
        self.newest = (self.newest + self.past.len() - 1) % self.past.len();
        self.time.copy_from_slice(&self.input);
        self.fft
            .forward(&mut self.time, &mut self.past[self.newest]);
        self.add_product(0, 0);
        self.fft.inverse(&mut self.sum, &mut self.time);
        self.ready.copy_from_slice(&self.time[self.size..]);
        self.input.copy_within(self.size.., 0);
        self.sum.fill(Bin::default());
        self.filled = 0;
        self.summed = 1;
    }

    fn reset(&mut self) {
        self.past
            .iter_mut()
            .for_each(|spectrum| spectrum.fill(Bin::default()));
        for samples in [&mut self.input, &mut self.ready, &mut self.line] {
            samples.fill(0.0);
        }
        self.sum.fill(Bin::default());
        self.filled = 0;
        self.summed = 1;
    }
}

/// One channel: an optional direct part without delay, then growing FFT partitions.
struct Engine {
    head: Vec<f32>,
    history: Vec<f32>,
    position: usize,
    segments: Vec<Segment>,
}

impl Engine {
    fn new(response: &[f32], latency: usize) -> Result<Self, DspError> {
        let head_length = if latency == 0 {
            HEAD.min(response.len())
        } else {
            0
        };
        let (head, mut rest) = response.split_at(head_length);
        let mut segments = Vec::new();
        let mut start = head_length;
        let mut size = if latency == 0 { HEAD } else { latency };
        while !rest.is_empty() {
            let grows = size * 2 <= MAX_PARTITION;
            let length = if grows {
                rest.len().min(size * PARTITIONS_PER_SIZE)
            } else {
                rest.len()
            };
            let (part, later) = rest.split_at(length);
            segments.push(Segment::new(part, size, start + latency - size)?);
            start += length;
            rest = later;
            if grows {
                size *= 2;
            }
        }
        Ok(Self {
            head: head.iter().rev().copied().collect(),
            history: vec![0.0; head_length * 2],
            position: 0,
            segments,
        })
    }

    #[inline]
    fn tick(&mut self, sample: f32) -> f32 {
        let taps = self.head.len();
        let mut output = 0.0;
        if taps > 0 {
            self.history[self.position] = sample;
            self.history[self.position + taps] = sample;
            self.position = (self.position + 1) % taps;
            output = vector::dot(
                &self.history[self.position..self.position + taps],
                &self.head,
            );
        }
        for segment in &mut self.segments {
            output += segment.tick(sample);
        }
        output
    }

    fn reset(&mut self) {
        self.history.fill(0.0);
        self.segments.iter_mut().for_each(Segment::reset);
    }
}

type Response = Vec<Engine>;

struct Impulse {
    audio: AudioBuffer<f32>,
    sample_rate: f64,
    options: ImpulseOptions,
}

fn resample(samples: &[f32], ratio: f64) -> Vec<f32> {
    let kind = Interpolation::WindowedSinc;
    let wanted = (samples.len() as f64 / ratio).ceil() as usize;
    let mut resampler = Resampler::new(kind);
    let mut primed = [0.0];
    resampler.process(1.0, &samples[..samples.len().min(1)], &mut primed);
    let mut lead = vec![0.0; kind.latency()];
    let mut padded = samples[samples.len().min(1)..].to_vec();
    padded.resize(
        padded.len() + kind.latency() * 2 + ratio.ceil() as usize + 1,
        0.0,
    );
    let settled = resampler.process(
        1.0,
        &padded[..kind.latency() - 1],
        &mut lead[..kind.latency() - 1],
    );
    let mut output = vec![0.0; wanted];
    resampler.process(ratio, &padded[settled.consumed..], &mut output);
    output.iter_mut().for_each(|sample| *sample *= ratio as f32);
    output
}

fn build(impulse: &Impulse, spec: ProcessSpec, latency: usize) -> Result<Response, DspError> {
    let ratio = impulse.sample_rate / spec.sample_rate;
    let mut channels: Vec<Vec<f32>> = (0..impulse.audio.channel_count())
        .map(|index| {
            let samples = impulse.audio.channel(index);
            if (ratio - 1.0).abs() < 1.0e-9 {
                samples.to_vec()
            } else {
                resample(samples, ratio)
            }
        })
        .collect();
    if impulse.options.trim {
        let peak = channels
            .iter()
            .map(|channel| vector::peak(channel))
            .fold(0.0, f32::max);
        let length = channels
            .iter()
            .filter_map(|channel| {
                channel
                    .iter()
                    .rposition(|sample| sample.abs() > peak * 1.0e-4)
            })
            .max()
            .map_or(1, |last| last + 1);
        channels
            .iter_mut()
            .for_each(|channel| channel.truncate(length));
    }
    if impulse.options.normalize {
        let energy = channels
            .iter()
            .map(|channel| {
                channel
                    .iter()
                    .map(|sample| f64::from(*sample).powi(2))
                    .sum::<f64>()
            })
            .fold(0.0, f64::max);
        if energy > 0.0 {
            let gain = (1.0 / energy.sqrt()) as f32;
            channels
                .iter_mut()
                .flatten()
                .for_each(|sample| *sample *= gain);
        }
    }
    (0..spec.channels)
        .map(|index| Engine::new(&channels[index.min(channels.len() - 1)], latency))
        .collect()
}

#[derive(Default)]
struct Wanted {
    impulse: Option<Arc<Impulse>>,
    spec: Option<ProcessSpec>,
    version: u64,
    built: u64,
}

struct Shared {
    latency: usize,
    wanted: Mutex<Wanted>,
    ready: SharedQueue<Box<Response>>,
    retired: SharedQueue<Box<Response>>,
}

impl Shared {
    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn drain_retired(&self) {
        while self.retired.pop().is_some() {}
    }

    /// Builds the newest impulse response, unless another job already has.
    fn update(&self) {
        self.drain_retired();
        let (impulse, spec, version) = {
            let wanted = self.wanted();
            match (&wanted.impulse, wanted.spec) {
                (Some(impulse), Some(spec)) if wanted.built != wanted.version => {
                    (Arc::clone(impulse), spec, wanted.version)
                }
                _ => return,
            }
        };
        match build(&impulse, spec, self.latency) {
            Ok(response) => {
                let mut wanted = self.wanted();
                if wanted.version == version {
                    wanted.built = version;
                    let mut response = Box::new(response);
                    while let Err(returned) = self.ready.push(response) {
                        response = returned;
                        drop(self.ready.pop());
                    }
                }
            }
            Err(error) => eprintln!("SYRUP could not prepare an impulse response: {error}"),
        }
    }
}

type Executor = dyn Fn(Job) + Send + Sync;

#[derive(Default)]
struct Worker {
    running: Mutex<Option<(Sender<Job>, JoinHandle<()>)>>,
}

impl Worker {
    fn run(&self, job: Job) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let (sender, _) = running.get_or_insert_with(|| {
            let (sender, jobs) = mpsc::channel::<Job>();
            let thread = thread::spawn(move || jobs.into_iter().for_each(|job| job()));
            (sender, thread)
        });
        if let Err(returned) = sender.send(job) {
            (returned.0)();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let running = self
            .running
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((sender, thread)) = running.take() {
            drop(sender);
            if thread.join().is_err() {
                eprintln!("SYRUP impulse response worker stopped early");
            }
        }
    }
}

/// Gives a [`Convolution`] new impulse responses from any thread but the audio thread.
///
/// The background thread ends when the convolution and every loader are dropped.
#[derive(Clone)]
pub struct ImpulseLoader {
    shared: Arc<Shared>,
    execute: Arc<Executor>,
}

impl std::fmt::Debug for ImpulseLoader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ImpulseLoader")
            .finish_non_exhaustive()
    }
}

impl ImpulseLoader {
    /// Takes an impulse response and returns at once. It is prepared in the background and
    /// fades in when ready. If several are loaded quickly, only the newest is used.
    pub fn load(
        &self,
        audio: AudioBuffer<f32>,
        sample_rate: f64,
        options: ImpulseOptions,
    ) -> Result<(), DspError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(DspError::SampleRate(sample_rate));
        }
        if audio.channel_count() == 0 || audio.frames() == 0 {
            return Err(DspError::Parameter {
                name: "impulse length",
                value: 0.0,
            });
        }
        let prepared = {
            let mut wanted = self.shared.wanted();
            wanted.impulse = Some(Arc::new(Impulse {
                audio,
                sample_rate,
                options,
            }));
            wanted.version += 1;
            wanted.spec.is_some()
        };
        if prepared {
            let shared = Arc::clone(&self.shared);
            (self.execute)(Box::new(move || shared.update()));
        }
        Ok(())
    }
}

/// Applies an impulse response, such as a room or a speaker cabinet.
///
/// Audio passes through unchanged until a response is loaded.
pub struct Convolution {
    loader: ImpulseLoader,
    current: Option<Box<Response>>,
    next: Option<Box<Response>>,
    faded: usize,
    fade_length: usize,
}

impl std::fmt::Debug for Convolution {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Convolution")
            .field("latency", &self.loader.shared.latency)
            .field("loaded", &self.current.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for Convolution {
    fn default() -> Self {
        Self::with_executor(0, Self::own_worker())
    }
}

impl Convolution {
    /// A convolution without added delay.
    pub fn new() -> Self {
        Self::default()
    }

    /// A convolution that uses less processor time but delays the audio.
    /// `latency` must be a power of two of at least 16 samples.
    pub fn with_latency(latency: usize) -> Result<Self, DspError> {
        if latency < 16 || !latency.is_power_of_two() {
            return Err(DspError::Parameter {
                name: "latency",
                value: latency as f64,
            });
        }
        Ok(Self::with_executor(latency, Self::own_worker()))
    }

    /// Prepares responses with your own thread pool instead of a private thread.
    pub fn on_executor(self, execute: impl Fn(Job) + Send + Sync + 'static) -> Self {
        Self::with_executor(self.loader.shared.latency, Arc::new(execute))
    }

    fn own_worker() -> Arc<Executor> {
        let worker = Worker::default();
        Arc::new(move |job| worker.run(job))
    }

    fn with_executor(latency: usize, execute: Arc<Executor>) -> Self {
        Self {
            loader: ImpulseLoader {
                shared: Arc::new(Shared {
                    latency,
                    wanted: Mutex::default(),
                    ready: SharedQueue::new(1),
                    retired: SharedQueue::new(4),
                }),
                execute,
            },
            current: None,
            next: None,
            faded: 0,
            fade_length: 1,
        }
    }

    pub fn loader(&self) -> ImpulseLoader {
        self.loader.clone()
    }

    fn advance_swap(&mut self) {
        if self.next.is_some() && self.faded >= self.fade_length {
            if let Some(old) = std::mem::replace(&mut self.current, self.next.take()) {
                if let Err(old) = self.loader.shared.retired.push(old) {
                    self.next = self.current.replace(old);
                    return;
                }
            }
        }
        if self.next.is_none() {
            self.next = self.loader.shared.ready.pop();
            self.faded = 0;
        }
    }
}

impl Processor<f32> for Convolution {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        let shared = &self.loader.shared;
        let mut wanted = shared.wanted();
        wanted.spec = Some(spec);
        wanted.version += 1;
        wanted.built = wanted.version;
        shared.drain_retired();
        while shared.ready.pop().is_some() {}
        self.next = None;
        self.faded = 0;
        self.fade_length = ((FADE_SECONDS * spec.sample_rate) as usize).max(1);
        self.current = match &wanted.impulse {
            Some(impulse) => Some(Box::new(build(impulse, spec, shared.latency)?)),
            None if shared.latency > 0 => {
                let mut audio = AudioBuffer::new(1, 1);
                audio.channel_mut(0)[0] = 1.0;
                let unit = Impulse {
                    audio,
                    sample_rate: spec.sample_rate,
                    options: ImpulseOptions::default(),
                };
                Some(Box::new(build(&unit, spec, shared.latency)?))
            }
            None => None,
        };
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, f32>) {
        self.advance_swap();
        let block = context.block();
        let frames = block.frames();
        for channel in 0..block.channel_count() {
            let mut current = self
                .current
                .as_mut()
                .and_then(|response| response.get_mut(channel));
            let mut next = self
                .next
                .as_mut()
                .and_then(|response| response.get_mut(channel));
            for (frame, sample) in block.channel_mut(channel).iter_mut().enumerate() {
                let input = *sample;
                let old = current.as_mut().map_or(input, |engine| engine.tick(input));
                *sample = match &mut next {
                    Some(engine) => {
                        let share =
                            ((self.faded + frame) as f32 / self.fade_length as f32).min(1.0);
                        old + (engine.tick(input) - old) * share
                    }
                    None => old,
                };
            }
        }
        if self.next.is_some() {
            self.faded += frames;
        }
    }

    fn reset(&mut self) {
        for response in [&mut self.current, &mut self.next].into_iter().flatten() {
            response.iter_mut().for_each(Engine::reset);
        }
    }

    fn latency(&self) -> usize {
        self.loader.shared.latency
    }
}

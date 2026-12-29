use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, vector};
use syrup_audio_devices::{AudioCallback, StreamInfo};
use syrup_audio_formats::AudioFormatManager;
use syrup_rt::{Consumer, Producer, SharedQueue, spsc};

use crate::{AudioSource, BufferSource, PlayError};

type Source = Box<dyn AudioSource>;

/// Starts sounds from any thread but the audio thread.
#[derive(Clone)]
pub struct SoundPlayer {
    link: Arc<Mutex<Link>>,
    shared: Arc<Shared>,
}

/// Mixes the sounds of a [`SoundPlayer`]. Give it to an
/// [`AudioDeviceManager`](syrup_audio_devices::AudioDeviceManager).
pub struct SoundMixer {
    link: Arc<Mutex<Link>>,
    shared: Arc<Shared>,
    arriving: Consumer<Source>,
    sources: Vec<Source>,
    block: AudioBuffer<f32>,
    capacity: usize,
    stops: u32,
}

struct Link {
    sender: Producer<Source>,
    /// The sample rate and largest block of the device.
    device: Option<(f64, usize)>,
}

struct Shared {
    /// Sources that ended, on their way to a thread that may free memory.
    ended: SharedQueue<Source>,
    /// How often everything was stopped.
    stops: AtomicU32,
}

fn lock(link: &Mutex<Link>) -> MutexGuard<'_, Link> {
    link.lock().unwrap_or_else(PoisonError::into_inner)
}

impl std::fmt::Debug for SoundPlayer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SoundPlayer")
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for SoundMixer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SoundMixer")
            .field("playing", &self.sources.len())
            .finish_non_exhaustive()
    }
}

impl SoundPlayer {
    /// Makes the two halves, for at most `capacity` sounds at once.
    pub fn new(capacity: usize) -> (Self, SoundMixer) {
        let capacity = capacity.max(1);
        let (sender, arriving) = spsc(capacity);
        let link = Arc::new(Mutex::new(Link {
            sender,
            device: None,
        }));
        let shared = Arc::new(Shared {
            ended: SharedQueue::new(capacity * 2),
            stops: AtomicU32::new(0),
        });
        let mixer = SoundMixer {
            link: Arc::clone(&link),
            shared: Arc::clone(&shared),
            arriving,
            sources: Vec::with_capacity(capacity),
            block: AudioBuffer::default(),
            capacity,
            stops: 0,
        };
        (Self { link, shared }, mixer)
    }

    pub fn play(&self, mut source: impl AudioSource + 'static) -> Result<(), PlayError> {
        self.free_ended();
        let mut link = lock(&self.link);
        if let Some((sample_rate, max_frames)) = link.device {
            source.prepare(sample_rate, max_frames)?;
        }
        link.sender
            .push(Box::new(source))
            .map_err(|_| PlayError::Full)
    }

    /// Loads a whole file and plays it. Use [`Transport`](crate::Transport) for long ones.
    pub fn play_file(&self, path: impl AsRef<Path>) -> Result<(), PlayError> {
        let mut reader = AudioFormatManager::new().open(path)?;
        let sample_rate = f64::from(reader.info().sample_rate);
        let audio = reader.read_all()?;
        self.play(BufferSource::new(Arc::new(audio), sample_rate))
    }

    /// Plays a quiet tone for one second, so that the user can hear whether the device works.
    pub fn play_test_tone(&self) -> Result<(), PlayError> {
        const RATE: usize = 48_000;
        const FADE: f32 = 480.0;
        let mut audio = AudioBuffer::new(1, RATE);
        for (index, sample) in audio.channel_mut(0).iter_mut().enumerate() {
            let phase = (index * 440 % RATE) as f32 / RATE as f32;
            let fade = (index.min(RATE - 1 - index) as f32 / FADE).min(1.0);
            *sample = (phase * std::f32::consts::TAU).sin() * 0.1 * fade;
        }
        self.play(BufferSource::new(Arc::new(audio), RATE as f64))
    }

    /// Fades out everything that plays now.
    pub fn stop_all(&self) {
        self.shared.stops.fetch_add(1, Ordering::Release);
        self.free_ended();
    }

    /// Frees the memory of sounds that ended. Starting a sound does this too.
    pub fn free_ended(&self) {
        while self.shared.ended.pop().is_some() {}
    }
}

impl AudioCallback for SoundMixer {
    fn prepare(&mut self, info: &StreamInfo) {
        let link = Arc::clone(&self.link);
        let mut link = lock(&link);
        link.device = Some((info.sample_rate, info.max_frames));
        while let Some(source) = self.arriving.pop() {
            self.sources.push(source);
        }
        self.sources
            .retain_mut(|source| source.prepare(info.sample_rate, info.max_frames).is_ok());
        self.sources.truncate(self.capacity);
        self.block = AudioBuffer::new(info.outputs, info.max_frames);
    }

    fn process(&mut self, _input: &dyn Channels<f32>, output: &mut dyn ChannelsMut<f32>) {
        let stops = self.shared.stops.load(Ordering::Acquire);
        let is_stopping = stops != self.stops;
        self.stops = stops;
        while self.sources.len() < self.capacity {
            let Some(source) = self.arriving.pop() else {
                break;
            };
            self.sources.push(source);
        }
        if self.block.set_frames(output.frames()).is_err() {
            return;
        }
        let mut index = 0;
        while index < self.sources.len() {
            self.block.clear();
            let goes_on = self.sources[index].render(&mut self.block);
            if is_stopping {
                self.block.apply_gain_ramp(1.0, 0.0);
            }
            for channel in 0..output.channel_count().min(self.block.channel_count()) {
                vector::add(output.channel_mut(channel), self.block.channel(channel));
            }
            if goes_on && !is_stopping {
                index += 1;
                continue;
            }
            let ended = self.sources.swap_remove(index);
            if let Err(ended) = self.shared.ended.push(ended) {
                drop(ended);
            }
        }
    }
}

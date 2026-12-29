use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::thread::JoinHandle;
use std::time::SystemTime;

use syrup_audio_basics::{AudioBuffer, Channels};
use syrup_audio_formats::{AudioFormatManager, AudioFormatReader, FormatError};

/// How many frames one entry covers. Closer views blend between entries.
const FRAMES: usize = 256;
const BLOCK: usize = FRAMES * 64;

type Range = (f32, f32);

fn join(ranges: &[Range]) -> Range {
    let start = (f32::INFINITY, f32::NEG_INFINITY);
    ranges
        .iter()
        .fold(start, |all, range| (all.0.min(range.0), all.1.max(range.1)))
}

/// The lowest and the highest samples of a sound, for drawing its waveform.
///
/// A thread reads the file, so an interface can draw what is there already.
#[derive(Clone, Debug)]
pub struct Thumbnail(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Debug, Default)]
struct Shared {
    channels: OnceLock<usize>,
    sample_rate: OnceLock<u32>,
    /// All frames, as far as the file says or as far as they were read.
    frames: AtomicU64,
    peaks: RwLock<Vec<Vec<Range>>>,
    is_done: AtomicBool,
    is_cancelled: AtomicBool,
    problem: OnceLock<String>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.shared.is_cancelled.store(true, Ordering::Relaxed);
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(thread) = thread.take() {
            let _ = thread.join();
        }
    }
}

impl Thumbnail {
    /// Starts to read a file. Everything that goes wrong is in [`Thumbnail::problem`].
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_owned();
        Self::start(move || AudioFormatManager::new().open(path))
    }

    fn start(
        open: impl FnOnce() -> Result<Box<dyn AudioFormatReader>, FormatError> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let work = Arc::clone(&shared);
        let thread = std::thread::Builder::new().name("SYRUP thumbnail".to_owned());
        let thread = thread.spawn(move || {
            if let Err(error) = open().and_then(|reader| work.read(reader)) {
                let _ = work.problem.set(error.to_string());
            }
            work.is_done.store(true, Ordering::Release);
        });
        if let Err(error) = &thread {
            let _ = shared.problem.set(error.to_string());
            shared.is_done.store(true, Ordering::Release);
        }
        Self(Arc::new(Inner {
            shared,
            thread: Mutex::new(thread.ok()),
        }))
    }

    /// Makes one of sound that is in memory already.
    pub fn of(audio: &dyn Channels<f32>, sample_rate: u32) -> Self {
        let shared = Shared::default();
        let _ = shared.channels.set(audio.channel_count());
        let _ = shared.sample_rate.set(sample_rate);
        shared
            .frames
            .store(audio.frames() as u64, Ordering::Relaxed);
        let channels = (0..audio.channel_count()).map(|index| ranges(audio.channel(index)));
        let peaks = RwLock::new(channels.collect());
        Self(Arc::new(Inner {
            shared: Arc::new(Shared {
                peaks,
                is_done: AtomicBool::new(true),
                ..shared
            }),
            thread: Mutex::new(None),
        }))
    }

    /// Whether the whole file was read, or the reading failed.
    pub fn is_done(&self) -> bool {
        self.0.shared.is_done.load(Ordering::Acquire)
    }

    /// Why the file could not be read to its end.
    pub fn problem(&self) -> Option<&str> {
        self.0.shared.problem.get().map(String::as_str)
    }

    /// `None` until the file is open.
    pub fn channels(&self) -> Option<usize> {
        self.0.shared.channels.get().copied()
    }

    /// The length in seconds. It can grow while a file without a length is read.
    pub fn seconds(&self) -> f64 {
        let rate = self.0.shared.sample_rate.get().copied().unwrap_or(1).max(1);
        self.0.shared.frames.load(Ordering::Relaxed) as f64 / f64::from(rate)
    }

    /// Appends the lowest and the highest sample of `count` columns that cover a part of the sound,
    /// where 0 is the start and 1 the end. Returns [`Thumbnail::is_done`].
    ///
    /// This is what a `WaveformView` asks for.
    pub fn columns(
        &self,
        channel: usize,
        part: (f64, f64),
        count: usize,
        columns: &mut Vec<Range>,
    ) -> bool {
        let is_done = self.is_done();
        let shared = &self.0.shared;
        let peaks = shared.peaks.read().unwrap_or_else(PoisonError::into_inner);
        let entries = shared.frames.load(Ordering::Relaxed) as f64 / FRAMES as f64;
        let peaks = peaks.get(channel).map_or(&[][..], Vec::as_slice);
        let width = (part.1 - part.0) * entries / count.max(1) as f64;
        for column in 0..count {
            let from = part.0 * entries + column as f64 * width;
            let first = (from.max(0.0) as usize).min(peaks.len());
            let last = ((from + width).max(0.0) as usize).max(first + 1);
            let range = join(&peaks[first..last.min(peaks.len())]);
            columns.push(if range.0 <= range.1 {
                range
            } else {
                (0.0, 0.0)
            });
        }
        is_done
    }
}

fn ranges(samples: &[f32]) -> Vec<Range> {
    let range = |samples: &[f32]| {
        let start = (f32::INFINITY, f32::NEG_INFINITY);
        samples.iter().fold(start, |(low, high), sample| {
            (low.min(*sample), high.max(*sample))
        })
    };
    samples.chunks(FRAMES).map(range).collect()
}

impl Shared {
    fn read(&self, mut reader: Box<dyn AudioFormatReader>) -> Result<(), FormatError> {
        let info = reader.info();
        let channels = info.channels.channels();
        self.frames
            .store(info.frames.unwrap_or(0), Ordering::Relaxed);
        let _ = self.sample_rate.set(info.sample_rate);
        *self.peaks.write().unwrap_or_else(PoisonError::into_inner) = vec![Vec::new(); channels];
        let _ = self.channels.set(channels);
        let mut block = AudioBuffer::new(channels, BLOCK);
        let mut total = 0;
        while !self.is_cancelled.load(Ordering::Relaxed) {
            let frames = reader.read(&mut block)?;
            total += frames as u64;
            let new: Vec<_> = (0..channels)
                .map(|channel| ranges(&block.channel(channel)[..frames]))
                .collect();
            let mut peaks = self.peaks.write().unwrap_or_else(PoisonError::into_inner);
            for (peaks, new) in peaks.iter_mut().zip(new) {
                peaks.extend(new);
            }
            drop(peaks);
            self.frames.fetch_max(total, Ordering::Relaxed);
            if frames < BLOCK {
                self.frames.store(total, Ordering::Relaxed);
                break;
            }
        }
        Ok(())
    }
}

/// Keeps the thumbnails of the last files, so that a list of sounds scrolls smoothly.
#[derive(Debug)]
pub struct ThumbnailCache {
    capacity: usize,
    kept: VecDeque<(PathBuf, Option<SystemTime>, Thumbnail)>,
}

impl ThumbnailCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            kept: VecDeque::new(),
        }
    }

    /// The thumbnail of a file. It is read again after the file changed.
    pub fn get(&mut self, path: impl AsRef<Path>) -> Thumbnail {
        let path = path.as_ref();
        let changed = path.metadata().and_then(|data| data.modified()).ok();
        if let Some(index) = self.kept.iter().position(|(kept, _, _)| kept == path)
            && let Some(kept) = self.kept.remove(index)
            && kept.1 == changed
        {
            let thumbnail = kept.2.clone();
            self.kept.push_front(kept);
            return thumbnail;
        }
        let thumbnail = Thumbnail::load(path);
        self.kept
            .push_front((path.to_owned(), changed, thumbnail.clone()));
        self.kept.truncate(self.capacity);
        thumbnail
    }
}

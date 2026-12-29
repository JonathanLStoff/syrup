use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, Thread};
use std::time::Duration;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup_audio_formats::{AudioFormatReader, FormatError};
use syrup_dsp::{ResampleQuality, SincResampler};
use syrup_rt::{Consumer, Producer, spsc};

use crate::source::spread;
use crate::{AudioSource, PlayError};

const CHUNK_FRAMES: usize = 2048;
/// How soon the reader looks again while little is in memory.
const SHORT_WAIT: Duration = Duration::from_millis(1);
const FEWEST_CHUNKS: usize = 4;
const POSITION_BITS: u32 = 48;
const NOT_OVER: u32 = u32::MAX;

/// A frame of the file and the number of jumps before it, in one atomic value.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Place {
    jump: u16,
    frame: u64,
}

impl Place {
    fn unpack(value: u64) -> Self {
        Self {
            jump: (value >> POSITION_BITS) as u16,
            frame: value & ((1 << POSITION_BITS) - 1),
        }
    }

    fn pack(self) -> u64 {
        let frame = self.frame.min((1 << POSITION_BITS) - 1);
        u64::from(self.jump) << POSITION_BITS | frame
    }
}

struct Shared {
    /// Where the user jumped to last.
    wanted: AtomicU64,
    /// What sounds now.
    heard: AtomicU64,
    is_playing: AtomicBool,
    /// The jump after which the file was over, or [`NOT_OVER`].
    ended: AtomicU32,
    gain: AtomicU32,
    dropouts: AtomicU64,
    is_closed: AtomicBool,
    repeat: Mutex<Option<Range<u64>>>,
    error: Mutex<Option<String>>,
}

/// A piece of the file.
struct Chunk {
    place: Place,
    is_last: bool,
    audio: AudioBuffer<f32>,
}

/// Plays, stops and seeks in one file. Use it from any thread.
///
/// Another thread reads ahead, so that a slow disk does not hold up the audio.
#[derive(Clone)]
pub struct Transport {
    shared: Arc<Shared>,
    reader: Thread,
    sample_rate: u32,
    frames: Option<u64>,
}

impl std::fmt::Debug for Transport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Transport")
            .field("position", &self.position())
            .field("is_playing", &self.is_playing())
            .finish_non_exhaustive()
    }
}

impl Transport {
    /// Prepares to play a file. `read_ahead` is how much of it waits in memory, for example one
    /// second. Give the [`TransportSource`] to a [`SoundPlayer`](crate::SoundPlayer).
    pub fn new(
        reader: Box<dyn AudioFormatReader>,
        read_ahead: Duration,
    ) -> Result<(Self, TransportSource), PlayError> {
        let info = reader.info();
        let (sample_rate, frames) = (info.sample_rate, info.frames);
        let channels = info.channels.channels();
        let ahead = read_ahead.as_secs_f64() * f64::from(sample_rate) / CHUNK_FRAMES as f64;
        let chunks = (ahead.ceil() as usize).clamp(FEWEST_CHUNKS, 1 << 14);
        let shared = Arc::new(Shared {
            wanted: AtomicU64::new(0),
            heard: AtomicU64::new(0),
            is_playing: AtomicBool::new(false),
            ended: AtomicU32::new(NOT_OVER),
            gain: AtomicU32::new(1.0_f32.to_bits()),
            dropouts: AtomicU64::new(0),
            is_closed: AtomicBool::new(false),
            repeat: Mutex::new(None),
            error: Mutex::new(None),
        });
        let (mut to_reader, empty) = spsc(chunks);
        let (full, from_reader) = spsc(chunks);
        for _ in 0..chunks {
            let chunk = Chunk {
                place: Place::unpack(0),
                is_last: false,
                audio: AudioBuffer::new(channels, CHUNK_FRAMES),
            };
            let _ = to_reader.push(chunk);
        }
        let idle = f64::from(CHUNK_FRAMES as u32) / f64::from(sample_rate.max(1)) / 2.0;
        let work = ReadAhead {
            reader,
            shared: Arc::clone(&shared),
            empty,
            full,
            idle: Duration::from_secs_f64(idle),
            chunks,
        };
        let thread = thread::Builder::new()
            .name("audio file reader".to_owned())
            .spawn(move || work.run())?
            .thread()
            .clone();
        let source = TransportSource {
            shared: Arc::clone(&shared),
            reader: thread.clone(),
            file: File {
                full: from_reader,
                empty: to_reader,
                current: None,
                offset: 0,
                jump: 0,
                next: 0,
                is_over: false,
                missed: false,
            },
            block: AudioBuffer::new(channels, CHUNK_FRAMES),
            channels,
            sample_rate,
            resampler: None,
            tail: 0,
            level: 0.0,
            is_waiting: true,
        };
        let transport = Self {
            shared,
            reader: thread,
            sample_rate,
            frames,
        };
        Ok((transport, source))
    }

    /// Continues, or starts again after the end.
    pub fn play(&self) {
        if self.has_ended() {
            self.seek(0);
        }
        self.shared.is_playing.store(true, Ordering::Release);
    }

    pub fn stop(&self) {
        self.shared.is_playing.store(false, Ordering::Release);
    }

    pub fn is_playing(&self) -> bool {
        self.shared.is_playing.load(Ordering::Acquire) && !self.has_ended()
    }

    /// Whether playback stopped because the file was over.
    pub fn has_ended(&self) -> bool {
        let wanted = Place::unpack(self.shared.wanted.load(Ordering::Acquire));
        self.shared.ended.load(Ordering::Acquire) == u32::from(wanted.jump)
    }

    /// Jumps to a frame of the file. After the end it stays silent until [`Transport::play`].
    pub fn seek(&self, frame: u64) {
        if self.has_ended() {
            self.stop();
        }
        let jump = |value| {
            let place = Place {
                jump: Place::unpack(value).jump.wrapping_add(1),
                frame,
            };
            Some(place.pack())
        };
        let _ = self
            .shared
            .wanted
            .try_update(Ordering::AcqRel, Ordering::Acquire, jump);
        self.reader.unpark();
    }

    /// The frame that sounds now, or the one that was jumped to.
    pub fn position(&self) -> u64 {
        let heard = Place::unpack(self.shared.heard.load(Ordering::Acquire));
        let wanted = Place::unpack(self.shared.wanted.load(Ordering::Acquire));
        if heard.jump == wanted.jump {
            heard.frame
        } else {
            wanted.frame
        }
    }

    /// The length of the file, when the file says it.
    pub fn frames(&self) -> Option<u64> {
        self.frames
    }

    /// The rate of the file, which all positions count in.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn set_gain(&self, gain: f32) {
        self.shared.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    /// Repeats a part of the file without a gap, or plays on to the end.
    pub fn set_repeat(&self, part: Option<Range<u64>>) {
        let part = part.filter(|part| part.start < part.end);
        *self
            .shared
            .repeat
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = part;
        self.seek(self.position());
    }

    /// How often the disk was too slow.
    pub fn dropouts(&self) -> u64 {
        self.shared.dropouts.load(Ordering::Relaxed)
    }

    /// Why the file could not be read further.
    pub fn error(&self) -> Option<String> {
        let error = self.shared.error.lock();
        error.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

struct ReadAhead {
    reader: Box<dyn AudioFormatReader>,
    shared: Arc<Shared>,
    empty: Consumer<Chunk>,
    full: Producer<Chunk>,
    idle: Duration,
    chunks: usize,
}

impl ReadAhead {
    fn run(mut self) {
        let mut jump = None;
        let mut frame = 0;
        let mut is_over = false;
        while !self.shared.is_closed.load(Ordering::Acquire) {
            let wanted = Place::unpack(self.shared.wanted.load(Ordering::Acquire));
            if jump != Some(wanted.jump) {
                jump = Some(wanted.jump);
                frame = wanted.frame;
                is_over = false;
                let result = self.reader.seek(frame);
                self.report(result);
            }
            let chunk = if is_over { None } else { self.empty.pop() };
            let Some(mut chunk) = chunk else {
                let heard = Place::unpack(self.shared.heard.load(Ordering::Acquire));
                let is_jumping = heard.jump != wanted.jump;
                let is_low = self.full.free() > self.chunks / 2 && !is_over;
                let is_playing = self.shared.is_playing.load(Ordering::Acquire);
                let is_urgent = is_playing && (is_jumping || is_low);
                thread::park_timeout(if is_urgent { SHORT_WAIT } else { self.idle });
                continue;
            };
            chunk.place = Place {
                jump: wanted.jump,
                frame,
            };
            let result = self.fill(&mut chunk, &mut frame);
            chunk.is_last = result.as_ref().map_or(true, |goes_on| !goes_on);
            is_over = chunk.is_last;
            self.report(result.map(drop));
            let _ = self.full.push(chunk);
        }
    }

    /// Reads the next frames and returns whether there are more.
    fn fill(&mut self, chunk: &mut Chunk, frame: &mut u64) -> Result<bool, FormatError> {
        let repeat = self.shared.repeat.lock();
        let repeat = repeat.unwrap_or_else(PoisonError::into_inner).clone();
        let repeat = repeat.filter(|part| *frame < part.end);
        let left = repeat.as_ref().map_or(u64::MAX, |part| part.end - *frame);
        let wanted = left.min(CHUNK_FRAMES as u64) as usize;
        chunk
            .audio
            .set_frames(wanted)
            .expect("a chunk has room for this");
        let result = self.reader.read(&mut chunk.audio);
        let frames = *result.as_ref().unwrap_or(&0);
        chunk
            .audio
            .set_frames(frames)
            .expect("a chunk has room for this");
        result?;
        *frame += frames as u64;
        let is_at_end = frames < wanted;
        match repeat {
            Some(part) if is_at_end || *frame >= part.end => {
                let is_empty = *frame <= part.start;
                self.reader.seek(part.start)?;
                *frame = part.start;
                Ok(!is_empty)
            }
            _ => Ok(!is_at_end),
        }
    }

    fn report(&self, result: Result<(), FormatError>) {
        if let Err(error) = result {
            let mut last = self
                .shared
                .error
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *last = Some(error.to_string());
        }
    }
}

/// The audio half of a [`Transport`].
pub struct TransportSource {
    shared: Arc<Shared>,
    reader: Thread,
    file: File,
    block: AudioBuffer<f32>,
    channels: usize,
    sample_rate: u32,
    resampler: Option<SincResampler<f32>>,
    /// Output frames that the resampler still holds after the end.
    tail: usize,
    level: f32,
    /// Nothing was read since the last jump.
    is_waiting: bool,
}

impl std::fmt::Debug for TransportSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TransportSource")
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .finish_non_exhaustive()
    }
}

/// The chunks as one stream.
struct File {
    full: Consumer<Chunk>,
    empty: Producer<Chunk>,
    current: Option<Chunk>,
    offset: usize,
    jump: u16,
    /// The frame of the file that comes next.
    next: u64,
    is_over: bool,
    missed: bool,
}

impl File {
    fn jump(&mut self, jump: u16) {
        self.jump = jump;
        self.is_over = false;
        self.give_back();
    }

    fn give_back(&mut self) {
        self.offset = 0;
        if let Some(chunk) = self.current.take() {
            let _ = self.empty.push(chunk);
        }
    }

    /// Makes sure that a chunk is there, skipping those from before the last jump.
    fn is_ready(&mut self) -> bool {
        while self.current.is_none() {
            self.current = self.full.pop();
            match &self.current {
                None => return false,
                Some(chunk) if chunk.place.jump != self.jump => self.give_back(),
                Some(_) => {}
            }
        }
        true
    }

    fn read(&mut self, target: &mut dyn ChannelsMut<f32>) {
        let mut done = 0;
        while done < target.frames() && !self.is_over {
            if !self.is_ready() {
                self.missed = true;
                return;
            }
            let Some(chunk) = &self.current else {
                return;
            };
            let frames = (chunk.audio.frames() - self.offset).min(target.frames() - done);
            for index in 0..target.channel_count().min(chunk.audio.channel_count()) {
                let samples = &chunk.audio.channel(index)[self.offset..self.offset + frames];
                target.channel_mut(index)[done..done + frames].copy_from_slice(samples);
            }
            done += frames;
            self.offset += frames;
            self.next = chunk.place.frame + self.offset as u64;
            if self.offset == chunk.audio.frames() {
                self.is_over = chunk.is_last;
                if !self.is_over {
                    self.give_back();
                }
            }
        }
    }
}

impl AudioSource for TransportSource {
    fn prepare(&mut self, sample_rate: f64, max_frames: usize) -> Result<(), PlayError> {
        let rate = f64::from(self.sample_rate);
        self.resampler = (rate != sample_rate)
            .then(|| {
                let quality = ResampleQuality::Good;
                SincResampler::new((rate, sample_rate), 1.0, quality, max_frames, self.channels)
            })
            .transpose()?;
        self.block = AudioBuffer::new(self.channels, max_frames);
        self.level = 0.0;
        Ok(())
    }

    fn render(&mut self, output: &mut dyn ChannelsMut<f32>) -> bool {
        let wanted = Place::unpack(self.shared.wanted.load(Ordering::Acquire));
        if wanted.jump != self.file.jump && self.level == 0.0 {
            self.file.jump(wanted.jump);
            self.is_waiting = true;
            self.tail = 0;
            if let Some(resampler) = &mut self.resampler {
                resampler.reset();
            }
        }
        let is_steady = wanted.jump == self.file.jump;
        let is_playing = self.shared.is_playing.load(Ordering::Acquire);
        let level = if is_playing && is_steady {
            f32::from_bits(self.shared.gain.load(Ordering::Relaxed))
        } else {
            0.0
        };
        let has_ended = self.file.is_over && self.tail == 0;
        if self.level == 0.0 && (!is_playing || has_ended) {
            return true;
        }
        if self.is_waiting && !self.file.is_ready() {
            return true;
        }
        let frames = output.frames();
        if self.block.set_frames(frames).is_err() {
            return true;
        }
        self.block.clear();
        self.is_waiting = false;
        let was_over = self.file.is_over;
        match &mut self.resampler {
            Some(resampler) => {
                resampler.process(&mut self.block, |input| self.file.read(input));
                if !was_over {
                    self.tail = resampler.latency();
                } else {
                    self.tail = self.tail.saturating_sub(frames);
                }
            }
            None => self.file.read(&mut self.block),
        }
        spread(&self.block, 0, output, 0, frames);
        output.apply_gain_ramp(self.level, level);
        self.level = level;
        let heard = Place {
            jump: self.file.jump,
            frame: self.file.next,
        };
        self.shared.heard.store(heard.pack(), Ordering::Release);
        if std::mem::take(&mut self.file.missed) {
            self.shared.dropouts.fetch_add(1, Ordering::Relaxed);
            self.is_waiting = true;
        }
        if self.file.is_over && self.tail == 0 && is_steady {
            self.level = 0.0;
            let jump = u32::from(self.file.jump);
            self.shared.ended.store(jump, Ordering::Release);
        }
        true
    }
}

impl Drop for TransportSource {
    fn drop(&mut self) {
        self.shared.is_closed.store(true, Ordering::Release);
        self.reader.unpark();
    }
}

//! Reads and writes audio files.
//!
//! ```no_run
//! use syrup_audio_basics::AudioBuffer;
//! use syrup_audio_formats::{AudioFormatManager, WriteOptions};
//!
//! let formats = AudioFormatManager::new();
//! let mut reader = formats.open("drum.wav")?;
//! let audio: AudioBuffer<f32> = reader.read_all()?;
//! let options = WriteOptions::new(reader.info().sample_rate, reader.info().channels);
//! let mut writer = formats.create("copy.flac", &options)?;
//! writer.write(&audio)?;
//! writer.finish()?;
//! # Ok::<(), syrup_audio_formats::FormatError>(())
//! ```
#![deny(unsafe_code)]

mod aiff;
mod chunks;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod core_audio;
#[cfg(feature = "flac")]
mod flac;
#[cfg(feature = "legacy-lame")]
mod lame;
mod manager;
#[cfg(any(feature = "opus", feature = "vorbis"))]
mod movable;
#[cfg(feature = "opus")]
mod opus;
mod output;
mod read;
mod standard;
#[cfg(feature = "vorbis")]
mod vorbis;
mod wave;
mod xiph;

use std::io::{Read, Seek, Write};

use syrup_audio_basics::{AudioBuffer, ChannelSet, Channels, ChannelsMut};

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use core_audio::CoreAudioFormat;
#[cfg(feature = "legacy-lame")]
pub use lame::LameFormat;
pub use manager::AudioFormatManager;
pub use standard::StandardFormat;

/// The most channels that a file may claim to have.
pub const MAX_CHANNELS: usize = 1024;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FormatError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The file is not audio, or its format is not known.
    #[error("this is not an audio file that SYRUP can read")]
    Unknown,
    #[error("the audio file is damaged: {0}")]
    Damaged(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("the audio is longer than the limit of {limit} samples")]
    TooLong { limit: u64 },
}

/// How a file stores each sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SampleKind {
    Int16,
    #[default]
    Int24,
    Int32,
    Float32,
}

impl SampleKind {
    pub const fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 | Self::Float32 => 32,
        }
    }
}

/// Part of a sample that repeats, for samplers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleLoop {
    pub start: u64,
    /// The first frame after the loop.
    pub end: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CoverArt {
    /// A type such as `image/jpeg`, when the file says so.
    pub media_type: Option<String>,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for CoverArt {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CoverArt")
            .field("media_type", &self.media_type)
            .field("bytes", &self.data.len())
            .finish()
    }
}

/// What a file says about its audio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub comment: Option<String>,
    pub cover_art: Option<CoverArt>,
    /// The MIDI note that the sample was recorded at.
    pub root_note: Option<u8>,
    pub loops: Vec<SampleLoop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioInfo {
    pub sample_rate: u32,
    pub channels: ChannelSet,
    /// The length, when the file says it. Treat it as a hint.
    pub frames: Option<u64>,
    pub metadata: Metadata,
}

/// Reads one file from start to end or from any frame.
pub trait AudioFormatReader: Send {
    fn info(&self) -> &AudioInfo;

    /// Fills `target` with the next frames and returns how many there were. Fewer than
    /// `target.frames()` means the end, and the rest of `target` becomes silent.
    fn read(&mut self, target: &mut dyn ChannelsMut<f32>) -> Result<usize, FormatError>;

    /// Continues at `frame`, or at the end if the file is shorter.
    fn seek(&mut self, frame: u64) -> Result<(), FormatError>;

    /// Reads everything that is left, up to 2^30 samples.
    fn read_all(&mut self) -> Result<AudioBuffer<f32>, FormatError> {
        self.read_at_most(1 << 30)
    }

    /// Reads everything that is left. It fails if that is more than `limit` samples, counting
    /// every channel.
    fn read_at_most(&mut self, limit: u64) -> Result<AudioBuffer<f32>, FormatError> {
        const STEP: usize = 1 << 14;
        let channels = self.info().channels.channels();
        let mut all: Vec<Vec<f32>> = vec![Vec::new(); channels];
        let mut block = AudioBuffer::new(channels, STEP);
        loop {
            let frames = self.read(&mut block)?;
            for (index, channel) in all.iter_mut().enumerate() {
                channel.extend_from_slice(&block.channel(index)[..frames]);
            }
            let length = all.first().map_or(0, Vec::len);
            if (length * channels) as u64 > limit {
                return Err(FormatError::TooLong { limit });
            }
            if frames < STEP {
                let mut audio = AudioBuffer::new(channels, length);
                for (index, channel) in all.iter().enumerate() {
                    audio.channel_mut(index).copy_from_slice(channel);
                }
                return Ok(audio);
            }
        }
    }
}

/// Writes one file from start to end.
///
/// The file is complete only after [`AudioFormatWriter::finish`].
pub trait AudioFormatWriter: Send {
    /// Adds frames. `audio` needs as many channels as the file.
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError>;

    /// Makes the file playable up to here, so that a crash loses nothing that was written before.
    /// Formats that cannot do so return an error.
    fn save_so_far(&mut self) -> Result<(), FormatError>;

    fn finish(self: Box<Self>) -> Result<(), FormatError>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WriteOptions {
    pub sample_rate: u32,
    pub channels: ChannelSet,
    /// Ignored by formats that lose detail to save space.
    pub samples: SampleKind,
    /// For Vorbis, Opus and AAC, from 0 for small files to 1 for the best sound.
    pub quality: f32,
}

impl WriteOptions {
    /// 24-bit audio, or medium quality for Vorbis, Opus and AAC.
    pub fn new(sample_rate: u32, channels: ChannelSet) -> Self {
        Self {
            sample_rate,
            channels,
            samples: SampleKind::default(),
            quality: 0.5,
        }
    }

    pub fn samples(mut self, samples: SampleKind) -> Self {
        self.samples = samples;
        self
    }

    pub fn quality(mut self, quality: f32) -> Self {
        self.quality = quality;
        self
    }
}

pub trait Source: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> Source for T {}

pub trait Target: Write + Seek + Send {}
impl<T: Write + Seek + Send> Target for T {}

/// One kind of audio file.
pub trait AudioFormat: Send + Sync {
    fn name(&self) -> &str;

    /// File extensions in lower case, without the dot.
    fn extensions(&self) -> &[&str];

    /// Whether a file that starts with `start`, up to 64 bytes, has this format.
    fn matches(&self, start: &[u8]) -> bool;

    fn read(&self, source: Box<dyn Source>) -> Result<Box<dyn AudioFormatReader>, FormatError>;

    fn write(
        &self,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Box<dyn AudioFormatWriter>, FormatError> {
        let _ = (target, options);
        Err(FormatError::Unsupported(format!(
            "SYRUP cannot write {} files",
            self.name()
        )))
    }
}

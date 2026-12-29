use std::io::{Seek, SeekFrom, Write};

use syrup_audio_basics::Channels;

use crate::{FormatError, SampleKind, Target, WriteOptions};

/// Rounds a sample to a whole number of `bits` bits.
pub(crate) fn whole(sample: f32, bits: u16) -> i32 {
    let most = f64::from(1_u32 << (bits - 1));
    (f64::from(sample) * most).round().clamp(-most, most - 1.0) as i32
}

/// Writes interleaved samples and counts their bytes.
pub(crate) struct Samples {
    pub(crate) target: Box<dyn Target>,
    pub(crate) start: u64,
    pub(crate) bytes: u64,
    kind: SampleKind,
    channels: usize,
    is_big: bool,
    buffer: Vec<u8>,
}

impl Samples {
    pub(crate) fn new(
        mut target: Box<dyn Target>,
        options: &WriteOptions,
        is_big: bool,
    ) -> Result<Self, FormatError> {
        Ok(Self {
            start: target.stream_position()?,
            target,
            bytes: 0,
            kind: options.samples,
            channels: options.channels.channels(),
            is_big,
            buffer: Vec::new(),
        })
    }

    pub(crate) fn frames(&self) -> u64 {
        self.bytes / (self.channels as u64 * u64::from(self.kind.bits() / 8))
    }

    pub(crate) fn size_of(&self, frames: usize) -> u64 {
        frames as u64 * self.channels as u64 * u64::from(self.kind.bits() / 8)
    }

    pub(crate) fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.channels)?;
        self.buffer.clear();
        for frame in 0..audio.frames() {
            for index in 0..self.channels {
                let sample = audio.channel(index)[frame];
                let bytes = match self.kind {
                    SampleKind::Float32 => sample.to_bits(),
                    kind => (whole(sample, kind.bits()) as u32) << (32 - kind.bits()),
                };
                let used = usize::from(self.kind.bits() / 8);
                if self.is_big {
                    self.buffer.extend_from_slice(&bytes.to_be_bytes()[..used]);
                } else {
                    self.buffer
                        .extend_from_slice(&bytes.to_le_bytes()[4 - used..]);
                }
            }
        }
        self.target.write_all(&self.buffer)?;
        self.bytes += self.buffer.len() as u64;
        Ok(())
    }

    /// Writes a new header and returns to the end of the samples.
    pub(crate) fn rewrite_header(&mut self, header: &[u8]) -> Result<(), FormatError> {
        if self.bytes % 2 == 1 {
            self.target.write_all(&[0])?;
        }
        self.target.seek(SeekFrom::Start(self.start))?;
        self.target.write_all(header)?;
        self.target.seek(SeekFrom::Current(self.bytes as i64))?;
        self.target.flush()?;
        Ok(())
    }
}

pub(crate) fn check_channels(audio: &dyn Channels<f32>, wanted: usize) -> Result<(), FormatError> {
    if audio.channel_count() == wanted {
        return Ok(());
    }
    Err(FormatError::Unsupported(format!(
        "the file has {wanted} channels but the audio has {}",
        audio.channel_count()
    )))
}

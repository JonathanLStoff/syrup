use std::io::Write;

use syrup_audio_basics::Channels;

use crate::output::Samples;
use crate::{AudioFormatWriter, FormatError, SampleKind, Target, WriteOptions};

/// Writes AIFF, or AIFF-C for 32-bit float samples.
pub(crate) struct Writer {
    samples: Samples,
    options: WriteOptions,
}

/// A whole number as an 80-bit float.
fn extended(value: u32) -> [u8; 10] {
    let shift = value.leading_zeros();
    let exponent = 16383 + 31 - shift as u16;
    let mut bytes = [0; 10];
    bytes[..2].copy_from_slice(&exponent.to_be_bytes());
    bytes[2..6].copy_from_slice(&(value << shift).to_be_bytes());
    bytes
}

fn header(options: &WriteOptions, bytes: u64, frames: u64) -> Option<Vec<u8>> {
    let is_float = options.samples == SampleKind::Float32;
    let mut common = Vec::new();
    common.extend_from_slice(&(options.channels.channels() as u16).to_be_bytes());
    common.extend_from_slice(&u32::try_from(frames).ok()?.to_be_bytes());
    common.extend_from_slice(&options.samples.bits().to_be_bytes());
    common.extend_from_slice(&extended(options.sample_rate));
    if is_float {
        common.extend_from_slice(b"fl32\x0c32-bit float\0");
    }
    let version = if is_float { 12 } else { 0 };
    let before = 12 + version + 8 + common.len() as u64 + 16;
    let whole = u32::try_from(before - 8 + bytes + bytes % 2).ok()?;

    let mut header = Vec::with_capacity(before as usize);
    header.extend_from_slice(b"FORM");
    header.extend_from_slice(&whole.to_be_bytes());
    header.extend_from_slice(if is_float { b"AIFC" } else { b"AIFF" });
    if is_float {
        header.extend_from_slice(b"FVER");
        header.extend_from_slice(&4_u32.to_be_bytes());
        header.extend_from_slice(&0xA280_5140_u32.to_be_bytes());
    }
    header.extend_from_slice(b"COMM");
    header.extend_from_slice(&(common.len() as u32).to_be_bytes());
    header.extend_from_slice(&common);
    header.extend_from_slice(b"SSND");
    header.extend_from_slice(&(bytes as u32 + 8).to_be_bytes());
    header.extend_from_slice(&[0; 8]);
    Some(header)
}

fn too_large() -> FormatError {
    FormatError::Unsupported("an AIFF file cannot grow past 4 GB. Write a WAV file".to_owned())
}

impl Writer {
    pub(crate) fn new(
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let mut samples = Samples::new(target, options, true)?;
        let header = header(options, 0, 0).ok_or_else(too_large)?;
        samples.target.write_all(&header)?;
        Ok(Self {
            samples,
            options: *options,
        })
    }
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        let bytes = self.samples.bytes + self.samples.size_of(audio.frames());
        if bytes + 1024 > u64::from(u32::MAX) {
            return Err(too_large());
        }
        self.samples.write(audio)
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        let header = header(&self.options, self.samples.bytes, self.samples.frames());
        self.samples.rewrite_header(&header.ok_or_else(too_large)?)
    }

    fn finish(mut self: Box<Self>) -> Result<(), FormatError> {
        self.save_so_far()
    }
}

use std::io::Write;

use syrup_audio_basics::{ChannelSet, Channels};

use crate::output::Samples;
use crate::{AudioFormatWriter, FormatError, SampleKind, Target, WriteOptions};

const PCM: u16 = 1;
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xFFFE;
/// What follows the format number in the identifier of an extensible format.
const FORMAT_FAMILY: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
/// The speakers that WAV files can name.
const NAMED_SPEAKERS: u64 = (1 << 18) - 1;

/// Writes WAV, which becomes RF64 when it grows past 4 GB.
pub(crate) struct Writer {
    samples: Samples,
    options: WriteOptions,
}

fn speaker_mask(channels: ChannelSet) -> u32 {
    let mask = channels.speakers().map_or(0, |set| set.mask());
    if mask & !NAMED_SPEAKERS == 0 {
        mask as u32
    } else {
        0
    }
}

fn header(options: &WriteOptions, bytes: u64, frames: u64) -> Vec<u8> {
    let channels = options.channels.channels() as u16;
    let bits = options.samples.bits();
    let frame_bytes = channels * (bits / 8);
    let kind = if options.samples == SampleKind::Float32 {
        FLOAT
    } else {
        PCM
    };
    let is_plain = channels <= 2 && (kind == FLOAT || bits == 16);

    let mut format = Vec::new();
    format.extend_from_slice(&if is_plain { kind } else { EXTENSIBLE }.to_le_bytes());
    format.extend_from_slice(&channels.to_le_bytes());
    format.extend_from_slice(&options.sample_rate.to_le_bytes());
    let byte_rate = options.sample_rate.saturating_mul(u32::from(frame_bytes));
    format.extend_from_slice(&byte_rate.to_le_bytes());
    format.extend_from_slice(&frame_bytes.to_le_bytes());
    format.extend_from_slice(&bits.to_le_bytes());
    if !is_plain {
        format.extend_from_slice(&22_u16.to_le_bytes());
        format.extend_from_slice(&bits.to_le_bytes());
        format.extend_from_slice(&speaker_mask(options.channels).to_le_bytes());
        format.extend_from_slice(&kind.to_le_bytes());
        format.extend_from_slice(&FORMAT_FAMILY);
    } else if kind == FLOAT {
        format.extend_from_slice(&0_u16.to_le_bytes());
    }

    let fact_bytes = if kind == PCM { 0 } else { 12 };
    let before = 12 + 36 + 8 + format.len() as u64 + fact_bytes + 8;
    let whole = before - 8 + bytes + bytes % 2;
    let is_large = u32::try_from(whole).is_err();
    let short = |value: u64| {
        let value = if is_large { u32::MAX } else { value as u32 };
        value.to_le_bytes()
    };

    let mut header = Vec::with_capacity(before as usize);
    header.extend_from_slice(if is_large { b"RF64" } else { b"RIFF" });
    header.extend_from_slice(&short(whole));
    header.extend_from_slice(b"WAVE");
    header.extend_from_slice(if is_large { b"ds64" } else { b"JUNK" });
    header.extend_from_slice(&28_u32.to_le_bytes());
    let sizes = if is_large {
        [whole, bytes, frames]
    } else {
        [0; 3]
    };
    for size in sizes {
        header.extend_from_slice(&size.to_le_bytes());
    }
    header.extend_from_slice(&0_u32.to_le_bytes());
    header.extend_from_slice(b"fmt ");
    header.extend_from_slice(&(format.len() as u32).to_le_bytes());
    header.extend_from_slice(&format);
    if kind != PCM {
        header.extend_from_slice(b"fact");
        header.extend_from_slice(&4_u32.to_le_bytes());
        header.extend_from_slice(&short(frames));
    }
    header.extend_from_slice(b"data");
    header.extend_from_slice(&short(bytes));
    header
}

impl Writer {
    pub(crate) fn new(
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let bytes = options.channels.channels() * usize::from(options.samples.bits() / 8);
        if u16::try_from(bytes).is_err() {
            return Err(FormatError::Unsupported(
                "a WAV file cannot hold this many channels".to_owned(),
            ));
        }
        let mut samples = Samples::new(target, options, false)?;
        samples.target.write_all(&header(options, 0, 0))?;
        Ok(Self {
            samples,
            options: *options,
        })
    }
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        self.samples.write(audio)
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        let header = header(&self.options, self.samples.bytes, self.samples.frames());
        self.samples.rewrite_header(&header)
    }

    fn finish(mut self: Box<Self>) -> Result<(), FormatError> {
        self.save_so_far()
    }
}

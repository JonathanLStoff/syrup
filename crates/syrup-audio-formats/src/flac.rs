use atome::export::FlacWriter;
use syrup_audio_basics::Channels;

use crate::output::{check_channels, whole};
use crate::{AudioFormatWriter, FormatError, SampleKind, Target, WriteOptions};

/// FLAC wants the centre surround speaker of 6.1 before the other two.
const SURROUND_6_1: [usize; 7] = [0, 1, 2, 3, 6, 4, 5];

pub(crate) struct Writer {
    encoder: FlacWriter<Box<dyn Target>>,
    /// Where each file channel comes from.
    order: Vec<usize>,
    bits: u16,
    samples: Vec<i32>,
}

fn refused(error: impl std::fmt::Display) -> FormatError {
    FormatError::Unsupported(error.to_string())
}

impl Writer {
    pub(crate) fn new(
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let bits = match options.samples {
            SampleKind::Int16 => 16,
            SampleKind::Int24 => 24,
            SampleKind::Int32 | SampleKind::Float32 => {
                return Err(FormatError::Unsupported(
                    "FLAC files hold 16-bit or 24-bit samples".to_owned(),
                ));
            }
        };
        let channels = options.channels.channels();
        let encoder = FlacWriter::new(target, options.sample_rate, channels as u16, bits as u8);
        Ok(Self {
            encoder: encoder.map_err(refused)?,
            order: if channels == 7 {
                SURROUND_6_1.to_vec()
            } else {
                (0..channels).collect()
            },
            bits,
            samples: Vec::new(),
        })
    }
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.order.len())?;
        self.samples.clear();
        for frame in 0..audio.frames() {
            for &index in &self.order {
                self.samples
                    .push(whole(audio.channel(index)[frame], self.bits));
            }
        }
        self.encoder
            .write(&self.samples)
            .map_err(|error| std::io::Error::other(error.to_string()).into())
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        Err(FormatError::Unsupported(
            "a FLAC file is only playable after it is finished".to_owned(),
        ))
    }

    fn finish(self: Box<Self>) -> Result<(), FormatError> {
        let mut target = match self.encoder.finish_into_inner() {
            Ok((_, target)) => target,
            Err(error) => return Err(std::io::Error::other(error.to_string()).into()),
        };
        Ok(target.flush()?)
    }
}

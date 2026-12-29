use std::io::Write;
use std::num::{NonZeroU8, NonZeroU32};

use syrup_audio_basics::Channels;
use vorbis_rs::{
    VorbisBitrateManagementStrategy, VorbisEncoder, VorbisEncoderBuilder, VorbisError,
};

use crate::movable::Movable;
use crate::output::check_channels;
use crate::{AudioFormatWriter, FormatError, Target, WriteOptions, xiph};

const STEP_FRAMES: usize = 1024;

pub(crate) struct Writer {
    encoder: Movable<VorbisEncoder<Box<dyn Target>>>,
    order: &'static [usize],
}

fn failed(error: VorbisError) -> FormatError {
    match error {
        VorbisError::Io(error) => error.into(),
        error => FormatError::Unsupported(error.to_string()),
    }
}

impl Writer {
    pub(crate) fn new(
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let order = xiph::order(options.channels)?;
        let sample_rate = NonZeroU32::new(options.sample_rate);
        let (Some(rate), Some(channels)) = (sample_rate, NonZeroU8::new(order.len() as u8)) else {
            return Err(FormatError::Unsupported(
                "an audio file needs channels and a sample rate".to_owned(),
            ));
        };
        let encoder = VorbisEncoderBuilder::new(rate, channels, target)
            .map_err(failed)?
            .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
                target_quality: options.quality.clamp(0.0, 1.0),
            })
            .build()
            .map_err(failed)?;
        Ok(Self {
            encoder: Movable::vorbis(encoder),
            order,
        })
    }
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.order.len())?;
        for start in (0..audio.frames()).step_by(STEP_FRAMES) {
            let end = audio.frames().min(start + STEP_FRAMES);
            let mut block: [&[f32]; 8] = [&[]; 8];
            for (part, index) in block.iter_mut().zip(self.order) {
                *part = &audio.channel(*index)[start..end];
            }
            self.encoder
                .encode_audio_block(&block[..self.order.len()])
                .map_err(failed)?;
        }
        Ok(())
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        Err(FormatError::Unsupported(
            "an Ogg file is only complete after it is finished".to_owned(),
        ))
    }

    fn finish(self: Box<Self>) -> Result<(), FormatError> {
        Ok(self
            .encoder
            .into_inner()
            .finish()
            .map_err(failed)?
            .flush()?)
    }
}

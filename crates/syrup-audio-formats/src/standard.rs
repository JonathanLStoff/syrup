use crate::read::Decoder;
use crate::{
    AudioFormat, AudioFormatReader, AudioFormatWriter, FormatError, Source, Target, WriteOptions,
};
use crate::{aiff, wave};

/// The formats that SYRUP knows without help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StandardFormat {
    Wave,
    Aiff,
    Flac,
    Mp3,
    /// Needs the `opus` feature.
    Opus,
    /// Vorbis or FLAC in an Ogg file. Writing makes Vorbis and needs the `vorbis` feature.
    Ogg,
    /// Apple Lossless, and AAC where the operating system can decode it.
    Mpeg4,
    /// Apple's Core Audio Format.
    Caf,
}

impl StandardFormat {
    pub const ALL: [Self; 8] = [
        Self::Wave,
        Self::Aiff,
        Self::Flac,
        Self::Mp3,
        Self::Opus,
        Self::Ogg,
        Self::Mpeg4,
        Self::Caf,
    ];
}

#[cfg(not(all(feature = "flac", feature = "opus", feature = "vorbis")))]
fn missing(feature: &str) -> FormatError {
    FormatError::Unsupported(format!(
        "this needs the `{feature}` feature of syrup-audio-formats"
    ))
}

impl AudioFormat for StandardFormat {
    fn name(&self) -> &str {
        match self {
            Self::Wave => "WAV",
            Self::Aiff => "AIFF",
            Self::Flac => "FLAC",
            Self::Mp3 => "MP3",
            Self::Opus => "Opus",
            Self::Ogg => "Ogg Vorbis",
            Self::Mpeg4 => "MPEG-4",
            Self::Caf => "CAF",
        }
    }

    fn extensions(&self) -> &[&str] {
        match self {
            Self::Wave => &["wav", "wave", "bwf", "rf64"],
            Self::Aiff => &["aiff", "aif", "aifc"],
            Self::Flac => &["flac"],
            Self::Mp3 => &["mp3"],
            Self::Opus => &["opus"],
            Self::Ogg => &["ogg", "oga"],
            Self::Mpeg4 => &["m4a", "mp4", "m4b"],
            Self::Caf => &["caf"],
        }
    }

    fn matches(&self, start: &[u8]) -> bool {
        let at = |position: usize, text: &[u8]| {
            start
                .get(position..)
                .is_some_and(|rest| rest.starts_with(text))
        };
        match self {
            Self::Wave => (at(0, b"RIFF") || at(0, b"RF64")) && at(8, b"WAVE"),
            Self::Aiff => at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")),
            Self::Flac => at(0, b"fLaC"),
            Self::Mp3 => {
                at(0, b"ID3")
                    || matches!(start, [0xFF, second, ..] if second & 0xE6 == 0xE2 && second & 0x18 != 0x08)
            }
            Self::Opus => at(0, b"OggS") && at(28, b"OpusHead"),
            Self::Ogg => at(0, b"OggS"),
            Self::Mpeg4 => at(4, b"ftyp"),
            Self::Caf => at(0, b"caff"),
        }
    }

    fn read(&self, source: Box<dyn Source>) -> Result<Box<dyn AudioFormatReader>, FormatError> {
        #[cfg(feature = "opus")]
        if *self == Self::Opus {
            return crate::read::opus(source);
        }
        #[cfg(not(feature = "opus"))]
        if *self == Self::Opus {
            return Err(missing("opus"));
        }
        Ok(Box::new(Decoder::open(*self, source)?))
    }

    fn write(
        &self,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Box<dyn AudioFormatWriter>, FormatError> {
        let channels = options.channels.channels();
        if channels == 0 || channels > crate::MAX_CHANNELS || options.sample_rate == 0 {
            return Err(FormatError::Unsupported(
                "an audio file needs channels and a sample rate".to_owned(),
            ));
        }
        match self {
            Self::Wave => Ok(Box::new(wave::Writer::new(target, options)?)),
            Self::Aiff => Ok(Box::new(aiff::Writer::new(target, options)?)),
            #[cfg(feature = "flac")]
            Self::Flac => Ok(Box::new(crate::flac::Writer::new(target, options)?)),
            #[cfg(feature = "opus")]
            Self::Opus => Ok(Box::new(crate::opus::Writer::new(target, options)?)),
            #[cfg(feature = "vorbis")]
            Self::Ogg => Ok(Box::new(crate::vorbis::Writer::new(target, options)?)),
            #[cfg(not(feature = "opus"))]
            Self::Opus => Err(missing("opus")),
            #[cfg(not(feature = "vorbis"))]
            Self::Ogg => Err(missing("vorbis")),
            #[cfg(not(feature = "flac"))]
            Self::Flac => Err(missing("flac")),
            Self::Mp3 | Self::Mpeg4 | Self::Caf => Err(FormatError::Unsupported(format!(
                "SYRUP cannot write {} files",
                self.name()
            ))),
        }
    }
}

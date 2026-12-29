//! Plays files and sounds.
//!
//! [`Transport`] plays one long file with play, stop and seek. [`SoundPlayer`] mixes any number of
//! sources into an audio device.
#![forbid(unsafe_code)]

#[cfg(feature = "gui")]
mod devices;
mod impulse;
mod sounds;
mod source;
mod thumbnail;
mod transport;

#[cfg(feature = "gui")]
pub use devices::{AudioApp, DeviceSelector, Devices};
pub use impulse::{load_impulse, read_impulse};
pub use sounds::{SoundMixer, SoundPlayer};
pub use source::{AudioSource, BufferSource};
pub use thumbnail::{Thumbnail, ThumbnailCache};
pub use transport::{Transport, TransportSource};

#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("too many sounds are playing")]
    Full,
    #[error(transparent)]
    Format(#[from] syrup_audio_formats::FormatError),
    #[error(transparent)]
    Dsp(#[from] syrup_dsp::DspError),
    #[error("could not start the thread that reads the file: {0}")]
    Thread(#[from] std::io::Error),
}

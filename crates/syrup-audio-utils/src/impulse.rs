use std::path::Path;

use syrup_audio_formats::{AudioFormatManager, AudioFormatReader, Source};
use syrup_dsp::{ImpulseLoader, ImpulseOptions};

use crate::PlayError;

/// Reads an impulse response from a file and gives it to a convolution. Do not call this on the
/// audio thread.
pub fn load_impulse(
    loader: &ImpulseLoader,
    path: impl AsRef<Path>,
    options: ImpulseOptions,
) -> Result<(), PlayError> {
    load(loader, AudioFormatManager::new().open(path)?, options)
}

/// Does the same with the contents of a file, for example
/// `std::io::Cursor::new(include_bytes!("room.wav"))`.
pub fn read_impulse(
    loader: &ImpulseLoader,
    source: impl Source + 'static,
    options: ImpulseOptions,
) -> Result<(), PlayError> {
    let reader = AudioFormatManager::new().read(source, "")?;
    load(loader, reader, options)
}

fn load(
    loader: &ImpulseLoader,
    mut reader: Box<dyn AudioFormatReader>,
    options: ImpulseOptions,
) -> Result<(), PlayError> {
    let sample_rate = f64::from(reader.info().sample_rate);
    Ok(loader.load(reader.read_all()?, sample_rate, options)?)
}

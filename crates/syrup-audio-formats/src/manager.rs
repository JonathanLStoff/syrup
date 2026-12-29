use std::fmt;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom};
use std::path::Path;

use crate::{
    AudioFormat, AudioFormatReader, AudioFormatWriter, FormatError, Source, StandardFormat,
    WriteOptions,
};

/// The formats that an application can read and write.
pub struct AudioFormatManager(Vec<Box<dyn AudioFormat>>);

impl fmt::Debug for AudioFormatManager {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.0.iter().map(|format| format.name());
        formatter.debug_list().entries(names).finish()
    }
}

impl Default for AudioFormatManager {
    fn default() -> Self {
        Self::new()
    }
}

fn extension(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_lowercase()
}

impl AudioFormatManager {
    /// Every [`StandardFormat`], and before them the formats of macOS and iOS.
    pub fn new() -> Self {
        let mut formats = Self(Vec::new());
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        for format in crate::CoreAudioFormat::ALL {
            formats.0.push(Box::new(format));
        }
        for format in StandardFormat::ALL {
            formats.0.push(Box::new(format));
        }
        formats
    }

    /// Adds a format, which is tried before the ones that are already here.
    pub fn add(&mut self, format: impl AudioFormat + 'static) {
        self.0.insert(0, Box::new(format));
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn AudioFormat> {
        self.0.iter().map(|format| &**format)
    }

    /// The format for a file extension without its dot.
    pub fn by_extension(&self, extension: &str) -> Option<&dyn AudioFormat> {
        let extension = extension.to_lowercase();
        self.iter()
            .find(|format| format.extensions().contains(&extension.as_str()))
    }

    /// Opens a file by its contents. The name only decides when they are not clear.
    pub fn open(&self, path: impl AsRef<Path>) -> Result<Box<dyn AudioFormatReader>, FormatError> {
        let path = path.as_ref();
        self.read(BufReader::new(File::open(path)?), &extension(path))
    }

    /// Opens audio from memory or anywhere else. `extension` is a hint and may be empty.
    pub fn read(
        &self,
        source: impl Source + 'static,
        extension: &str,
    ) -> Result<Box<dyn AudioFormatReader>, FormatError> {
        let mut source = Box::new(source);
        source.rewind()?;
        let mut start = Vec::with_capacity(64);
        source.by_ref().take(64).read_to_end(&mut start)?;
        source.seek(SeekFrom::Start(0))?;
        let format = self
            .iter()
            .find(|format| format.matches(&start))
            .or_else(|| self.by_extension(extension))
            .ok_or(FormatError::Unknown)?;
        format.read(source)
    }

    /// Creates a file in the format that its extension names.
    pub fn create(
        &self,
        path: impl AsRef<Path>,
        options: &WriteOptions,
    ) -> Result<Box<dyn AudioFormatWriter>, FormatError> {
        let path = path.as_ref();
        let extension = extension(path);
        let format = self.by_extension(&extension).ok_or_else(|| {
            FormatError::Unsupported(format!("no audio format has the extension \"{extension}\""))
        })?;
        format.write(Box::new(BufWriter::new(File::create(path)?)), options)
    }
}

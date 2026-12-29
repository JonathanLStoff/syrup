use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};

use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::files::AtomicFile;

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("the entry \"{0}\" would be written outside the target folder")]
    Escapes(String),
    #[error("the entry \"{0}\" is a link, which is not allowed")]
    Link(String),
    #[error("the archive holds more than the allowed {0} bytes")]
    TooLarge(u64),
    #[error("the archive holds more than the allowed {0} entries")]
    TooManyEntries(usize),
    #[error("the archive has no entry named \"{0}\"")]
    Missing(String),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// The most an archive may unpack to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnpackLimits {
    pub bytes: u64,
    pub entries: usize,
}

impl Default for UnpackLimits {
    fn default() -> Self {
        Self {
            bytes: 4 << 30,
            entries: 100_000,
        }
    }
}

/// Copies at most `left` bytes, and fails if there are more.
fn copy_limited(
    source: &mut dyn Read,
    target: &mut dyn Write,
    left: &mut u64,
    limit: u64,
) -> Result<(), ArchiveError> {
    let copied = io::copy(&mut source.take(left.saturating_add(1)), target)?;
    *left = left
        .checked_sub(copied)
        .ok_or(ArchiveError::TooLarge(limit))?;
    Ok(())
}

/// Writes a zip archive. Entries and archives over 4 GB are supported.
pub struct ArchiveWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
}

impl<W: Write + Seek> std::fmt::Debug for ArchiveWriter<W> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ArchiveWriter")
            .finish_non_exhaustive()
    }
}

impl<W: Write + Seek> ArchiveWriter<W> {
    pub fn new(target: W) -> Self {
        Self {
            zip: ZipWriter::new(target),
        }
    }

    /// Adds a file. Use `/` between folders in `name`.
    pub fn add(&mut self, name: &str, contents: &mut dyn Read) -> Result<(), ArchiveError> {
        if inner_path(name).is_none() {
            return Err(ArchiveError::Escapes(name.to_owned()));
        }
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        self.zip.start_file(name, options)?;
        io::copy(contents, &mut self.zip)?;
        Ok(())
    }

    /// Completes the archive. Without this call it cannot be read.
    pub fn finish(self) -> Result<W, ArchiveError> {
        Ok(self.zip.finish()?)
    }
}

/// The path of an entry inside a target folder, or `None` if it could lead out of it.
fn inner_path(name: &str) -> Option<PathBuf> {
    if name.contains(['\\', ':', '\0']) {
        return None;
    }
    let mut path = PathBuf::new();
    for component in Path::new(name).components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

/// Reads a zip archive.
pub struct Archive<R: Read + Seek> {
    zip: ZipArchive<R>,
    limits: UnpackLimits,
}

impl<R: Read + Seek> std::fmt::Debug for Archive<R> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Archive")
            .field("entries", &self.zip.len())
            .field("limits", &self.limits)
            .finish()
    }
}

impl<R: Read + Seek> Archive<R> {
    pub fn open(source: R, limits: UnpackLimits) -> Result<Self, ArchiveError> {
        let zip = ZipArchive::new(source)?;
        if zip.len() > limits.entries {
            return Err(ArchiveError::TooManyEntries(limits.entries));
        }
        Ok(Self { zip, limits })
    }

    /// The names of every entry, with folders ending in `/`.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.zip.file_names()
    }

    /// Unpacks one entry into memory.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, ArchiveError> {
        let index = self
            .zip
            .index_for_name(name)
            .ok_or_else(|| ArchiveError::Missing(name.to_owned()))?;
        let mut contents = Vec::new();
        let mut left = self.limits.bytes;
        let mut entry = self.zip.by_index(index)?;
        copy_limited(&mut entry, &mut contents, &mut left, self.limits.bytes)?;
        Ok(contents)
    }

    /// Unpacks everything into `folder`, replacing files that exist.
    ///
    /// Names, links and stated sizes are checked first, so an unsafe archive writes nothing.
    /// Sizes are checked again while unpacking, because an archive can lie about them.
    pub fn extract(&mut self, folder: &Path) -> Result<(), ArchiveError> {
        let mut paths = Vec::with_capacity(self.zip.len());
        let mut stated = 0u64;
        for index in 0..self.zip.len() {
            let entry = self.zip.by_index_raw(index)?;
            let name = entry.name().to_owned();
            if entry.is_symlink() {
                return Err(ArchiveError::Link(name));
            }
            stated = stated.saturating_add(entry.size());
            if stated > self.limits.bytes {
                return Err(ArchiveError::TooLarge(self.limits.bytes));
            }
            let path = inner_path(&name).ok_or(ArchiveError::Escapes(name.clone()))?;
            paths.push((name, path, entry.is_dir()));
        }
        fs::create_dir_all(folder)?;
        let folder = folder.canonicalize()?;
        let mut left = self.limits.bytes;
        for (index, (name, path, is_folder)) in paths.into_iter().enumerate() {
            let parent = if is_folder {
                path.as_path()
            } else {
                path.parent().unwrap_or(Path::new(""))
            };
            create_inside(&folder, parent, &name)?;
            if is_folder {
                continue;
            }
            let mut file = AtomicFile::create(&folder.join(&path))?;
            let mut entry = self.zip.by_index(index)?;
            copy_limited(&mut entry, &mut file, &mut left, self.limits.bytes)?;
            file.commit()?;
        }
        Ok(())
    }
}

/// Creates folders one at a time, refusing any that is already a link to somewhere else.
fn create_inside(root: &Path, inner: &Path, name: &str) -> Result<(), ArchiveError> {
    let mut path = root.to_owned();
    for part in inner.components() {
        path.push(part);
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !path.canonicalize()?.starts_with(root) {
                    return Err(ArchiveError::Escapes(name.to_owned()));
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Opens a zip file with the default limits.
pub fn open_file(path: &Path) -> Result<Archive<io::BufReader<File>>, ArchiveError> {
    Archive::open(
        io::BufReader::new(File::open(path)?),
        UnpackLimits::default(),
    )
}

pub fn gzip(contents: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(contents)?;
    encoder.finish()
}

/// Unpacks gzip data, failing if it holds more than `limit` bytes.
pub fn gunzip(source: impl Read, limit: u64) -> Result<Vec<u8>, ArchiveError> {
    let mut contents = Vec::new();
    let mut left = limit;
    copy_limited(
        &mut MultiGzDecoder::new(source),
        &mut contents,
        &mut left,
        limit,
    )?;
    Ok(contents)
}

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder that every system has, in its own place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Home,
    Desktop,
    Documents,
    Downloads,
    Music,
    /// Settings that follow the user between machines where the system supports it.
    Settings,
    /// Data that stays on this machine.
    LocalData,
    Cache,
    Temporary,
}

impl Location {
    /// The folder's path, or `None` when this system or user does not have it.
    pub fn path(self) -> Option<PathBuf> {
        match self {
            Self::Home => dirs::home_dir(),
            Self::Desktop => dirs::desktop_dir(),
            Self::Documents => dirs::document_dir(),
            Self::Downloads => dirs::download_dir(),
            Self::Music => dirs::audio_dir(),
            Self::Settings => dirs::config_dir(),
            Self::LocalData => dirs::data_local_dir(),
            Self::Cache => dirs::cache_dir(),
            Self::Temporary => Some(std::env::temp_dir()),
        }
    }

    /// The folder for one product, such as `Settings/Vendor/Product`. It is created if missing.
    pub fn for_product(self, vendor: &str, product: &str) -> io::Result<PathBuf> {
        let base = self.path().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "this system has no such folder")
        })?;
        let folder = base
            .join(safe_file_name(vendor))
            .join(safe_file_name(product));
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }
}

/// Changes a name so that it is a valid file name on every system.
pub fn safe_file_name(name: &str) -> String {
    const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    let replaced: String = name
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            other if other.is_control() => '_',
            other => other,
        })
        .collect();
    let trimmed = crate::text::truncated(replaced.trim(), 200).trim_end_matches(['.', ' ']);
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let is_port = stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.ends_with(|last: char| last.is_ascii_digit());
    if trimmed.is_empty() || is_port || RESERVED.contains(&stem.as_str()) {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

/// Writes a file so that readers see either the old contents or all of the new ones, even after
/// a crash.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = AtomicFile::create(path)?;
    file.write_all(contents)?;
    file.commit()
}

/// A file that replaces its target only when committed. Dropping it earlier leaves no trace.
#[derive(Debug)]
pub struct AtomicFile {
    file: Option<File>,
    temporary: PathBuf,
    target: PathBuf,
}

impl AtomicFile {
    pub fn create(target: &Path) -> io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let name = target.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "the path has no file name")
        })?;
        loop {
            let mut temporary_name = name.to_owned();
            let number = COUNTER.fetch_add(1, Ordering::Relaxed);
            temporary_name.push(format!(".{}-{number}.tmp", std::process::id()));
            let temporary = target.with_file_name(temporary_name);
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(file) => {
                    return Ok(Self {
                        file: Some(file),
                        temporary,
                        target: target.to_owned(),
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }

    pub fn commit(mut self) -> io::Result<()> {
        if let Some(file) = &self.file {
            file.sync_all()?;
        }
        let file = self.file.take();
        drop(file);
        let result = fs::rename(&self.temporary, &self.target);
        if result.is_err() {
            discard(&self.temporary);
        }
        result
    }

    fn open(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "the file is closed"))
    }
}

fn discard(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        tracing::warn!(path = %path.display(), %error, "could not remove a temporary file");
    }
}

impl Write for AtomicFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.open()?.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.open()?.flush()
    }
}

impl Drop for AtomicFile {
    fn drop(&mut self) {
        if self.file.take().is_some() {
            discard(&self.temporary);
        }
    }
}

/// Every file under `folder` whose extension is in `extensions`, in natural name order.
/// An empty list matches every file. Links to folders are not followed.
pub fn find_files(folder: &Path, extensions: &[&str]) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                folders.push(path);
            } else if extensions.is_empty()
                || path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        extensions
                            .iter()
                            .any(|wanted| wanted.eq_ignore_ascii_case(extension))
                    })
            {
                found.push(path);
            }
        }
    }
    found.sort_by(|a, b| crate::text::natural_order(&a.to_string_lossy(), &b.to_string_lossy()));
    Ok(found)
}

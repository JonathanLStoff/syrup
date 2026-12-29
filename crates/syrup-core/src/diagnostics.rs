use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use sha2::{Digest, Sha256};

static LIVE: Mutex<BTreeMap<&'static str, usize>> = Mutex::new(BTreeMap::new());

fn with_live<R>(use_counts: impl FnOnce(&mut BTreeMap<&'static str, usize>) -> R) -> R {
    use_counts(&mut LIVE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Put this in a struct to count how many of it exist. It must not be created or dropped on the
/// audio thread.
#[derive(Debug)]
pub struct LeakCheck(&'static str);

impl LeakCheck {
    pub fn new(name: &'static str) -> Self {
        with_live(|live| *live.entry(name).or_default() += 1);
        Self(name)
    }
}

impl Clone for LeakCheck {
    fn clone(&self) -> Self {
        Self::new(self.0)
    }
}

impl Drop for LeakCheck {
    fn drop(&mut self) {
        with_live(|live| {
            if let Some(count) = live.get_mut(self.0) {
                *count -= 1;
                if *count == 0 {
                    live.remove(self.0);
                }
            }
        });
    }
}

/// The counted objects that still exist. At shutdown, anything here has leaked.
pub fn live_objects() -> Vec<(&'static str, usize)> {
    with_live(|live| live.iter().map(|(name, count)| (*name, *count)).collect())
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
fn hardware_id() -> io::Result<String> {
    machine_uid::get().map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn hardware_id() -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "phones give a device id only to Java or Swift code",
    ))
}

#[cfg(target_family = "wasm")]
fn hardware_id() -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "browsers do not give web pages a device id",
    ))
}

/// An id for this machine that differs for every product and does not reveal the hardware id.
pub fn machine_id(product: &str) -> io::Result<String> {
    let raw = hardware_id()?;
    let mut hash = Sha256::new();
    hash.update((product.len() as u64).to_le_bytes());
    hash.update(product.as_bytes());
    hash.update(raw.trim().as_bytes());
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogFormat {
    #[default]
    Text,
    /// One JSON object on each line.
    Json,
}

const MAX_LOG_BYTES: u64 = 4 << 20;

/// Sends this binary's [`tracing`] messages to a file. A file over 4 MB is first renamed with
/// the extension `old`, replacing the previous one.
///
/// It fails if logging was already started. Never log from the audio thread.
pub fn log_to_file(path: &Path, level: tracing::Level, format: LogFormat) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
        fs::rename(path, path.with_extension("old"))?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_writer(Mutex::new(file));
    match format {
        LogFormat::Text => log.try_init(),
        LogFormat::Json => log.json().try_init(),
    }
    .map_err(|error| io::Error::other(error.to_string()))
}

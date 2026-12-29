use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use syrup_core::files::write_atomic;
use syrup_core::json::{self, Limits, Value, json};

/// A claim this old belongs to a program that stopped before it was done.
const OLD_CLAIM: u64 = 60 * 60 * 1000;

const UNFINISHED: &str = ".part";

/// The milliseconds since 1970.
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

fn random_name() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn read(path: &Path) -> Option<Value> {
    json::parse(&fs::read(path).ok()?, Limits::default()).ok()
}

/// Another window may have moved or deleted the file first.
fn unless_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// The decision of the user and the batches that wait, which all windows share.
///
/// A batch is a file with the ending `json`. While someone sends it, it ends in the time at which
/// that began. Batches are not forced onto the disk, which is slow: a power cut may lose one.
pub(crate) struct Store {
    consent: PathBuf,
    batches: PathBuf,
}

/// A batch that nobody else sends.
pub(crate) struct Claim {
    original: PathBuf,
    path: PathBuf,
}

impl Claim {
    pub(crate) fn read(&self) -> Option<Value> {
        read(&self.path)
    }

    pub(crate) fn delete(self) -> io::Result<()> {
        unless_missing(fs::remove_file(&self.path))
    }

    pub(crate) fn release(self) -> io::Result<()> {
        unless_missing(fs::rename(&self.path, &self.original))
    }
}

impl Store {
    pub(crate) fn open(folder: &Path) -> io::Result<Self> {
        let batches = folder.join("batches");
        fs::create_dir_all(&batches)?;
        Ok(Self {
            consent: folder.join("consent.json"),
            batches,
        })
    }

    pub(crate) fn consent(&self) -> Option<bool> {
        read(&self.consent)?["agrees"].as_bool()
    }

    /// The random number of this installation, if the user agrees.
    pub(crate) fn user(&self) -> Option<String> {
        let consent = read(&self.consent)?;
        let agrees = consent["agrees"].as_bool() == Some(true);
        consent["user"]
            .as_str()
            .filter(|_| agrees)
            .map(str::to_owned)
    }

    pub(crate) fn set_consent(&self, agrees: bool) -> io::Result<()> {
        let consent = match self.user() {
            Some(_) if agrees => return Ok(()),
            _ if agrees => json!({"agrees": true, "user": random_name()?}),
            _ => json!({"agrees": false}),
        };
        write_atomic(&self.consent, json::to_text(&consent).as_bytes())
    }

    pub(crate) fn add(&self, mut batch: Value) -> io::Result<()> {
        let id = random_name()?;
        let name = format!("{:015}-{id}", now());
        batch["id"] = id.into();
        let unfinished = self.batches.join(format!("{name}{UNFINISHED}"));
        fs::write(&unfinished, batch.to_string())?;
        let path = self.batches.join(format!("{name}.json"));
        unless_missing(fs::rename(unfinished, path))
    }

    fn names(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.batches)? {
            names.extend(entry?.file_name().into_string().ok());
        }
        names.sort_unstable();
        Ok(names)
    }

    /// The batches that wait, from old to new.
    pub(crate) fn batches(&self) -> io::Result<Vec<String>> {
        let mut waiting = Vec::new();
        for name in self.names()? {
            if let Some((batch, claimed)) = name.split_once(".json-") {
                let time: u64 = claimed.parse().unwrap_or(0);
                if now().abs_diff(time) > OLD_CLAIM {
                    let original = format!("{batch}.json");
                    let result = fs::rename(self.batches.join(&name), self.batches.join(&original));
                    unless_missing(result)?;
                    waiting.push(original);
                }
            } else if let Some(batch) = name.strip_suffix(UNFINISHED) {
                let time = batch.split('-').next().and_then(|time| time.parse().ok());
                if now().abs_diff(time.unwrap_or(0)) > OLD_CLAIM {
                    unless_missing(fs::remove_file(self.batches.join(&name)))?;
                }
            } else if name.ends_with(".json") {
                waiting.push(name);
            }
        }
        waiting.sort_unstable();
        Ok(waiting)
    }

    pub(crate) fn claim(&self, name: &str) -> Option<Claim> {
        let original = self.batches.join(name);
        let path = self.batches.join(format!("{name}-{}", now()));
        fs::rename(&original, &path).ok()?;
        Some(Claim { original, path })
    }

    pub(crate) fn limit(&self, most: usize) -> io::Result<()> {
        let batches = self.batches()?;
        let extra = batches.len().saturating_sub(most);
        for name in &batches[..extra] {
            unless_missing(fs::remove_file(self.batches.join(name)))?;
        }
        Ok(())
    }

    /// Deletes all batches, unless the user agrees. It looks at the batches first: if the user
    /// agrees in between, new ones are not in the list.
    pub(crate) fn clear(&self) -> io::Result<()> {
        let names = self.names()?;
        if self.user().is_some() {
            return Ok(());
        }
        for name in names {
            unless_missing(fs::remove_file(self.batches.join(name)))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use syrup_core::json::json;

    use super::Store;

    #[test]
    fn a_late_cleanup_keeps_events_with_consent() {
        let folder = std::env::temp_dir().join(format!("syrup-store-{}", std::process::id()));
        let store = Store::open(&folder).unwrap();
        store.set_consent(true).unwrap();
        store.add(json!({"events": []})).unwrap();
        store.clear().unwrap();
        assert_eq!(store.batches().unwrap().len(), 1);
        store.set_consent(false).unwrap();
        store.clear().unwrap();
        assert!(store.batches().unwrap().is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

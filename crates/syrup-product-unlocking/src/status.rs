use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use syrup_core::diagnostics::machine_id;
use syrup_core::files::write_atomic;
use syrup_cryptography::ed25519::PublicKey;
use syrup_cryptography::random;

use crate::{License, LicenseError, UnlockRequest};

#[derive(Debug, thiserror::Error)]
pub enum UnlockError {
    #[error(transparent)]
    License(#[from] LicenseError),
    #[error("the license ended")]
    Expired,
    #[error("the license cannot be stored: {0}")]
    Io(#[from] io::Error),
}

#[derive(Clone, Debug)]
pub struct Settings {
    /// The same name as in the licenses, such as `com.example.synth`.
    pub product: String,
    pub key: PublicKey,
    /// Where the license is stored. All plugin formats of a product should share it.
    pub folder: PathBuf,
    /// A name for this computer. `None` uses its hardware id, mixed with the product so that it
    /// reveals nothing. Phones have none, so they store a random one.
    pub machine: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Locked,
    Unlocked,
    /// There is a license, but its time is over.
    Expired,
}

/// Tells the audio thread whether the product is unlocked.
#[derive(Clone, Debug)]
pub struct Unlocked(Arc<AtomicBool>);

impl Unlocked {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether the product is unlocked on this computer.
#[derive(Debug)]
pub struct OnlineUnlockStatus {
    settings: Settings,
    machine: String,
    license: Option<License>,
    problem: Option<LicenseError>,
    unlocked: Arc<AtomicBool>,
}

/// The number that stands for a device without a hardware id.
fn stored_machine(settings: &Settings) -> io::Result<String> {
    let path = settings.folder.join("machine");
    match fs::read_to_string(&path) {
        Ok(machine) if !machine.is_empty() => return Ok(machine),
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut bytes = [0; 32];
    random(&mut bytes).map_err(io::Error::other)?;
    let machine: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    write_atomic(&path, machine.as_bytes())?;
    Ok(machine)
}

impl OnlineUnlockStatus {
    /// Reads the stored license. It needs no connection. A license that does not fit counts as
    /// none, and [`OnlineUnlockStatus::problem`] tells why.
    pub fn open(settings: Settings) -> io::Result<Self> {
        fs::create_dir_all(&settings.folder)?;
        let machine = match &settings.machine {
            Some(machine) => machine.clone(),
            None => machine_id(&settings.product).or_else(|_| stored_machine(&settings))?,
        };
        let mut status = Self {
            settings,
            machine,
            license: None,
            problem: None,
            unlocked: Arc::new(AtomicBool::new(false)),
        };
        status.reload()?;
        Ok(status)
    }

    fn path(&self) -> PathBuf {
        self.settings.folder.join("license")
    }

    fn read(&self, text: &str) -> Result<License, LicenseError> {
        let license = License::read(text, &self.settings.key)?;
        license.check(&self.settings.product, &self.machine)?;
        Ok(license)
    }

    /// Reads the license again, after another window or program may have changed it.
    pub fn reload(&mut self) -> io::Result<()> {
        let result = match fs::read(self.path()) {
            Ok(text) => {
                let text = String::from_utf8(text).map_err(|_| LicenseError::Unreadable);
                text.and_then(|text| self.read(&text)).map(Some)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => return Err(error),
        };
        self.problem = result.as_ref().err().copied();
        self.license = result.unwrap_or(None);
        self.status();
        Ok(())
    }

    /// The state right now. Call this now and then, so that [`Unlocked`] notices when a license
    /// ends.
    pub fn status(&self) -> Status {
        self.status_at(SystemTime::now())
    }

    fn status_at(&self, now: SystemTime) -> Status {
        let status = match &self.license {
            None => Status::Locked,
            Some(license) if license.is_expired_at(now) => Status::Expired,
            Some(_) => Status::Unlocked,
        };
        self.unlocked
            .store(status == Status::Unlocked, Ordering::Relaxed);
        status
    }

    pub fn license(&self) -> Option<&License> {
        self.license.as_ref()
    }

    /// Why the stored license does not count.
    pub fn problem(&self) -> Option<LicenseError> {
        self.problem
    }

    /// The name of this computer in licenses. Customers without a connection send it to the
    /// developer.
    pub fn machine(&self) -> &str {
        &self.machine
    }

    pub fn unlocked(&self) -> Unlocked {
        Unlocked(self.unlocked.clone())
    }

    /// What to send to a [`Server`](crate::Server).
    pub fn request(&self, account: &str, secret: &str) -> UnlockRequest {
        UnlockRequest {
            product: self.settings.product.clone(),
            machine: self.machine.clone(),
            account: account.to_owned(),
            secret: secret.to_owned(),
        }
    }

    /// Checks and stores the text of a license, from a server, a file or the clipboard. A license
    /// that does not fit leaves the old one in place.
    pub fn unlock(&mut self, text: &str) -> Result<(), UnlockError> {
        let license = self.read(text)?;
        if license.is_expired_at(SystemTime::now()) {
            return Err(UnlockError::Expired);
        }
        write_atomic(&self.path(), text.trim().as_bytes())?;
        self.license = Some(license);
        self.problem = None;
        self.status();
        Ok(())
    }

    /// Deletes the license from this computer.
    pub fn lock(&mut self) -> io::Result<()> {
        match fs::remove_file(self.path()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        self.license = None;
        self.problem = None;
        self.status();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use syrup_cryptography::ed25519::PrivateKey;

    use super::{OnlineUnlockStatus, Settings, Status};
    use crate::License;

    #[test]
    fn a_license_ends_on_time() {
        let folder = std::env::temp_dir().join(format!("syrup-ends-{}", std::process::id()));
        let key = PrivateKey::generate().unwrap();
        let mut unlock = OnlineUnlockStatus::open(Settings {
            product: "p".to_owned(),
            key: key.public_key(),
            folder: folder.clone(),
            machine: Some("m".to_owned()),
        })
        .unwrap();
        let end = SystemTime::now() + Duration::from_secs(1000);
        let handle = unlock.unlocked();
        unlock
            .unlock(&License::new("p", "o").until(end).sign(&key))
            .unwrap();
        assert!(handle.get());
        assert_eq!(unlock.status_at(end), Status::Expired);
        assert!(!handle.get());
        let before = end - Duration::from_secs(2);
        assert_eq!(unlock.status_at(before), Status::Unlocked);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

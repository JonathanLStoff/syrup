//! Collects usage statistics, but only once the user agrees.
//!
//! ```no_run
//! use syrup_analytics::{Analytics, HttpDestination, Settings};
//! use syrup_core::{files::Location, json::json};
//!
//! let folder = Location::LocalData.for_product("My Company", "My Synth")?.join("statistics");
//! let destination = HttpDestination::new("https://example.com/statistics");
//! let analytics = Analytics::new(Settings::new("My Synth", "1.0.0", folder), destination)?;
//! if analytics.consent().is_none() {
//!     // Ask the user, and keep the answer.
//!     analytics.set_consent(true)?;
//! }
//! analytics.record("preset opened", json!({"factory": true}));
//! # Ok::<(), std::io::Error>(())
//! ```
#![forbid(unsafe_code)]

mod destination;
mod store;

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use syrup_core::http::CancelToken;
use syrup_core::json::{Value, json};
use syrup_core::threads::{self, Priority};

pub use destination::{Destination, HttpDestination, SendError};

use store::{Store, now};

const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub app: String,
    pub version: String,
    /// A folder of its own. Several windows and programs can share it.
    pub folder: PathBuf,
    /// How many events make a batch. A smaller one leaves after [`Settings::interval`].
    pub batch: usize,
    pub interval: Duration,
    /// How many batches wait on the disk while there is no connection. The oldest go first.
    pub most_batches: usize,
}

impl Settings {
    pub fn new(app: &str, version: &str, folder: impl Into<PathBuf>) -> Self {
        Self {
            app: app.to_owned(),
            version: version.to_owned(),
            folder: folder.into(),
            batch: 50,
            interval: Duration::from_secs(60),
            most_batches: 200,
        }
    }
}

struct Shared {
    settings: Settings,
    store: Store,
    events: Mutex<Vec<Value>>,
    cancel: CancelToken,
}

enum Command {
    Send,
    Stop,
}

/// Records events and sends them from a thread of its own.
///
/// Until the user agrees, it records, stores and sends nothing. Each batch has a random number for
/// the installation, the name and version of the app, and the operating system. Leave names, file
/// names and other personal details out of the events.
pub struct Analytics {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Analytics {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Analytics")
            .field("settings", &self.shared.settings)
            .finish_non_exhaustive()
    }
}

impl Shared {
    fn events(&self) -> MutexGuard<'_, Vec<Value>> {
        self.events.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves the events to the disk. Without consent, it deletes everything.
    fn save(&self) -> io::Result<()> {
        let events = std::mem::take(&mut *self.events());
        let Some(user) = self.store.user() else {
            return self.store.clear();
        };
        for events in events.chunks(self.settings.batch.max(1)) {
            let batch = json!({
                "user": user,
                "app": self.settings.app,
                "version": self.settings.version,
                "system": std::env::consts::OS,
                "events": events,
            });
            self.store.add(batch)?;
        }
        self.store.limit(self.settings.most_batches)
    }

    /// Sends what is on the disk. `false` means to try again later.
    fn send(&self, destination: &mut dyn Destination) -> io::Result<bool> {
        for name in self.store.batches()? {
            let user = self.store.user();
            if self.cancel.is_cancelled() || user.is_none() {
                return Ok(true);
            }
            let Some(claim) = self.store.claim(&name) else {
                continue;
            };
            let result = match claim.read() {
                Some(batch) if batch["user"].as_str() != user.as_deref() => {
                    Err(SendError::Refused("the user withdrew consent".to_owned()))
                }
                Some(batch) => destination.send(&batch, &self.cancel),
                None => Err(SendError::Refused("the stored batch is damaged".to_owned())),
            };
            match result {
                Ok(()) => claim.delete()?,
                Err(SendError::Refused(reason)) => {
                    syrup_core::tracing::warn!("statistics were refused: {reason}");
                    claim.delete()?;
                }
                Err(SendError::Later(reason)) => {
                    syrup_core::tracing::debug!("statistics have to wait: {reason}");
                    claim.release()?;
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn run(&self, commands: &Receiver<Command>, destination: &mut dyn Destination) {
        let mut wait = self.settings.interval;
        let mut has_connection = true;
        loop {
            let command = commands.recv_timeout(wait);
            if let Err(error) = self.save() {
                syrup_core::tracing::warn!("statistics cannot be stored: {error}");
            }
            match command {
                Ok(Command::Send) if !has_connection => continue,
                Ok(Command::Send) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }
            has_connection = self.send(destination).unwrap_or(false);
            wait = if has_connection {
                self.settings.interval
            } else {
                (wait * 2).min(LONGEST_WAIT.max(self.settings.interval))
            };
        }
    }
}

impl Analytics {
    pub fn new(settings: Settings, destination: impl Destination + 'static) -> io::Result<Self> {
        let store = Store::open(&settings.folder)?;
        let shared = Arc::new(Shared {
            settings,
            store,
            events: Mutex::new(Vec::new()),
            cancel: CancelToken::new(),
        });
        let (commands, receiver) = channel();
        let of_thread = shared.clone();
        let mut destination = destination;
        let thread = threads::spawn("syrup-analytics", Priority::Normal, move || {
            of_thread.run(&receiver, &mut destination);
        })?;
        Ok(Self {
            shared,
            commands,
            thread: Some(thread),
        })
    }

    /// What the user decided, or `None` if nobody asked yet.
    pub fn consent(&self) -> Option<bool> {
        self.shared.store.consent()
    }

    /// Keeps the decision of the user, for all windows of the app. Without consent, this deletes
    /// the events that wait and the number of the installation.
    pub fn set_consent(&self, agrees: bool) -> io::Result<()> {
        self.shared.store.set_consent(agrees)?;
        if !agrees {
            self.shared.events().clear();
            self.shared.store.clear()?;
        }
        Ok(())
    }

    /// Records an event with a JSON object of values. Never call this on the audio thread.
    pub fn record(&self, name: &str, values: Value) {
        if self.consent() != Some(true) {
            return;
        }
        let mut events = self.shared.events();
        events.push(json!({"name": name, "time": now(), "values": values}));
        if events.len() == self.shared.settings.batch.max(1) {
            self.commands.send(Command::Send).ok();
        }
    }

    /// Sends everything soon instead of at the next interval.
    pub fn flush(&self) {
        self.commands.send(Command::Send).ok();
    }
}

impl Drop for Analytics {
    /// Stores the events that are not sent yet. They leave the next time.
    fn drop(&mut self) {
        self.shared.cancel.cancel();
        self.commands.send(Command::Stop).ok();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

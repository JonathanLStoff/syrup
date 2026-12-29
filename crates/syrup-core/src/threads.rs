use std::io;
use std::thread::{self, JoinHandle};

#[cfg(not(target_family = "wasm"))]
use thread_priority::{ThreadPriority, ThreadPriorityValue};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    /// For scanning, analysis and other work nobody is waiting for.
    Background,
    #[default]
    Normal,
    /// For work with a deadline, such as reading audio files ahead of playback.
    High,
    /// The most the system allows. Many systems need permission for this.
    Realtime,
}

/// Starts a named thread. If the system refuses the priority, the thread still runs and the
/// refusal is logged.
pub fn spawn<T: Send + 'static>(
    name: &str,
    priority: Priority,
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<JoinHandle<T>> {
    thread::Builder::new().name(name.to_owned()).spawn(move || {
        if let Err(error) = set_current_priority(priority) {
            tracing::warn!(?priority, %error, "the system refused a thread priority");
        }
        work()
    })
}

/// Changes the priority of the thread that calls this.
#[cfg(not(target_family = "wasm"))]
pub fn set_current_priority(priority: Priority) -> io::Result<()> {
    let level = |value: u8| ThreadPriorityValue::try_from(value).map(ThreadPriority::Crossplatform);
    let priority = match priority {
        Priority::Normal => return Ok(()),
        Priority::Background => Ok(ThreadPriority::Min),
        Priority::High => level(75),
        Priority::Realtime => Ok(ThreadPriority::Max),
    };
    priority
        .map_err(|error| io::Error::other(error.to_string()))?
        .set_for_current()
        .map_err(|error| io::Error::other(format!("{error:?}")))
}

/// Changes the priority of the thread that calls this. Browsers only have the normal one.
#[cfg(target_family = "wasm")]
pub fn set_current_priority(priority: Priority) -> io::Result<()> {
    match priority {
        Priority::Normal => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "browsers do not let web pages change a thread's priority",
        )),
    }
}

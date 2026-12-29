use std::time::Duration;

use syrup_core::http::{CancelToken, Request};
use syrup_core::json::Value;

const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// There is no connection, or the server is busy.
    #[error("try again later: {0}")]
    Later(String),
    /// The batch will never be accepted, so it is deleted.
    #[error("refused: {0}")]
    Refused(String),
}

/// Where batches go. Each one is a JSON object with `id`, `user`, `app`, `version`, `system` and
/// `events`, and each event has `name`, `time` in milliseconds since 1970, and `values`.
///
/// A batch can arrive twice when the app stops at the wrong moment. Its `id` stays the same.
pub trait Destination: Send {
    /// Runs on a background thread. Give up soon when `cancel` asks for it, because the app or the
    /// plugin is closing.
    fn send(&mut self, batch: &Value, cancel: &CancelToken) -> Result<(), SendError>;
}

/// Posts each batch as JSON.
#[derive(Clone, Debug)]
pub struct HttpDestination {
    url: String,
    headers: Vec<(String, String)>,
}

impl HttpDestination {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            headers: Vec::new(),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

impl Destination for HttpDestination {
    fn send(&mut self, batch: &Value, cancel: &CancelToken) -> Result<(), SendError> {
        let mut request = Request::post(&self.url, batch.to_string().into_bytes())
            .header("Content-Type", "application/json")
            .connect_timeout(PATIENCE)
            .read_timeout(PATIENCE)
            .limit(1 << 20)
            .cancel_with(cancel);
        for (name, value) in &self.headers {
            request = request.header(name, value);
        }
        let answer = request
            .send()
            .map_err(|error| SendError::Later(error.to_string()))?;
        let reason = || format!("status {}", answer.status);
        match answer.status {
            200..=299 => Ok(()),
            408 | 425 | 429 | 500.. => Err(SendError::Later(reason())),
            _ => Err(SendError::Refused(reason())),
        }
    }
}

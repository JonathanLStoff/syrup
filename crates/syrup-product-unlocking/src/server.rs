use std::time::Duration;

use syrup_core::http::{CancelToken, HttpError, Request};
use syrup_core::json::{self, Limits, json};

const LIMITS: Limits = Limits {
    bytes: 1 << 20,
    depth: 8,
};

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("the address of the server must start with https://")]
    Insecure,
    #[error("the server cannot be reached: {0}")]
    Connection(#[from] HttpError),
    /// The server's own words, such as that the password is wrong.
    #[error("{0}")]
    Refused(String),
    #[error("the server gave no license, but the status {0}")]
    Answer(u16),
}

/// What a product sends to get a license. Make it with
/// [`OnlineUnlockStatus::request`](crate::OnlineUnlockStatus::request).
#[derive(Clone, PartialEq, Eq)]
pub struct UnlockRequest {
    pub product: String,
    pub machine: String,
    /// The email address or the order number of the customer.
    pub account: String,
    /// The password or the serial number. It is never stored.
    pub secret: String,
}

impl std::fmt::Debug for UnlockRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UnlockRequest")
            .field("product", &self.product)
            .field("machine", &self.machine)
            .finish_non_exhaustive()
    }
}

/// A web server that gives licenses to customers.
///
/// It gets a JSON object with `product`, `machine`, `account` and `secret` as a POST request. It
/// answers with a JSON object that has either `license`, the text of
/// [`License::sign`](crate::License::sign), or `error`, a sentence for the customer.
#[derive(Clone, Debug)]
pub struct Server {
    url: String,
    cancel: CancelToken,
}

/// Only this computer can listen to a connection with itself.
fn is_safe(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    let host = |rest: &str| {
        let end = rest.find(['/', '?', '#', ':']).unwrap_or(rest.len());
        matches!(&rest[..end], "localhost" | "127.0.0.1") && !rest.contains('@')
    };
    url.starts_with("https://") || url.strip_prefix("http://").is_some_and(host)
}

impl Server {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            cancel: CancelToken::new(),
        }
    }

    pub fn cancel_with(mut self, token: &CancelToken) -> Self {
        self.cancel = token.clone();
        self
    }

    /// Asks for a license and returns its text. It blocks, so use a background thread, and give the
    /// text to [`OnlineUnlockStatus::unlock`](crate::OnlineUnlockStatus::unlock).
    pub fn ask(&self, request: &UnlockRequest) -> Result<String, ServerError> {
        if !is_safe(&self.url) {
            return Err(ServerError::Insecure);
        }
        let content = json::to_text(&json!({
            "product": request.product,
            "machine": request.machine,
            "account": request.account,
            "secret": request.secret,
        }));
        let answer = Request::post(&self.url, content.into_bytes())
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .read_timeout(Duration::from_secs(15))
            .limit(LIMITS.bytes as u64)
            .cancel_with(&self.cancel)
            .send()?;
        let content = json::parse(&answer.body, LIMITS).unwrap_or_default();
        if let Some(error) = content["error"].as_str() {
            return Err(ServerError::Refused(error.to_owned()));
        }
        match content["license"].as_str() {
            Some(license) if answer.is_success() => Ok(license.to_owned()),
            _ => Err(ServerError::Answer(answer.status)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_safe;

    #[test]
    fn secrets_only_travel_encrypted() {
        for url in [
            "https://example.com",
            "HTTPS://example.com",
            "http://localhost:80/a",
            "http://127.0.0.1",
        ] {
            assert!(is_safe(url), "{url}");
        }
        for url in [
            "http://example.com",
            "example.com",
            "http://localhost.example.com",
            "http://localhost:1@example.com",
        ] {
            assert!(!is_safe(url), "{url}");
        }
    }
}

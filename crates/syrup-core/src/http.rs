use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ureq::http;

use crate::files::AtomicFile;

#[cfg(all(feature = "libcurl", any(target_os = "linux", target_os = "macos")))]
mod libcurl;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("the request was cancelled")]
    Cancelled,
    #[error("the response is larger than the allowed {0} bytes")]
    TooLarge(u64),
    #[error("the server answered with status {0}")]
    Status(u16),
    #[error("the request is not valid: {0}")]
    Invalid(#[from] http::Error),
    #[error(transparent)]
    Transport(#[from] ureq::Error),
    #[cfg(all(feature = "libcurl", any(target_os = "linux", target_os = "macos")))]
    #[error(transparent)]
    Libcurl(#[from] curl::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Stops a request from another thread.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    /// The full size, when the server says.
    pub total: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The first header with this name, in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

type OnProgress = Box<dyn FnMut(Progress) + Send>;
type Transport = fn(&mut Request, &mut dyn Sink) -> Result<(), HttpError>;

#[cfg(all(feature = "libcurl", any(target_os = "linux", target_os = "macos")))]
const TRANSPORT: Transport = libcurl::perform;
#[cfg(not(all(feature = "libcurl", any(target_os = "linux", target_os = "macos"))))]
const TRANSPORT: Transport = Request::perform;

/// Takes an answer: first its start, then its body.
trait Sink: Write {
    fn start(&mut self, status: u16, headers: Vec<(String, String)>) -> Result<(), HttpError>;
}

struct Memory(Response);

impl Write for Memory {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.body.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Sink for Memory {
    fn start(&mut self, status: u16, headers: Vec<(String, String)>) -> Result<(), HttpError> {
        self.0.status = status;
        self.0.headers = headers;
        Ok(())
    }
}

struct Disk<'a> {
    path: &'a Path,
    file: Option<AtomicFile>,
}

impl Write for Disk<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match &mut self.file {
            Some(file) => file.write(bytes),
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

impl Sink for Disk<'_> {
    fn start(&mut self, status: u16, _headers: Vec<(String, String)>) -> Result<(), HttpError> {
        if !(200..300).contains(&status) {
            return Err(HttpError::Status(status));
        }
        self.file = Some(AtomicFile::create(self.path)?);
        Ok(())
    }
}

/// An HTTP request. It blocks the calling thread, so use a background one.
pub struct Request {
    method: http::Method,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    connect_timeout: Duration,
    read_timeout: Duration,
    limit: u64,
    cancel: CancelToken,
    progress: Option<OnProgress>,
}

impl std::fmt::Debug for Request {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl Request {
    fn new(method: http::Method, url: &str, body: Vec<u8>) -> Self {
        Self {
            method,
            url: url.to_owned(),
            headers: Vec::new(),
            body,
            connect_timeout: Duration::from_secs(15),
            read_timeout: Duration::from_secs(30),
            limit: 64 << 20,
            cancel: CancelToken::new(),
            progress: None,
        }
    }

    pub fn get(url: &str) -> Self {
        Self::new(http::Method::GET, url, Vec::new())
    }

    pub fn post(url: &str, body: Vec<u8>) -> Self {
        Self::new(http::Method::POST, url, body)
    }

    pub fn put(url: &str, body: Vec<u8>) -> Self {
        Self::new(http::Method::PUT, url, body)
    }

    pub fn delete(url: &str) -> Self {
        Self::new(http::Method::DELETE, url, Vec::new())
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// How long the server may stay silent. It is also the longest a cancel can take.
    pub fn read_timeout(mut self, timeout: Duration) -> Self {
        self.read_timeout = timeout;
        self
    }

    /// The most bytes to accept. The default is 64 MB.
    pub fn limit(mut self, bytes: u64) -> Self {
        self.limit = bytes;
        self
    }

    pub fn cancel_with(mut self, token: &CancelToken) -> Self {
        self.cancel = token.clone();
        self
    }

    pub fn on_progress(mut self, report: impl FnMut(Progress) + Send + 'static) -> Self {
        self.progress = Some(Box::new(report));
        self
    }

    fn check_cancelled(&self) -> Result<(), HttpError> {
        if self.cancel.is_cancelled() {
            Err(HttpError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn build<B>(&self, body: B) -> Result<http::Request<B>, HttpError> {
        let mut request = http::Request::builder()
            .method(self.method.clone())
            .uri(&self.url);
        for (name, value) in &self.headers {
            request = request.header(name, value);
        }
        Ok(request.body(body)?)
    }

    fn has_body(&self) -> bool {
        matches!(self.method, http::Method::POST | http::Method::PUT)
    }

    fn connect(&mut self) -> Result<http::Response<ureq::Body>, HttpError> {
        self.check_cancelled()?;
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(self.connect_timeout))
            .timeout_recv_response(Some(self.read_timeout))
            .timeout_per_read(Some(self.read_timeout))
            .build()
            .new_agent();
        let response = if self.has_body() {
            let body = std::mem::take(&mut self.body);
            agent.run(self.build(body)?)?
        } else {
            agent.run(self.build(())?)?
        };
        self.check_cancelled()?;
        Ok(response)
    }

    fn receive(&mut self, body: ureq::Body, target: &mut dyn Sink) -> Result<(), HttpError> {
        let total = body.content_length();
        if total.is_some_and(|total| total > self.limit) {
            return Err(HttpError::TooLarge(self.limit));
        }
        let mut reader = body.into_with_config().limit(u64::MAX).reader();
        let mut chunk = vec![0; 64 << 10];
        let mut received = 0;
        loop {
            self.check_cancelled()?;
            let count = match reader.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(count) => count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.check_cancelled()?;
                    return Err(error.into());
                }
            };
            received += count as u64;
            if received > self.limit {
                return Err(HttpError::TooLarge(self.limit));
            }
            target.write_all(&chunk[..count])?;
            if let Some(report) = &mut self.progress {
                report(Progress { received, total });
            }
        }
    }

    #[cfg_attr(
        all(feature = "libcurl", any(target_os = "linux", target_os = "macos")),
        allow(dead_code)
    )]
    fn perform(&mut self, sink: &mut dyn Sink) -> Result<(), HttpError> {
        let response = self.connect()?;
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                (name.as_str().to_owned(), value)
            })
            .collect();
        sink.start(response.status().as_u16(), headers)?;
        self.receive(response.into_body(), sink)
    }

    /// Sends the request and keeps the answer in memory. Any status counts as an answer.
    pub fn send(self) -> Result<Response, HttpError> {
        self.send_over(TRANSPORT)
    }

    fn send_over(mut self, transport: Transport) -> Result<Response, HttpError> {
        let mut memory = Memory(Response {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
        });
        transport(&mut self, &mut memory)?;
        Ok(memory.0)
    }

    /// Saves the answer to a file, which appears only once it is complete.
    pub fn download(self, path: &Path) -> Result<(), HttpError> {
        self.download_over(TRANSPORT, path)
    }

    fn download_over(mut self, transport: Transport, path: &Path) -> Result<(), HttpError> {
        let mut disk = Disk { path, file: None };
        transport(&mut self, &mut disk)?;
        if let Some(file) = disk.file {
            file.commit()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

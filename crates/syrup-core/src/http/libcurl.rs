use std::cell::RefCell;
use std::time::Duration;

use curl::easy::{Easy, List};

use super::{HttpError, Progress, Request, Sink};

const MOST_REDIRECTS: u32 = 10;
const USER_AGENT: &str = concat!("syrup/", env!("CARGO_PKG_VERSION"));

struct Transfer<'a> {
    request: &'a mut Request,
    sink: &'a mut dyn Sink,
    status: u16,
    headers: Vec<(String, String)>,
    total: Option<u64>,
    received: u64,
    is_started: bool,
    error: Option<HttpError>,
}

impl Transfer<'_> {
    /// Each redirect has its own header lines, and only the last ones count.
    fn header(&mut self, line: &[u8]) {
        let line = String::from_utf8_lossy(line);
        if line.starts_with("HTTP/") {
            let status = line.split_whitespace().nth(1);
            self.status = status.and_then(|text| text.parse().ok()).unwrap_or(0);
            self.headers.clear();
        } else if let Some((name, value)) = line.split_once(':') {
            let name = name.to_ascii_lowercase();
            self.headers.push((name, value.trim().to_owned()));
        }
    }

    fn start(&mut self) -> Result<(), HttpError> {
        if self.is_started {
            return Ok(());
        }
        self.is_started = true;
        let mut headers = std::mem::take(&mut self.headers);
        let is_packed = headers
            .iter()
            .any(|(name, value)| name == "content-encoding" && value.eq_ignore_ascii_case("gzip"));
        if is_packed {
            headers.retain(|(name, _)| name != "content-encoding" && name != "content-length");
        }
        let length = headers.iter().find(|(name, _)| name == "content-length");
        self.total = length.and_then(|(_, value)| value.parse().ok());
        self.sink.start(self.status, headers)?;
        self.check(self.total.unwrap_or(0))
    }

    fn check(&self, size: u64) -> Result<(), HttpError> {
        if size > self.request.limit {
            return Err(HttpError::TooLarge(self.request.limit));
        }
        Ok(())
    }

    fn body(&mut self, bytes: &[u8]) -> Result<(), HttpError> {
        self.request.check_cancelled()?;
        self.start()?;
        self.received += bytes.len() as u64;
        self.check(self.received)?;
        self.sink.write_all(bytes)?;
        if let Some(report) = &mut self.request.progress {
            report(Progress {
                received: self.received,
                total: self.total,
            });
        }
        Ok(())
    }
}

fn prepare(request: &mut Request) -> Result<Easy, HttpError> {
    let checked = request.build(())?;
    if !matches!(checked.uri().scheme_str(), Some("http" | "https")) {
        return Err(ureq::Error::BadUri(request.url.clone()).into());
    }
    let mut easy = Easy::new();
    easy.url(&request.url)?;
    easy.follow_location(true)?;
    easy.max_redirections(MOST_REDIRECTS)?;
    easy.connect_timeout(request.connect_timeout)?;
    easy.low_speed_limit(1)?;
    let seconds = request.read_timeout.as_secs_f64().ceil().max(1.0);
    easy.low_speed_time(Duration::from_secs(seconds as u64))?;
    easy.accept_encoding("gzip")?;
    easy.useragent(USER_AGENT)?;
    easy.progress(true)?;
    let mut headers = List::new();
    if request.has_body() {
        easy.post(true)?;
        easy.post_fields_copy(&std::mem::take(&mut request.body))?;
        headers.append("Expect:")?;
        if !checked.headers().contains_key("content-type") {
            headers.append("Content-Type:")?;
        }
    }
    if !matches!(checked.method().as_str(), "GET" | "POST") {
        easy.custom_request(checked.method().as_str())?;
    }
    for (name, value) in &request.headers {
        let line = if value.is_empty() {
            format!("{name};")
        } else {
            format!("{name}: {value}")
        };
        headers.append(&line)?;
    }
    easy.http_headers(headers)?;
    Ok(easy)
}

pub(super) fn perform(request: &mut Request, sink: &mut dyn Sink) -> Result<(), HttpError> {
    request.check_cancelled()?;
    let mut easy = prepare(request)?;
    let cancel = request.cancel.clone();
    let transfer = RefCell::new(Transfer {
        request,
        sink,
        status: 0,
        headers: Vec::new(),
        total: None,
        received: 0,
        is_started: false,
        error: None,
    });
    let result = {
        let mut handle = easy.transfer();
        handle.header_function(|line| {
            transfer.borrow_mut().header(line);
            true
        })?;
        handle.write_function(|bytes| {
            let mut transfer = transfer.borrow_mut();
            Ok(match transfer.body(bytes) {
                Ok(()) => bytes.len(),
                Err(error) => {
                    transfer.error = Some(error);
                    0
                }
            })
        })?;
        handle.progress_function(|_, _, _, _| !cancel.is_cancelled())?;
        handle.perform()
    };
    let mut transfer = transfer.into_inner();
    if let Some(error) = transfer.error.take() {
        return Err(error);
    }
    transfer.request.check_cancelled()?;
    result?;
    transfer.start()
}

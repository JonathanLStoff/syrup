use std::borrow::Cow;
use std::rc::Rc;

use syrup_events::contain;
use wry::http::header::{self, HeaderValue};
use wry::http::{Request, Response};

use crate::assets::{POLICY, Pages, answer};
use crate::bridge::Bridge;
use crate::telemetry::{self, Telemetry};

/// The page of a [`WebEditor`](crate::WebEditor), for a WebView that another library made, such as
/// Tauri. Use it on the interface thread.
pub struct WebPage {
    pub(crate) bridge: Rc<Bridge>,
    pub(crate) scripts: Vec<String>,
    pub(crate) files: PageFiles,
    pub(crate) origin: String,
}

impl std::fmt::Debug for WebPage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WebPage")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl WebPage {
    /// Where the page is. The WebView has to stay there.
    pub fn url(&self) -> String {
        format!("{}/", self.origin)
    }

    /// The scripts that run before the page's own, in order.
    pub fn scripts(&self) -> &[String] {
        &self.scripts
    }

    /// What the WebView loads through the `syrup` protocol.
    pub fn files(&self) -> PageFiles {
        self.files.clone()
    }

    /// Handles a message that the page sent.
    pub fn message(&self, text: &str) {
        self.bridge.message(text);
    }

    /// The scripts that bring the page up to date. Run them about 60 times a second.
    pub fn update(&self) -> Vec<String> {
        self.bridge.update()
    }

    /// Ends what the page holds, such as notes. Call this when the page closes.
    pub fn release(&self) {
        self.bridge.release();
    }
}

/// Answers what a page loads through the `syrup` protocol. Any thread may use it.
#[derive(Clone)]
pub struct PageFiles {
    pub(crate) pages: Pages,
    pub(crate) telemetry: Telemetry,
    pub(crate) server: Option<HeaderValue>,
    pub(crate) connections: String,
}

impl std::fmt::Debug for PageFiles {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("PageFiles").finish_non_exhaustive()
    }
}

impl PageFiles {
    pub fn respond(&self, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        if request.uri().path() != telemetry::PATH {
            let mut response = self.pages.respond(request);
            let policy = format!(
                "{POLICY}; connect-src 'self' syrup: data: blob: {}",
                self.connections
            );
            if let Ok(policy) = HeaderValue::from_str(&policy) {
                let headers = response.headers_mut();
                headers.insert(header::CONTENT_SECURITY_POLICY, policy);
            }
            return response;
        }
        let mut bytes = Vec::new();
        contain(|| bytes = self.telemetry.respond(request.uri()));
        let mut response = answer("application/octet-stream", bytes.into());
        if let Some(server) = &self.server {
            let name = header::ACCESS_CONTROL_ALLOW_ORIGIN;
            response.headers_mut().insert(name, server.clone());
        }
        response
    }
}

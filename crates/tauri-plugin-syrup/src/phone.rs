//! The one window of a phone. An outer page has a bar with the settings button, and shows the
//! plugin and the settings in frames below it.

use std::borrow::Cow;

use syrup_core::json::{Value, json, to_text};
use syrup_gui_extra::http::header::{self, HeaderValue};
use syrup_gui_extra::http::{Request, Response, Uri};
use syrup_gui_extra::{ORIGIN, PageFiles, WebPage};

use crate::CONNECTIONS;
use crate::shell::{MAIN, SETTINGS};

const PATH: &str = "/syrup-phone/";
const SETTINGS_PATH: &str = "/syrup-settings";
/// The JavaScript function that sends a text of a frame to the outer page.
pub(crate) const POST: &str = "(text) => window.parent.postMessage({ syrup: text }, '*')";

/// What the window of a phone loads.
#[derive(Clone)]
pub(crate) struct PhoneFiles {
    page: String,
    policy: HeaderValue,
    main: PageFiles,
    settings: PageFiles,
}

pub(crate) fn url() -> String {
    format!("{ORIGIN}{PATH}")
}

fn script_text(value: &Value) -> String {
    to_text(value).replace('<', "\\u003c")
}

/// The scripts that run before those of a frame's own page.
pub(crate) fn scripts(label: &str, page: &WebPage) -> String {
    let mut all = format!(
        "if (window.name === 'syrup:{label}') {{\n{}\n",
        include_str!("phone.js")
    );
    for script in page.scripts() {
        all.push_str("{\n");
        all.push_str(script);
        all.push_str("\n}\n");
    }
    all.push('}');
    all
}

/// The script for the outer page that runs `script` in a frame.
pub(crate) fn run(label: &str, script: &str) -> String {
    let arguments = [label, script].map(|text| script_text(&json!(text)));
    format!("window.syrupPhone?.run({})", arguments.join(","))
}

/// The script for the outer page that shows the settings.
pub(crate) const OPEN_SETTINGS: &str = "window.syrupPhone?.open()";

impl PhoneFiles {
    pub(crate) fn new(title: &str, main: &WebPage, settings: &WebPage, is_asked: bool) -> Self {
        let start = json!({
            "title": title,
            "main": MAIN,
            "settings": SETTINGS,
            "url": main.url(),
            "settingsUrl": format!("{ORIGIN}{SETTINGS_PATH}/"),
            "isAsked": is_asked,
        });
        let policy = format!(
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
             frame-src {ORIGIN} {}; connect-src {CONNECTIONS}; base-uri 'none'; \
             form-action 'none'",
            main.url()
        );
        Self {
            page: include_str!("phone.html").replace("__SYRUP_PHONE__", &script_text(&start)),
            policy: HeaderValue::from_str(&policy)
                .unwrap_or(HeaderValue::from_static("default-src 'none'")),
            main: main.files(),
            settings: settings.files(),
        }
    }

    pub(crate) fn respond(&self, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        let uri = request.uri();
        if uri.path() == PATH {
            let mut response = Response::new(self.page.clone().into_bytes().into());
            let headers = response.headers_mut();
            let kind = HeaderValue::from_static("text/html; charset=utf-8");
            headers.insert(header::CONTENT_TYPE, kind);
            headers.insert(header::CONTENT_SECURITY_POLICY, self.policy.clone());
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return response;
        }
        let rest = uri.path().strip_prefix(SETTINGS_PATH);
        let Some(rest) = rest.filter(|rest| rest.starts_with('/')) else {
            return self.main.respond(request);
        };
        let mut inner = request.clone();
        if let Ok(uri) = rest.parse::<Uri>() {
            *inner.uri_mut() = uri;
        }
        self.settings.respond(&inner)
    }
}

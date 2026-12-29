use std::borrow::Cow;

use syrup_core::archive::gunzip;
use wry::http::{Request, Response, StatusCode, header};

const CONTROLS: &str = include_str!("../assets/syrup-ui.js");
const GENERIC: &str = include_str!("../assets/generic.html");
const STOPPED: &str = include_str!("../assets/stopped.html");

/// Pages may load only what the plugin itself contains, so no outside script can control it.
pub(crate) const POLICY: &str = "default-src 'self' syrup: data: blob:; \
    script-src 'self' syrup: 'unsafe-inline' 'wasm-unsafe-eval'; \
    style-src 'self' syrup: 'unsafe-inline'; frame-src 'none'; object-src 'none'; \
    base-uri 'none'; form-action 'none'";

/// The most that one compressed file may hold.
const MOST_UNPACKED: u64 = 1 << 28;

/// Files for `syrup://`, each with its path from the root, such as `assets/app.js`.
/// `gz:` before the path says that the contents are compressed with gzip.
pub(crate) type Files = &'static [(&'static str, &'static [u8])];

#[derive(Clone, Copy)]
pub(crate) enum Pages {
    Generic,
    /// Says that the page crashed too often.
    Stopped,
    Files(Files),
}

fn mime(path: &str) -> &'static str {
    let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decoded(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(if byte == b'%' {
            let digits = [rest.next()?, rest.next()?];
            u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
        } else {
            byte
        });
    }
    String::from_utf8(bytes).ok()
}

impl Pages {
    fn find(self, path: &str) -> Option<Cow<'static, [u8]>> {
        if path == "syrup-ui.js" {
            return Some(CONTROLS.as_bytes().into());
        }
        let files = match self {
            Self::Stopped => return (path == "index.html").then_some(STOPPED.as_bytes().into()),
            Self::Generic => return (path == "index.html").then_some(GENERIC.as_bytes().into()),
            Self::Files(files) => files,
        };
        files.iter().find_map(|(name, bytes)| {
            if *name == path {
                return Some(Cow::Borrowed(*bytes));
            }
            (name.strip_prefix("gz:")? == path).then_some(())?;
            gunzip(*bytes, MOST_UNPACKED).ok().map(Cow::Owned)
        })
    }

    pub(crate) fn respond(self, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        let path = percent_decoded(request.uri().path().trim_start_matches('/'));
        let path = path.map(|path| match path.as_str() {
            "" => "index.html".to_owned(),
            _ => path,
        });
        let found = path.and_then(|path| self.find(&path).map(|bytes| (mime(&path), bytes)));
        let (status, kind, bytes) = match found {
            Some((kind, bytes)) => (StatusCode::OK, kind, bytes),
            None => (StatusCode::NOT_FOUND, "text/plain", b"Not found"[..].into()),
        };
        let mut response = answer(kind, bytes);
        *response.status_mut() = status;
        response
    }
}

pub(crate) fn answer(
    kind: &'static str,
    bytes: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::new(bytes);
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, kind),
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    response
}

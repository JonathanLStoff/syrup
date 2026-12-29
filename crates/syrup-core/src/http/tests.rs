use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::{CancelToken, HttpError, Progress, Request, Transport};

const PACKED: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 43, 174, 44, 42, 45, 80, 40, 70, 144, 0, 70, 198, 207, 223,
    17, 0, 0, 0,
];

fn transports() -> Vec<Transport> {
    vec![
        Request::perform,
        #[cfg(all(feature = "libcurl", any(target_os = "linux", target_os = "macos")))]
        super::libcurl::perform,
    ]
}

fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head)? == 0 {
            return Ok(());
        }
    }
    let lower = head.to_ascii_lowercase();
    let length = lower
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .map_or(0, |value| value.trim().parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let path = head.split(' ').nth(1).unwrap_or_default();
    let mut reply = |start: &str, body: &[u8]| {
        write!(stream, "HTTP/1.1 {start}\r\nConnection: close\r\n")?;
        write!(stream, "Content-Length: {}\r\n\r\n", body.len())?;
        stream.write_all(body)
    };
    match path {
        "/echo" => reply("200 OK", &[head.as_bytes(), &body].concat()),
        "/packed" => reply("200 OK\r\nContent-Encoding: gzip", PACKED),
        "/moved" => reply("302 Found\r\nX-Old: 1\r\nLocation: /echo", b"old"),
        "/circle" => reply("302 Found\r\nLocation: /circle", b""),
        "/empty" => reply("200 OK\r\nX-Name: a: b", b""),
        "/silent" => {
            thread::sleep(Duration::from_secs(4));
            Ok(())
        }
        "/endless" => {
            stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
            loop {
                stream.write_all(&[7; 1000])?;
                thread::sleep(Duration::from_millis(1));
            }
        }
        "/broken" => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort"),
        _ => reply("404 Not Found", b"nothing here"),
    }
}

fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer(stream));
        }
    });
    format!("http://{address}")
}

#[test]
fn requests_and_answers_arrive_whole() {
    let server = server();
    for transport in transports() {
        let url = format!("{server}/echo");
        for (request, method) in [
            (Request::post(&url, b"a=1".to_vec()), "POST"),
            (Request::put(&url, b"a=1".to_vec()), "PUT"),
        ] {
            let request = request.header("X-Key", "7").header("X-Empty", "");
            let text = String::from_utf8(request.send_over(transport).unwrap().body).unwrap();
            assert!(
                text.starts_with(&format!("{method} /echo HTTP/1.1")),
                "{text}"
            );
            assert!(text.ends_with("\r\n\r\na=1"), "{text}");
            let text = text.to_ascii_lowercase();
            assert!(text.contains("x-key: 7\r\n"), "{text}");
            assert!(text.contains("x-empty:"), "{text}");
            assert!(!text.contains("content-type"), "{text}");
        }
        let answer = Request::delete(&url).send_over(transport).unwrap();
        assert!(answer.body.starts_with(b"DELETE /echo"));
        let answer = Request::get(&format!("{server}/missing"))
            .send_over(transport)
            .unwrap();
        assert_eq!((answer.status, answer.is_success()), (404, false));
        assert_eq!(answer.body, b"nothing here");
        let answer = Request::get(&format!("{server}/empty"))
            .send_over(transport)
            .unwrap();
        assert_eq!(answer.header("x-NAME"), Some("a: b"));
        assert!(answer.body.is_empty());
    }
}

#[test]
fn packed_answers_are_unpacked() {
    let server = server();
    for transport in transports() {
        let answer = Request::get(&format!("{server}/packed"))
            .send_over(transport)
            .unwrap();
        assert_eq!(answer.body, b"syrup syrup syrup");
        assert_eq!(answer.header("content-encoding"), None);
    }
}

#[test]
fn redirects_lead_to_the_last_answer() {
    let server = server();
    for transport in transports() {
        let answer = Request::get(&format!("{server}/moved"))
            .send_over(transport)
            .unwrap();
        assert_eq!((answer.status, answer.header("x-old")), (200, None));
        assert!(answer.body.starts_with(b"GET /echo"));
        let circle = Request::get(&format!("{server}/circle"));
        assert!(circle.send_over(transport).is_err());
    }
}

#[test]
fn bad_requests_are_refused() {
    for transport in transports() {
        for url in ["file:///etc/hosts", "nothing", "http://"] {
            assert!(Request::get(url).send_over(transport).is_err(), "{url}");
        }
        let request = Request::get("http://127.0.0.1:1").header("X-A", "1\r\nX-B: 2");
        let result = request.send_over(transport);
        assert!(matches!(result, Err(HttpError::Invalid(_))));
    }
}

#[test]
fn limits_and_cancels_stop_an_answer() {
    let server = server();
    for transport in transports() {
        let url = format!("{server}/endless");
        let result = Request::get(&url).limit(5000).send_over(transport);
        assert!(matches!(result, Err(HttpError::TooLarge(5000))));
        let result = Request::get(&format!("{server}/missing"))
            .limit(5)
            .send_over(transport);
        assert!(matches!(result, Err(HttpError::TooLarge(5))));
        let token = CancelToken::new();
        let from_progress = token.clone();
        let (sender, reports) = mpsc::channel();
        let result = Request::get(&url)
            .cancel_with(&token)
            .on_progress(move |progress| {
                sender.send(progress).unwrap();
                from_progress.cancel();
            })
            .send_over(transport);
        assert!(matches!(result, Err(HttpError::Cancelled)));
        assert!(matches!(
            reports.recv(),
            Ok(Progress {
                received: 1..,
                total: None
            })
        ));
    }
}

#[test]
fn a_silent_server_times_out() {
    let server = server();
    for transport in transports() {
        let start = Instant::now();
        let request = Request::get(&format!("{server}/silent"));
        let result = request
            .read_timeout(Duration::from_secs(1))
            .send_over(transport);
        assert!(result.is_err());
        assert!(start.elapsed() < Duration::from_millis(3500));
    }
}

#[test]
fn only_complete_files_appear() {
    let server = server();
    let folder = std::env::temp_dir().join(format!("syrup-http-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for transport in transports() {
        let path = folder.join("file");
        for bad in ["missing", "broken"] {
            let request = Request::get(&format!("{server}/{bad}"));
            assert!(request.download_over(transport, &path).is_err());
            assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "{bad}");
        }
        for (good, content) in [("packed", &b"syrup syrup syrup"[..]), ("empty", b"")] {
            let request = Request::get(&format!("{server}/{good}"));
            request.download_over(transport, &path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), content);
            std::fs::remove_file(&path).unwrap();
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use syrup_analytics::{Analytics, Destination, HttpDestination, SendError, Settings};
use syrup_core::http::CancelToken;
use syrup_core::json::{Value, json};

const SOON: Duration = Duration::from_secs(10);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("syrup-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        Self(path)
    }

    fn settings(&self) -> Settings {
        Settings {
            batch: 3,
            interval: Duration::from_millis(50),
            ..Settings::new("Test", "1.2.3", &self.0)
        }
    }

    fn batches(&self) -> usize {
        std::fs::read_dir(self.0.join("batches")).unwrap().count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Channel(Sender<Value>, Option<SendError>);

impl Destination for Channel {
    fn send(&mut self, batch: &Value, _cancel: &CancelToken) -> Result<(), SendError> {
        self.0.send(batch.clone()).unwrap();
        self.1.clone().map_or(Ok(()), Err)
    }
}

fn collect(receiver: &Receiver<Value>, count: usize) -> Vec<Value> {
    let mut events = Vec::new();
    while events.len() < count {
        let batch = receiver.recv_timeout(SOON).unwrap();
        events.extend(batch["events"].as_array().unwrap().iter().cloned());
    }
    events
}

#[test]
fn nothing_happens_without_consent() {
    let folder = Folder::new("consent");
    let (sender, receiver) = channel();
    let analytics = Analytics::new(folder.settings(), Channel(sender, None)).unwrap();
    assert_eq!(analytics.consent(), None);
    for _ in 0..10 {
        analytics.record("start", json!({}));
    }
    analytics.flush();
    assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err());
    analytics.set_consent(true).unwrap();
    analytics.record("start", json!({"voices": 8}));
    let batch = receiver.recv_timeout(SOON).unwrap();
    assert_eq!(batch["app"], "Test");
    assert_eq!(batch["events"][0]["name"], "start");
    assert_eq!(batch["events"][0]["values"], json!({"voices": 8}));
    let user = batch["user"].clone();
    analytics.set_consent(false).unwrap();
    analytics.record("secret", json!({}));
    assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err());
    assert_eq!(analytics.consent(), Some(false));
    analytics.set_consent(true).unwrap();
    analytics.record("again", json!({}));
    let batch = receiver.recv_timeout(SOON).unwrap();
    assert_ne!(batch["user"], user);
}

#[test]
fn events_wait_for_a_connection() {
    let folder = Folder::new("offline");
    let (sender, receiver) = channel();
    let offline = SendError::Later("no connection".to_owned());
    let analytics = Analytics::new(folder.settings(), Channel(sender, Some(offline))).unwrap();
    analytics.set_consent(true).unwrap();
    for number in 0..7 {
        analytics.record("number", json!(number));
    }
    receiver.recv_timeout(SOON).unwrap();
    drop(analytics);
    assert!(folder.batches() >= 3);

    let (sender, receiver) = channel();
    let analytics = Analytics::new(folder.settings(), Channel(sender, None)).unwrap();
    let events = collect(&receiver, 7);
    let mut numbers: Vec<_> = events
        .iter()
        .map(|event| event["values"].as_u64())
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..7).map(Some).collect::<Vec<_>>());
    drop(analytics);
    assert_eq!(folder.batches(), 0);
}

#[test]
fn refusing_deletes_what_waits() {
    let folder = Folder::new("refuse");
    let (sender, receiver) = channel();
    let offline = SendError::Later("no connection".to_owned());
    let window = || {
        let destination = Channel(sender.clone(), Some(offline.clone()));
        Analytics::new(folder.settings(), destination).unwrap()
    };
    let (analytics, other) = (window(), window());
    analytics.set_consent(true).unwrap();
    analytics.record("one", json!({}));
    receiver.recv_timeout(SOON).unwrap();
    other.set_consent(false).unwrap();
    analytics.record("two", json!({}));
    drop(analytics);
    drop(other);
    assert_eq!(folder.batches(), 0);
}

#[test]
fn only_the_newest_batches_wait() {
    let folder = Folder::new("limit");
    let settings = Settings {
        most_batches: 2,
        batch: 1,
        ..folder.settings()
    };
    let (sender, _receiver) = channel();
    let offline = SendError::Later("no connection".to_owned());
    let analytics = Analytics::new(settings, Channel(sender, Some(offline))).unwrap();
    analytics.set_consent(true).unwrap();
    for number in 0..9 {
        analytics.record("number", json!(number));
        thread::sleep(Duration::from_millis(2));
    }
    drop(analytics);
    assert_eq!(folder.batches(), 2);
}

#[test]
fn several_windows_send_each_event_once() {
    let folder = Folder::new("windows");
    let (sender, receiver) = channel();
    let windows: Vec<_> = (0..4)
        .map(|_| Analytics::new(folder.settings(), Channel(sender.clone(), None)).unwrap())
        .collect();
    windows[0].set_consent(true).unwrap();
    for number in 0..100 {
        windows[number % 4].record("number", json!(number));
    }
    let events = collect(&receiver, 100);
    let mut numbers: Vec<_> = events
        .iter()
        .map(|event| event["values"].as_u64())
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..100).map(Some).collect::<Vec<_>>());
    drop(windows);
    drop(sender);
    assert!(receiver.recv().is_err());
}

#[test]
fn a_server_gets_the_batch_as_json() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/events", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let mut bodies = Vec::new();
        for status in ["503 Busy", "200 OK"] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).unwrap();
            }
            let head = head.to_ascii_lowercase();
            assert!(head.contains("content-type: application/json"));
            assert!(head.contains("x-key: 7"));
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap();
            let mut body = vec![0; length.parse().unwrap()];
            reader.read_exact(&mut body).unwrap();
            bodies.push(body);
            let answer =
                format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            stream.write_all(answer.as_bytes()).unwrap();
        }
        bodies
    });
    let folder = Folder::new("server");
    let destination = HttpDestination::new(&url).header("X-Key", "7");
    let analytics = Analytics::new(folder.settings(), destination).unwrap();
    analytics.set_consent(true).unwrap();
    analytics.record("start", json!({}));
    let bodies = server.join().unwrap();
    assert_eq!(bodies[0], bodies[1]);
    let text = String::from_utf8(bodies[0].clone()).unwrap();
    assert!(text.contains(r#""name":"start""#), "{text}");
}

#[test]
fn windows_do_not_delete_the_first_events_after_consent() {
    let folder = Folder::new("race");
    let settings = Settings {
        interval: Duration::from_micros(200),
        batch: 1,
        ..folder.settings()
    };
    let (sender, receiver) = channel();
    let windows: Vec<_> = (0..4)
        .map(|_| Analytics::new(settings.clone(), Channel(sender.clone(), None)).unwrap())
        .collect();
    for number in 0..50 {
        windows[0].set_consent(true).unwrap();
        windows[0].record("number", json!(number));
        let batch = receiver.recv_timeout(Duration::from_secs(5));
        let batch = batch.unwrap_or_else(|_| panic!("event {number} is lost"));
        assert_eq!(batch["events"][0]["values"], json!(number));
        windows[0].set_consent(false).unwrap();
    }
}

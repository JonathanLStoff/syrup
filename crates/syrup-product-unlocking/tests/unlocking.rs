use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use syrup_core::json::{self, Limits, json};
use syrup_cryptography::ed25519::PrivateKey;
use syrup_product_unlocking::{
    License, LicenseError, OnlineUnlockStatus, Server, ServerError, Settings, Status, UnlockError,
};

const PRODUCT: &str = "com.example.synth";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("syrup-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn open(folder: &Path, key: &PrivateKey, machine: &str) -> OnlineUnlockStatus {
    OnlineUnlockStatus::open(Settings {
        product: PRODUCT.to_owned(),
        key: key.public_key(),
        folder: folder.to_owned(),
        machine: Some(machine.to_owned()),
    })
    .unwrap()
}

#[test]
fn a_license_stays_after_a_restart() {
    let folder = Folder::new("restart");
    let key = PrivateKey::generate().unwrap();
    let mut unlock = open(&folder.0, &key, "studio");
    let handle = unlock.unlocked();
    assert_eq!((unlock.status(), handle.get()), (Status::Locked, false));
    let license = License::new(PRODUCT, "Zoë 🎹")
        .for_machine("studio")
        .with_feature("mpe");
    let text = license.sign(&key);
    let (start, end) = text.split_at(40);
    unlock.unlock(&format!("  {start}\r\n{end}\n")).unwrap();
    assert!(handle.get());

    let again = open(&folder.0, &key, "studio");
    assert_eq!(again.status(), Status::Unlocked);
    assert_eq!(again.license(), Some(&license));
    assert!(again.license().unwrap().has_feature("mpe"));

    let copied = open(&folder.0, &key, "laptop");
    assert_eq!(copied.status(), Status::Locked);
    assert_eq!(copied.problem(), Some(LicenseError::Machine));

    unlock.lock().unwrap();
    assert!(!handle.get());
    let mut again = again;
    again.reload().unwrap();
    assert_eq!(again.status(), Status::Locked);
}

#[test]
fn wrong_licenses_change_nothing() {
    let folder = Folder::new("wrong");
    let key = PrivateKey::generate().unwrap();
    let mut unlock = open(&folder.0, &key, "studio");
    let good = License::new(PRODUCT, "Ada");
    unlock.unlock(&good.sign(&key)).unwrap();
    let error = |result: Result<(), UnlockError>| match result {
        Err(UnlockError::License(error)) => error,
        other => panic!("{other:?}"),
    };
    let stranger = PrivateKey::generate().unwrap();
    assert_eq!(
        error(unlock.unlock(&good.sign(&stranger))),
        LicenseError::Signature
    );
    let other = License::new("com.example.other", "Ada").sign(&key);
    assert_eq!(error(unlock.unlock(&other)), LicenseError::Product);
    let other = License::new(PRODUCT, "Ada")
        .for_machine("laptop")
        .sign(&key);
    assert_eq!(error(unlock.unlock(&other)), LicenseError::Machine);
    let old = SystemTime::now() - Duration::from_secs(5);
    let old = License::new(PRODUCT, "Ada").until(old).sign(&key);
    assert!(matches!(unlock.unlock(&old), Err(UnlockError::Expired)));
    for text in ["", ".", "abc", "a.b.c", "💥.💥"] {
        assert_eq!(
            error(unlock.unlock(text)),
            LicenseError::Unreadable,
            "{text}"
        );
    }
    let text = good.sign(&key);
    for index in 0..text.len() {
        let mut bytes = text.clone().into_bytes();
        bytes[index] = if bytes[index] == b'A' { b'B' } else { b'A' };
        let changed = String::from_utf8(bytes).unwrap();
        assert!(unlock.unlock(&changed).is_err(), "{index}");
    }
    assert_eq!(unlock.license(), Some(&good));
    assert_eq!(open(&folder.0, &key, "studio").status(), Status::Unlocked);
}

#[test]
fn the_computer_keeps_its_name() {
    let folder = Folder::new("machine");
    let key = PrivateKey::generate().unwrap();
    let settings = Settings {
        product: PRODUCT.to_owned(),
        key: key.public_key(),
        folder: folder.0.clone(),
        machine: None,
    };
    let first = OnlineUnlockStatus::open(settings.clone()).unwrap();
    let second = OnlineUnlockStatus::open(settings).unwrap();
    assert_eq!(first.machine(), second.machine());
    assert_eq!(first.machine().len(), 64);
}

#[test]
fn a_server_unlocks_the_product() {
    let key = PrivateKey::generate().unwrap();
    let of_server = PrivateKey::from_bytes(&key.to_bytes());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/unlock", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                reader.read_line(&mut head).unwrap();
            }
            let head = head.to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap();
            let mut body = vec![0; length.parse().unwrap()];
            reader.read_exact(&mut body).unwrap();
            let request = json::parse(&body, Limits::default()).unwrap();
            let (status, answer) = match request["secret"].as_str().unwrap() {
                "right" => {
                    let product = request["product"].as_str().unwrap();
                    let license = License::new(product, request["account"].as_str().unwrap())
                        .for_machine(request["machine"].as_str().unwrap());
                    ("200 OK", json!({"license": license.sign(&of_server)}))
                }
                "broken" => ("500 Broken", json!("oh")),
                _ => ("403 No", json!({"error": "The password is wrong."})),
            };
            let answer = json::to_text(&answer);
            let length = answer.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{answer}"
            )
            .unwrap();
        }
    });
    let folder = Folder::new("online");
    let mut unlock = open(&folder.0, &key, "studio");
    let server = Server::new(&url);
    let refused = server.ask(&unlock.request("ada", "wrong"));
    assert!(
        matches!(refused, Err(ServerError::Refused(reason)) if reason == "The password is wrong.")
    );
    let broken = server.ask(&unlock.request("ada", "broken"));
    assert!(matches!(broken, Err(ServerError::Answer(500))));
    let request = unlock.request("ada", "right");
    assert!(!format!("{request:?}").contains("right"));
    let text = server.ask(&request).unwrap();
    unlock.unlock(&text).unwrap();
    assert_eq!(unlock.status(), Status::Unlocked);
    let insecure = Server::new("http://example.com").ask(&request);
    assert!(matches!(insecure, Err(ServerError::Insecure)));
    for file in std::fs::read_dir(&folder.0).unwrap() {
        let content = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!content.contains("right"));
    }
}

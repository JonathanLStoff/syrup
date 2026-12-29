#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use syrup_core::archive::{Archive, UnpackLimits, gunzip};

const LIMITS: UnpackLimits = UnpackLimits {
    bytes: 1 << 20,
    entries: 100,
};

fuzz_target!(|data: &[u8]| {
    if let Ok(contents) = gunzip(data, LIMITS.bytes) {
        assert!(contents.len() as u64 <= LIMITS.bytes);
    }
    let Ok(mut archive) = Archive::open(Cursor::new(data), LIMITS) else {
        return;
    };
    let names: Vec<String> = archive.names().map(str::to_owned).collect();
    assert!(names.len() <= LIMITS.entries);
    for name in names {
        if let Ok(contents) = archive.read(&name) {
            assert!(contents.len() as u64 <= LIMITS.bytes);
        }
    }
});

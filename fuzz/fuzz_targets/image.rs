#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_graphics::{DecodeLimits, Image};

const LIMITS: DecodeLimits = DecodeLimits {
    side: 1024,
    memory: 16 << 20,
};

fuzz_target!(|data: &[u8]| {
    let Ok(image) = Image::decode_with(data, LIMITS) else {
        return;
    };
    assert!(image.width().max(image.height()) <= LIMITS.side);
    assert_eq!(
        image.to_rgba().len(),
        image.width() as usize * image.height() as usize * 4
    );
});

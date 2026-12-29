#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_cryptography::{ed25519, legacy, rsa};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = rsa::PrivateKey::from_pem(text);
        if let Ok(key) = rsa::PublicKey::from_pem(text) {
            assert!(key.to_pem().is_ok());
            assert!(key.verify(rsa::Scheme::Pss, b"message", data).is_err());
        }
    }
    if let Some((start, rest)) = data.split_first_chunk::<8>() {
        let _ = legacy::blowfish_decrypt(&rest[..rest.len().min(56)], start, rest);
    }
    let Some((key, rest)) = data.split_first_chunk::<32>() else {
        return;
    };
    if let (Ok(key), Some((signature, message))) = (
        ed25519::PublicKey::from_bytes(key),
        rest.split_first_chunk::<64>(),
    ) {
        let _ = key.verify(message, signature);
    }
});

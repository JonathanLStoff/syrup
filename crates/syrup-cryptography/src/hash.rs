//! Fingerprints of data. For passwords, use a password hash such as Argon2 instead.

/// Hashes data that arrives in pieces: `Sha256::new()`, `update`, `finalize`.
pub use sha2::Digest;
pub use sha2::{Sha256, Sha512};

/// Only for old formats and protocols: two files with the same SHA-1 can be made on purpose.
pub use sha1::Sha1;

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn sha512(data: &[u8]) -> [u8; 64] {
    Sha512::digest(data).into()
}

/// Only for old formats and protocols: two files with the same SHA-1 can be made on purpose.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    Sha1::digest(data).into()
}

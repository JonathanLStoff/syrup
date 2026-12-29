//! Signatures, encryption and hashes, from the RustCrypto and `ed25519-dalek` crates.
#![forbid(unsafe_code)]

pub mod ed25519;
pub mod hash;
#[cfg(feature = "legacy-crypto")]
pub mod legacy;
pub mod rsa;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    #[error("the key is not valid")]
    Key,
    #[error("RSA keys must have 2048 to 8192 bits, not {0}")]
    KeySize(usize),
    #[error("the signature does not match")]
    Signature,
    #[error("the data is too long for this key")]
    TooLong,
    #[error("the data cannot be decrypted with this key")]
    Decrypt,
    #[error("the operating system gave no random numbers")]
    Random,
}

/// Fills `bytes` with random numbers from the operating system, good enough for keys.
pub fn random(bytes: &mut [u8]) -> Result<(), CryptoError> {
    getrandom::fill(bytes).map_err(|_| CryptoError::Random)
}

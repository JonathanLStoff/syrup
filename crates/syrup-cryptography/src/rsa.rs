//! RSA with SHA-256, for systems that already use it. Prefer [`ed25519`](crate::ed25519) for new ones.

use rsa::pkcs8::{
    DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding,
};
use rsa::rand_core::UnwrapErr;
use rsa::traits::PublicKeyParts;
use sha2::Sha256;

use crate::CryptoError;

const SIZES: core::ops::RangeInclusive<usize> = 2048..=8192;

/// How a signature is made from the hash of a message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    /// RSASSA-PSS, with a salt as long as the hash.
    #[default]
    Pss,
    /// RSASSA-PKCS1-v1_5, which older programs expect.
    Pkcs1v15,
}

fn checked<K: PublicKeyParts>(key: K) -> Result<K, CryptoError> {
    let bits = key.size() * 8;
    if SIZES.contains(&bits) {
        Ok(key)
    } else {
        Err(CryptoError::KeySize(bits))
    }
}

/// Signs and decrypts. Keep it off the computers of users.
#[derive(Clone)]
pub struct PrivateKey(rsa::PrivateKey);

impl core::fmt::Debug for PrivateKey {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("rsa::PrivateKey(..)")
    }
}

impl PrivateKey {
    /// Makes a key of 2048 to 8192 bits. This takes up to several seconds; 3072 is a good size.
    pub fn generate(bits: usize) -> Result<Self, CryptoError> {
        if !SIZES.contains(&bits) {
            return Err(CryptoError::KeySize(bits));
        }
        crate::random(&mut [0; 1])?;
        rsa::PrivateKey::new(&mut UnwrapErr(getrandom::SysRng), bits)
            .map(Self)
            .map_err(|_| CryptoError::KeySize(bits))
    }

    /// Reads a PKCS #8 key, which starts with `-----BEGIN PRIVATE KEY-----`.
    pub fn from_pem(pem: &str) -> Result<Self, CryptoError> {
        checked(rsa::PrivateKey::from_pkcs8_pem(pem).map_err(|_| CryptoError::Key)?).map(Self)
    }

    pub fn to_pem(&self) -> Result<String, CryptoError> {
        self.0
            .to_pkcs8_pem(LineEnding::LF)
            .map(|pem| pem.as_str().to_owned())
            .map_err(|_| CryptoError::Key)
    }

    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.0.to_public_key())
    }

    pub fn sign(&self, scheme: Scheme, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        match scheme {
            Scheme::Pss => self.0.pss_sign::<Sha256>(message),
            Scheme::Pkcs1v15 => self.0.pkcs1v15_sign::<Sha256>(message),
        }
        .map_err(|_| CryptoError::Random)
    }

    /// Opens what [`PublicKey::encrypt`] made.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.0
            .oaep_decrypt::<Sha256>(data)
            .map_err(|_| CryptoError::Decrypt)
    }
}

/// Checks signatures and encrypts. Safe to ship inside a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey(rsa::PublicKey);

impl PublicKey {
    /// Reads an SPKI key, which starts with `-----BEGIN PUBLIC KEY-----`.
    pub fn from_pem(pem: &str) -> Result<Self, CryptoError> {
        checked(rsa::PublicKey::from_public_key_pem(pem).map_err(|_| CryptoError::Key)?).map(Self)
    }

    pub fn to_pem(&self) -> Result<String, CryptoError> {
        self.0
            .to_public_key_pem(LineEnding::LF)
            .map_err(|_| CryptoError::Key)
    }

    pub fn verify(
        &self,
        scheme: Scheme,
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), CryptoError> {
        match scheme {
            Scheme::Pss => self.0.pss_verify::<Sha256>(message, signature),
            Scheme::Pkcs1v15 => self.0.pkcs1v15_verify::<Sha256>(message, signature),
        }
        .map_err(|_| CryptoError::Signature)
    }

    /// Encrypts a short message, such as another key, with OAEP. A 3072-bit key takes up to 318 bytes.
    pub fn encrypt(&self, data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if data.len() + 66 > self.0.size() {
            return Err(CryptoError::TooLong);
        }
        self.0
            .oaep_encrypt::<Sha256>(data)
            .map_err(|_| CryptoError::Random)
    }
}

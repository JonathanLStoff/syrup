//! Blowfish and MD5, only to read and write data of old programs. Both are broken.

use blowfish::Blowfish;
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};

use crate::CryptoError;

/// MD5 in pieces: `Md5::new()`, `update`, `finalize`. Not safe against anyone who wants to fool you.
pub use md5::Md5;

/// Not safe against anyone who wants to fool you.
pub fn md5(data: &[u8]) -> [u8; 16] {
    use md5::Digest as _;
    Md5::digest(data).into()
}

/// Blowfish in CBC mode with PKCS #7 padding and a key of 4 to 56 bytes.
///
/// It does not notice changed data. Use a new random `start` for every message.
pub fn blowfish_encrypt(key: &[u8], start: &[u8; 8], data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cipher =
        cbc::Encryptor::<Blowfish>::new_from_slices(key, start).map_err(|_| CryptoError::Key)?;
    Ok(cipher.encrypt_padded_vec::<Pkcs7>(data))
}

/// Opens what [`blowfish_encrypt`] made. A wrong key usually gives an error, but can give nonsense.
pub fn blowfish_decrypt(key: &[u8], start: &[u8; 8], data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cipher =
        cbc::Decryptor::<Blowfish>::new_from_slices(key, start).map_err(|_| CryptoError::Key)?;
    cipher
        .decrypt_padded_vec::<Pkcs7>(data)
        .map_err(|_| CryptoError::Decrypt)
}

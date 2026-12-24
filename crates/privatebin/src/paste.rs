//! The PrivateBin v2 paste format, without any I/O.
//!
//! The text becomes `{"paste": …}`, is deflated (raw, no zlib header) and
//! encrypted with AES-256-GCM. The AES key comes from PBKDF2-HMAC-SHA256
//! over the paste key, and the JSON text of the paste's settings is the
//! authenticated data, so the server cannot change them unnoticed.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use aes_gcm::aead::{Aead as _, Payload};
use aes_gcm::aes::Aes256;
use aes_gcm::aes::cipher::consts::U16;
use aes_gcm::{AesGcm, Key, KeyInit as _, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use sha2::Sha256;
use zeroize::Zeroize as _;

pub const KEY_BYTES: usize = 32;
/// PrivateBin uses a 16 byte nonce, not the 12 bytes common for GCM.
pub const IV_BYTES: usize = 16;
pub const SALT_BYTES: usize = 8;
pub const ITERATIONS: u32 = 100_000;
const KEY_BITS: u32 = 256;
const TAG_BITS: u32 = 128;
/// zlib's default.
const DEFLATE_LEVEL: u8 = 6;
const EXPIRE: &str = "1month";

type Cipher = AesGcm<Aes256, U16>;

/// The random parts of one paste. The key never reaches the server: it
/// travels in the link's fragment only.
pub struct Secrets {
    pub key: [u8; KEY_BYTES],
    pub iv: [u8; IV_BYTES],
    pub salt: [u8; SALT_BYTES],
}

/// `[iv, salt, iterations, key bits, tag bits, "aes", "gcm", "zlib"]`
#[derive(Serialize)]
struct Spec(
    String,
    String,
    u32,
    u32,
    u32,
    &'static str,
    &'static str,
    &'static str,
);

/// `[spec, format, open discussion, burn after reading]`. Its compact JSON
/// text is what AES-GCM authenticates.
#[derive(Serialize)]
pub struct Adata(Spec, &'static str, u8, u8);

#[derive(Serialize)]
struct Meta {
    expire: &'static str,
}

#[derive(Serialize)]
pub struct PasteRequest {
    #[serde(rename = "v")]
    version: u8,
    ct: String,
    adata: Adata,
    meta: Meta,
}

#[derive(Serialize)]
struct Content<'text> {
    paste: &'text str,
}

/// Two are equal when of one kind. The encoder's error has no equality of
/// its own and is shared so the error stays `Clone`.
#[derive(Clone, Debug, thiserror::Error)]
pub enum SealError {
    #[error("the system gave no random numbers")]
    NoRandomness,
    #[error("the text cannot be encrypted")]
    Encryption,
    #[error("the paste cannot be written as JSON: {0}")]
    Serialize(Arc<serde_json::Error>),
}

impl PartialEq for SealError {
    fn eq(&self, other: &Self) -> bool {
        core::mem::discriminant(self) == core::mem::discriminant(other)
    }
}

impl Eq for SealError {}

impl Secrets {
    pub fn random() -> Result<Self, SealError> {
        let mut secrets = Self {
            key: [0; KEY_BYTES],
            iv: [0; IV_BYTES],
            salt: [0; SALT_BYTES],
        };

        for part in [
            secrets.key.as_mut_slice(),
            secrets.iv.as_mut_slice(),
            secrets.salt.as_mut_slice(),
        ] {
            getrandom::fill(part).map_err(|_unavailable| SealError::NoRandomness)?;
        }

        Ok(secrets)
    }

    /// The key as the link's fragment, base58 with Bitcoin's alphabet.
    pub fn fragment(&self) -> String {
        bs58::encode(&self.key).into_string()
    }
}

/// The key opens the paste, so it does not stay in freed memory. The iv
/// and the salt are sent with the paste.
impl Drop for Secrets {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl PasteRequest {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

/// Fails with [`SealError::Encryption`] for a text beyond AES-GCM's size
/// limit.
pub fn seal(text: &str, secrets: &Secrets) -> Result<PasteRequest, SealError> {
    encrypt(&compress(text)?, secrets)
}

fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>, SealError> {
    serde_json::to_vec(value).map_err(|error| SealError::Serialize(Arc::new(error)))
}

fn compress(text: &str) -> Result<Vec<u8>, SealError> {
    let content = json_bytes(&Content { paste: text })?;

    Ok(miniz_oxide::deflate::compress_to_vec(
        &content,
        DEFLATE_LEVEL,
    ))
}

/// Deterministic given the secrets.
fn encrypt(compressed: &[u8], secrets: &Secrets) -> Result<PasteRequest, SealError> {
    let adata = Adata(
        Spec(
            STANDARD.encode(secrets.iv),
            STANDARD.encode(secrets.salt),
            ITERATIONS,
            KEY_BITS,
            TAG_BITS,
            "aes",
            "gcm",
            "zlib",
        ),
        "plaintext",
        0,
        0,
    );

    let authenticated = json_bytes(&adata)?;

    let mut derived =
        pbkdf2::pbkdf2_hmac_array::<Sha256, KEY_BYTES>(&secrets.key, &secrets.salt, ITERATIONS);

    let mut key = Key::<Cipher>::from(derived);
    let cipher = Cipher::new(&key);
    derived.zeroize();
    key.as_mut_slice().zeroize();

    let sealed = cipher
        .encrypt(
            &Nonce::<U16>::from(secrets.iv),
            Payload {
                msg: compressed,
                aad: &authenticated,
            },
        )
        .map_err(|_too_long| SealError::Encryption)?;

    Ok(PasteRequest {
        version: 2,
        ct: STANDARD.encode(sealed),
        adata,
        meta: Meta { expire: EXPIRE },
    })
}

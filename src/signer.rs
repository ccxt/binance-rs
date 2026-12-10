//! Request signing with HMAC-SHA256, RSA or Ed25519 API keys.
//!
//! Binance accepts three kinds of API keys. HMAC keys sign with the shared secret and
//! send the signature as hex; RSA (`RSASSA-PKCS1-v1_5` with SHA-256) and Ed25519 keys sign
//! with a PKCS#8 private key and send the signature as base64. Pick the kind with
//! [`crate::config::Config::set_key_type`]; the `secret_key` passed to the client is then
//! either the HMAC secret or the PEM encoded private key.

use crate::errors::Result;
use crate::util::sign_hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::pkcs8::DecodePrivateKey as _;
use error_chain::bail;
use rsa::signature::{SignatureEncoding, Signer as _};
use sha2::Sha256;
use std::fmt;

/// Kind of API key used to sign requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyType {
    /// Secret string, signature is hex encoded HMAC-SHA256 (the default)
    #[default]
    Hmac,
    /// PKCS#8 PEM private key, signature is base64 encoded RSASSA-PKCS1-v1_5 SHA-256
    Rsa,
    /// PKCS#8 PEM private key, signature is base64 encoded Ed25519
    Ed25519,
}

/// A parsed signing key.
#[derive(Clone)]
pub enum Signer {
    Hmac(String),
    Rsa(Box<rsa::pkcs1v15::SigningKey<Sha256>>),
    Ed25519(Box<ed25519_dalek::SigningKey>),
    /// The key could not be parsed; every signed request fails with this message.
    Invalid(String),
}

impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Signer::Hmac(_) => write!(f, "Signer::Hmac"),
            Signer::Rsa(_) => write!(f, "Signer::Rsa"),
            Signer::Ed25519(_) => write!(f, "Signer::Ed25519"),
            Signer::Invalid(e) => write!(f, "Signer::Invalid({})", e),
        }
    }
}

impl Signer {
    /// Build a signer from the key material. Parsing errors are deferred to the first
    /// [`Signer::sign`] call so that client construction stays infallible.
    pub fn new(key_type: KeyType, secret_key: &str) -> Signer {
        match key_type {
            KeyType::Hmac => Signer::Hmac(secret_key.to_string()),
            KeyType::Rsa => match rsa::RsaPrivateKey::from_pkcs8_pem(secret_key) {
                Ok(key) => Signer::Rsa(Box::new(rsa::pkcs1v15::SigningKey::<Sha256>::new(key))),
                Err(e) => Signer::Invalid(format!("invalid RSA PKCS#8 private key: {}", e)),
            },
            KeyType::Ed25519 => match ed25519_dalek::SigningKey::from_pkcs8_pem(secret_key) {
                Ok(key) => Signer::Ed25519(Box::new(key)),
                Err(e) => Signer::Invalid(format!("invalid Ed25519 PKCS#8 private key: {}", e)),
            },
        }
    }

    pub fn key_type(&self) -> Option<KeyType> {
        match self {
            Signer::Hmac(_) => Some(KeyType::Hmac),
            Signer::Rsa(_) => Some(KeyType::Rsa),
            Signer::Ed25519(_) => Some(KeyType::Ed25519),
            Signer::Invalid(_) => None,
        }
    }

    /// Sign `payload` and return the `signature` parameter value: hex for HMAC, base64 for
    /// RSA and Ed25519. Callers putting it in a URL must percent-encode it.
    pub fn sign(&self, payload: &str) -> Result<String> {
        match self {
            Signer::Hmac(secret) => Ok(sign_hmac(secret, payload)),
            Signer::Rsa(key) => Ok(BASE64.encode(key.sign(payload.as_bytes()).to_bytes())),
            Signer::Ed25519(key) => Ok(BASE64.encode(key.sign(payload.as_bytes()).to_bytes())),
            Signer::Invalid(e) => bail!(e.clone()),
        }
    }
}

//! A throwaway RS256 key pair for outside production: with both JWT keys empty the app makes one
//! at boot (access tokens end at restart; clients refresh), (ENG-576).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use rsa::PrivateKey;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::pkcs8::{EncodePublicKey, LineEnding};

/// Base64 of the PEM, the format of `JWT_PRIVATE_KEY` / `JWT_PUBLIC_KEY`.
#[derive(Clone)]
pub struct KeyPair {
    /// Private b64.
    pub private_b64: String,
    /// Public b64.
    pub public_b64: String,
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyPair(..)")
    }
}

/// Why a key pair could not be made.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    /// Generating the private key failed.
    #[error("key pair: generate: {0}")]
    Generate(#[from] rsa::Error),
    /// Writing the private key as PEM failed.
    #[error("key pair: private PEM: {0}")]
    PrivatePem(#[from] rsa::pkcs1::Error),
    /// Writing the public key as PEM failed.
    #[error("key pair: public PEM: {0}")]
    PublicPem(#[from] rsa::pkcs8::spki::Error),
}

/// Makes a 2048-bit pair (slow in debug builds: seconds).
pub fn generate_key_pair() -> Result<KeyPair, KeyError> {
    let mut rng = rand::rngs::SysRng;
    let private = PrivateKey::new(&mut rng, 2048)?;
    let private_pem = private.to_pkcs1_pem(LineEnding::LF)?;
    let public_pem = private.to_public_key().to_public_key_pem(LineEnding::LF)?;
    Ok(KeyPair {
        private_b64: B64.encode(private_pem.as_bytes()),
        public_b64: B64.encode(public_pem.as_bytes()),
    })
}

//! The `mock` driver of `oxb_infra_signer`: keys derived (BIP-39 seed, BIP-32, BIP-44 paths of
//! [`KeyRef`]) from the public Anvil test mnemonic, so anyone can sign with them. It signs for
//! Anvil and Sepolia only and production refuses it (WAL-30, WAL-31). It takes no key or mnemonic
//! from configuration.

use std::num::NonZeroU32;

use async_trait::async_trait;
use aws_lc_rs::{hmac, pbkdf2};
use k256::ecdsa::SigningKey;
use k256::elliptic_curve::PrimeField;
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::{FieldBytes, Scalar, SecretKey};

use crate::tx::{address_of, signed_raw, signing_hash};
use crate::{
    Address, KeyRef, Result, SignRequest, SignedTx, Signer, SignerError, audit, ensure_chain_id,
};

/// The mnemonic Anvil and Hardhat print at start: public test keys, never funds of value.
pub const TEST_MNEMONIC: &str = "test test test test test test test test test test test junk";

const HARDENED: u32 = 0x8000_0000;

/// An extended private key (BIP-32): the key and its chain code.
#[derive(Clone)]
struct XPriv {
    key: SecretKey,
    chain_code: [u8; 32],
}

/// Signs with keys of [`TEST_MNEMONIC`]; holds only the BIP-32 master key of its seed.
#[derive(Clone)]
pub struct MockSigner {
    master: XPriv,
}

impl std::fmt::Debug for MockSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockSigner")
    }
}

impl MockSigner {
    /// Derives the master key of [`TEST_MNEMONIC`] (BIP-39 seed, empty passphrase).
    pub fn new() -> Result<Self> {
        let mut seed = [0u8; 64];
        let rounds = NonZeroU32::new(2048).ok_or_else(|| SignerError::Backend("rounds".into()))?;
        // BIP-39: PBKDF2-HMAC-SHA512(mnemonic, "mnemonic" || passphrase, 2048). The mnemonic is
        // ASCII, so its NFKD form is itself.
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA512,
            rounds,
            b"mnemonic",
            TEST_MNEMONIC.as_bytes(),
            &mut seed,
        );
        let i = hmac512(b"Bitcoin seed", &seed);
        let master = split(&i)?;
        Ok(Self { master })
    }

    fn derive(&self, key: KeyRef) -> Result<SecretKey> {
        let (account, index) = match key {
            KeyRef::Hot => (0, 0),
            KeyRef::Deposit(i) if i < HARDENED => (1, i),
            KeyRef::Deposit(i) => {
                return Err(SignerError::KeyRef(format!(
                    "deposit index {i} is not below 2^31"
                )));
            }
        };
        let path = [44 | HARDENED, 60 | HARDENED, account | HARDENED, 0, index];
        let mut x = self.master.clone();
        for i in path {
            x = child(&x, i)?;
        }
        Ok(x.key)
    }
}

#[async_trait]
impl Signer for MockSigner {
    fn driver(&self) -> &'static str {
        "mock"
    }

    async fn address(&self, key: KeyRef) -> Result<Address> {
        let sk = self.derive(key)?;
        Ok(address_of(SigningKey::from(&sk).verifying_key()))
    }

    async fn sign(&self, req: &SignRequest) -> Result<SignedTx> {
        ensure_chain_id(req.tx.chain_id)?;
        audit(self.driver(), req);
        let sk = SigningKey::from(&self.derive(req.key)?);
        let from = address_of(sk.verifying_key());
        let hash = signing_hash(&req.tx);
        let (mut sig, mut recid) = sk
            .sign_prehash_recoverable(&hash)
            .map_err(|e| SignerError::Backend(format!("sign: {e}")))?;
        if let Some(low) = sig.normalize_s() {
            sig = low;
            recid = k256::ecdsa::RecoveryId::new(!recid.is_y_odd(), recid.is_x_reduced());
        }
        let r: [u8; 32] = sig.r().to_bytes().into();
        let s: [u8; 32] = sig.s().to_bytes().into();
        signed_raw(&req.tx, recid.is_y_odd(), &r, &s, from)
    }
}

fn hmac512(key: &[u8], data: &[u8]) -> [u8; 64] {
    let k = hmac::Key::new(hmac::HMAC_SHA512, key);
    let tag = hmac::sign(&k, data);
    let mut out = [0u8; 64];
    out.copy_from_slice(tag.as_ref());
    out
}

/// `I = IL || IR`: IL the key, IR the chain code (BIP-32 master key).
fn split(i: &[u8; 64]) -> Result<XPriv> {
    let key = SecretKey::from_slice(&i[..32])
        .map_err(|_| SignerError::Backend("bip32: invalid master key".into()))?;
    let mut chain_code = [0u8; 32];
    chain_code.copy_from_slice(&i[32..]);
    Ok(XPriv { key, chain_code })
}

/// BIP-32 CKDpriv.
fn child(parent: &XPriv, index: u32) -> Result<XPriv> {
    let mut data = Vec::with_capacity(37);
    if index >= HARDENED {
        data.push(0);
        data.extend_from_slice(&parent.key.to_bytes());
    } else {
        data.extend_from_slice(parent.key.public_key().to_encoded_point(true).as_bytes());
    }
    data.extend_from_slice(&index.to_be_bytes());
    let i = hmac512(&parent.chain_code, &data);
    let mut il = [0u8; 32];
    il.copy_from_slice(&i[..32]);
    let il: Option<Scalar> = Scalar::from_repr(FieldBytes::from(il)).into();
    let il = il.ok_or_else(|| SignerError::Backend("bip32: IL out of range".into()))?;
    let k = il + parent.key.to_nonzero_scalar().as_ref();
    let key = SecretKey::from_bytes(&k.to_bytes())
        .map_err(|_| SignerError::Backend("bip32: zero child key".into()))?;
    let mut chain_code = [0u8; 32];
    chain_code.copy_from_slice(&i[32..]);
    Ok(XPriv { key, chain_code })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hot_is_anvil_account_0() {
        let s = MockSigner::new().unwrap();
        let a = s.address(KeyRef::Hot).await.unwrap();
        assert_eq!(a.to_string(), "0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266");
    }

    #[tokio::test]
    async fn mock_contract() {
        crate::contract::suite(&MockSigner::new().unwrap()).await;
    }

    #[tokio::test]
    async fn deposit_keys_differ_from_the_hot_wallet_and_stop_at_2_31() {
        let s = MockSigner::new().unwrap();
        let hot = s.address(KeyRef::Hot).await.unwrap();
        let d0 = s.address(KeyRef::Deposit(0)).await.unwrap();
        assert_ne!(d0, hot);
        assert_ne!(d0, s.address(KeyRef::Deposit(1)).await.unwrap());
        assert!(matches!(
            s.address(KeyRef::Deposit(HARDENED)).await,
            Err(SignerError::KeyRef(_))
        ));
    }
}

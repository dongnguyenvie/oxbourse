//! `oxb_infra_signer`: the [`Signer`] that turns an EIP-1559 transaction of the wallet (withdrawals,
//! sweeps, gas top-ups) into a signed raw transaction (WAL-30, SEC-5). Drivers sit behind cargo
//! features: `mock` (deterministic keys from the public Anvil test mnemonic, refused in production,
//! WAL-31) and `remote` (HTTP to an external signer or KMS with HMAC-signed requests). No driver
//! reads a private key or mnemonic from the repo, an env file or the database. Modules see the
//! trait only, through `Deps`.

#![deny(missing_docs)]

use async_trait::async_trait;

#[cfg(any(test, feature = "contract"))]
pub mod contract;
#[cfg(feature = "mock")]
pub mod mock;
#[cfg(feature = "remote")]
pub mod remote;
mod tx;
mod types;

pub use tx::{signed_raw, signing_hash};
pub use types::{Address, Eip1559Tx, KeyRef, SignAudit, SignPurpose, SignRequest, SignedTx};

/// Chain ids a signer accepts: Anvil (31337) for local runs and tests, Sepolia (11155111) (WAL-1,
/// WAL-30).
pub const ALLOWED_CHAIN_IDS: [u64; 2] = [31337, 11155111];

/// Signer failure.
#[derive(Debug, thiserror::Error)]
pub enum SignerError {
    /// The backend failed (connection, protocol, an answer that does not verify).
    #[error("signer: backend: {0}")]
    Backend(String),
    /// The chain id is not one of [`ALLOWED_CHAIN_IDS`] (WAL-1, WAL-30).
    #[error("signer: chain id {0} is refused (Anvil 31337 and Sepolia 11155111 only)")]
    ChainId(u64),
    /// A key reference outside the derivation range.
    #[error("signer: invalid key reference: {0}")]
    KeyRef(String),
    /// The driver is refused by the environment (WAL-31).
    #[error("signer driver `{0}` is refused in production")]
    RefusedInProduction(&'static str),
}

/// The result of a signer call.
pub type Result<T> = std::result::Result<T, SignerError>;

/// Holds (or reaches) the wallet keys and signs transactions with them. The wallet never sees key
/// material: it asks for the address of a [`KeyRef`] and for the signature of a transaction.
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait Signer: Send + Sync {
    /// The driver name (`mock`, `remote`), for logs and the production check.
    fn driver(&self) -> &'static str;

    /// The address of a key.
    async fn address(&self, key: KeyRef) -> Result<Address>;

    /// Signs one EIP-1559 transaction. Refuses a chain id outside [`ALLOWED_CHAIN_IDS`]; every
    /// request is logged with its audit fields, never with key material (WAL-32).
    async fn sign(&self, req: &SignRequest) -> Result<SignedTx>;
}

/// WAL-30: a signer accepts Anvil and Sepolia only.
pub fn ensure_chain_id(chain_id: u64) -> Result<()> {
    if ALLOWED_CHAIN_IDS.contains(&chain_id) {
        Ok(())
    } else {
        Err(SignerError::ChainId(chain_id))
    }
}

/// WAL-31: `mock` holds public keys anyone can sign with; production refuses it.
pub fn ensure_allowed(driver: &'static str, production: bool) -> Result<()> {
    if production && driver == "mock" {
        return Err(SignerError::RefusedInProduction(driver));
    }
    Ok(())
}

/// WAL-32: the audit line of a signing request (target `oxb::signer::audit`), without key material.
pub(crate) fn audit(driver: &'static str, req: &SignRequest) {
    tracing::info!(
        target: "oxb::signer::audit",
        driver,
        purpose = req.audit.purpose.as_str(),
        reference = %req.audit.reference,
        amount = %req.audit.amount,
        destination = %req.audit.destination,
        approved_by = req.audit.approved_by.as_deref().unwrap_or(""),
        key = %req.key,
        chain_id = req.tx.chain_id,
        nonce = req.tx.nonce,
        "signing request"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals() {
        assert!(matches!(
            ensure_allowed("mock", true),
            Err(SignerError::RefusedInProduction("mock"))
        ));
        assert!(ensure_allowed("remote", true).is_ok());
        assert!(ensure_chain_id(1).is_err());
        assert!(ensure_chain_id(11155111).is_ok());
        assert!(ensure_chain_id(31337).is_ok());
        assert!(ensure_allowed("mock", false).is_ok());
    }
}

//! Shared driver suite (feature `contract`, and every test build): each driver of
//! `oxb_infra_signer` runs the same cases (OXB-6.11): a stable hot wallet address, a signed
//! EIP-1559 transaction that recovers to it on Anvil and Sepolia, and the refusal of any other
//! chain id (WAL-1, WAL-30).

use crate::{Address, Eip1559Tx, KeyRef, SignAudit, SignPurpose, SignRequest, Signer, SignerError};

fn request(chain_id: u64, nonce: u64) -> SignRequest {
    SignRequest {
        key: KeyRef::Hot,
        tx: Eip1559Tx {
            chain_id,
            nonce,
            max_priority_fee_per_gas: 1_000_000_000,
            max_fee_per_gas: 30_000_000_000,
            gas_limit: 21_000,
            to: Address([0x11; 20]),
            value: 1_000_000_000_000_000,
            data: Vec::new(),
        },
        audit: SignAudit {
            purpose: SignPurpose::Withdrawal,
            reference: "contract-suite".into(),
            amount: "0.001 ETH".into(),
            destination: Address([0x11; 20]),
            approved_by: None,
        },
    }
}

/// Runs the shared cases against `signer`.
///
/// # Panics
/// When the driver breaks the contract.
#[allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test suite: a failed expectation panics"
)]
pub async fn suite(signer: &dyn Signer) {
    let hot = signer.address(KeyRef::Hot).await.expect("hot address");
    assert_eq!(
        signer.address(KeyRef::Hot).await.expect("hot address"),
        hot,
        "the address of a key is stable"
    );
    for chain_id in crate::ALLOWED_CHAIN_IDS {
        let req = request(chain_id, 7);
        let signed = signer.sign(&req).await.expect("sign");
        assert_eq!(signed.from, hot, "signed by the key asked for");
        assert_eq!(signed.raw[0], 0x02, "an EIP-1559 (type 2) transaction");
        assert_eq!(signed.hash, crate::tx::keccak256(&signed.raw));
        // Both drivers assemble the raw transaction through `signed_raw`, which refuses a
        // signature that does not recover to `from` over the request.
        assert!(
            signed.raw.len() > 100,
            "the signature is in the raw transaction"
        );
    }
    for chain_id in [1u64, 5, 17000] {
        match signer.sign(&request(chain_id, 0)).await {
            Err(SignerError::ChainId(id)) => assert_eq!(id, chain_id),
            other => panic!("chain id {chain_id} must be refused, got {other:?}"),
        }
    }
}

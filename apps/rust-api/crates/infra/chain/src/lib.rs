//! `oxb_infra_chain`: EVM JSON-RPC client for the wallet (WAL-1, WAL-11, WAL-22). It reads blocks,
//! ERC-20 `Transfer` logs, balances, receipts, nonces and fees, sends transactions already signed
//! elsewhere, and refuses any chain id but Sepolia (WAL-1). It holds no key and signs nothing:
//! transactions are signed through the signer interface (WAL-30).

#![deny(missing_docs)]

mod client;
mod hex;
mod transport;
mod types;

pub use client::{ChainClient, ChainConfig, SEPOLIA_CHAIN_ID, check_chain_id};
pub use transport::{HttpTransport, RpcTransport};
pub use types::{Address, Block, FeeQuote, Hash, LogFilter, NativeTransfer, Receipt, TransferLog};

/// Errors of the chain client.
#[derive(Debug, thiserror::Error)]
pub enum ChainError {
    /// The HTTP call failed.
    #[error("chain rpc transport: {0}")]
    Transport(String),
    /// The node answered with a JSON-RPC error.
    #[error("chain rpc error {code}: {message}")]
    Rpc {
        /// JSON-RPC error code.
        code: i64,
        /// JSON-RPC error message.
        message: String,
    },
    /// The answer does not have the expected shape.
    #[error("chain rpc malformed response: {0}")]
    Malformed(String),
    /// The node is on a chain this build refuses (WAL-1).
    #[error("chain id {actual} refused: only {expected} is allowed (WAL-1)")]
    WrongChain {
        /// Chain id the node reported.
        actual: u64,
        /// Chain id the build allows.
        expected: u64,
    },
    /// Mainnet was asked for without both the opt-in flag and the `mainnet` build feature (WAL-1).
    #[error("mainnet needs WALLET_ALLOW_MAINNET=true and the `mainnet` build feature (WAL-1)")]
    MainnetNotAllowed,
}

impl ChainError {
    /// Whether the node refused a raw transaction because it already holds it (in its pool or
    /// mined): sending the same signed bytes again is not a failure (WAL-25).
    pub fn is_known_transaction(&self) -> bool {
        self.rpc_message_has(&["already known", "known transaction", "already imported"])
    }

    /// Whether the node refused a raw transaction because its nonce is already used.
    pub fn is_nonce_too_low(&self) -> bool {
        self.rpc_message_has(&["nonce too low", "nonce is too low"])
    }

    /// Whether the node refused an estimate because the call reverts.
    pub fn is_execution_reverted(&self) -> bool {
        matches!(self, Self::Rpc { code: 3, .. }) || self.rpc_message_has(&["revert"])
    }

    fn rpc_message_has(&self, needles: &[&str]) -> bool {
        match self {
            Self::Rpc { message, .. } => {
                let m = message.to_ascii_lowercase();
                needles.iter().any(|n| m.contains(n))
            }
            _ => false,
        }
    }
}

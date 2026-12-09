//! `oxb_infra_chain`: read-only EVM JSON-RPC client for the wallet (WAL-1, WAL-11). It reads blocks,
//! ERC-20 `Transfer` logs and balances, and refuses any chain id but Sepolia (WAL-1). It signs and
//! sends nothing: transactions go through the signer interface (WAL-30).

#![deny(missing_docs)]

mod client;
mod hex;
mod transport;
mod types;

pub use client::{ChainClient, ChainConfig, SEPOLIA_CHAIN_ID, check_chain_id};
pub use transport::{HttpTransport, RpcTransport};
pub use types::{Address, Block, Hash, LogFilter, NativeTransfer, TransferLog};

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

//! Chain values the wallet reads.

use std::fmt;
use std::str::FromStr;

use crate::{ChainError, hex};

/// 20-byte EVM address, the one type the chain client and the signer (`oxb_infra_signer`) share.
/// Displays (and debugs) as lowercase `0x` hex; the EIP-55 checksum is the wallet's concern.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Address(pub [u8; 20]);

impl Address {
    /// Parses `0x` + 40 hex digits (any case; the EIP-55 checksum is not checked).
    pub fn parse(s: &str) -> Result<Self, ChainError> {
        hex::decode_fixed::<20>(s).map(Self)
    }

    /// Lowercase `0x` form.
    pub fn to_hex(&self) -> String {
        hex::encode(&self.0)
    }

    /// The 20 raw bytes.
    pub fn as_bytes(&self) -> &[u8; 20] {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Address {
    type Err = ChainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// 32-byte hash (block or transaction).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Hash(pub [u8; 32]);

impl Hash {
    /// Parses `0x` + 64 hex digits.
    pub fn parse(s: &str) -> Result<Self, ChainError> {
        hex::decode_fixed::<32>(s).map(Self)
    }

    /// Lowercase `0x` form.
    pub fn to_hex(&self) -> String {
        hex::encode(&self.0)
    }
}

/// Header fields the reorg window needs (WAL-12).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// Block height.
    pub number: u64,
    /// Block hash.
    pub hash: Hash,
    /// Hash of the parent block.
    pub parent_hash: Hash,
    /// Unix seconds.
    pub timestamp: u64,
}

/// Range and filters of an ERC-20 `Transfer` log query.
#[derive(Clone, Debug)]
pub struct LogFilter {
    /// First block, inclusive.
    pub from_block: u64,
    /// Last block, inclusive.
    pub to_block: u64,
    /// Token contract.
    pub token: Address,
    /// Keep only transfers to one of these addresses; empty keeps all.
    pub recipients: Vec<Address>,
}

/// One decoded ERC-20 `Transfer(from, to, value)` log; `(tx_hash, log_index)` is the deposit
/// idempotency key (WAL-11).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransferLog {
    /// Token contract that emitted it.
    pub token: Address,
    /// Sender.
    pub from: Address,
    /// Recipient.
    pub to: Address,
    /// Amount in the token's smallest unit.
    pub value: u128,
    /// Block height.
    pub block_number: u64,
    /// Block hash, to detect reorgs (WAL-12).
    pub block_hash: Hash,
    /// Transaction hash.
    pub tx_hash: Hash,
    /// Index of the log in the block.
    pub log_index: u64,
}

/// One native-coin value transfer of a block's transaction (WAL-11): a transaction with a
/// recipient and a value above zero. Whether it succeeded is a separate receipt read
/// ([`crate::ChainClient::transaction_succeeded`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NativeTransfer {
    /// Sender.
    pub from: Address,
    /// Recipient.
    pub to: Address,
    /// Amount in wei.
    pub value: u128,
    /// Block height.
    pub block_number: u64,
    /// Block hash, to detect reorgs (WAL-12).
    pub block_hash: Hash,
    /// Transaction hash; with the chain id, the deposit idempotency key of a native transfer.
    pub tx_hash: Hash,
}

/// A mined transaction's receipt: where it landed and whether it succeeded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Receipt {
    /// Transaction hash.
    pub tx_hash: Hash,
    /// Block height it was mined in.
    pub block_number: u64,
    /// Hash of that block.
    pub block_hash: Hash,
    /// Receipt `status` 1; a reverted transaction still used its nonce and gas.
    pub success: bool,
    /// Gas used.
    pub gas_used: u64,
    /// The wei per gas the transaction paid (`effectiveGasPrice`); `None` when the node leaves
    /// it out.
    pub effective_gas_price: Option<u128>,
}

/// The fee market at the head (EIP-1559), wei per gas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FeeQuote {
    /// The head block's base fee.
    pub base_fee_per_gas: u128,
    /// The node's suggested tip.
    pub max_priority_fee_per_gas: u128,
}

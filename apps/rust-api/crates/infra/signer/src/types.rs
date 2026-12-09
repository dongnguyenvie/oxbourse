//! Values of the signer API: addresses, key references, the transaction and its audit fields.

use std::fmt;
use std::str::FromStr;

use crate::SignerError;

/// A 20-byte EVM address. Displays as lowercase `0x` hex.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Address(pub [u8; 20]);

impl Address {
    /// The 20 raw bytes.
    pub fn as_bytes(&self) -> &[u8; 20] {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_hex(&self.0))
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Address {
    type Err = SignerError;

    /// Parses `0x` + 40 hex digits, any case (the EIP-55 checksum is not checked).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bytes = from_hex(s).map_err(|e| SignerError::Backend(format!("address: {e}")))?;
        let arr: [u8; 20] = bytes
            .try_into()
            .map_err(|_| SignerError::Backend(format!("address: `{s}` is not 20 bytes")))?;
        Ok(Self(arr))
    }
}

/// Which wallet key signs. Mock derivation paths (BIP-44, coin 60): the hot wallet is
/// `m/44'/60'/0'/0/0` (Anvil account 0), deposit address `i` is `m/44'/60'/1'/0/i`, so a deposit
/// address never equals the hot wallet (WAL-30). A remote signer maps the same references to its
/// own keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyRef {
    /// The hot wallet of the chain (withdrawals, gas top-ups).
    Hot,
    /// The per-member deposit address with this derivation index (sweeps), below 2^31.
    Deposit(u32),
}

impl fmt::Display for KeyRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hot => f.write_str("hot"),
            Self::Deposit(i) => write!(f, "deposit/{i}"),
        }
    }
}

/// An EIP-1559 (type 2) transaction with an empty access list. Amounts are in wei; an ERC-20
/// transfer has `value` 0 and the `transfer(to, amount)` call in `data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eip1559Tx {
    /// The chain id (replay protection).
    pub chain_id: u64,
    /// The sender's nonce.
    pub nonce: u64,
    /// Tip to the block producer, wei per gas.
    pub max_priority_fee_per_gas: u128,
    /// Fee cap, wei per gas.
    pub max_fee_per_gas: u128,
    /// Gas limit.
    pub gas_limit: u64,
    /// The recipient: the beneficiary, or the token contract.
    pub to: Address,
    /// Wei sent; 0 for an ERC-20 transfer.
    pub value: u128,
    /// The call data.
    pub data: Vec<u8>,
}

/// Why the wallet signs (WAL-32 audit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignPurpose {
    /// A member withdrawal from the hot wallet (WAL-25).
    Withdrawal,
    /// A sweep from a deposit address to the hot wallet (WAL-24).
    Sweep,
    /// Gas sent from the hot wallet to a deposit address before an ERC-20 sweep (WAL-24).
    GasTopUp,
}

impl SignPurpose {
    /// The stable wire name of the purpose.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Withdrawal => "withdrawal",
            Self::Sweep => "sweep",
            Self::GasTopUp => "gas_top_up",
        }
    }
}

/// The audit fields logged with every signing request (WAL-32). `amount` is the asset amount as
/// the ledger shows it (decimal string with the asset), `destination` the beneficiary (for an
/// ERC-20 transfer the recipient, not the token contract).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignAudit {
    /// Why the transaction is signed.
    pub purpose: SignPurpose,
    /// The withdrawal or sweep id.
    pub reference: String,
    /// The amount as the ledger shows it (decimal string with the asset).
    pub amount: String,
    /// The beneficiary.
    pub destination: Address,
    /// The staff member who approved the withdrawal, if any.
    pub approved_by: Option<String>,
}

/// One signing request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignRequest {
    /// The key that signs.
    pub key: KeyRef,
    /// The transaction to sign.
    pub tx: Eip1559Tx,
    /// What the audit log records.
    pub audit: SignAudit,
}

/// A signed transaction, stored before broadcast (WAL-25).
#[derive(Clone, PartialEq, Eq)]
pub struct SignedTx {
    /// The signing address.
    pub from: Address,
    /// `0x02 || rlp(...)`, what `eth_sendRawTransaction` takes.
    pub raw: Vec<u8>,
    /// Keccak-256 of `raw`.
    pub hash: [u8; 32],
}

impl SignedTx {
    /// The signed raw transaction, `0x` hex.
    pub fn raw_hex(&self) -> String {
        to_hex(&self.raw)
    }

    /// The transaction hash, `0x` hex.
    pub fn hash_hex(&self) -> String {
        to_hex(&self.hash)
    }
}

impl fmt::Debug for SignedTx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedTx")
            .field("from", &self.from)
            .field("hash", &self.hash_hex())
            .field("raw_len", &self.raw.len())
            .finish()
    }
}

/// Lowercase `0x` hex.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(2 + bytes.len() * 2);
    s.push_str("0x");
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    s
}

/// Parses hex with or without `0x`, an even number of digits.
pub(crate) fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    let h = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    if !h.len().is_multiple_of(2) {
        return Err(format!("odd hex length in `{s}`"));
    }
    let nib = |c: u8| -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err(format!("non-hex digit in `{s}`")),
        }
    };
    h.as_bytes()
        .chunks(2)
        .map(|p| Ok((nib(p[0])? << 4) | nib(p[1])?))
        .collect()
}

//! The signing path of a withdrawal (WAL-22, WAL-25): the transaction a withdrawal sends (native
//! value or an ERC-20 `transfer`), its fee caps and gas limit, and when a mined one is final.

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

/// Withdrawals one pass of `wallet.withdrawal-send` takes, oldest first.
pub const SEND_BATCH: i64 = 20;
/// A `broadcast` transaction the node has not mined is sent again (the same signed bytes, WAL-25)
/// this long after the last send.
pub const REBROADCAST_AFTER: TimeDelta = TimeDelta::seconds(60);
/// Gas of a plain value transfer to an existing account: the least a limit is, never the limit a
/// native transfer is signed with (a transfer that creates the account costs more, WAL-22).
pub const NATIVE_TRANSFER_GAS: u64 = 21_000;
/// The most gas a transfer is signed with: a node estimate above it is refused, not signed.
pub const MAX_TRANSFER_GAS: u64 = 1_000_000;
/// The lowest tip offered, wei per gas (1 gwei): a node that suggests less would leave the
/// transaction waiting.
pub const MIN_PRIORITY_FEE: u128 = 1_000_000_000;
/// Characters kept of a broadcast error.
pub const ERROR_MAX: usize = 500;

/// Selector of ERC-20 `transfer(address,uint256)`.
const TRANSFER_SELECTOR: [u8; 4] = [0xa9, 0x05, 0x9c, 0xbb];

/// How the asset moves on its network (`asset_networks.kind`, WAL-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkKind {
    /// The chain's coin: the value of the transaction.
    Native,
    /// An ERC-20 token at this contract (lowercase `0x` hex): a `transfer` call.
    Erc20 { contract: String },
}

/// What the signing path reads of a withdrawal's network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendNetwork {
    pub kind: NetworkKind,
    /// Blocks a mined withdrawal waits before it is confirmed (the block itself is the first).
    pub confirmations: u32,
}

/// The chain fields of a signed withdrawal (WAL-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedWithdrawal {
    pub id: Uuid,
    pub chain_id: i64,
    /// The hot wallet that signed, lowercase `0x` hex.
    pub from_address: String,
    pub nonce: u64,
    /// Lowercase `0x` hex.
    pub tx_hash: String,
    /// The signed raw transaction, `0x` hex: what every (re)broadcast sends.
    pub signed_tx: String,
    pub signed_at: DateTime<Utc>,
    pub broadcast_at: Option<DateTime<Utc>>,
    pub broadcast_attempts: i32,
    pub mined_block: Option<u64>,
    /// The asset network of the withdrawal (`asset_networks.id`).
    pub network_id: Uuid,
    /// The gas limit, tip and fee cap it was signed with; `None` on a row signed before they were
    /// stored (WAL-22).
    pub gas_limit: Option<u64>,
    pub max_priority_fee_per_gas: Option<u128>,
    pub max_fee_per_gas: Option<u128>,
    /// The hashes a staff replacement superseded, oldest first: any of them may be the one mined
    /// (WAL-25).
    pub replaced_tx_hashes: Vec<String>,
}

impl SignedWithdrawal {
    /// Every transaction it signed: the current one first, then the replaced ones (WAL-25).
    pub fn hashes(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.tx_hash.as_str())
            .chain(self.replaced_tx_hashes.iter().map(String::as_str))
    }
}

/// A replacement's fee (tip or cap, WAL-25): the higher of the current value and 9/8 of the stored
/// one, rounded up, so a node takes it as a replacement of the same nonce.
pub fn replacement_fee(current: u128, stored: Option<u128>) -> u128 {
    let bumped = stored.map_or(0, |s| s.saturating_add(s.div_ceil(8)));
    current.max(bumped)
}

/// The call a withdrawal makes: recipient, wei value and call data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxCall {
    /// The beneficiary (native) or the token contract (ERC-20).
    pub to: [u8; 20],
    pub value: u128,
    pub data: Vec<u8>,
}

/// The call of a withdrawal of `chain_amount` base units to `beneficiary` (WAL-22): the value
/// itself on a native network, `transfer(beneficiary, chain_amount)` on the token contract of an
/// ERC-20 one.
pub fn withdrawal_call(
    kind: &NetworkKind,
    beneficiary: [u8; 20],
    contract: Option<[u8; 20]>,
    chain_amount: u128,
) -> Option<TxCall> {
    match kind {
        NetworkKind::Native => Some(TxCall {
            to: beneficiary,
            value: chain_amount,
            data: Vec::new(),
        }),
        NetworkKind::Erc20 { .. } => {
            let mut data = Vec::with_capacity(68);
            data.extend_from_slice(&TRANSFER_SELECTOR);
            data.extend_from_slice(&[0u8; 12]);
            data.extend_from_slice(&beneficiary);
            data.extend_from_slice(&[0u8; 16]);
            data.extend_from_slice(&chain_amount.to_be_bytes());
            Some(TxCall {
                to: contract?,
                value: 0,
                data,
            })
        }
    }
}

/// The fee caps of an EIP-1559 transaction from the head's base fee and the suggested tip:
/// `(max_priority_fee, max_fee)` with `max_fee = 2 × base fee + tip`, room for the base fee to
/// double before the transaction is mined.
pub fn fee_caps(base_fee: u128, suggested_tip: u128) -> (u128, u128) {
    let tip = suggested_tip.max(MIN_PRIORITY_FEE);
    (tip, base_fee.saturating_mul(2).saturating_add(tip))
}

/// The gas limit of an estimated call: the estimate plus a fifth, so a state change between the
/// estimate and the block does not run the transaction out of gas; at least a plain transfer's gas
/// and at most `MAX_TRANSFER_GAS` (`None` when the estimate is beyond it).
pub fn gas_limit(estimate: u64) -> Option<u64> {
    let limit = estimate
        .saturating_add(estimate / 5)
        .max(NATIVE_TRANSFER_GAS);
    (limit <= MAX_TRANSFER_GAS).then_some(limit)
}

/// Whether a transaction mined in block `mined` is final at head `head` with `required`
/// confirmations (the block itself is the first; at least one).
pub fn is_final(head: u64, mined: u64, required: u32) -> bool {
    head >= mined && head - mined + 1 >= u64::from(required.max(1))
}

/// Whether a `broadcast` transaction with no receipt is due to be sent again (WAL-25).
pub fn rebroadcast_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_none_or(|at| now - at >= REBROADCAST_AFTER)
}

/// The next nonce of a hot wallet: the allocator's row, or the node's pending count when the
/// row is new, whichever is higher, so a transaction the hot wallet sent outside the allocator is
/// never overwritten.
pub fn next_nonce(stored: Option<u64>, chain_pending: u64) -> u64 {
    stored.map_or(chain_pending, |n| n.max(chain_pending))
}

/// Bytes of a lowercase or mixed-case `0x` + 40 hex address.
pub fn address_bytes(address: &str) -> Option<[u8; 20]> {
    let hex = address.strip_prefix("0x")?;
    if hex.len() != 40 {
        return None;
    }
    let mut out = [0u8; 20];
    for (i, pair) in hex.as_bytes().chunks(2).enumerate() {
        let nib = |c: u8| (c as char).to_digit(16);
        let (h, l) = (nib(pair[0])?, nib(pair[1])?);
        out[i] = u8::try_from(h << 4 | l).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_rules() {
        let to = [0x11; 20];
        let token = [0x22; 20];
        // native: the value itself, no data
        let call = withdrawal_call(&NetworkKind::Native, to, None, 5).unwrap();
        assert_eq!((call.to, call.value, call.data.len()), (to, 5, 0));
        // ERC-20: transfer(address, uint256) on the contract, no value (WAL-22)
        let erc20 = NetworkKind::Erc20 {
            contract: "0x22".into(),
        };
        let call = withdrawal_call(&erc20, to, Some(token), 1_000).unwrap();
        assert_eq!((call.to, call.value), (token, 0));
        assert_eq!(call.data.len(), 68);
        assert_eq!(call.data[..4], [0xa9, 0x05, 0x9c, 0xbb]);
        assert_eq!(call.data[4..16], [0u8; 12]);
        assert_eq!(call.data[16..36], to);
        assert_eq!(
            u128::from_be_bytes(call.data[52..68].try_into().unwrap()),
            1_000
        );
        assert_eq!(call.data[36..52], [0u8; 16]);
        assert_eq!(withdrawal_call(&erc20, to, None, 1), None, "no contract");
        // fee caps: the tip never under the floor, max fee = 2 x base + tip
        assert_eq!(fee_caps(10, 0), (MIN_PRIORITY_FEE, 20 + MIN_PRIORITY_FEE));
        assert_eq!(
            fee_caps(10, 2 * MIN_PRIORITY_FEE),
            (2 * MIN_PRIORITY_FEE, 20 + 2 * MIN_PRIORITY_FEE)
        );
        // WAL-25: a replacement pays 9/8 of the stored fee, rounded up, or the current one
        assert_eq!(replacement_fee(100, Some(80)), 100);
        assert_eq!(replacement_fee(0, Some(81)), 81 + 11);
        assert_eq!(replacement_fee(7, None), 7);
        // gas limit: estimate + 1/5, at least a transfer, at most the cap
        assert_eq!(gas_limit(50_000), Some(60_000));
        assert_eq!(gas_limit(1), Some(NATIVE_TRANSFER_GAS));
        assert_eq!(gas_limit(MAX_TRANSFER_GAS), None);
        // finality counts the mined block as the first confirmation
        assert!(is_final(100, 100, 1));
        assert!(is_final(100, 100, 0), "at least one");
        assert!(!is_final(100, 100, 2));
        assert!(is_final(111, 100, 12));
        assert!(!is_final(99, 100, 1), "a head behind the block");
        // the nonce never goes below the node's pending count
        assert_eq!(next_nonce(None, 4), 4);
        assert_eq!(next_nonce(Some(9), 4), 9);
        assert_eq!(next_nonce(Some(3), 4), 4);
        let now = chrono::Utc::now();
        assert!(rebroadcast_due(None, now));
        assert!(!rebroadcast_due(Some(now - TimeDelta::seconds(59)), now));
        assert!(rebroadcast_due(Some(now - REBROADCAST_AFTER), now));
        assert_eq!(
            address_bytes(&format!("0x{}", "ab".repeat(20))),
            Some([0xab; 20])
        );
        assert_eq!(address_bytes("0xzz"), None);
    }
}

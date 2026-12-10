//! Sweeps (WAL-24, WAL-33) and the hot wallet limit (WAL-23, WAL-34): what a sweep moves, the gas
//! it needs and the top-up that pays it, all in integer wei and base units.

use chrono::{DateTime, Utc};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::NetworkKind;

/// Deposit addresses one pass of `wallet.sweep` considers, oldest unswept deposit first.
pub const SWEEP_BATCH: i64 = 20;

/// What a sweep-path transaction does (`wallet_sweeps.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepKind {
    /// A deposit address sends its balance of an asset to the hot wallet.
    Sweep,
    /// The hot wallet sends gas (the chain's coin) to a deposit address before an ERC-20 sweep.
    GasTopUp,
}

/// The states of a sweep-path transaction (`wallet_sweeps.status`): `signed → broadcast →
/// confirmed` or `failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepStatus {
    /// Signed and stored, not yet taken by the node.
    Signed,
    /// Taken by the node; waits for its receipt and confirmations.
    Broadcast,
    /// Mined, successful and final.
    Confirmed,
    /// Reverted, or its nonce went to another transaction.
    Failed,
}

/// The label of a kind.
pub fn sweep_kind_label(k: SweepKind) -> &'static str {
    match k {
        SweepKind::Sweep => "sweep",
        SweepKind::GasTopUp => "gas_top_up",
    }
}

/// A kind from its label.
pub fn parse_sweep_kind(label: &str) -> Option<SweepKind> {
    match label {
        "sweep" => Some(SweepKind::Sweep),
        "gas_top_up" => Some(SweepKind::GasTopUp),
        _ => None,
    }
}

/// The label of a status.
pub fn sweep_status_label(s: SweepStatus) -> &'static str {
    match s {
        SweepStatus::Signed => "signed",
        SweepStatus::Broadcast => "broadcast",
        SweepStatus::Confirmed => "confirmed",
        SweepStatus::Failed => "failed",
    }
}

/// A status from its label.
pub fn parse_sweep_status(label: &str) -> Option<SweepStatus> {
    match label {
        "signed" => Some(SweepStatus::Signed),
        "broadcast" => Some(SweepStatus::Broadcast),
        "confirmed" => Some(SweepStatus::Confirmed),
        "failed" => Some(SweepStatus::Failed),
        _ => None,
    }
}

/// One transaction of the sweep path (`wallet_sweeps`). Addresses and hashes are lowercase `0x`
/// hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sweep {
    pub id: Uuid,
    pub kind: SweepKind,
    pub status: SweepStatus,
    pub chain_id: i64,
    /// The network of the deposit swept; for a top-up, the token network it pays gas for.
    pub network_id: Uuid,
    /// The asset the transaction moves: the swept asset, or the chain's coin for a top-up.
    pub asset_id: Uuid,
    pub deposit_index: u32,
    pub deposit_address: String,
    pub from_address: String,
    pub to_address: String,
    /// Base units moved: token units of an ERC-20 sweep, wei otherwise.
    pub value: u128,
    /// The head the balance was read at: deposits up to it are what a sweep moves.
    pub balance_block: u64,
    pub nonce: u64,
    pub gas_limit: u64,
    pub max_fee_per_gas: u128,
    pub tx_hash: String,
    /// The signed raw transaction, `0x` hex: what every (re)broadcast sends.
    pub signed_tx: String,
    pub broadcast_at: Option<DateTime<Utc>>,
    pub broadcast_attempts: i32,
    pub mined_block: Option<u64>,
    pub created_at: DateTime<Utc>,
}

/// A deposit address with credited deposits of one asset network not yet swept (WAL-33).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepCandidate {
    pub network_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
    pub kind: NetworkKind,
    /// The network's `sweep_min`, ledger minor units of the asset.
    pub sweep_min: Amount,
    pub deposit_index: u32,
    /// Lowercase `0x` hex.
    pub deposit_address: String,
}

/// The chain's coin as the sweep path pays gas in it: its native network and ledger asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GasAsset {
    pub network_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
}

/// A network with a hot wallet limit (WAL-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotLimit {
    pub network_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
    pub kind: NetworkKind,
    /// `hot_wallet_max`, ledger minor units of the asset.
    pub hot_wallet_max: Amount,
}

/// The most a transaction of `gas` gas costs at fee cap `max_fee` (wei).
pub fn gas_budget(gas: u64, max_fee: u128) -> u128 {
    u128::from(gas).saturating_mul(max_fee)
}

/// The value a native sweep sends: the address's balance less the most its gas can cost, so the
/// transaction always pays for itself; `None` when nothing would be left.
pub fn native_sweep_value(balance: u128, gas: u64, max_fee: u128) -> Option<u128> {
    balance
        .checked_sub(gas_budget(gas, max_fee))
        .filter(|v| *v > 0)
}

/// How an ERC-20 sweep of `gas` gas is paid from a deposit address holding `coin` wei (WAL-33):
/// `Ok(fee cap)` when the coin there pays it, at the full cap `max_fee` or, short of it, at the
/// most the coin covers while that still meets the head's `base_fee + tip`; `Err(top-up)` with the
/// wei the hot wallet sends first otherwise.
pub fn token_gas(
    coin: u128,
    gas: u64,
    base_fee: u128,
    tip: u128,
    max_fee: u128,
) -> Result<u128, u128> {
    let budget = gas_budget(gas, max_fee);
    if coin >= budget {
        return Ok(max_fee);
    }
    let affordable = coin / u128::from(gas.max(1));
    if affordable >= base_fee.saturating_add(tip) {
        return Ok(affordable);
    }
    Err(budget - coin)
}

/// Whether the hot wallet's balance (ledger minor units) is above its limit (WAL-34).
pub fn over_hot_limit(balance: Amount, max: Amount) -> bool {
    balance.minor() > max.minor()
}

/// The wei a mined transaction paid: gas used times the effective price, or the signed fee cap
/// when the node does not report the price (an upper bound).
pub fn gas_paid(gas_used: u64, effective_price: Option<u128>, max_fee: u128) -> u128 {
    u128::from(gas_used).saturating_mul(effective_price.unwrap_or(max_fee))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAS: u64 = 21_000;
    const MAX_FEE: u128 = 30_000_000_000;

    #[test]
    fn a_native_sweep_keeps_its_gas_budget() {
        let budget = gas_budget(GAS, MAX_FEE);
        assert_eq!(budget, 630_000_000_000_000);
        assert_eq!(native_sweep_value(budget + 7, GAS, MAX_FEE), Some(7));
        // nothing left once the gas is paid: no sweep (WAL-24)
        assert_eq!(native_sweep_value(budget, GAS, MAX_FEE), None);
        assert_eq!(native_sweep_value(budget - 1, GAS, MAX_FEE), None);
        assert_eq!(gas_budget(u64::MAX, u128::MAX), u128::MAX, "saturates");
    }

    #[test]
    fn an_erc20_sweep_lowers_its_cap_or_is_topped_up() {
        let gas = 65_000;
        let full = gas_budget(gas, MAX_FEE);
        // enough coin: the full cap
        assert_eq!(token_gas(full, gas, 10, 2, MAX_FEE), Ok(MAX_FEE));
        // short of the full cap but over base fee + tip: the cap the coin covers (WAL-33)
        let coin = u128::from(gas) * 20_000_000_000;
        assert_eq!(
            token_gas(coin, gas, 15_000_000_000, 1_000_000_000, MAX_FEE),
            Ok(20_000_000_000)
        );
        // under base fee + tip: the hot wallet tops up the shortfall to the full budget
        assert_eq!(
            token_gas(coin, gas, 25_000_000_000, 1_000_000_000, MAX_FEE),
            Err(full - coin)
        );
        assert_eq!(token_gas(0, gas, 1, 1, MAX_FEE), Err(full));
    }

    #[test]
    fn the_hot_wallet_limit_and_the_gas_paid() {
        let max = Amount::from_minor(100);
        assert!(
            !over_hot_limit(Amount::from_minor(100), max),
            "WAL-34: at the limit"
        );
        assert!(over_hot_limit(Amount::from_minor(101), max));
        assert_eq!(gas_paid(21_000, Some(2), MAX_FEE), 42_000);
        // no price from the node: the signed cap, an upper bound
        assert_eq!(gas_paid(21_000, None, MAX_FEE), 21_000 * MAX_FEE);
    }
}

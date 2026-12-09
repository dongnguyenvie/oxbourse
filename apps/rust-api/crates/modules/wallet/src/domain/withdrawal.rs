//! Withdrawals: states and transitions (WAL-21), amount conversion and checks (WAL-3, WAL-20,
//! WAL-28), whitelist (WAL-29) and risk flags (WAL-26).

use chrono::{DateTime, TimeDelta, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{WithdrawalRiskFlag, WithdrawalStatus};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::errors::{amount_out_of_range, amount_precision, invalid_amount};

/// A new whitelisted address is usable this long after it was added (WAL-29).
pub const WHITELIST_DELAY: TimeDelta = TimeDelta::hours(24);
/// A change of the whitelist flags withdrawals for this long (`SECURITY_CHANGE`, WAL-26).
pub const SECURITY_CHANGE_WINDOW: TimeDelta = TimeDelta::hours(24);
/// An account younger than this is flagged `NEW_ACCOUNT` (WAL-26).
pub const NEW_ACCOUNT_AGE: TimeDelta = TimeDelta::days(7);
/// Addresses per member on the whitelist (WAL-29).
pub const WHITELIST_MAX: i64 = 50;
/// Characters of a whitelist label.
pub const LABEL_MAX: usize = 64;
/// Characters of an idempotency key (LED-20).
pub const IDEMPOTENCY_KEY_MAX: usize = 128;
/// Characters of a rejection or failure reason.
pub const REASON_MAX: usize = 500;

/// The database label of a status (`wallet_withdrawal_status`).
pub fn status_label(s: WithdrawalStatus) -> &'static str {
    match s {
        WithdrawalStatus::Requested => "requested",
        WithdrawalStatus::Approved => "approved",
        WithdrawalStatus::Signing => "signing",
        WithdrawalStatus::Broadcast => "broadcast",
        WithdrawalStatus::Confirmed => "confirmed",
        WithdrawalStatus::Rejected => "rejected",
        WithdrawalStatus::Failed => "failed",
    }
}

/// The status of a database label; `None` for an unknown one.
pub fn parse_status(label: &str) -> Option<WithdrawalStatus> {
    WithdrawalStatus::ALL
        .iter()
        .copied()
        .find(|s| status_label(*s) == label)
}

/// The database label of a risk flag (`wallet_withdrawals.risk_flags`).
pub fn flag_label(f: WithdrawalRiskFlag) -> &'static str {
    f.as_str()
}

/// The risk flag of a stored label; unknown labels are dropped.
pub fn parse_flag(label: &str) -> Option<WithdrawalRiskFlag> {
    WithdrawalRiskFlag::ALL
        .iter()
        .copied()
        .find(|f| f.as_str() == label)
}

/// Whether a withdrawal in `status` is closed: its hold was released or captured (WAL-21).
pub fn is_closed(status: WithdrawalStatus) -> bool {
    matches!(
        status,
        WithdrawalStatus::Confirmed | WithdrawalStatus::Rejected | WithdrawalStatus::Failed
    )
}

/// The transitions of WAL-21: `requested → approved → signing → broadcast → confirmed`, staff
/// reject a `requested` one, and `approved`, `signing` or `broadcast` may fail. Nothing leaves a
/// closed state.
pub fn can_move(from: WithdrawalStatus, to: WithdrawalStatus) -> bool {
    use WithdrawalStatus::{Approved, Broadcast, Confirmed, Failed, Rejected, Requested, Signing};
    matches!(
        (from, to),
        (Requested, Approved | Rejected)
            | (Approved, Signing | Failed)
            | (Signing, Broadcast | Failed)
            | (Broadcast, Confirmed | Failed)
    )
}

/// The registry row of the asset and its network on the chain (WAL-2, WAL-28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetNetwork {
    pub asset_id: Uuid,
    pub network_id: Uuid,
    pub code: String,
    pub scale: u8,
    pub asset_enabled: bool,
    pub chain_id: i64,
    pub decimals: u8,
    pub min_withdraw: Amount,
    pub max_withdraw: Option<Amount>,
    pub withdraw_fee: Amount,
    pub withdraw_enabled: bool,
    pub daily_limit: Option<Amount>,
    pub review_threshold: Option<Amount>,
    pub dual_threshold: Option<Amount>,
}

/// The ledger and chain amounts of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amounts {
    /// Ledger minor units sent to the address.
    pub amount: Amount,
    /// Ledger minor units of the network fee.
    pub fee: Amount,
    /// `amount + fee`: what the hold reserves (LED-10).
    pub hold: Amount,
    /// The token's base units sent on chain (WAL-3).
    pub chain: i128,
}

/// Reads the requested amount (an integer string of the asset's minor units, EXC-12), converts it
/// to the chain's decimals exactly (WAL-3) and checks the network's min / max (WAL-20).
///
/// # Errors
/// `INVALID_AMOUNT`, `AMOUNT_PRECISION`, `AMOUNT_OUT_OF_RANGE`.
pub fn amounts(raw: &str, net: &AssetNetwork) -> Result<Amounts, AppError> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_amount());
    }
    let amount = raw.parse::<Amount>().map_err(|_| invalid_amount())?;
    if amount.minor() <= 0 {
        return Err(invalid_amount());
    }
    let chain = to_chain(amount, net.scale, net.decimals)?;
    if amount < net.min_withdraw || net.max_withdraw.is_some_and(|max| amount > max) {
        return Err(amount_out_of_range());
    }
    let hold = amount
        .checked_add(net.withdraw_fee)
        .map_err(|_| invalid_amount())?;
    Ok(Amounts {
        amount,
        fee: net.withdraw_fee,
        hold,
        chain,
    })
}

/// `chain = ledger × 10^(decimals − scale)`; when the token has fewer decimals than the ledger
/// scale the amount must divide exactly (WAL-3), else `AMOUNT_PRECISION`.
///
/// # Errors
/// `AMOUNT_PRECISION`, `INVALID_AMOUNT` on overflow.
pub fn to_chain(amount: Amount, scale: u8, decimals: u8) -> Result<i128, AppError> {
    let pow = |n: u8| 10i128.checked_pow(u32::from(n)).ok_or_else(invalid_amount);
    if decimals >= scale {
        amount
            .minor()
            .checked_mul(pow(decimals - scale)?)
            .ok_or_else(invalid_amount)
    } else {
        let div = pow(scale - decimals)?;
        if amount.minor() % div != 0 {
            return Err(amount_precision());
        }
        Ok(amount.minor() / div)
    }
}

/// The start of the UTC day of `now`: the daily limit counts withdrawals since then (WAL-28).
pub fn day_start(now: DateTime<Utc>) -> DateTime<Utc> {
    now.date_naive()
        .and_hms_opt(0, 0, 0)
        .map_or(now, |d| d.and_utc())
}

/// Whether `used` (the day's withdrawals of the asset, not rejected or failed) plus `amount`
/// stays within the asset's daily limit (WAL-28); no limit always passes.
pub fn within_daily_limit(limit: Option<Amount>, used: Amount, amount: Amount) -> bool {
    match limit {
        None => true,
        Some(limit) => used.checked_add(amount).is_ok_and(|total| total <= limit),
    }
}

/// What the risk flags of WAL-26 are computed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskInputs {
    pub now: DateTime<Utc>,
    /// When the member's account was created; `None` when unknown (flagged as new).
    pub account_created_at: Option<DateTime<Utc>>,
    /// The last change of the member's whitelist (turned on or off, address added or removed).
    pub whitelist_changed_at: Option<DateTime<Utc>>,
    /// A deposit of the asset the member has not traded since (WAL-26).
    pub untraded_deposit: bool,
}

/// The risk flags of a request (WAL-26), in a fixed order.
pub fn risk_flags(r: &RiskInputs) -> Vec<WithdrawalRiskFlag> {
    let mut flags = Vec::new();
    if r.account_created_at
        .is_none_or(|at| r.now - at < NEW_ACCOUNT_AGE)
    {
        flags.push(WithdrawalRiskFlag::NewAccount);
    }
    if r.whitelist_changed_at
        .is_some_and(|at| r.now - at < SECURITY_CHANGE_WINDOW)
    {
        flags.push(WithdrawalRiskFlag::SecurityChange);
    }
    if r.untraded_deposit {
        flags.push(WithdrawalRiskFlag::UntradedDeposit);
    }
    flags
}

/// Whether staff must approve (WAL-21): the amount reaches the asset's review threshold, or the
/// request carries a risk flag.
pub fn review_required(net: &AssetNetwork, amount: Amount, flags: &[WithdrawalRiskFlag]) -> bool {
    !flags.is_empty() || net.review_threshold.is_some_and(|t| amount >= t)
}

/// Whether two staff members must approve (four-eyes, XAD-30): the amount reaches the asset's
/// dual threshold.
pub fn dual_required(net: &AssetNetwork, amount: Amount) -> bool {
    net.dual_threshold.is_some_and(|t| amount >= t)
}

/// A stored withdrawal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawal {
    pub id: Uuid,
    pub user_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub asset_scale: u8,
    pub network_id: Uuid,
    pub chain_id: i64,
    pub address: String,
    pub amount: Amount,
    pub fee: Amount,
    pub chain_amount: i128,
    pub hold_id: Uuid,
    pub idempotency_key: String,
    pub status: WithdrawalStatus,
    pub review_required: bool,
    pub dual_required: bool,
    pub risk_flags: Vec<WithdrawalRiskFlag>,
    pub first_approver_id: Option<String>,
    pub first_approved_at: Option<DateTime<Utc>>,
    pub approved_by: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub rejected_by: Option<String>,
    pub reject_reason: Option<String>,
    pub failure_reason: Option<String>,
    /// The hash of the signed transaction, stored before it is broadcast (WAL-25); `None` until
    /// the withdrawal is signed.
    pub tx_hash: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Withdrawal {
    /// Whether a repeat of `createWithdrawal` with the same key asks for the same thing (LED-20).
    pub fn same_request(
        &self,
        asset_id: Uuid,
        chain_id: i64,
        address: &str,
        amount: Amount,
    ) -> bool {
        self.asset_id == asset_id
            && self.chain_id == chain_id
            && self.address.eq_ignore_ascii_case(address)
            && self.amount == amount
    }
}

/// One address of a member's whitelist (WAL-29).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhitelistAddress {
    pub id: Uuid,
    pub user_id: Uuid,
    pub chain_id: i64,
    pub address: String,
    pub label: String,
    pub usable_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// The member's withdrawal settings (WAL-29); a member without a row has the whitelist off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WithdrawSettings {
    pub whitelist_enabled: bool,
    pub whitelist_changed_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: WAL-21 transitions, WAL-3 conversion both ways, WAL-28 daily limit, WAL-26 flags"]
    fn withdrawal_rules() {}
}

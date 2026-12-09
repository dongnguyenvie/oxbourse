//! The shapes several wallet operations share: the withdrawal, its state and risk flags, a
//! whitelisted address. Amounts are integer strings of minor units (EXC-12).

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{WithdrawalRiskFlag, WithdrawalStatus};
use oxb_kernel_core::{AppError, FieldError};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::domain;

/// 422 `VALIDATION_FAILED` on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

// `WithdrawalStatus` on the wire (WAL-21).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub enum WithdrawalStatusChoice {
    #[serde(rename = "REQUESTED")]
    Requested,
    #[serde(rename = "APPROVED")]
    Approved,
    #[serde(rename = "SIGNING")]
    Signing,
    #[serde(rename = "BROADCAST")]
    Broadcast,
    #[serde(rename = "CONFIRMED")]
    Confirmed,
    #[serde(rename = "REJECTED")]
    Rejected,
    #[serde(rename = "FAILED")]
    Failed,
}

impl From<WithdrawalStatus> for WithdrawalStatusChoice {
    fn from(s: WithdrawalStatus) -> Self {
        match s {
            WithdrawalStatus::Requested => Self::Requested,
            WithdrawalStatus::Approved => Self::Approved,
            WithdrawalStatus::Signing => Self::Signing,
            WithdrawalStatus::Broadcast => Self::Broadcast,
            WithdrawalStatus::Confirmed => Self::Confirmed,
            WithdrawalStatus::Rejected => Self::Rejected,
            WithdrawalStatus::Failed => Self::Failed,
        }
    }
}

impl From<WithdrawalStatusChoice> for WithdrawalStatus {
    fn from(s: WithdrawalStatusChoice) -> Self {
        match s {
            WithdrawalStatusChoice::Requested => Self::Requested,
            WithdrawalStatusChoice::Approved => Self::Approved,
            WithdrawalStatusChoice::Signing => Self::Signing,
            WithdrawalStatusChoice::Broadcast => Self::Broadcast,
            WithdrawalStatusChoice::Confirmed => Self::Confirmed,
            WithdrawalStatusChoice::Rejected => Self::Rejected,
            WithdrawalStatusChoice::Failed => Self::Failed,
        }
    }
}

// `WithdrawalRiskFlag` on the wire (WAL-26).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum WithdrawalRiskFlagChoice {
    #[serde(rename = "NEW_ACCOUNT")]
    NewAccount,
    #[serde(rename = "SECURITY_CHANGE")]
    SecurityChange,
    #[serde(rename = "UNTRADED_DEPOSIT")]
    UntradedDeposit,
}

impl From<WithdrawalRiskFlag> for WithdrawalRiskFlagChoice {
    fn from(f: WithdrawalRiskFlag) -> Self {
        match f {
            WithdrawalRiskFlag::NewAccount => Self::NewAccount,
            WithdrawalRiskFlag::SecurityChange => Self::SecurityChange,
            WithdrawalRiskFlag::UntradedDeposit => Self::UntradedDeposit,
        }
    }
}

// A withdrawal as its member sees it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Withdrawal {
    #[schema(format = Uuid)]
    id: String,
    /// The asset code, e.g. USDT
    asset: String,
    /// The asset's ledger scale: decimals of the minor units
    #[schema(format = Int32)]
    scale: i32,
    #[schema(format = Int64)]
    chain_id: i64,
    /// EIP-55 checksummed destination
    address: String,
    /// Minor units sent to the address
    amount: String,
    /// Minor units of the network fee, held with the amount
    fee: String,
    status: WithdrawalStatusChoice,
    /// Whether staff must approve before signing
    review_required: bool,
    #[schema(required = true)]
    reject_reason: Option<String>,
    /// The on-chain transaction hash, once signed (WAL-25)
    #[schema(required = true)]
    tx_hash: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<domain::Withdrawal> for Withdrawal {
    fn from(w: domain::Withdrawal) -> Self {
        Self {
            id: w.id.to_string(),
            asset: w.asset_code,
            scale: i32::from(w.asset_scale),
            chain_id: w.chain_id,
            address: w.address,
            amount: w.amount.to_string(),
            fee: w.fee.to_string(),
            status: w.status.into(),
            review_required: w.review_required,
            reject_reason: w.reject_reason,
            tx_hash: w.tx_hash,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

// A withdrawal in the staff queue (XAD-30).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminWithdrawal {
    #[schema(format = Uuid)]
    id: String,
    #[schema(format = Uuid)]
    user_id: String,
    asset: String,
    #[schema(format = Int32)]
    scale: i32,
    #[schema(format = Int64)]
    chain_id: i64,
    address: String,
    amount: String,
    fee: String,
    /// The token's base units sent on chain
    chain_amount: String,
    status: WithdrawalStatusChoice,
    review_required: bool,
    /// Two different staff members must approve (four-eyes)
    dual_required: bool,
    risk_flags: Vec<WithdrawalRiskFlagChoice>,
    #[schema(required = true)]
    first_approver_id: Option<String>,
    #[schema(required = true)]
    approved_by: Option<String>,
    #[schema(required = true)]
    approved_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    rejected_by: Option<String>,
    #[schema(required = true)]
    reject_reason: Option<String>,
    #[schema(required = true)]
    failure_reason: Option<String>,
    /// The on-chain transaction hash, once signed (WAL-25)
    #[schema(required = true)]
    tx_hash: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<domain::Withdrawal> for AdminWithdrawal {
    fn from(w: domain::Withdrawal) -> Self {
        Self {
            id: w.id.to_string(),
            user_id: w.user_id.to_string(),
            asset: w.asset_code,
            scale: i32::from(w.asset_scale),
            chain_id: w.chain_id,
            address: w.address,
            amount: w.amount.to_string(),
            fee: w.fee.to_string(),
            chain_amount: w.chain_amount.to_string(),
            status: w.status.into(),
            review_required: w.review_required,
            dual_required: w.dual_required,
            risk_flags: w.risk_flags.into_iter().map(Into::into).collect(),
            first_approver_id: w.first_approver_id,
            approved_by: w.approved_by,
            approved_at: w.approved_at,
            rejected_by: w.rejected_by,
            reject_reason: w.reject_reason,
            failure_reason: w.failure_reason,
            tx_hash: w.tx_hash,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

// One address of the member's withdrawal whitelist (WAL-29).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithdrawAddress {
    #[schema(format = Uuid)]
    id: String,
    #[schema(format = Int64)]
    chain_id: i64,
    /// EIP-55 checksummed
    address: String,
    label: String,
    /// Withdrawals to the address are allowed from this time (24 h after it was added)
    usable_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

impl From<domain::WhitelistAddress> for WithdrawAddress {
    fn from(a: domain::WhitelistAddress) -> Self {
        Self {
            id: a.id.to_string(),
            chain_id: a.chain_id,
            address: a.address,
            label: a.label,
            usable_at: a.usable_at,
            created_at: a.created_at,
        }
    }
}

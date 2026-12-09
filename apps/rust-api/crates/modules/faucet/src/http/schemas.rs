//! The shapes several faucet operations share: the grant, its source and the stats; the
//! `Idempotency-Key` header and amount parsing. Amounts are digit strings of minor units (EXC-12).

use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_money::Amount;
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{AdminGetFaucetStats, Issued, StatsAsset};

/// The idempotency header (XAP-2).
pub const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

/// 422 `VALIDATION_FAILED` on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The `Idempotency-Key` header: present, 1..=128 printable ASCII characters (XAP-2).
pub fn idempotency_key(headers: &HeaderMap) -> Result<String, AppError> {
    let location = "header.Idempotency-Key";
    let value = headers
        .get(IDEMPOTENCY_KEY)
        .ok_or_else(|| invalid(location, "required"))?
        .to_str()
        .map_err(|_| invalid(location, "expected printable ASCII"))?;
    let ok = (1..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic());
    if !ok {
        return Err(invalid(
            location,
            "expected 1 to 128 printable ASCII characters",
        ));
    }
    Ok(value.to_owned())
}

/// A minor-unit amount in text, digits only and > 0.
pub fn positive_amount(location: &str, text: &str) -> Result<Amount, AppError> {
    if text.is_empty() || text.len() > 38 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(location, "expected a string of 1 to 38 digits"));
    }
    let amount: Amount = text
        .parse()
        .map_err(|_| invalid(location, "expected an amount that fits 38 digits"))?;
    if amount.minor() <= 0 {
        return Err(invalid(location, "expected an amount > 0"));
    }
    Ok(amount)
}

/// An asset code: 1..=12 characters.
pub fn asset_code(location: &str, text: &str) -> Result<String, AppError> {
    let code = text.trim();
    if code.is_empty() || code.chars().count() > 12 {
        return Err(invalid(location, "expected length 1..12"));
    }
    Ok(code.to_owned())
}

// `FaucetGrantSource` on the wire (FCT-23).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[schema(as = FaucetGrantSource)]
pub enum SourceChoice {
    #[serde(rename = "MEMBER")]
    Member,
    #[serde(rename = "STAFF")]
    Staff,
}

impl From<FaucetGrantSource> for SourceChoice {
    fn from(s: FaucetGrantSource) -> Self {
        match s {
            FaucetGrantSource::Member => Self::Member,
            FaucetGrantSource::Staff => Self::Staff,
        }
    }
}

// One faucet grant (FCT-10, FCT-11).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetGrant {
    #[schema(format = Uuid)]
    id: String,
    /// The member credited
    #[schema(format = Uuid)]
    member_id: String,
    /// The asset code, e.g. USDT
    asset: String,
    #[schema(format = Uuid)]
    asset_id: String,
    /// Minor units credited, digits
    amount: String,
    source: SourceChoice,
    /// The `faucet` ledger entry
    #[schema(format = Uuid)]
    entry_id: String,
    created_at: DateTime<Utc>,
}

// A grant and whether the `Idempotency-Key` was used before (LED-20).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetGrantOutput {
    grant: FaucetGrant,
    /// True when the key was used before: this is the first result
    replayed: bool,
}

impl From<Issued> for FaucetGrantOutput {
    fn from(i: Issued) -> Self {
        let g = i.grant;
        Self {
            grant: FaucetGrant {
                id: g.id.to_string(),
                member_id: g.user_id.to_string(),
                asset: g.asset_code,
                asset_id: g.asset_id.to_string(),
                amount: g.amount.to_string(),
                source: g.source.into(),
                entry_id: g.entry_id.to_string(),
                created_at: g.created_at,
            },
            replayed: i.replayed,
        }
    }
}

// The issued totals of one asset (FCT-21).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetAssetStats {
    asset: String,
    #[schema(format = Uuid)]
    asset_id: String,
    /// Member + staff, minor units
    issued: String,
    member_issued: String,
    staff_issued: String,
    #[schema(format = Int64)]
    grants: i64,
    /// Null when the asset is not in FAUCET_LIMITS
    per_request_max: Option<String>,
    daily_max: Option<String>,
}

impl From<StatsAsset> for FaucetAssetStats {
    fn from(s: StatsAsset) -> Self {
        Self {
            asset: s.asset,
            asset_id: s.asset_id.to_string(),
            issued: s.issued.to_string(),
            member_issued: s.member_issued.to_string(),
            staff_issued: s.staff_issued.to_string(),
            grants: s.grants,
            per_request_max: s.per_request_max.map(|a| a.to_string()),
            daily_max: s.daily_max.map(|a| a.to_string()),
        }
    }
}

// The faucet's flag, pause switch and totals (FCT-21, FCT-22).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaucetStats {
    /// DEMO_FAUCET_ENABLED
    enabled: bool,
    paused: bool,
    /// The staff member who paused, while paused
    #[schema(format = Uuid)]
    paused_by: Option<String>,
    paused_at: Option<DateTime<Utc>>,
    assets: Vec<FaucetAssetStats>,
}

impl From<AdminGetFaucetStats> for FaucetStats {
    fn from(s: AdminGetFaucetStats) -> Self {
        Self {
            enabled: s.enabled,
            paused: s.paused,
            paused_by: s.paused_by.map(|u| u.to_string()),
            paused_at: s.paused_at,
            assets: s.assets.into_iter().map(Into::into).collect(),
        }
    }
}

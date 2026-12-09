//! What the ledger operations share: the enums on the wire, the caller's member id, the
//! `Idempotency-Key` header (XAP-2) and the amount text.

use axum::http::HeaderMap;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::MemberAuth;
use oxb_mod_ledger_port::{Amount, Book, EntryKind, Uuid, WalletType};
use serde::Deserialize;
use utoipa::ToSchema;

/// The `Idempotency-Key` header name (XAP-2).
pub const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

// The book of an account (LED-1).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LedgerBook)]
pub enum BookChoice {
    Real,
    Paper,
}

impl From<BookChoice> for Book {
    fn from(b: BookChoice) -> Self {
        match b {
            BookChoice::Real => Book::Real,
            BookChoice::Paper => Book::Paper,
        }
    }
}

// The wallet of a member (LED-1).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LedgerWalletType)]
pub enum WalletChoice {
    Spot,
    Futures,
    Binary,
    Funding,
}

impl From<WalletChoice> for WalletType {
    fn from(w: WalletChoice) -> Self {
        match w {
            WalletChoice::Spot => WalletType::Spot,
            WalletChoice::Futures => WalletType::Futures,
            WalletChoice::Binary => WalletType::Binary,
            WalletChoice::Funding => WalletType::Funding,
        }
    }
}

// The kind of a journal entry (LED-2).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LedgerEntryKind)]
pub enum KindChoice {
    Deposit,
    Withdrawal,
    Transfer,
    Trade,
    Fee,
    BinaryStake,
    BinaryPayout,
    Funding,
    Liquidation,
    Insurance,
    Adjustment,
    Faucet,
}

impl From<KindChoice> for EntryKind {
    fn from(k: KindChoice) -> Self {
        match k {
            KindChoice::Deposit => EntryKind::Deposit,
            KindChoice::Withdrawal => EntryKind::Withdrawal,
            KindChoice::Transfer => EntryKind::Transfer,
            KindChoice::Trade => EntryKind::Trade,
            KindChoice::Fee => EntryKind::Fee,
            KindChoice::BinaryStake => EntryKind::BinaryStake,
            KindChoice::BinaryPayout => EntryKind::BinaryPayout,
            KindChoice::Funding => EntryKind::Funding,
            KindChoice::Liquidation => EntryKind::Liquidation,
            KindChoice::Insurance => EntryKind::Insurance,
            KindChoice::Adjustment => EntryKind::Adjustment,
            KindChoice::Faucet => EntryKind::Faucet,
        }
    }
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The caller's member id.
pub fn member_id(auth: &MemberAuth) -> Result<Uuid, AppError> {
    auth.0
        .user_id
        .parse()
        .map_err(|_| AppError::internal("member id is not a uuid"))
}

/// A uuid query value, or a 422 at `location`.
pub fn uuid(location: &str, value: &str) -> Result<Uuid, AppError> {
    value
        .parse()
        .map_err(|_| invalid(location, "expected string to be RFC 4122 uuid"))
}

/// An empty query value is no filter.
pub fn given(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.is_empty())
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

/// A minor-unit amount in text: digits only, so JSON never rounds it (LED-2).
pub fn amount(location: &str, text: &str) -> Result<Amount, AppError> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(location, "expected a string of digits"));
    }
    text.parse()
        .map_err(|_| invalid(location, "expected an amount that fits 38 digits"))
}

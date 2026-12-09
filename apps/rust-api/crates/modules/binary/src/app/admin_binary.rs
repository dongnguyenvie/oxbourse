//! The staff operations of the binary module (XAD-20, XAD-23..25): symbols, the round browser and
//! the pool P&L. Reads need `metrics:read`; editing a symbol needs `exchange:binary_write` and is
//! audited in the transaction of the edit.

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_db::{Conn, DbError, Tx, in_tx};
use oxb_kernel_http::AdminPrincipal;
use oxb_kernel_money::Decimal;
use oxb_mod_admin_port::{ACTION_PERMISSION_DENIED, ENTITY_ADMIN_ACCOUNT, require_permissions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::UseCases;

/// Audit action of a symbol edit (XAD-24).
pub const ACTION_SYMBOL_UPDATE: &str = "binary_symbol_update";
/// Audit entity type of a binary symbol.
pub const ENTITY_BINARY_SYMBOL: &str = "BinarySymbol";

/// The client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminMeta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

/// A symbol as staff see and edit it (table `binary_symbols`); money in minor units as digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSymbol {
    pub id: Uuid,
    pub code: String,
    pub index_symbol: String,
    pub round_seconds: i64,
    /// `"0.8500"`.
    pub payout_rate: String,
    pub min_stake: String,
    pub max_stake: String,
    pub max_exposure: String,
    pub enabled: bool,
    pub updated_at: DateTime<Utc>,
}

impl AdminSymbol {
    fn state(&self) -> Value {
        json!({
            "code": self.code,
            "payoutRate": self.payout_rate,
            "minStake": self.min_stake,
            "maxStake": self.max_stake,
            "maxExposure": self.max_exposure,
            "enabled": self.enabled,
        })
    }
}

/// The fields of a symbol edit; `None` keeps the stored value (XAD-24).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolEdit {
    pub payout_rate: Option<String>,
    pub min_stake: Option<String>,
    pub max_stake: Option<String>,
    pub max_exposure: Option<String>,
    pub enabled: Option<bool>,
}

/// A round as the browser lists it (XAD-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminRound {
    pub id: Uuid,
    pub symbol: String,
    /// The database value of the round status (BIN-18).
    pub status: String,
    pub opens_at: DateTime<Utc>,
    pub locks_at: DateTime<Utc>,
    pub settles_at: DateTime<Utc>,
    pub payout_rate: String,
    pub open_price: Option<String>,
    pub close_price: Option<String>,
    pub up_stake: String,
    pub down_stake: String,
    pub up_potential: String,
    pub down_potential: String,
}

/// The filter of the round browser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoundFilter {
    pub symbol: Option<String>,
    pub status: Option<String>,
}

/// The cursor of the round browser: the last row of the page (newest first).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundCursor {
    pub opens_at: DateTime<Utc>,
    pub id: Uuid,
}

/// One symbol's row of the pool P&L, sums in minor units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolRow {
    pub symbol: String,
    pub settled_orders: i64,
    pub settled_stake: i128,
    pub paid_out: i128,
    pub open_stake: i128,
}

/// The pool P&L (XAD-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolReport {
    pub rows: Vec<PoolRow>,
    pub since: DateTime<Utc>,
}

/// The tables behind the staff operations.
#[async_trait]
pub trait AdminRepository: Send + Sync {
    /// Every symbol, by code.
    async fn symbols(&self, conn: Conn<'_>) -> Result<Vec<AdminSymbol>, DbError>;

    /// The symbol, locked until the transaction ends.
    async fn lock_symbol(&self, tx: &mut Tx<'_>, id: Uuid) -> Result<Option<AdminSymbol>, DbError>;

    /// Stores the edited symbol (all five editable columns).
    async fn save_symbol(
        &self,
        tx: &mut Tx<'_>,
        symbol: &AdminSymbol,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// Up to `limit` rounds, newest first, after `after`.
    async fn rounds(
        &self,
        conn: Conn<'_>,
        filter: &RoundFilter,
        after: Option<&RoundCursor>,
        limit: i64,
    ) -> Result<Vec<AdminRound>, DbError>;

    /// The per-symbol sums of `book` (`real` or `paper`): orders settled since `since`, and the
    /// stake still open.
    async fn pool(
        &self,
        conn: Conn<'_>,
        book: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<PoolRow>, DbError>;
}

fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

fn digits(location: &str, text: &str) -> Result<i128, AppError> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(location, "expected digits"));
    }
    text.parse()
        .map_err(|_| invalid(location, "expected a smaller number"))
}

fn payout_rate(text: &str) -> Result<String, AppError> {
    let rate: Decimal = text
        .parse()
        .map_err(|_| invalid("body.payoutRate", "expected a decimal number"))?;
    if rate <= Decimal::ZERO || rate > Decimal::ONE || rate != rate.round_dp(4) {
        return Err(invalid(
            "body.payoutRate",
            "expected a rate > 0 and <= 1 with at most 4 decimals",
        ));
    }
    Ok(format!("{:.4}", rate.round_dp(4)))
}

/// The symbol with `edit` applied, checked against the limits of XAD-24.
fn apply(current: &AdminSymbol, edit: &SymbolEdit) -> Result<AdminSymbol, AppError> {
    let mut next = current.clone();
    if let Some(rate) = &edit.payout_rate {
        next.payout_rate = payout_rate(rate)?;
    }
    if let Some(v) = &edit.min_stake {
        next.min_stake = digits("body.minStake", v)?.to_string();
    }
    if let Some(v) = &edit.max_stake {
        next.max_stake = digits("body.maxStake", v)?.to_string();
    }
    if let Some(v) = &edit.max_exposure {
        next.max_exposure = digits("body.maxExposure", v)?.to_string();
    }
    if let Some(enabled) = edit.enabled {
        next.enabled = enabled;
    }
    let min = digits("body.minStake", &next.min_stake)?;
    let max = digits("body.maxStake", &next.max_stake)?;
    if min == 0 {
        return Err(invalid("body.minStake", "expected a stake > 0"));
    }
    if max < min {
        return Err(invalid("body.maxStake", "expected maxStake >= minStake"));
    }
    Ok(next)
}

/// The statuses of a round (BIN-18) the browser filters on.
pub const ROUND_STATUSES: &[&str] = &["scheduled", "open", "locked", "settling", "settled", "void"];

/// The window of the pool P&L when the caller gives none, in days (XAD-25).
pub const POOL_DAYS_DEFAULT: i64 = 30;

impl UseCases {
    /// Refuses with 403 `PERMISSION_REQUIRED` unless the role grants `perm`, and audits the refusal
    /// as `permission_denied` (ADM-6).
    ///
    /// # Errors
    /// `PERMISSION_REQUIRED`.
    pub async fn permit(
        &self,
        admin: &AdminPrincipal,
        operation: &str,
        perm: PermissionKey,
        meta: &AdminMeta,
    ) -> Result<(), AppError> {
        let Err(denied) = require_permissions(&admin.role, operation, &[perm]) else {
            return Ok(());
        };
        let event = AuditEvent {
            actor_id: Uuid::parse_str(&admin.admin_id).ok(),
            action: ACTION_PERMISSION_DENIED.to_owned(),
            entity_type: ENTITY_ADMIN_ACCOUNT.to_owned(),
            entity_id: Some(admin.admin_id.clone()),
            after_state: Some(denied.after_state()),
            ..client(meta)
        };
        let res: Result<(), String> = async {
            let mut tx = self.db.begin().await.map_err(|e| e.to_string())?;
            self.audit
                .write(&mut tx, event)
                .await
                .map_err(|e| e.to_string())?;
            tx.commit().await.map_err(|e| e.to_string())
        }
        .await;
        if let Err(e) = res {
            tracing::error!(error = %e, "binary: could not write the audit event");
        }
        Err(denied.error())
    }

    /// Every symbol (XAD-23).
    ///
    /// # Errors
    /// A database error.
    pub async fn admin_binary_symbols(&self) -> Result<Vec<AdminSymbol>, AppError> {
        Ok(self.admin.symbols(self.db.conn()).await?)
    }

    /// Edits a symbol and writes its audit row in the same transaction (XAD-24).
    ///
    /// # Errors
    /// `VALIDATION_FAILED`, `NOT_FOUND`, a database error.
    pub async fn admin_update_binary_symbol(
        &self,
        actor_id: &str,
        id: Uuid,
        edit: SymbolEdit,
        meta: AdminMeta,
    ) -> Result<AdminSymbol, AppError> {
        let now = self.clock.now();
        let (repo, audit) = (self.admin.clone(), self.audit.clone());
        let actor = Uuid::parse_str(actor_id).ok();
        in_tx(&self.db, |tx| {
            Box::pin(async move {
                let current = repo
                    .lock_symbol(tx, id)
                    .await?
                    .ok_or_else(|| AppError::not_found("symbol not found"))?;
                let mut next = apply(&current, &edit)?;
                if next == current {
                    return Ok::<_, AppError>(current);
                }
                repo.save_symbol(tx, &next, now).await?;
                next.updated_at = now;
                audit
                    .write(
                        tx,
                        AuditEvent {
                            actor_id: actor,
                            action: ACTION_SYMBOL_UPDATE.to_owned(),
                            entity_type: ENTITY_BINARY_SYMBOL.to_owned(),
                            entity_id: Some(id.to_string()),
                            before_state: Some(current.state()),
                            after_state: Some(next.state()),
                            ..client(&meta)
                        },
                    )
                    .await
                    .map_err(AppError::internal)?;
                Ok(next)
            })
        })
        .await
    }

    /// A page of rounds, newest first (XAD-20, XAD-23).
    ///
    /// # Errors
    /// `VALIDATION_FAILED` (status), `INVALID_CURSOR`, a database error.
    pub async fn admin_binary_rounds(
        &self,
        filter: RoundFilter,
        page: PageInput,
    ) -> Result<Page<AdminRound>, AppError> {
        if let Some(status) = &filter.status
            && !ROUND_STATUSES.contains(&status.as_str())
        {
            return Err(invalid("query.status", "expected a round status"));
        }
        let after: Option<RoundCursor> = page.after().map(paging::decode).transpose()?;
        let limit = i64::try_from(page.fetch_limit()).map_err(AppError::internal)?;
        let rows = self
            .admin
            .rounds(self.db.conn(), &filter, after.as_ref(), limit)
            .await?;
        paging::build(rows, &page, |r| RoundCursor {
            opens_at: r.opens_at,
            id: r.id,
        })
    }

    /// The pool P&L of `book` over the last `days` days (XAD-25).
    ///
    /// # Errors
    /// `VALIDATION_FAILED` (book, days), a database error.
    pub async fn admin_binary_pool(
        &self,
        book: &str,
        days: Option<i64>,
    ) -> Result<PoolReport, AppError> {
        if book != "real" && book != "paper" {
            return Err(invalid("query.book", "expected real or paper"));
        }
        let days = days.unwrap_or(POOL_DAYS_DEFAULT);
        if !(1..=3660).contains(&days) {
            return Err(invalid("query.days", "expected number between 1 and 3660"));
        }
        let since = self.clock.now() - Duration::days(days);
        let rows = self.admin.pool(self.db.conn(), book, since).await?;
        Ok(PoolReport { rows, since })
    }
}

/// The client columns of an audit event.
fn client(meta: &AdminMeta) -> AuditEvent {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    AuditEvent {
        request_id: some(&meta.request_id),
        actor_ip: some(&meta.ip),
        user_agent: some(&meta.user_agent),
        ..AuditEvent::default()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn symbol() -> AdminSymbol {
        AdminSymbol {
            id: Uuid::nil(),
            code: "BTC-USDT-1M".to_owned(),
            index_symbol: "BTC-USDT".to_owned(),
            round_seconds: 60,
            payout_rate: "0.8500".to_owned(),
            min_stake: "1000000".to_owned(),
            max_stake: "1000000000".to_owned(),
            max_exposure: "10000000000".to_owned(),
            enabled: true,
            updated_at: DateTime::<Utc>::UNIX_EPOCH,
        }
    }

    #[test]
    fn edit_merges_and_checks_limits() {
        let edit = SymbolEdit {
            payout_rate: Some("0.9".to_owned()),
            enabled: Some(false),
            ..SymbolEdit::default()
        };
        let next = apply(&symbol(), &edit).unwrap();
        assert_eq!(next.payout_rate, "0.9000");
        assert!(!next.enabled);
        for bad in [
            SymbolEdit {
                payout_rate: Some("1.5".to_owned()),
                ..SymbolEdit::default()
            },
            SymbolEdit {
                payout_rate: Some("0.85001".to_owned()),
                ..SymbolEdit::default()
            },
            SymbolEdit {
                max_stake: Some("1".to_owned()),
                ..SymbolEdit::default()
            },
            SymbolEdit {
                min_stake: Some("0".to_owned()),
                ..SymbolEdit::default()
            },
            SymbolEdit {
                max_exposure: Some("-1".to_owned()),
                ..SymbolEdit::default()
            },
        ] {
            assert!(apply(&symbol(), &bad).is_err());
        }
    }
}

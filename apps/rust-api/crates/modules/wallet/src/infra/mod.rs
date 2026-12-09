//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582). Amounts cross the
//! wire as text (`numeric` ↔ `i128`), enums as their labels.

mod chain_reader;
mod chain_watch;
mod deposits;
mod recon;
mod sweeps;
mod withdrawal_send;

pub use chain_reader::EvmChain;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::WithdrawalStatus;
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use crate::app::Repository;
use crate::domain::{
    AssetNetwork, WhitelistAddress, WithdrawSettings, Withdrawal, flag_label, parse_flag,
    parse_status, status_label,
};

/// The Postgres repository of the wallet module.
#[derive(Debug, Clone, Copy, Default)]
pub struct PgStore;

fn decode(what: &str) -> DbError {
    DbError::Other(sqlx::Error::Decode(what.to_owned().into()))
}

fn amount(text: &str) -> Result<Amount, DbError> {
    text.parse::<Amount>()
        .map_err(|_| decode(&format!("bad amount {text}")))
}

fn opt_amount(text: Option<&str>) -> Result<Option<Amount>, DbError> {
    text.map(amount).transpose()
}

fn small(v: i16) -> Result<u8, DbError> {
    u8::try_from(v).map_err(|_| decode("scale or decimals out of range"))
}

#[derive(sqlx::FromRow)]
struct AssetNetworkRow {
    asset_id: Uuid,
    network_id: Uuid,
    code: String,
    scale: i16,
    asset_enabled: bool,
    chain_id: i64,
    decimals: i16,
    min_withdraw: String,
    max_withdraw: Option<String>,
    withdraw_fee: String,
    withdraw_enabled: bool,
    daily_limit: Option<String>,
    review_threshold: Option<String>,
    dual_threshold: Option<String>,
}

impl TryFrom<AssetNetworkRow> for AssetNetwork {
    type Error = DbError;
    fn try_from(r: AssetNetworkRow) -> Result<Self, DbError> {
        Ok(Self {
            asset_id: r.asset_id,
            network_id: r.network_id,
            code: r.code,
            scale: small(r.scale)?,
            asset_enabled: r.asset_enabled,
            chain_id: r.chain_id,
            decimals: small(r.decimals)?,
            min_withdraw: amount(&r.min_withdraw)?,
            max_withdraw: opt_amount(r.max_withdraw.as_deref())?,
            withdraw_fee: amount(&r.withdraw_fee)?,
            withdraw_enabled: r.withdraw_enabled,
            daily_limit: opt_amount(r.daily_limit.as_deref())?,
            review_threshold: opt_amount(r.review_threshold.as_deref())?,
            dual_threshold: opt_amount(r.dual_threshold.as_deref())?,
        })
    }
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    whitelist_enabled: bool,
    whitelist_changed_at: Option<DateTime<Utc>>,
}

impl From<SettingsRow> for WithdrawSettings {
    fn from(r: SettingsRow) -> Self {
        Self {
            whitelist_enabled: r.whitelist_enabled,
            whitelist_changed_at: r.whitelist_changed_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct AddressRow {
    id: Uuid,
    user_id: Uuid,
    chain_id: i64,
    address: String,
    label: String,
    usable_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

impl From<AddressRow> for WhitelistAddress {
    fn from(r: AddressRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            chain_id: r.chain_id,
            address: r.address,
            label: r.label,
            usable_at: r.usable_at,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct WithdrawalRow {
    id: Uuid,
    user_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    asset_scale: i16,
    network_id: Uuid,
    chain_id: i64,
    address: String,
    amount: String,
    fee: String,
    chain_amount: String,
    hold_id: Uuid,
    idempotency_key: String,
    status: String,
    review_required: bool,
    dual_required: bool,
    risk_flags: Vec<String>,
    first_approver_id: Option<String>,
    first_approved_at: Option<DateTime<Utc>>,
    approved_by: Option<String>,
    approved_at: Option<DateTime<Utc>>,
    rejected_by: Option<String>,
    reject_reason: Option<String>,
    failure_reason: Option<String>,
    tx_hash: Option<String>,
    closed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<WithdrawalRow> for Withdrawal {
    type Error = DbError;
    fn try_from(r: WithdrawalRow) -> Result<Self, DbError> {
        Ok(Self {
            id: r.id,
            user_id: r.user_id,
            asset_id: r.asset_id,
            asset_code: r.asset_code,
            asset_scale: small(r.asset_scale)?,
            network_id: r.network_id,
            chain_id: r.chain_id,
            address: r.address,
            amount: amount(&r.amount)?,
            fee: amount(&r.fee)?,
            chain_amount: r
                .chain_amount
                .parse::<i128>()
                .map_err(|_| decode("bad chain amount"))?,
            hold_id: r.hold_id,
            idempotency_key: r.idempotency_key,
            status: parse_status(&r.status).ok_or_else(|| decode("bad withdrawal status"))?,
            review_required: r.review_required,
            dual_required: r.dual_required,
            risk_flags: r.risk_flags.iter().filter_map(|f| parse_flag(f)).collect(),
            first_approver_id: r.first_approver_id,
            first_approved_at: r.first_approved_at,
            approved_by: r.approved_by,
            approved_at: r.approved_at,
            rejected_by: r.rejected_by,
            reject_reason: r.reject_reason,
            failure_reason: r.failure_reason,
            tx_hash: r.tx_hash,
            closed_at: r.closed_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }
}

const WITHDRAWAL_COLUMNS: &str = "w.id, w.user_id, w.asset_id, a.code AS asset_code, \
     a.scale AS asset_scale, w.network_id, w.chain_id, w.address, w.amount::text AS amount, \
     w.fee::text AS fee, w.chain_amount::text AS chain_amount, w.hold_id, w.idempotency_key, \
     w.status::text AS status, w.review_required, w.dual_required, w.risk_flags, \
     w.first_approver_id, w.first_approved_at, w.approved_by, w.approved_at, w.rejected_by, \
     w.reject_reason, w.failure_reason, w.tx_hash, w.closed_at, w.created_at, w.updated_at";

fn rows(rows: Vec<WithdrawalRow>) -> Result<Vec<Withdrawal>, DbError> {
    rows.into_iter().map(Withdrawal::try_from).collect()
}

#[async_trait]
impl Repository for PgStore {
    async fn asset_network(
        &self,
        conn: Conn<'_>,
        asset_code: &str,
        chain_id: i64,
    ) -> Result<Option<AssetNetwork>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<AssetNetworkRow> = sqlx::query_as(
            "SELECT a.id AS asset_id, n.id AS network_id, a.code, a.scale, a.enabled AS asset_enabled, \
             n.chain_id, n.decimals, n.min_withdraw::text AS min_withdraw, \
             n.max_withdraw::text AS max_withdraw, n.withdraw_fee::text AS withdraw_fee, \
             n.withdraw_enabled, a.withdraw_daily_limit::text AS daily_limit, \
             a.withdraw_review_threshold::text AS review_threshold, \
             a.withdraw_dual_threshold::text AS dual_threshold \
             FROM assets a JOIN asset_networks n ON n.asset_id = a.id \
             WHERE a.code = $1 AND n.chain_id = $2",
        )
        .bind(asset_code)
        .bind(chain_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(AssetNetwork::try_from).transpose()
    }

    async fn settings(&self, conn: Conn<'_>, user_id: Uuid) -> Result<WithdrawSettings, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<SettingsRow> = sqlx::query_as(
            "SELECT whitelist_enabled, whitelist_changed_at FROM wallet_withdraw_settings \
             WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into).unwrap_or_default())
    }

    async fn lock_settings(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<WithdrawSettings, DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO wallet_withdraw_settings (user_id, updated_at) VALUES ($1, $2) \
             ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        let row: SettingsRow = sqlx::query_as(
            "SELECT whitelist_enabled, whitelist_changed_at FROM wallet_withdraw_settings \
             WHERE user_id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.into())
    }

    async fn set_whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        enabled: bool,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdraw_settings SET whitelist_enabled = $2, \
             whitelist_changed_at = $3, updated_at = $3 WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(enabled)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn touch_whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdraw_settings SET whitelist_changed_at = $2, updated_at = $2 \
             WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(now)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
    ) -> Result<Vec<WhitelistAddress>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<AddressRow> = sqlx::query_as(
            "SELECT id, user_id, chain_id, address, label, usable_at, created_at \
             FROM wallet_withdraw_addresses WHERE user_id = $1 ORDER BY id DESC",
        )
        .bind(user_id)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn whitelisted(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        chain_id: i64,
        address: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let (found,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM wallet_withdraw_addresses WHERE user_id = $1 \
             AND chain_id = $2 AND lower(address) = lower($3) AND usable_at <= $4)",
        )
        .bind(user_id)
        .bind(chain_id)
        .bind(address)
        .bind(now)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(found)
    }

    async fn chain_known(&self, conn: Conn<'_>, chain_id: i64) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let (found,): (bool,) =
            sqlx::query_as("SELECT EXISTS (SELECT 1 FROM asset_networks WHERE chain_id = $1)")
                .bind(chain_id)
                .fetch_one(&mut *c)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(found)
    }

    async fn whitelist_count(&self, conn: Conn<'_>, user_id: Uuid) -> Result<i64, DbError> {
        let mut c = conn.acquire().await?;
        let (n,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM wallet_withdraw_addresses WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&mut *c)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(n)
    }

    async fn add_address(&self, conn: Conn<'_>, row: &WhitelistAddress) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO wallet_withdraw_addresses \
             (id, user_id, chain_id, address, label, usable_at, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
        )
        .bind(row.id)
        .bind(row.user_id)
        .bind(row.chain_id)
        .bind(&row.address)
        .bind(&row.label)
        .bind(row.usable_at)
        .bind(row.created_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn remove_address(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<bool, DbError> {
        let mut c = conn.acquire().await?;
        let done =
            sqlx::query("DELETE FROM wallet_withdraw_addresses WHERE id = $1 AND user_id = $2")
                .bind(id)
                .bind(user_id)
                .execute(&mut *c)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn find_by_key(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        key: &str,
    ) -> Result<Option<Withdrawal>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<WithdrawalRow> = sqlx::query_as(&format!(
            "SELECT {WITHDRAWAL_COLUMNS} FROM wallet_withdrawals w JOIN assets a ON a.id = w.asset_id \
             WHERE w.user_id = $1 AND w.idempotency_key = $2"
        ))
        .bind(user_id)
        .bind(key)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(Withdrawal::try_from).transpose()
    }

    async fn used_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Amount, DbError> {
        let mut c = conn.acquire().await?;
        let (sum,): (String,) = sqlx::query_as(
            "SELECT COALESCE(sum(amount), 0)::text FROM wallet_withdrawals \
             WHERE user_id = $1 AND asset_id = $2 AND created_at >= $3 \
             AND status NOT IN ('rejected', 'failed')",
        )
        .bind(user_id)
        .bind(asset_id)
        .bind(since)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        amount(&sum)
    }

    async fn insert_withdrawal(&self, conn: Conn<'_>, w: &Withdrawal) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        let flags: Vec<&str> = w.risk_flags.iter().map(|f| flag_label(*f)).collect();
        sqlx::query(
            "INSERT INTO wallet_withdrawals (id, user_id, asset_id, network_id, chain_id, address, \
             amount, fee, chain_amount, hold_id, idempotency_key, status, review_required, \
             dual_required, risk_flags, approved_at, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7::numeric, $8::numeric, $9::numeric, $10, $11, \
             $12::wallet_withdrawal_status, $13, $14, $15, $16, $17, $18)",
        )
        .bind(w.id)
        .bind(w.user_id)
        .bind(w.asset_id)
        .bind(w.network_id)
        .bind(w.chain_id)
        .bind(&w.address)
        .bind(w.amount.to_string())
        .bind(w.fee.to_string())
        .bind(w.chain_amount.to_string())
        .bind(w.hold_id)
        .bind(&w.idempotency_key)
        .bind(status_label(w.status))
        .bind(w.review_required)
        .bind(w.dual_required)
        .bind(&flags)
        .bind(w.approved_at)
        .bind(w.created_at)
        .bind(w.updated_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn lock_withdrawal(
        &self,
        conn: Conn<'_>,
        id: Uuid,
    ) -> Result<Option<Withdrawal>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<WithdrawalRow> = sqlx::query_as(&format!(
            "SELECT {WITHDRAWAL_COLUMNS} FROM wallet_withdrawals w JOIN assets a ON a.id = w.asset_id \
             WHERE w.id = $1 FOR UPDATE OF w"
        ))
        .bind(id)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(Withdrawal::try_from).transpose()
    }

    async fn update_withdrawal(&self, conn: Conn<'_>, w: &Withdrawal) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE wallet_withdrawals SET status = $2::wallet_withdrawal_status, \
             first_approver_id = $3, first_approved_at = $4, approved_by = $5, approved_at = $6, \
             rejected_by = $7, reject_reason = $8, failure_reason = $9, closed_at = $10, \
             updated_at = $11 WHERE id = $1",
        )
        .bind(w.id)
        .bind(status_label(w.status))
        .bind(&w.first_approver_id)
        .bind(w.first_approved_at)
        .bind(&w.approved_by)
        .bind(w.approved_at)
        .bind(&w.rejected_by)
        .bind(&w.reject_reason)
        .bind(&w.failure_reason)
        .bind(w.closed_at)
        .bind(w.updated_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn member_withdrawals(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        before: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Withdrawal>, DbError> {
        let mut c = conn.acquire().await?;
        let found: Vec<WithdrawalRow> = sqlx::query_as(&format!(
            "SELECT {WITHDRAWAL_COLUMNS} FROM wallet_withdrawals w JOIN assets a ON a.id = w.asset_id \
             WHERE w.user_id = $1 AND ($2::uuid IS NULL OR w.id < $2) ORDER BY w.id DESC LIMIT $3"
        ))
        .bind(user_id)
        .bind(before)
        .bind(limit)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows(found)
    }

    async fn withdrawals(
        &self,
        conn: Conn<'_>,
        status: Option<WithdrawalStatus>,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Withdrawal>, DbError> {
        let mut c = conn.acquire().await?;
        let found: Vec<WithdrawalRow> = sqlx::query_as(&format!(
            "SELECT {WITHDRAWAL_COLUMNS} FROM wallet_withdrawals w JOIN assets a ON a.id = w.asset_id \
             WHERE ($1::text IS NULL OR w.status::text = $1) AND ($2::uuid IS NULL OR w.id > $2) \
             ORDER BY w.id ASC LIMIT $3"
        ))
        .bind(status.map(status_label))
        .bind(after)
        .bind(limit)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows(found)
    }
}

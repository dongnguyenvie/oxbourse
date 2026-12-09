//! The reads and writes the compat API needs (XAP-30, XAP-31), as functions of [`UseCases`] over
//! the repository, so the http layer never sees sqlx or `infra`.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
pub use crate::infra::compat::{CandleRow, LevelRow, PublicTradeRow, Ticker24Row};
use crate::infra::{self, compat as q};
pub use crate::infra::{MarketRow, OrderRow, OrderScope, TradeRow};

/// Every market, by symbol.
pub async fn markets(c: &UseCases) -> Result<Vec<MarketRow>, AppError> {
    Ok(infra::markets(c.db().conn()).await?)
}

/// One market.
pub async fn market(c: &UseCases, symbol: &str) -> Result<Option<MarketRow>, AppError> {
    Ok(infra::market(c.db().conn(), symbol).await?)
}

/// The member's order by id.
pub async fn order(c: &UseCases, member: Uuid, id: i64) -> Result<Option<OrderRow>, AppError> {
    Ok(infra::order(c.db().conn(), member, id).await?)
}

/// The member's orders, newest first (open ones or all).
pub async fn orders(
    c: &UseCases,
    member: Uuid,
    symbol: Option<&str>,
    scope: OrderScope,
    limit: i64,
) -> Result<Vec<OrderRow>, AppError> {
    Ok(infra::orders(c.db().conn(), member, symbol, scope, None, limit).await?)
}

/// The member's fills, newest first.
pub async fn trades(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    limit: i64,
) -> Result<Vec<TradeRow>, AppError> {
    Ok(infra::trades(c.db().conn(), member, Some(symbol), None, limit).await?)
}

/// The aggregated resting orders of one side, best first.
pub async fn depth_side(
    c: &UseCases,
    symbol: &str,
    side: &str,
    limit: i64,
) -> Result<Vec<LevelRow>, AppError> {
    Ok(q::depth_side(c.db().conn(), symbol, side, limit).await?)
}

/// The `lastUpdateId` of a depth answer.
pub async fn last_update_id(c: &UseCases) -> Result<i64, AppError> {
    Ok(q::last_update_id(c.db().conn()).await?)
}

/// The newest public trades of `symbol`, newest first.
pub async fn public_trades(
    c: &UseCases,
    symbol: &str,
    limit: i64,
) -> Result<Vec<PublicTradeRow>, AppError> {
    Ok(q::public_trades(c.db().conn(), symbol, None, limit).await?)
}

/// Candles of `seconds`-wide buckets, oldest first.
pub async fn candles(
    c: &UseCases,
    symbol: &str,
    seconds: i64,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: i64,
) -> Result<Vec<CandleRow>, AppError> {
    Ok(q::candles(c.db().conn(), symbol, seconds, from, to, limit).await?)
}

/// The 24 h statistics of `symbol`.
pub async fn ticker24(
    c: &UseCases,
    symbol: &str,
    now: DateTime<Utc>,
) -> Result<Ticker24Row, AppError> {
    Ok(q::ticker24(c.db().conn(), symbol, now).await?)
}

/// The member's order of a client order id.
pub async fn order_by_client_id(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    client_order_id: &str,
) -> Result<Option<OrderRow>, AppError> {
    Ok(q::order_by_client_id(c.db().conn(), member, symbol, client_order_id).await?)
}

/// The member's orders of `symbol` from id `from_id`, oldest first.
pub async fn all_orders(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    from_id: Option<i64>,
    limit: i64,
) -> Result<Vec<OrderRow>, AppError> {
    Ok(q::all_orders(c.db().conn(), member, symbol, from_id, limit).await?)
}

/// The member's orders changed after `after`.
pub async fn orders_changed(
    c: &UseCases,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<OrderRow>, AppError> {
    Ok(q::orders_changed(c.db().conn(), member, after).await?)
}

/// Stores a listen key valid until `expires_at`.
pub async fn insert_listen_key(
    c: &UseCases,
    key: &str,
    member: Uuid,
    expires_at: DateTime<Utc>,
) -> Result<(), AppError> {
    Ok(q::insert_listen_key(c.db().conn(), key, member, expires_at).await?)
}

/// The member's live key.
pub async fn live_listen_key(
    c: &UseCases,
    member: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<String>, AppError> {
    Ok(q::live_listen_key(c.db().conn(), member, now).await?)
}

/// Extends the member's live key; whether there was one.
pub async fn extend_listen_key(
    c: &UseCases,
    key: &str,
    member: Uuid,
    now: DateTime<Utc>,
    expires_at: DateTime<Utc>,
) -> Result<bool, AppError> {
    Ok(q::extend_listen_key(c.db().conn(), key, member, now, expires_at).await?)
}

/// Deletes the member's key; whether it existed.
pub async fn delete_listen_key(c: &UseCases, key: &str, member: Uuid) -> Result<bool, AppError> {
    Ok(q::delete_listen_key(c.db().conn(), key, member).await?)
}

/// The member of a key still valid at `now`.
pub async fn listen_key_member(
    c: &UseCases,
    key: &str,
    now: DateTime<Utc>,
) -> Result<Option<(Uuid, DateTime<Utc>)>, AppError> {
    Ok(q::listen_key_member(c.db().conn(), key, now).await?)
}

/// Drops the keys expired before `now`.
pub async fn purge_listen_keys(c: &UseCases, now: DateTime<Utc>) -> Result<(), AppError> {
    Ok(q::purge_listen_keys(c.db().conn(), now).await?)
}

//! The reads and writes the compat API needs (XAP-30, XAP-31, XAP-36), as functions of
//! [`UseCases`] over the repository, so the http layer never sees sqlx or `infra`.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::gateway::{market_of, position_of};
use super::{FuturesOrder, FuturesPosition, FuturesTrade, UseCases};
use crate::domain::Market;
pub use crate::infra::OrderScope;
pub use crate::infra::compat::{CandleRow, LevelRow};
use crate::infra::{self, compat as q};

/// Every market, by symbol.
pub async fn markets(c: &UseCases) -> Result<Vec<Market>, AppError> {
    infra::markets(c.db.conn())
        .await?
        .iter()
        .map(market_of)
        .collect()
}

/// One market; `UNKNOWN_SYMBOL` when there is none.
pub async fn market(c: &UseCases, symbol: &str) -> Result<Market, AppError> {
    c.market(symbol).await
}

/// The newest mark of the market in whole prices, else its last price.
pub async fn mark(c: &UseCases, market: &Market) -> Result<Option<String>, AppError> {
    Ok(c.mark_ticks(market)
        .await?
        .map(|t| market.price(t).to_string()))
}

/// The member's order by id.
pub async fn order(c: &UseCases, member: Uuid, id: i64) -> Result<Option<FuturesOrder>, AppError> {
    Ok(infra::order(c.db.conn(), member, id)
        .await?
        .map(FuturesOrder::from))
}

/// The member's orders, newest first (open ones or all).
pub async fn orders(
    c: &UseCases,
    member: Uuid,
    symbol: Option<&str>,
    scope: OrderScope,
    limit: i64,
) -> Result<Vec<FuturesOrder>, AppError> {
    Ok(
        infra::orders(c.db.conn(), member, symbol, scope, None, limit)
            .await?
            .into_iter()
            .map(FuturesOrder::from)
            .collect(),
    )
}

/// The member's order of a client order id.
pub async fn order_by_client_id(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    client_order_id: &str,
) -> Result<Option<FuturesOrder>, AppError> {
    Ok(
        q::order_by_client_id(c.db.conn(), member, symbol, client_order_id)
            .await?
            .map(FuturesOrder::from),
    )
}

/// The member's orders of `symbol` from id `from_id`, oldest first.
pub async fn all_orders(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    from_id: Option<i64>,
    limit: i64,
) -> Result<Vec<FuturesOrder>, AppError> {
    Ok(q::all_orders(c.db.conn(), member, symbol, from_id, limit)
        .await?
        .into_iter()
        .map(FuturesOrder::from)
        .collect())
}

/// The member's orders changed after `after`.
pub async fn orders_changed(
    c: &UseCases,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<FuturesOrder>, AppError> {
    Ok(q::orders_changed(c.db.conn(), member, after)
        .await?
        .into_iter()
        .map(FuturesOrder::from)
        .collect())
}

/// The member's fills of `symbol`, newest first, in the settle asset's units.
pub async fn trades(
    c: &UseCases,
    member: Uuid,
    symbol: &str,
    limit: i64,
) -> Result<Vec<FuturesTrade>, AppError> {
    let market = c.market(symbol).await?;
    Ok(
        infra::trades(c.db.conn(), member, Some(symbol), None, limit)
            .await?
            .into_iter()
            .map(|r| FuturesTrade::of(r, Some(&market)))
            .collect(),
    )
}

/// The member's positions that are open or hold margin, at the newest mark.
pub async fn positions(
    c: &UseCases,
    member: Uuid,
    symbol: Option<&str>,
) -> Result<Vec<FuturesPosition>, AppError> {
    c.list_futures_positions(member, symbol).await
}

/// The member's positions changed after `after`, at the newest mark.
pub async fn positions_changed(
    c: &UseCases,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<FuturesPosition>, AppError> {
    let mut out = Vec::new();
    for row in q::positions_changed(c.db.conn(), member, after).await? {
        let market = c.market(&row.symbol).await?;
        let state = position_of(&row)?;
        out.push(
            c.position_view(&market, &state, row.updated_at)
                .await?
                .on_side(super::hedge::order_side(&row.position_side)?),
        );
    }
    Ok(out)
}

/// The aggregated resting orders of one side, best first.
pub async fn depth_side(
    c: &UseCases,
    symbol: &str,
    side: &str,
    limit: i64,
) -> Result<Vec<LevelRow>, AppError> {
    Ok(q::depth_side(c.db.conn(), symbol, side, limit).await?)
}

/// The `lastUpdateId` of a depth answer.
pub async fn last_update_id(c: &UseCases) -> Result<i64, AppError> {
    Ok(q::last_update_id(c.db.conn()).await?)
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
    Ok(q::candles(c.db.conn(), symbol, seconds, from, to, limit).await?)
}

/// Stores a listen key valid until `expires_at`.
pub async fn insert_listen_key(
    c: &UseCases,
    key: &str,
    member: Uuid,
    expires_at: DateTime<Utc>,
) -> Result<(), AppError> {
    Ok(q::insert_listen_key(c.db.conn(), key, member, expires_at).await?)
}

/// The member's live key.
pub async fn live_listen_key(
    c: &UseCases,
    member: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<String>, AppError> {
    Ok(q::live_listen_key(c.db.conn(), member, now).await?)
}

/// Extends the member's live key; whether there was one.
pub async fn extend_listen_key(
    c: &UseCases,
    key: &str,
    member: Uuid,
    now: DateTime<Utc>,
    expires_at: DateTime<Utc>,
) -> Result<bool, AppError> {
    Ok(q::extend_listen_key(c.db.conn(), key, member, now, expires_at).await?)
}

/// Deletes the member's key; whether it existed.
pub async fn delete_listen_key(c: &UseCases, key: &str, member: Uuid) -> Result<bool, AppError> {
    Ok(q::delete_listen_key(c.db.conn(), key, member).await?)
}

/// The member of a key still valid at `now`.
pub async fn listen_key_member(
    c: &UseCases,
    key: &str,
    now: DateTime<Utc>,
) -> Result<Option<(Uuid, DateTime<Utc>)>, AppError> {
    Ok(q::listen_key_member(c.db.conn(), key, now).await?)
}

/// Drops the keys expired before `now`.
pub async fn purge_listen_keys(c: &UseCases, now: DateTime<Utc>) -> Result<(), AppError> {
    Ok(q::purge_listen_keys(c.db.conn(), now).await?)
}

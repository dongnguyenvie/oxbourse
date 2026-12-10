//! What other modules read of a member's futures account and the close of an account (ENG-567,
//! ENG-580, ENG-583): `oxb_app` adapters forward to these functions and map their types, so the
//! futures tables, the PnL maths and the close loop stay in this module. The copytrading module is
//! the reader (CPY-1, CPY-4, CPY-13, CPY-14, CPY-20..28).

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Conn;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use super::{CancelAllFuturesOrdersInput, PlaceFuturesOrderInput, UseCases};
use crate::domain::{OrderRequest, OrderType, Side};
pub use crate::infra::accounts::StreamAfter;
use crate::infra::accounts::{self as q, MemberFillRow};

/// Where a fill of a member comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillOrigin {
    /// A fill of the perp event stream (FUT-13).
    Stream {
        shard: i32,
        seq: i64,
        event_index: i32,
    },
    /// An ADL reduction (RSK-52), keyed once by `adl_key`.
    Adl { adl_key: String },
}

/// One fill of a member, from the member's side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberFill {
    pub origin: FillOrigin,
    /// True for the maker side.
    pub maker: bool,
    pub symbol: String,
    /// The member's side.
    pub side: Side,
    /// Base units.
    pub quantity: Decimal,
    pub price: Decimal,
    pub at: DateTime<Utc>,
}

/// The trading results of one UTC day of a member's fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayResult {
    pub day: NaiveDate,
    /// Σ realized PnL less fees, settle minor units.
    pub pnl: i64,
    /// Fills that realized PnL (closed part of a position).
    pub closed: i64,
    /// Closing fills whose PnL after fee is above zero.
    pub wins: i64,
}

fn dec(s: &str, what: &str) -> Result<Decimal, AppError> {
    s.parse::<Decimal>()
        .map_err(|e| AppError::internal(format!("futures {what}: {e}")))
}

fn fill_of(r: MemberFillRow) -> Result<MemberFill, AppError> {
    let origin = match (r.adl_key, r.shard, r.seq, r.event_index) {
        (Some(adl_key), ..) => FillOrigin::Adl { adl_key },
        (None, Some(shard), Some(seq), Some(event_index)) => FillOrigin::Stream {
            shard,
            seq,
            event_index,
        },
        _ => {
            return Err(AppError::internal(
                "futures fill: no stream place and no ADL key",
            ));
        }
    };
    Ok(MemberFill {
        origin,
        maker: r.maker,
        side: Side::parse(&r.side).ok_or_else(|| AppError::internal("futures fill: side"))?,
        quantity: dec(&r.quantity, "fill quantity")?,
        price: dec(&r.price, "fill price")?,
        symbol: r.symbol,
        at: r.created_at,
    })
}

/// The engine fills of `member` after `cursors` (per shard; a shard with none from its start), in
/// stream order per shard, at most `limit`; fills with itself and ADL fills are left out.
///
/// # Errors
/// A database error; a stored fill that does not parse (internal).
pub async fn stream_fills(
    c: &UseCases,
    member: Uuid,
    cursors: &[StreamAfter],
    limit: i64,
) -> Result<Vec<MemberFill>, AppError> {
    q::stream_fills(c.db.conn(), member, cursors, limit)
        .await?
        .into_iter()
        .map(fill_of)
        .collect()
}

/// The ADL fills of `member` (RSK-52) after `after` (`(at, adl_key)` of the last one read),
/// oldest first, at most `limit`.
///
/// # Errors
/// A database error; a stored fill that does not parse (internal).
pub async fn adl_fills(
    c: &UseCases,
    member: Uuid,
    after: Option<(DateTime<Utc>, &str)>,
    limit: i64,
) -> Result<Vec<MemberFill>, AppError> {
    q::adl_fills(c.db.conn(), member, after, limit)
        .await?
        .into_iter()
        .map(fill_of)
        .collect()
}

/// The market of `symbol`, `None` when there is none.
///
/// # Errors
/// A database error; a stored market that does not parse (internal).
pub async fn find_market(
    c: &UseCases,
    symbol: &str,
) -> Result<Option<crate::domain::Market>, AppError> {
    crate::infra::market(c.db.conn(), symbol)
        .await?
        .as_ref()
        .map(super::gateway::market_of)
        .transpose()
}

/// The leverage of `member` on `symbol`, `None` before it traded it.
///
/// # Errors
/// A database error; a stored leverage below 1 (internal).
pub async fn leverage(c: &UseCases, member: Uuid, symbol: &str) -> Result<Option<u32>, AppError> {
    q::leverage(c.db.conn(), member, symbol)
        .await?
        .map(|l| u32::try_from(l).map_err(|_| AppError::internal("futures leverage below 0")))
        .transpose()
}

/// The unrealized PnL of every position of `member` at the marks, settle minor units (truncated
/// toward zero per position); a position with no mark yet counts 0.
///
/// # Errors
/// A database error; a PnL that does not parse or fit (internal).
pub async fn unrealized_minor(c: &UseCases, member: Uuid) -> Result<i128, AppError> {
    let mut total: i128 = 0;
    for p in c.list_futures_positions(member, None).await? {
        let Some(pnl) = p.unrealized_pnl else {
            continue;
        };
        let market = c.market(&p.symbol).await?;
        let scale = Decimal::from(10_i64.pow(market.settle_scale));
        let minor = dec(&pnl, "unrealized PnL")?
            .checked_mul(scale)
            .and_then(|d| d.trunc().to_i128())
            .ok_or_else(|| AppError::internal("futures unrealized PnL out of range"))?;
        total += minor;
    }
    Ok(total)
}

/// The signed size in base units of each `(member, symbol)` of `pairs` that holds a position, in
/// one statement on `conn`.
///
/// # Errors
/// A database error; a size that does not parse (internal).
pub async fn position_sizes(
    conn: Conn<'_>,
    pairs: &[(Uuid, String)],
) -> Result<HashMap<(Uuid, String), Decimal>, AppError> {
    if pairs.is_empty() {
        return Ok(HashMap::new());
    }
    let (members, symbols): (Vec<Uuid>, Vec<String>) = pairs.iter().cloned().unzip();
    q::net_sizes(conn, &members, &symbols)
        .await?
        .into_iter()
        .map(|(m, s, size)| Ok(((m, s), dec(&size, "position size")?)))
        .collect()
}

/// Open positions plus live orders of `member`, on `conn`.
///
/// # Errors
/// A database error.
pub async fn open_count(conn: Conn<'_>, member: Uuid) -> Result<i64, AppError> {
    Ok(q::open_count(conn, member).await?)
}

/// The members of `members` that hold no position and no live order, on `conn`.
///
/// # Errors
/// A database error.
pub async fn flat_members(conn: Conn<'_>, members: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
    Ok(q::flat(conn, members).await?)
}

/// What a member's positions keep in its futures `locked` of one settle asset (FUT-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionMargin {
    pub member: Uuid,
    pub asset_id: Uuid,
    /// Σ `margin` of the member's positions settled in `asset_id`, settle minor units.
    pub margin: i128,
}

/// Every member's Σ position margin per settle asset, where not zero (FUT-25), on `conn`: the
/// ledger reconciliation reads it on its snapshot as the lock source `futures_position_margin`
/// (LED-53).
///
/// # Errors
/// A database error; a stored margin that does not parse (internal).
pub async fn position_margins(conn: Conn<'_>) -> Result<Vec<PositionMargin>, AppError> {
    q::position_margins(conn)
        .await?
        .into_iter()
        .map(|(member, asset_id, margin)| {
            Ok(PositionMargin {
                member,
                asset_id,
                margin: margin
                    .parse::<i128>()
                    .map_err(|e| AppError::internal(format!("futures margin: {e}")))?,
            })
        })
        .collect()
}

/// The fills of `member` per UTC day, oldest first (CPY-4, CPY-8).
///
/// # Errors
/// A database error.
pub async fn daily_results(c: &UseCases, member: Uuid) -> Result<Vec<DayResult>, AppError> {
    Ok(q::daily_results(c.db.conn(), member)
        .await?
        .into_iter()
        .map(|(day, pnl, closed, wins)| DayResult {
            day,
            pnl,
            closed,
            wins,
        })
        .collect())
}

/// The fills of `member` that realized profit or loss (CPY-1).
///
/// # Errors
/// A database error.
pub async fn closing_fills(c: &UseCases, member: Uuid) -> Result<i64, AppError> {
    Ok(q::closing_fills(c.db.conn(), member).await?)
}

impl UseCases {
    /// Cancels the account's orders and closes each of its positions with a reduce-only market
    /// order (CPY-13, CPY-14). A position that does not close stays open; the error is logged.
    /// The caller calls it again while a position is left (CPY-28): a close is keyed
    /// `<prefix>:<account>:<symbol>:<size>:<attempt>`, the attempt the number of the account's
    /// ended close orders on the symbol, so a close cancelled on a thin book is sent again under
    /// a new key, while one still live is left to work (a lost answer meets its own key, XAP-2).
    ///
    /// # Errors
    /// A database error reading the positions; a stored size that does not parse (internal).
    pub async fn close_account(&self, account: Uuid, prefix: &str) -> Result<(), AppError> {
        if let Err(e) = self
            .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
                member_id: account,
                symbol: None,
            })
            .await
        {
            tracing::warn!(member_id = %account, error = %e, "futures close: cancel failed");
        }
        // each position with its close orders: ended ones and live ones
        let positions = q::closing_positions(self.db.conn(), account, prefix).await?;
        for p in positions {
            if p.live > 0 {
                continue;
            }
            let request = OrderRequest {
                side: if p.size_lots > 0 {
                    Side::Sell
                } else {
                    Side::Buy
                },
                order_type: OrderType::Market,
                time_in_force: None,
                price: None,
                quantity: Some(dec(&p.quantity, "position size")?),
                reduce_only: true,
                stop_price: None,
                working_type: None,
                close_position: false,
                take_profit_price: None,
                stop_loss_price: None,
            };
            let placed = self
                .place_futures_order(PlaceFuturesOrderInput {
                    member_id: account,
                    symbol: p.symbol.clone(),
                    request,
                    client_order_id: None,
                    idempotency_key: format!(
                        "{prefix}:{account}:{}:{}:{}",
                        p.symbol, p.size_lots, p.ended
                    ),
                })
                .await;
            if let Err(e) = placed {
                tracing::warn!(member_id = %account, symbol = p.symbol, error = %e, "futures close: close failed");
            }
        }
        Ok(())
    }
}

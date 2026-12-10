//! Hedge mode in the use cases (RSK-53): the position row of a side, locked and written back, and
//! the side a member's order, fill, funding payment or liquidation is on. One-way mode is side
//! `both` and goes through the same calls unchanged.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use uuid::Uuid;

use crate::domain::{Market, PositionSide, PositionState};
use crate::infra::{self, PositionRow};

/// The member's position of `side` on `market`, locked for the rest of the transaction; created
/// flat the first time, a hedge side at the leverage the member last used on the symbol (so both
/// sides share it), else `default_leverage` (FUT-15, RSK-53).
pub(crate) async fn lock_side(
    tx: &mut Tx<'_>,
    member: Uuid,
    market: &Market,
    side: PositionSide,
    default_leverage: i32,
) -> Result<PositionRow, AppError> {
    if side == PositionSide::Both {
        return Ok(infra::lock_position(tx, member, &market.symbol, default_leverage).await?);
    }
    let leverage = infra::hedge::last_leverage(tx, member, &market.symbol)
        .await?
        .unwrap_or(default_leverage);
    Ok(infra::lock_position_side(tx, member, &market.symbol, side.as_str(), leverage).await?)
}

/// The position rows a transaction is about to change, each with the leverage its row is created
/// at the first time (FUT-21): by (member, side) on one market, the lock order of FUT-21
/// (`PositionSide` orders `both`, `long`, `short`, as the stored text does).
pub(crate) type SideLocks = BTreeMap<(Uuid, PositionSide), i32>;

/// Locks the position rows of `sides` on `market` in the lock order of FUT-21, before the
/// transaction takes any order row: by member, then side, each created flat the first time as
/// [`lock_side`] does. Later locks of these rows in the transaction are rows it already holds.
pub(crate) async fn lock_sides(
    tx: &mut Tx<'_>,
    market: &Market,
    sides: &SideLocks,
) -> Result<(), AppError> {
    for (&(member, side), &leverage) in sides {
        lock_side(tx, member, market, side, leverage).await?;
    }
    Ok(())
}

/// Writes a locked position of `side` back.
pub(crate) async fn write_side(
    tx: &mut Tx<'_>,
    member: Uuid,
    market: &Market,
    side: PositionSide,
    p: &PositionState,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    infra::set_position_side(
        tx,
        member,
        (&market.symbol, side.as_str()),
        p.size,
        &p.entry_value.to_string(),
        &p.margin.to_string(),
        i32::try_from(p.leverage).map_err(AppError::internal)?,
        &p.realized_pnl.to_string(),
        now,
    )
    .await?;
    Ok(())
}

/// The position side of a stored order (`both` for a row written before hedge mode).
pub(crate) fn order_side(stored: &str) -> Result<PositionSide, AppError> {
    PositionSide::parse(stored).ok_or_else(|| AppError::internal("futures: bad position side"))
}

/// The side a position of the member holds for a direction (RSK-53): `both` in one-way mode, else
/// `long` for a long (`long` true) and `short` for a short. A member's mode never changes while a
/// position is open, so the mode read here is the one the position was opened in.
pub(crate) async fn side_of_direction(
    tx: &mut Tx<'_>,
    member: Uuid,
    long: bool,
) -> Result<PositionSide, AppError> {
    Ok(if !infra::hedge::dual_side_in(tx, member).await? {
        PositionSide::Both
    } else if long {
        PositionSide::Long
    } else {
        PositionSide::Short
    })
}

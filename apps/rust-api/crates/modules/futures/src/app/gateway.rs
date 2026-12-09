//! The engine side of the order operations (FUT-6, FUT-11, SPT-26): the market and its shard, its
//! status, the backpressure test, the book's `Open`, and the position and prices the margin checks
//! read.

use std::str::FromStr;

use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;

use chrono::{DateTime, Utc};

use super::{FuturesPosition, UseCases};
use crate::domain::{Market, MarketBracket, MarketStatus, PositionState, RiskSpec};
use crate::infra::{self, BracketRow, MarketRow, PositionRow};

fn bad_row(what: &str) -> AppError {
    AppError::internal(format!("futures: bad {what}"))
}

fn decimal(text: &str, what: &str) -> Result<Decimal, AppError> {
    Decimal::from_str(text).map_err(|_| bad_row(what))
}

fn small(v: i32, what: &str) -> Result<u32, AppError> {
    u32::try_from(v).map_err(|_| bad_row(what))
}

/// A stored minor-unit amount.
pub(crate) fn minor(text: &str, what: &str) -> Result<i128, AppError> {
    text.split('.')
        .next()
        .unwrap_or_default()
        .parse::<i128>()
        .map_err(|_| bad_row(what))
}

/// The stored tier table of a market (RSK-50), ascending.
fn brackets_of(json: &str) -> Result<Vec<MarketBracket>, AppError> {
    let rows: Vec<BracketRow> = serde_json::from_str(json).map_err(|_| bad_row("brackets"))?;
    rows.iter()
        .map(|b| {
            Ok(MarketBracket {
                notional_cap: b
                    .cap
                    .as_deref()
                    .map(|c| minor(c, "notional_cap"))
                    .transpose()?,
                max_leverage: small(b.max_leverage, "max_leverage")?,
                mmr_bps: small(b.mmr_bps, "mmr_bps")?,
            })
        })
        .collect()
}

/// A market row as the domain market.
pub(crate) fn market_of(r: &MarketRow) -> Result<Market, AppError> {
    Ok(Market {
        symbol: r.symbol.clone(),
        base_code: r.base_code.clone(),
        settle_asset_id: r.settle_asset_id,
        settle_code: r.settle_code.clone(),
        settle_scale: u32::try_from(r.settle_scale).map_err(|_| bad_row("settle_scale"))?,
        tick_size: decimal(&r.tick_size, "tick_size")?,
        step_size: decimal(&r.step_size, "step_size")?,
        min_notional: decimal(&r.min_notional, "min_notional")?,
        price_band_bps: small(r.price_band_bps, "price_band_bps")?,
        maker_fee_bps: small(r.maker_fee_bps, "maker_fee_bps")?,
        taker_fee_bps: small(r.taker_fee_bps, "taker_fee_bps")?,
        market_max_slippage_bps: small(r.market_max_slippage_bps, "market_max_slippage_bps")?,
        brackets: brackets_of(&r.brackets)?,
        status: MarketStatus::parse(&r.status),
        last_price: r
            .last_price
            .as_deref()
            .map(|p| decimal(p, "last_price"))
            .transpose()?,
    })
}

/// A position row as the domain position.
pub(crate) fn position_of(r: &PositionRow) -> Result<PositionState, AppError> {
    Ok(PositionState {
        size: r.size_lots,
        entry_value: minor(&r.entry_value, "entry_value")?,
        margin: minor(&r.margin, "margin")?,
        leverage: small(r.leverage, "leverage")?,
        realized_pnl: minor(&r.realized_pnl, "realized_pnl")?,
    })
}

/// The risk spec of a market (FUT-1, RSK-6).
pub(crate) fn risk_spec(market: &Market) -> Result<RiskSpec, AppError> {
    let spec = market
        .spec()
        .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?;
    Ok(RiskSpec {
        quote_per_tick_lot: spec.quote_per_tick_lot,
        brackets: market.brackets(),
        taker_fee_bps: market.taker_fee_bps,
    })
}

impl UseCases {
    /// The market of `symbol`: `UNKNOWN_SYMBOL` when there is none.
    pub(crate) async fn market(&self, symbol: &str) -> Result<Market, AppError> {
        let row = infra::market(self.db.conn(), symbol)
            .await?
            .ok_or_else(|| AppError::new(404, codes::UNKNOWN_SYMBOL, "no such futures market"))?;
        market_of(&row)
    }

    /// The shard of `symbol` in `ENGINE_SHARDS`: a market on no shard takes no orders.
    pub(crate) fn shard_of(&self, symbol: &str) -> Result<u32, AppError> {
        self.engine.shards.get(symbol).copied().ok_or_else(|| {
            AppError::new(
                404,
                codes::UNKNOWN_SYMBOL,
                "the market is on no engine shard",
            )
        })
    }

    /// Refuses a new order on a halted market, and one that may open on a market paused to
    /// reduce-only (RSK-22).
    pub(crate) fn ensure_trading(market: &Market, reduce_only: bool) -> Result<(), AppError> {
        match market.status {
            MarketStatus::Trading => Ok(()),
            MarketStatus::ReduceOnly if reduce_only => Ok(()),
            MarketStatus::ReduceOnly => Err(AppError::conflict(
                codes::MARKET_REDUCE_ONLY,
                "the market takes reduce-only orders only",
            )),
            MarketStatus::Halted => Err(AppError::conflict(
                codes::MARKET_HALTED,
                "the market is halted: cancels only",
            )),
        }
    }

    /// `ENGINE_BUSY` when the shard lags `ENGINE_MAX_INFLIGHT` commands (SPT-26, EXC-28).
    pub(crate) async fn ensure_not_busy(&self, shard: u32) -> Result<(), AppError> {
        let max = u64::try_from(self.engine.max_inflight).unwrap_or(u64::MAX);
        if self.engine.matching.backlog(shard).await? >= max {
            return Err(AppError::new(
                503,
                codes::ENGINE_BUSY,
                "the matching engine is busy; try again",
            ));
        }
        Ok(())
    }

    /// Sends the book's `Open` once per process before its first command; the engine answers
    /// `AlreadyOpen` to a repeat and keeps its spec.
    pub(crate) async fn ensure_open(&self, shard: u32, market: &Market) -> Result<(), AppError> {
        let known = self
            .opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&market.symbol);
        if known {
            return Ok(());
        }
        let spec = market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?;
        self.engine
            .matching
            .open(shard, &market.symbol, &spec)
            .await?;
        self.opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(market.symbol.clone());
        Ok(())
    }

    /// The mark of the market in ticks (RSK-8), else its last trade price; `None` before both.
    pub(crate) async fn mark_ticks(&self, market: &Market) -> Result<Option<u64>, AppError> {
        if let Some(mark) = self.feeds.mark(&market.symbol).await? {
            return Ok(Some(mark));
        }
        Ok(market.last_price.and_then(|p| market.ticks(p)))
    }

    /// [`Self::mark_ticks`], or `NO_MARK_PRICE`.
    pub(crate) async fn require_mark(&self, market: &Market) -> Result<u64, AppError> {
        self.mark_ticks(market).await?.ok_or_else(|| {
            AppError::conflict(
                codes::NO_MARK_PRICE,
                "no mark or last price for the market yet",
            )
        })
    }

    /// A position as the operations return it, at the newest mark.
    pub(crate) async fn position_view(
        &self,
        market: &Market,
        position: &PositionState,
        at: DateTime<Utc>,
    ) -> Result<FuturesPosition, AppError> {
        let mark = self.mark_ticks(market).await?;
        let figures = match mark {
            Some(m) if position.size != 0 => {
                Some(self.risk.figures(&risk_spec(market)?, position, m)?)
            }
            _ => None,
        };
        Ok(FuturesPosition::of(market, position, mark, figures, at))
    }
}

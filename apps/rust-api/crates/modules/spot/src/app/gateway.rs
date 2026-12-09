//! The engine side of the order operations (SPT-14, SPT-26): the market and its shard, the halt,
//! the backpressure test and the book's `Open`.

use std::str::FromStr;

use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;

use super::UseCases;
use crate::domain::{Market, MarketStatus};
use crate::infra::{self, MarketRow};

fn bad_row(what: &str) -> AppError {
    AppError::internal(format!("spot_markets: bad {what}"))
}

fn decimal(text: &str, what: &str) -> Result<Decimal, AppError> {
    Decimal::from_str(text).map_err(|_| bad_row(what))
}

fn bps(v: i32, what: &str) -> Result<u32, AppError> {
    u32::try_from(v).map_err(|_| bad_row(what))
}

/// A market row as the domain market.
pub(crate) fn market_of(r: &MarketRow) -> Result<Market, AppError> {
    Ok(Market {
        symbol: r.symbol.clone(),
        base_asset_id: r.base_asset_id,
        quote_asset_id: r.quote_asset_id,
        base_scale: u32::try_from(r.base_scale).map_err(|_| bad_row("base_scale"))?,
        quote_scale: u32::try_from(r.quote_scale).map_err(|_| bad_row("quote_scale"))?,
        tick_size: decimal(&r.tick_size, "tick_size")?,
        step_size: decimal(&r.step_size, "step_size")?,
        min_notional: decimal(&r.min_notional, "min_notional")?,
        price_band_bps: bps(r.price_band_bps, "price_band_bps")?,
        maker_fee_bps: bps(r.maker_fee_bps, "maker_fee_bps")?,
        taker_fee_bps: bps(r.taker_fee_bps, "taker_fee_bps")?,
        market_max_slippage_bps: bps(r.market_max_slippage_bps, "market_max_slippage_bps")?,
        status: MarketStatus::parse(&r.status),
        last_price: r
            .last_price
            .as_deref()
            .map(|p| decimal(p, "last_price"))
            .transpose()?,
    })
}

impl UseCases {
    /// The market of `symbol`: `UNKNOWN_SYMBOL` when there is none.
    pub(crate) async fn market(&self, symbol: &str) -> Result<Market, AppError> {
        let row = infra::market(self.db.conn(), symbol)
            .await?
            .ok_or_else(|| AppError::new(404, codes::UNKNOWN_SYMBOL, "no such spot market"))?;
        market_of(&row)
    }

    /// The shard of `symbol` in `ENGINE_SHARDS`: a market on no shard takes no orders
    /// (`UNKNOWN_SYMBOL`).
    pub(crate) fn shard_of(&self, symbol: &str) -> Result<u32, AppError> {
        self.engine.shards.get(symbol).copied().ok_or_else(|| {
            AppError::new(
                404,
                codes::UNKNOWN_SYMBOL,
                "the market is on no engine shard",
            )
        })
    }

    /// Refuses a new order on a halted market (SPT-9).
    pub(crate) fn ensure_trading(market: &Market) -> Result<(), AppError> {
        match market.status {
            MarketStatus::Trading => Ok(()),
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

    /// Sends the book's `Open` once per process before its first command (SPT-14); the engine
    /// answers `AlreadyOpen` to a repeat and keeps its spec.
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
}

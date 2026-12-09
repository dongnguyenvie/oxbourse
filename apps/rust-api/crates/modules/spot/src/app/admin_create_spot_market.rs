use std::str::FromStr;

use oxb_kernel_core::{AppError, FieldError, codes};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use uuid::Uuid;

use super::gateway::market_of;
use super::{Meta, UseCases};
use crate::domain::Market;
use crate::infra::{self, NewMarketRow};

/// The audit action of a market made by staff.
pub const AUDIT_ACTION_MARKET_CREATE: &str = "spot_market.create";
/// The audit entity type of a spot market.
pub const AUDIT_ENTITY_SPOT_MARKET: &str = "SpotMarket";

/// What `adminCreateSpotMarket` returns: the market and whether an engine shard serves it.
pub type AdminCreateSpotMarket = (Market, bool);

/// What `adminCreateSpotMarket` takes (XAD-21); decimals as text.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminCreateSpotMarketInput {
    pub symbol: String,
    pub base_asset_id: Uuid,
    pub quote_asset_id: Uuid,
    pub tick_size: String,
    pub step_size: String,
    pub min_notional: String,
    pub price_band_bps: u32,
    pub maker_fee_bps: u32,
    pub taker_fee_bps: u32,
    pub market_max_slippage_bps: u32,
}

/// The state of a market as an audit row keeps it.
pub(super) fn state(m: &Market) -> Value {
    json!({
        "symbol": m.symbol,
        "baseAssetId": m.base_asset_id,
        "quoteAssetId": m.quote_asset_id,
        "tickSize": m.tick_size.normalize().to_string(),
        "stepSize": m.step_size.normalize().to_string(),
        "minNotional": m.min_notional.normalize().to_string(),
        "priceBandBps": m.price_band_bps,
        "makerFeeBps": m.maker_fee_bps,
        "takerFeeBps": m.taker_fee_bps,
        "marketMaxSlippageBps": m.market_max_slippage_bps,
        "status": m.status.as_str(),
    })
}

fn symbol_ok(s: &str) -> bool {
    (1..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

fn parse(field: &str, text: &str, errors: &mut Vec<FieldError>) -> Option<Decimal> {
    match Decimal::from_str(text.trim()) {
        Ok(d) if d >= Decimal::ZERO => Some(d),
        _ => {
            errors.push(FieldError::new(
                format!("body.{field}"),
                "a non-negative decimal",
            ));
            None
        }
    }
}

impl UseCases {
    /// Makes a spot market (XAD-21, SPT-10): the asset scales are copied from the registry, the
    /// sizes must make whole engine units, and the market starts `trading`; when `ENGINE_SHARDS`
    /// names it, its `Open` goes to the shard (SPT-14). Audited.
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED` for a bad field, an unknown, disabled or equal asset or sizes that
    /// make no whole units; 409 `MARKET_EXISTS`; a database error.
    pub async fn admin_create_spot_market(
        &self,
        actor_id: &str,
        input: AdminCreateSpotMarketInput,
        meta: Meta,
    ) -> Result<AdminCreateSpotMarket, AppError> {
        let mut errors = Vec::new();
        if !symbol_ok(&input.symbol) {
            errors.push(FieldError::new("body.symbol", "1 to 20 of A-Z and 0-9"));
        }
        let tick = parse("tickSize", &input.tick_size, &mut errors);
        let step = parse("stepSize", &input.step_size, &mut errors);
        let notional = parse("minNotional", &input.min_notional, &mut errors);
        if tick.is_some_and(|d| d.is_zero()) {
            errors.push(FieldError::new("body.tickSize", "greater than zero"));
        }
        if step.is_some_and(|d| d.is_zero()) {
            errors.push(FieldError::new("body.stepSize", "greater than zero"));
        }
        for (field, v) in [
            ("priceBandBps", input.price_band_bps),
            ("makerFeeBps", input.maker_fee_bps),
            ("takerFeeBps", input.taker_fee_bps),
            ("marketMaxSlippageBps", input.market_max_slippage_bps),
        ] {
            if v > 10_000 {
                errors.push(FieldError::new(format!("body.{field}"), "at most 10000"));
            }
        }
        if input.base_asset_id == input.quote_asset_id {
            errors.push(FieldError::new(
                "body.quoteAssetId",
                "differs from the base asset",
            ));
        }
        let base = self.assets.asset(input.base_asset_id).await?;
        let quote = self.assets.asset(input.quote_asset_id).await?;
        for (field, a) in [("baseAssetId", &base), ("quoteAssetId", &quote)] {
            match a {
                None => errors.push(FieldError::new(
                    format!("body.{field}"),
                    "an asset of the registry",
                )),
                Some(a) if !a.enabled => {
                    errors.push(FieldError::new(format!("body.{field}"), "an enabled asset"));
                }
                Some(_) => {}
            }
        }
        if !errors.is_empty() {
            return Err(AppError::validation(errors));
        }
        let (Some(tick), Some(step), Some(notional), Some(base), Some(quote)) =
            (tick, step, notional, base, quote)
        else {
            return Err(AppError::internal("validated fields missing"));
        };
        let market = Market {
            symbol: input.symbol,
            base_asset_id: base.id,
            quote_asset_id: quote.id,
            base_scale: u32::try_from(base.scale).unwrap_or(0),
            quote_scale: u32::try_from(quote.scale).unwrap_or(0),
            tick_size: tick,
            step_size: step,
            min_notional: notional,
            price_band_bps: input.price_band_bps,
            maker_fee_bps: input.maker_fee_bps,
            taker_fee_bps: input.taker_fee_bps,
            market_max_slippage_bps: input.market_max_slippage_bps,
            status: crate::domain::MarketStatus::Trading,
            last_price: None,
        };
        if market.spec().is_err() {
            return Err(AppError::validation([FieldError::new(
                "body.stepSize",
                "tick and step sizes that make whole minor units (SPT-10)",
            )]));
        }
        let exists =
            || AppError::conflict(codes::MARKET_EXISTS, "a market with that symbol exists");
        if infra::market(self.db.conn(), &market.symbol)
            .await?
            .is_some()
        {
            return Err(exists());
        }
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        let row = NewMarketRow {
            symbol: &market.symbol,
            base_asset_id: market.base_asset_id,
            quote_asset_id: market.quote_asset_id,
            base_scale: base.scale,
            quote_scale: quote.scale,
            tick_size: market.tick_size.to_string(),
            step_size: market.step_size.to_string(),
            min_notional: market.min_notional.to_string(),
            price_band_bps: i32::try_from(market.price_band_bps).unwrap_or(i32::MAX),
            maker_fee_bps: i32::try_from(market.maker_fee_bps).unwrap_or(i32::MAX),
            taker_fee_bps: i32::try_from(market.taker_fee_bps).unwrap_or(i32::MAX),
            market_max_slippage_bps: i32::try_from(market.market_max_slippage_bps)
                .unwrap_or(i32::MAX),
        };
        let inserted = match infra::insert_market(&mut tx, &row).await {
            Ok(v) => v,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e.into());
            }
        };
        if !inserted {
            let _ = tx.rollback().await;
            return Err(exists());
        }
        if let Err(e) = self
            .record(
                &mut tx,
                actor_id,
                AUDIT_ACTION_MARKET_CREATE,
                AUDIT_ENTITY_SPOT_MARKET,
                &market.symbol,
                None,
                Some(state(&market)),
                &meta,
            )
            .await
        {
            let _ = tx.rollback().await;
            return Err(e);
        }
        tx.commit().await.map_err(AppError::internal)?;
        let served = match self.engine.shards.get(&market.symbol) {
            Some(shard) => {
                // The gateway sends `Open` again before the first order, so a failure here only
                // delays the book.
                if let Err(e) = self.ensure_open(*shard, &market).await {
                    tracing::warn!(symbol = %market.symbol, error = %e, "spot: Open not sent");
                }
                true
            }
            None => false,
        };
        let stored = infra::market(self.db.conn(), &market.symbol)
            .await?
            .ok_or_else(|| AppError::internal("the new market is missing"))?;
        Ok((market_of(&stored)?, served))
    }
}

#[cfg(test)]
mod tests {
    use super::symbol_ok;

    #[test]
    fn symbols() {
        assert!(symbol_ok("BTCUSDT"));
        assert!(!symbol_ok(""));
        assert!(!symbol_ok("btc"));
        assert!(!symbol_ok("BTC/USDT"));
    }

    #[test]
    #[ignore = "test ticket: unit: adminCreateSpotMarket rules (XAD-21)"]
    fn admin_create_spot_market_rules() {}
}
